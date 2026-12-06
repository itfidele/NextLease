//! Offline license keys (Ed25519). New keys start `NXL-`; `KPM-` keys issued
//! for Keystone PM stay valid. The app ships only the public key; issue keys
//! with `nextlease-keygen`.
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use chrono::{DateTime, NaiveDate, Utc};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// SubjectPublicKeyInfo (DER, base64). Replaced by `nextlease-keygen init`.
pub const PUBLIC_KEY_SPKI_B64: &str = "MCowBQYDK2VwAyEA7bcwKKB3NZMBH1Q0L6lNAQbO50Cs3QLdf5F0yxP35do=";

pub const TRIAL_DAYS: i64 = 14;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct LicenseInfo {
    pub firm: String,
    #[serde(default)]
    pub seats: u32,
    #[serde(default)]
    pub plan: String,
    #[serde(default)]
    pub issued: String,
    #[serde(default)]
    pub exp: Option<String>,
    #[serde(default)]
    pub id: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LicenseMode {
    Licensed(LicenseInfo),
    Trial { days_left: i64 },
    Expired { reason: String },
}

impl LicenseMode {
    pub fn read_only(&self) -> bool {
        matches!(self, LicenseMode::Expired { .. })
    }
}

/// `license.json` in the data folder (shared with v1).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LicenseState {
    #[serde(default)]
    pub first_run: Option<String>,
    #[serde(default)]
    pub key: Option<String>,
}

fn public_key() -> Option<VerifyingKey> {
    let der = STANDARD.decode(PUBLIC_KEY_SPKI_B64).ok()?;
    let raw: [u8; 32] = der.get(der.len().checked_sub(32)?..)?.try_into().ok()?;
    VerifyingKey::from_bytes(&raw).ok()
}

fn b64url(s: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(s.trim_end_matches('=')).ok()
}

/// Ok with the license, or Err with the reason and (if the signature was
/// genuine) the expired license.
pub fn verify_key(key: &str, today: NaiveDate) -> Result<LicenseInfo, (String, Option<LicenseInfo>)> {
    let clean = key.trim();
    let clean = clean.strip_prefix("NXL-").or_else(|| clean.strip_prefix("KPM-")).unwrap_or(clean);
    let Some((p, s)) = clean.split_once('.') else {
        return Err(("Malformed key".into(), None));
    };
    let (Some(payload), Some(sig)) = (b64url(p), b64url(s)) else {
        return Err(("Invalid key".into(), None));
    };
    let Some(pk) = public_key() else {
        return Err(("This build has no license key installed".into(), None));
    };
    let Ok(sig) = Signature::from_slice(&sig) else {
        return Err(("Invalid key".into(), None));
    };
    if pk.verify(&payload, &sig).is_err() {
        return Err(("Signature check failed".into(), None));
    }
    let lic: LicenseInfo = serde_json::from_slice(&payload).map_err(|_| ("Invalid key".to_string(), None))?;
    if let Some(exp) = lic.exp.as_deref().and_then(|e| NaiveDate::parse_from_str(e, "%Y-%m-%d").ok()) {
        if exp < today {
            return Err((format!("License expired {}", lic.exp.clone().unwrap_or_default()), Some(lic)));
        }
    }
    Ok(lic)
}

pub fn status(state: &LicenseState, now: DateTime<Utc>) -> LicenseMode {
    if let Some(key) = &state.key {
        match verify_key(key, now.date_naive()) {
            Ok(lic) => return LicenseMode::Licensed(lic),
            Err((reason, Some(_))) => return LicenseMode::Expired { reason },
            Err(_) => {}
        }
    }
    let first = state
        .first_run
        .as_deref()
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or(now);
    let used = (now - first).num_milliseconds().div_euclid(86_400_000);
    let left = (TRIAL_DAYS - used).max(0);
    if left > 0 {
        LicenseMode::Trial { days_left: left }
    } else {
        LicenseMode::Expired { reason: "Trial ended".into() }
    }
}

fn state_path(dir: &Path) -> std::path::PathBuf {
    dir.join("license.json")
}

/// Loads `license.json`, recording the first run if this is a new install.
pub fn load_state(dir: &Path) -> LicenseState {
    let mut st: LicenseState = fs::read_to_string(state_path(dir))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    if st.first_run.is_none() {
        st.first_run = Some(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
        let _ = save_state(dir, &st);
    }
    st
}

pub fn save_state(dir: &Path, st: &LicenseState) -> Result<(), String> {
    let text = serde_json::to_string_pretty(st).map_err(|e| e.to_string())?;
    super::store::write_atomic(&state_path(dir), text.as_bytes())
}

pub fn activate(dir: &Path, key: &str) -> Result<LicenseMode, String> {
    verify_key(key, Utc::now().date_naive()).map_err(|(reason, _)| reason)?;
    let mut st = load_state(dir);
    st.key = Some(key.trim().to_string());
    save_state(dir, &st)?;
    Ok(status(&st, Utc::now()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trial_counts_down_then_expires() {
        let now = Utc::now();
        let st = LicenseState { first_run: Some((now - chrono::Duration::days(3)).to_rfc3339()), key: None };
        assert_eq!(status(&st, now), LicenseMode::Trial { days_left: 11 });
        let old = LicenseState { first_run: Some((now - chrono::Duration::days(20)).to_rfc3339()), key: None };
        assert!(status(&old, now).read_only());
    }

    #[test]
    fn rejects_forged_keys() {
        let today = Utc::now().date_naive();
        assert!(verify_key("KPM-abc", today).is_err());
        let payload = URL_SAFE_NO_PAD.encode(br#"{"firm":"Forged","seats":1}"#);
        let sig = URL_SAFE_NO_PAD.encode([7u8; 64]);
        let err = verify_key(&format!("KPM-{payload}.{sig}"), today).unwrap_err();
        assert_eq!(err.0, "Signature check failed");
    }
}
