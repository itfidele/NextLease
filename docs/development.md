# Maintainer guide

The NextLease 2.0.1 source is public for inspection. You may build the desktop app for a 14-day evaluation or for your firm’s own operations under its annual binary license. The release instructions are for authorized maintainers. Commercial source use beyond the permitted local build, embedding, redistribution, resale, and white-label rights are negotiated separately in writing with Nexttek Solutions LLC. [Current license terms](../LICENSE) · [Commercial licensing inquiries](https://nexttek.io)

The public 2.0.0 revision retains its MIT terms. Preserve its original license notice in release packages. [Public 2.0.0 revision](https://github.com/itfidele/nextlease/tree/a9b3162d7ec1eef196b10ab094c36b37c63e7bc0) · [2.0.0 MIT notice](../licenses/NextLease-2.0.0-MIT.txt)

Run commands from the root of the checkout. The `nextlease` binary launches the desktop app. The accounting and storage tests exercise its Rust library without opening a window.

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

For an authorized binary release, build the `nextlease` executable, install the packaging tool, and create the package on the target operating system. The packager configuration selects the desktop application and includes the proprietary license and the historical 2.0.0 notice. [Package metadata](../Cargo.toml)

```sh
cargo build --locked --release --bin nextlease
cargo install cargo-packager --locked
cargo packager --release
```

The manifest sets the output directory to `target/release/packages/`. Inspect each package for the desktop app, the current `LICENSE`, and the `licenses/` folder with the historical MIT and third-party notices. Check the transitive dependencies and native libraries shipped for the target and include their required notices. Keep the issuer executable, private signing key, and issuance log outside customer packages. For Windows, supply a Windows icon and sign the installer. For macOS, sign and notarize the app. If an offline packager run reports that it could not detect the configuration, run `cargo metadata --offline --format-version 1` to identify any crate missing from the local cache. [Third-party notices](../licenses/THIRD-PARTY.txt)

### Automatic releases

Every push to `main` runs `.github/workflows/release.yml`. It does four things:

1. Runs `cargo test` on macOS.
2. Builds the app for macOS (universal: Apple silicon and Intel), Windows x64 and Linux x64.
3. Packages a `.dmg` and `.zip` for macOS, a `.zip` for Windows and a `.tar.gz` for Linux.
4. Publishes them with `SHA256SUMS.txt` as a GitHub Release.

The issuer binary and `keys/` are never built or packaged.

| Push | Release tag | Type |
| --- | --- | --- |
| First push after `version` in `Cargo.toml` changes | `v2.0.2` | Stable, marked Latest |
| Any later push on the same version | `v2.0.2-build.<run>` | Prerelease |

To ship a new stable version, raise `version` in `Cargo.toml` and push. Pull requests and other branches run `.github/workflows/ci.yml` instead: tests on macOS and a compile check on Windows and Linux, with no release. You can also start a release by hand from **Actions → Release → Run workflow**.

macOS signing turns on when these repository secrets exist (**Settings → Secrets and variables → Actions**):

| Secret | Value |
| --- | --- |
| `APPLE_CERTIFICATE_P12` | Base64 of the Developer ID Application certificate exported as `.p12` (`base64 -i cert.p12 \| pbcopy`) |
| `APPLE_CERTIFICATE_PASSWORD` | Password of that `.p12` |
| `APPLE_SIGNING_IDENTITY` | For example `Developer ID Application: Nexttek Solutions LLC (TEAMID)` |
| `APPLE_ID`, `APPLE_TEAM_ID`, `APPLE_APP_PASSWORD` | Apple account, team ID and app-specific password for notarization |

Without them, the app is ad-hoc signed and macOS asks users to confirm it the first time they open it (Control-click → **Open**). To package locally, run `scripts/package-macos.sh target/release/nextlease 2.0.1 1 2.0.1 dist`.

### Firm activation

The desktop trial runs for 14 days. The app verifies firm activation keys offline with an embedded Ed25519 public key. Authorized maintainers can build and run tests with that public key. The separate `nextlease-keygen` binary is reserved for the authorized issuer. [License verifier](../src/core/license.rs)

For everyday activation inside the app, see [Trial and activation](data-and-recovery.md#trial-and-activation). Return to the [project README](../README.md).
