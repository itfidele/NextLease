//! SELLER-SIDE TOOL. Never ship this binary or the keys/ folder.
//!
//!   nextlease-keygen init                                   create keys/private.pem, embed the public key
//!   nextlease-keygen issue --firm "Acme PM" --seats 5 --months 12 [--plan pro]
//!   nextlease-keygen verify NXL-…                           check a key against this build
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use ed25519_dalek::pkcs8::spki::EncodePublicKey;
use ed25519_dalek::pkcs8::{DecodePrivateKey, EncodePrivateKey};
use ed25519_dalek::{Signer, SigningKey};
use nextlease::core::license;
use std::fs;
use std::io::Write;
use std::path::PathBuf;

fn keys_dir() -> PathBuf {
    std::env::var_os("NEXTLEASE_KEYS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("keys"))
}

fn arg(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|a| a == &format!("--{name}")).and_then(|i| args.get(i + 1).cloned())
}

fn fail(msg: &str) -> ! {
    eprintln!("{msg}");
    std::process::exit(1)
}

fn main() {
    let cmd = std::env::args().nth(1).unwrap_or_default();
    let dir = keys_dir();
    let private = dir.join("private.pem");
    match cmd.as_str() {
        "init" => {
            if private.exists() {
                fail("keys/private.pem already exists. Refusing to overwrite it (that would invalidate every key you have sold).");
            }
            let key = SigningKey::generate(&mut rand::rngs::OsRng);
            fs::create_dir_all(&dir).unwrap_or_else(|e| fail(&e.to_string()));
            let pem = key.to_pkcs8_pem(Default::default()).unwrap_or_else(|e| fail(&e.to_string()));
            write_private(&private, pem.as_bytes());
            let spki = key.verifying_key().to_public_key_der().unwrap_or_else(|e| fail(&e.to_string()));
            let b64 = STANDARD.encode(spki.as_bytes());
            let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/core/license.rs");
            let text = fs::read_to_string(&src).unwrap_or_else(|e| fail(&e.to_string()));
            let start = text.find("pub const PUBLIC_KEY_SPKI_B64: &str = \"").unwrap_or_else(|| fail("license.rs has no key constant"));
            let open = start + "pub const PUBLIC_KEY_SPKI_B64: &str = \"".len();
            let close = open + text[open..].find('"').unwrap_or_else(|| fail("license.rs key constant is malformed"));
            let patched = format!("{}{}{}", &text[..open], b64, &text[close..]);
            fs::write(&src, patched).unwrap_or_else(|e| fail(&e.to_string()));
            println!("Keypair created. {} is your signing key: back it up offline and never commit it.", private.display());
            println!("src/core/license.rs now contains the public key. Rebuild the app.");
        }
        "issue" => {
            let pem = fs::read_to_string(&private).unwrap_or_else(|_| fail("Run `nextlease-keygen init` first."));
            let key = SigningKey::from_pkcs8_pem(&pem).unwrap_or_else(|e| fail(&format!("Cannot read private.pem: {e}")));
            let firm = arg("firm").unwrap_or_else(|| fail("--firm is required"));
            let months: i32 = arg("months").and_then(|m| m.parse().ok()).unwrap_or(12);
            let seats: u32 = arg("seats").and_then(|m| m.parse().ok()).unwrap_or(1);
            let today = chrono::Utc::now().date_naive();
            let exp = (months > 0).then(|| nextlease::core::dates::add_months(today, months).format("%Y-%m-%d").to_string());
            let id: String = (0..4).map(|_| format!("{:02x}", rand::random::<u8>())).collect();
            // Field order matches the v1 tool so payloads look the same.
            let payload = serde_json::json!({
                "firm": firm,
                "seats": seats,
                "plan": arg("plan").unwrap_or_else(|| "pro".into()),
                "issued": today.format("%Y-%m-%d").to_string(),
                "exp": exp,
                "id": id,
            });
            let bytes = serde_json::to_vec(&payload).unwrap();
            let sig = key.sign(&bytes);
            let license_key = format!("NXL-{}.{}", URL_SAFE_NO_PAD.encode(&bytes), URL_SAFE_NO_PAD.encode(sig.to_bytes()));
            println!("{}", serde_json::to_string_pretty(&payload).unwrap());
            println!("\nLicense key:\n{license_key}");
            let line = format!("{}\t{}\t{}\n", chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true), payload, license_key);
            let mut log = fs::OpenOptions::new().create(true).append(true).open(dir.join("issued.log")).unwrap_or_else(|e| fail(&e.to_string()));
            let _ = log.write_all(line.as_bytes());
        }
        "verify" => {
            let key = std::env::args().nth(2).unwrap_or_else(|| fail("Usage: nextlease-keygen verify NXL-…"));
            match license::verify_key(&key, chrono::Utc::now().date_naive()) {
                Ok(lic) => println!("Valid: {} · {} seat(s) · plan {} · expires {}", lic.firm, lic.seats, lic.plan, lic.exp.unwrap_or_else(|| "never".into())),
                Err((reason, _)) => fail(&format!("Invalid: {reason}")),
            }
        }
        _ => println!("Usage: nextlease-keygen init | issue --firm \"Name\" --seats N --months N [--plan pro] | verify NXL-…"),
    }
}

fn write_private(path: &PathBuf, bytes: &[u8]) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path).unwrap_or_else(|e| fail(&e.to_string()));
        f.write_all(bytes).unwrap_or_else(|e| fail(&e.to_string()));
    }
    #[cfg(not(unix))]
    fs::write(path, bytes).unwrap_or_else(|e| fail(&e.to_string()));
}
