# Working on NextLease

Run commands from the directory containing `Cargo.toml`. The `nextlease` binary launches the desktop app. Its business logic is also available as a Rust library, which lets the accounting and storage tests run without opening a window.

## Build environment

Use Rust 1.100 or later and Cargo. Keep the checked-in `Cargo.lock` and use `--locked` to build the dependency versions recorded for the project. Start a graphical desktop session to run the app or capture a screen. [Install Rust](https://rust-lang.org/tools/install/)

| Platform | Build notes |
| --- | --- |
| macOS | Install Xcode command-line tools. If a build reports a missing Metal compiler, check the selected Xcode toolchain. [Upstream macOS build notes](https://zed.dev/docs/development/macos) |
| Windows | Use the native Rust MSVC toolchain with the Visual Studio C++ build tools and Windows SDK. [Rust Windows setup](https://rust-lang.github.io/rustup/installation/windows-msvc.html) |
| Linux | Install a C/C++ toolchain, `pkg-config`, and the native graphics and desktop development libraries for your distribution. The pinned GPUI Kit enables X11 by default. [Upstream Linux build prerequisites](https://zed.dev/docs/development/linux) |

```sh
cargo run --locked --bin nextlease
cargo build --locked --release --bin nextlease
```

The second command produces `target/release/nextlease` on macOS and Linux, or `target\release\nextlease.exe` on Windows. For local development, direct the app to a separate data directory. The following examples use a directory under the ignored `target/` tree. A clean build tree can remove those records, so use sample data there.

**macOS or Linux**

```sh
NEXTLEASE_DATA_DIR="$PWD/target/dev-portfolio" cargo run --locked --bin nextlease
```

**Windows PowerShell**

```powershell
$env:NEXTLEASE_DATA_DIR = Join-Path $PWD 'target/dev-portfolio'
cargo run --locked --bin nextlease
Remove-Item Env:NEXTLEASE_DATA_DIR
```

## Find the code

| If you are changing… | Start here |
| --- | --- |
| How records fit together | [Data model](../src/core/model.rs) and [money in integer cents](../src/core/money.rs) |
| Rent, deposits, owner balances or reconciliation | [Ledger and accounting rules](../src/core/ledger.rs) |
| File storage, backups or Keystone migration | [Storage](../src/core/store.rs) |
| Rent-roll import or report exports | [CSV handling](../src/core/csvio.rs) |
| Receipts, statements or printable reports | [Document layouts](../src/core/docs.rs) and [PDF writer](../src/core/pdf.rs) |
| Navigation, keyboard commands or forms | [App entry](../src/main.rs), [menus and shortcuts](../src/ui/mod.rs), [workspace](../src/ui/workspace.rs), and [pages](../src/ui/pages/) |
| Visual identity or sample records | [Theme](../src/ui/theme.rs), [brand artwork](../assets/brand/), and [sample portfolio](../src/core/seed.rs) |

## Run checks

```sh
cargo test --locked
cargo test --locked --test acceptance
```

The first command runs the suite. The second runs just the import-to-restore scenario in [acceptance.rs](../tests/acceptance.rs). It creates temporary portfolios and verifies rent proration, deposit classification, a vendor payment, bank reconciliation, an owner statement PDF, and recovery of an attachment.

To generate five sample PDFs, run the opt-in document test. It writes a receipt, resident statement, owner statement, deposit statement, and reconciliation report to `target/pdf-samples/`. Set `NEXTLEASE_PDF_DIR` to choose a different destination.

```sh
cargo test --locked --lib render_samples -- --ignored
```

## Capture the interface

For the README image, capture the full macOS window in dark mode. From the project root, launch NextLease with a dedicated sample portfolio directory.

```sh
NEXTLEASE_DATA_DIR="$PWD/target/readme-portfolio" NEXTLEASE_APPEARANCE=dark \
cargo run --locked --bin nextlease
```

Choose **Open sample portfolio** on first launch and wait for the confirmation to disappear. With NextLease frontmost, press **Shift-Command-4**, press **Space**, then **Option-click** the window. This captures the native red, yellow, and green controls and omits the surrounding shadow. Save the PNG as `docs/images/nextlease-overview-macos-dark.png`.

The optional screenshot tour opens the app, loads sample records, and performs a few transactions. Give it a dedicated portfolio directory. This example runs in a macOS or Linux shell and writes PNGs to `target/doc-screens/`.

```sh
NEXTLEASE_DATA_DIR="$PWD/target/tour-portfolio" \
NEXTLEASE_SCREENSHOT_DIR="$PWD/target/doc-screens" \
NEXTLEASE_APPEARANCE=dark NEXTLEASE_NO_OPEN=1 \
cargo run --locked --features screenshots --bin nextlease
```

The tour captures the app’s content area. The [tour source](../src/ui/tour.rs) lists the screens and their filenames.

## Distribution and signing

For a local installation, build the `nextlease` release binary. Maintainers preparing installers can use the icons and `cargo-packager` settings in [Cargo.toml](../Cargo.toml). The package also defines an issuer-only executable. Before using automatic packaging, set the following field under `[package.metadata.packager]` in the release checkout so only the desktop app is selected.

```toml
binaries = [{ path = "nextlease", main = true }]
```

With that selection in place, build the release binary, install the packaging tool, and create the package on the target operating system.

```sh
cargo build --locked --release --bin nextlease
cargo install cargo-packager --locked
cargo packager --release
```

The manifest sets the output directory to `target/release/packages/`. Check the resulting package contents before distribution. For a public Windows release, supply a Windows icon and sign the installer. For a public macOS release, sign and notarize the app. If an offline packager run reports that it could not detect the configuration, run `cargo metadata --offline --format-version 1` to identify any crate missing from the local cache.

### Activation keys for distributors

The app verifies firm activation keys with an embedded Ed25519 public key. A user or contributor can build and test NextLease with the checked-in public key. The issuer utility is a separate binary for distributors who manage their own signing key. [License verifier](../src/core/license.rs) · [Issuer utility](../src/bin/keygen.rs)

For a new independent distribution, the issuer’s `init` command creates a private key, updates the embedded public key, and requires a rebuild. For an existing distribution, retain the original signing key so issued keys continue to work. Store the private key and the issuance log outside public source archives and installer contents. The default `keys/` folder is ignored by Git.

Once an issuer has its signing key configured, these are the commands for issuing and verifying a firm’s key. Replace the quoted placeholder in the second command with the complete issued key.

```sh
cargo run --locked --bin nextlease-keygen -- issue --firm "Example Property Group" --seats 1 --months 12 --plan pro
cargo run --locked --bin nextlease-keygen -- verify "NXL-…"
```

For everyday activation inside the app, see [Trial and activation](data-and-recovery.md#trial-and-activation). Return to the [project README](../README.md).
