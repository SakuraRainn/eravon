# Eravon

[中文](README.md) | English

Version 0.1.5. `main` is under development; stable versions are on the `stable` branch and the
[releases page](https://github.com/kaptonia/eravon/releases).

Latest preview: [0.1.5.1](https://github.com/kaptonia/eravon/releases/tag/v0.1.5.1) (not anchored).

Eravon lets a seller sell goods through payment links whose funds are held on chain until the order completes, with a
judge or a guild of judges named in the terms to rule a dispute. The seller publishes products and follows orders in
the desktop app; the buyer opens the payment link in the same desktop app or the Android app, checks it step by step and pays; the Android app is buyer side only. Every order
is settled by its own instance of the Eravon standard contract, which has no owner and no privileged address; no server
or account sits between the parties.

The command line `eravon` offers the same seller and buyer actions as the window, one verb per action
(`seller-<verb>`, `buyer-<verb>`), each answering one JSON on stdout. With `--desktop <data folder>` a verb is done by
the running desktop app that holds that folder, and a request that signs or sends first comes up in the window for you
to approve; once "With a credential" is on in the app's Settings > Command line and AI control, the command line and AI
apps can write this machine's data while the desktop does not have that home open, each with a program key of its own.
`eravon mcp` lets AI apps call these verbs through the Model Context Protocol (MCP); a passcode, a private key or a
recovery phrase is never a parameter, and a program running errands never holds a wallet or a key.

## Download

The 0.1.5 packages ([release page](https://github.com/kaptonia/eravon/releases/tag/v0.1.5)):

| Platform | Download |
|---|---|
| macOS (Apple silicon, macOS 11 or later) | [`ERAVON-0.1.5-macos-arm64.dmg`](https://github.com/kaptonia/eravon/releases/download/v0.1.5/ERAVON-0.1.5-macos-arm64.dmg) · [`.pkg` installer](https://github.com/kaptonia/eravon/releases/download/v0.1.5/ERAVON-0.1.5-macos-arm64.pkg) |
| Windows 10 / 11 (x86_64) | [`ERAVON-0.1.5-windows-x86_64.msi`](https://github.com/kaptonia/eravon/releases/download/v0.1.5/ERAVON-0.1.5-windows-x86_64.msi) · [`.zip` package](https://github.com/kaptonia/eravon/releases/download/v0.1.5/ERAVON-0.1.5-windows-x86_64.zip) |
| Linux (x86_64, glibc 2.31 or later) | [`eravon-app_0.1.5_amd64.deb`](https://github.com/kaptonia/eravon/releases/download/v0.1.5/eravon-app_0.1.5_amd64.deb) · [`AppImage`](https://github.com/kaptonia/eravon/releases/download/v0.1.5/ERAVON-0.1.5-x86_64.AppImage) |
| Linux servers (command line only, x86_64 / aarch64) | [`eravon-0.1.5-linux-x86_64-musl.tar.gz`](https://github.com/kaptonia/eravon/releases/download/v0.1.5/eravon-0.1.5-linux-x86_64-musl.tar.gz) · [`eravon-0.1.5-linux-aarch64-musl.tar.gz`](https://github.com/kaptonia/eravon/releases/download/v0.1.5/eravon-0.1.5-linux-aarch64-musl.tar.gz) |
| Android 11 or later (arm64) | [`ERAVON-0.1.5-android-arm64.apk`](https://github.com/kaptonia/eravon/releases/download/v0.1.5/ERAVON-0.1.5-android-arm64.apk) |
| Source | [`eravon-0.1.5-src.tar.gz`](https://github.com/kaptonia/eravon/releases/download/v0.1.5/eravon-0.1.5-src.tar.gz) |

Check the SHA-256 against [`SHA256SUMS.txt`](https://github.com/kaptonia/eravon/releases/download/v0.1.5/SHA256SUMS.txt) first, then install as described under "Install" below.

## Platforms

- macOS on Apple silicon (`.dmg` and `.pkg` release packages)
- Linux x86_64 (`.deb` and AppImage release packages)
- Linux servers on x86_64 and aarch64 (static command-line-only packages, without the window)
- Windows 10 and 11 on x86_64 (an msi installer and a zip package)
- Android 11 and later on arm64 (an APK, buyer side only; 32-bit ARM and x86_64 Android devices cannot install it)

Every push to `main` and every pull request builds and runs `cargo test --workspace` on macOS, Linux and Windows
(`.github/workflows/test.yml`); until it has been run on a Windows machine, the Windows cell is not yet required to pass.

## Networks

One build knows three preset chains, Ethereum mainnet, OP Mainnet and Sepolia, and treats every chain alike. The logic
contract of the Eravon standard, `Eravon`, is deployed through the public keyless CREATE2 deployer and has the same
address on each; every order is one EIP-1167 minimal proxy instance of it (runtime codeHash
`0x9fcd87aa6d3f7b07234d4eba0cd8277506802498b41c377764ef05b3afb5583f`).

| Chain | Chain id | Standard contract (logic) | From block | Judge registry |
|---|---|---|---|---|
| Ethereum mainnet (default) | 1 | `0x63c2C2a4b21Ad15d68F2A42e746feDB1D8470875` | 26496124 | `0x5da2894fc5260832330305f50f948401b3c904d8` |
| OP Mainnet | 10 | `0x63c2C2a4b21Ad15d68F2A42e746feDB1D8470875` | 160086565 | `0x5da2894fc5260832330305f50f948401b3c904d8` |
| Sepolia testnet | 11155111 | `0x63c2C2a4b21Ad15d68F2A42e746feDB1D8470875` | 12010682 | `0x5da2894fc5260832330305f50f948401b3c904d8` |

Each home keeps its set of chains. The chain a home is made on is chosen when the home is made (the first-run wizard's
Network step, Ethereum mainnet or Custom, or the Test mode switch that pins it to Sepolia; the same on the new-identity
and import sheets; `--chain` on the command line's `seller-vault-init` and `buyer-vault-init`; mainnet when none is
chosen). Settings > Network then adds chains (OP Mainnet is preset, or a custom chain; it is saved only once its nine
required contracts pass the check) and removes them (never Ethereum mainnet, nor a chain that still has an unfinished
order, a product on sale or money not claimed back). Every chain added is online at once, each read through its own
nodes, and an endpoint table that answers another chain is refused by name. A home in test mode adds no chain. There is
one install and one data folder (`ERAVON`) however many chains its homes have.

On first start the home's chain already holds its factory endpoints (three for each preset chain, run by different
operators); Settings > Network has one group for each chain, adds and removes RPC nodes one at a time, adds services such
as Etherscan or Blockscout under "REST API mode", and sets the proxy.

On mainnet, publishing, paying and opening cases spend real ETH for gas, and settlement is in real tokens. The built-in
settlement tokens are USDT, USDC, USDS, DAI, PYUSD, FDUSD, EURC, USDe, WETH and WBTC on mainnet, USDC, USDT, DAI, WETH
and WBTC on OP Mainnet, and USDC, EURC, USDT, WETH and RPT on Sepolia. To try the app out without spending real funds,
turn on Test mode when you make a home.

## Install

The 0.1.5 release provides macOS and Linux packages, command-line packages for Linux servers, a Windows msi installer and zip, and an Android APK. The desktop packages carry the third-party licences
(`THIRD-PARTY-LICENSES.txt`); the Android app carries them inside, under Settings › About › Third-party licences.

**macOS.** Install `Eravon.app` from the `.dmg` (drag it into Applications) or with the `.pkg` installer. The app is
self-signed and is not notarized by Apple. Files downloaded in a browser carry macOS's quarantine flag, and macOS refuses
to open them; on recent macOS, "Open Anyway" in System Settings > Privacy & Security does not always work either. Check
the SHA-256 with `shasum -a 256 <file>` first, then remove the quarantine flag in Terminal:

- With the dmg: before opening the dmg, run the command below, then open the dmg and drag `Eravon.app` to Applications:

  ```
  xattr -d com.apple.quarantine ~/Downloads/ERAVON-0.1.5-macos-arm64.dmg
  ```

  If you have already dragged the app in, run this instead:

  ```
  xattr -dr com.apple.quarantine /Applications/Eravon.app
  ```

- With the pkg: run the command below, then double-click the pkg to install:

  ```
  xattr -d com.apple.quarantine ~/Downloads/ERAVON-0.1.5-macos-arm64.pkg
  ```

Change the paths to wherever you downloaded the files.

macOS 11 or later is required. The command line is `Eravon.app/Contents/MacOS/eravon`; the pkg also installs a copy at
`/usr/local/bin/eravon`. After installing from the dmg, drag the app into Applications first, then turn on "Enable the
eravon command" in the app's Settings > Command line and AI control (it places a link in `/usr/local/bin`, and the
system may ask for an administrator) to type `eravon` in a terminal. `eravon://` links are registered by `Eravon.app`
and open it when clicked. Machine data lives in `~/Library/Application Support/ERAVON/`.

**Linux.** On x86_64, use the `.deb` or the AppImage. Install the `.deb` with
`sudo apt install ./eravon-app_0.1.5_amd64.deb`, which puts the window program `eravon-app` and the command line
`eravon` in `/usr/bin` and Eravon in the applications menu. The AppImage installs nothing: make it executable with
`chmod +x ERAVON-0.1.5-x86_64.AppImage` and open the window with `./ERAVON-0.1.5-x86_64.AppImage window`; the command
line is inside but not exposed, and neither "Enable the eravon command" nor "Connect an AI app" is available in it;
without FUSE, run `./ERAVON-0.1.5-x86_64.AppImage --appimage-extract-and-run window`. Both need glibc 2.31 or later; the
packages are not signed, so check them with `sha256sum <file>` first. The system file dialog goes through the desktop
portal, so `xdg-desktop-portal` and a backend such as `xdg-desktop-portal-gtk` should be installed (the `.deb`
recommends both). `eravon://` links are registered for the current user each time the app starts. Machine data lives
in `~/.local/share/ERAVON/`.

**Linux servers.** On a machine without a desktop, x86_64 or aarch64, use `eravon-0.1.5-linux-<arch>-musl.tar.gz`:
only the command line `eravon`, statically linked and needing no system libraries; check it with `sha256sum <file>`
first. Unpack it with `tar xzf eravon-0.1.5-linux-x86_64-musl.tar.gz` and put `eravon-0.1.5-linux-x86_64-musl/eravon`
on your `PATH` (for example `sudo install -m 755 eravon-0.1.5-linux-x86_64-musl/eravon /usr/local/bin/`). Its verbs are
those of the `eravon` in the desktop packages, and `eravon mcp` connects an AI app; a server has no desktop app, so
`--desktop` is refused as usual. Machine data lives in `~/.local/share/ERAVON/` here too.

**Android.** Only an APK is published, outside any app store. Check its SHA-256 with `sha256sum <file>`, then check with the Android SDK's `apksigner verify --print-certs <file>` that the certificate's SHA-256 is the one the release page gives. Open the APK from the browser or a file manager to install it; the system asks you to allow installs from that source. Google has tightened installs of apps from developers who have not verified their identity: on a managed device the first install asks you to turn on developer mode, wait a day, and confirm with biometrics or the screen lock, once. A debug-signed package and a release-signed one cannot replace each other; uninstall before switching (uninstalling deletes the app's data, so export a whole-machine backup in "Settings > Local data" first). Data lives in the app's private storage and stays out of the system's cloud backup.

**Windows.** On Windows 10 or 11 (x86_64) use `ERAVON-0.1.5-windows-x86_64.msi` or the zip; check the SHA-256 first in
PowerShell with `Get-FileHash <file> -Algorithm SHA256`. Double-click the msi to install (its pages follow the Windows
display language, Chinese or English): for the current user (into `%LOCALAPPDATA%\Apps\Eravon`, no administrator rights
needed) or for all users (into
`C:\Program Files\Eravon`), with options to add the command line to `PATH` and to create a desktop shortcut (both chosen
by default); then open "Eravon" from the Start menu. The command line is `eravon-cli.exe` in the install folder, and the
app is removed under Settings › Apps. Or unpack the zip into any folder and double-click `eravon-app.exe`; the command
line is `eravon-cli.exe` in the same folder (run it in a terminal), and nothing is installed. Neither needs a runtime. The
programs are not signed: on first start Windows says "Windows protected your PC"; click "More info", then "Run anyway".
On Windows 11 with Smart App Control on, unsigned programs are blocked outright and cannot be allowed one by one; turn it
off first in Windows Security › App & browser control › Smart App Control settings. `eravon://` links are registered for
the current user each time the app starts. Machine data lives in `%LOCALAPPDATA%\ERAVON\` by default; uninstalling the
msi or deleting the unpacked folder does not delete it. With the zip, to type `eravon-cli` in any terminal, turn on "Enable the eravon command" in the app's
Settings > Command line and AI control, which adds the command line's folder to this user's `PATH`.

The user manual: [English](docs/manual.en.md), [中文](docs/manual.zh.md).

What changed in each version is in [`CHANGELOG.en.md`](CHANGELOG.en.md).

The command line's output shapes, exit codes, refusal reasons and flags are in [`CLI-SCHEMA.md`](CLI-SCHEMA.md).

## Build from source

Rust 1.97.1 (pinned by `rust-toolchain.toml`; rustup picks it up by itself), 2024 edition.

The same source builds on macOS, Linux and Windows. On Linux, install the build dependencies first (Debian / Ubuntu):

```
sudo apt install build-essential pkg-config libxkbcommon-dev libxkbcommon-x11-0 \
  libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev \
  libgl1-mesa-dev libegl1-mesa-dev xdg-desktop-portal xdg-desktop-portal-gtk
```

That is xkbcommon, Wayland, X11 (with its cursor, randr and input extensions), GL and EGL, and the desktop portal with
one backend.

Then build:

```
cargo build --release
```

This produces two binaries:

| Binary | What it is |
|---|---|
| `target/release/eravon-app` | The desktop app (packaged as `Eravon.app` on macOS, installed as `eravon-app` on Linux, `eravon-app.exe` on Windows) |
| `target/release/eravon` | The command line |

The build also produces a few small programs: the libraries' check entry points `era`, `ert`, `erl`, `erd`, `erj`,
`erv`, `erk`, `erx`, `erc`, `ers`, `erz`, `erq` and `evf`, `eravon-literals-check` and `eravon-galeed-leg`, and the
packaging tool `eravon-pack`.

Running from source:

- Desktop app: `target/release/eravon-app window` opens the window (`--data <dir>` chooses the data folder, the
  `ERAVON` folder in the system's application data when it is left out; `--lang zh|en` the language). On macOS,
  `eravon-app bundle --at <dir>` lays out an `Eravon.app` that registers the `eravon://` links.
- Command line: `target/release/eravon seller-<verb> ...` and `target/release/eravon buyer-<verb> ...`; every verb
  answers one canonical JSON on stdout. `eravon contract` prints the machine-readable verb book.

### The headless command line (servers)

The command line needs no window. Built alone it carries none of the window's libraries (eframe, winit, rfd and the
rest), and none of the graphical build dependencies above is needed:

```
cargo build --release --locked -p app --no-default-features --bin eravon
```

Its verbs, JSON answers, exit codes and `--data`, `--now` and `--passcode-file` are those of the `eravon` in the
desktop packages; `--desktop` still hands a verb to a desktop app running on the same machine, and is refused as usual
where none runs. `packaging/linux/build-server.sh` builds it with zig and `cargo-zigbuild` as static (musl) programs
for x86_64 and aarch64; see "Packaging".

### Android

You need JDK 17, the Android SDK (platform 35, build-tools 35.0.1), NDK r27c and Rust's `aarch64-linux-android` target (`rustup target add aarch64-linux-android`). With `JAVA_HOME`, `ANDROID_HOME` and `ANDROID_NDK_HOME` set:

```
cd android
./gradlew --no-daemon assembleRelease
```

gives the unsigned `android/target/gradle/app/outputs/apk/release/app-release-unsigned.apk`; `assembleDebug` gives one signed with the local debug key. The phone library is in `android/rust/` (its own workspace and lock file), the Kotlin host in `android/app/`.

## Test

```
cargo test --workspace
```

## Packaging

| Script | Output |
|---|---|
| `packaging/macos/build.sh [--identity NAME]` | `Eravon.app` in a `.dmg` and a `.pkg` (macOS) |
| `packaging/macos/build.sh --app-only` | Builds and lays out `dist/Eravon.app` only, not signed |
| `packaging/macos/build.sh --from-app <Eravon.app> [--identity NAME]` | Signs the `Eravon.app` laid out above and makes the `.dmg` and the `.pkg`, without building it again |
| `packaging/linux/build.sh` | Built natively on Linux: `.deb` and AppImage on x86_64; only the `.deb` on aarch64 (the AppImage step stops with an error) |
| `packaging/linux/cross-build.sh` | The same Linux x86_64 packages from another host, with zig and `cargo-zigbuild` (glibc 2.31 or later) |
| `packaging/linux/build-server.sh [x86_64\|aarch64]` | The headless command line `eravon`, static (musl) and loading no library: one `eravon-<version>-linux-<arch>-musl.tar.gz` for x86_64 and one for aarch64 (the program, the product's licence files and the third-party notices), with `SHA256SUMS-server-linux.txt`; the same commit gives the same bytes on any machine. Needs zig and `cargo-zigbuild`; runs on Linux or macOS |
| `packaging/linux/check-packages.sh [--start] [<folder>]` | Unpacks the finished Linux packages and checks them; `--start` also installs the `.deb` and starts the programs (Linux x86_64, needs sudo) |
| `cargo run --release --locked -p eravon-pack -- windows --out dist` | The Windows x86_64 package folder: window binary, command line, licences (built on Windows with the MSVC toolchain; `.github/workflows/package-windows.yml` runs exactly this) |

The macOS and Linux packages land in `dist/`, each with a `SHA256SUMS-<os>-<arch>.txt`; the Windows command lays out
the folder `dist/ERAVON-<version>-windows-x86_64/` only, with no zip and no checksum file (the zip on the release page
is made from that folder). Every package carries the third-party notices (`THIRD-PARTY-LICENSES.txt`, made from
`Cargo.lock` for the target) and nothing of the building machine's user name, owners, host or system version.

## Layout

| Path | Contents |
|---|---|
| `crates/app` | The desktop app `eravon-app` and the command-line program `eravon` (entry `src/bin/eravon.rs`): seller and buyer seats, vault and keys, products and payment links, orders, disputes, exports, wallet and settings |
| `crates/eravon-cli` | The command line `eravon`'s verbs: one verb per seller and buyer action, with `contract` and `mcp` |
| `crates/eravon-terms`, `eravon-link`, `eravon-dossier` | Checks of the three document specifications: terms documents and offers, link payloads and receipts, case dossiers; each with a check program (`ert`, `erl`, `erd`) |
| `crates/eravon-standard`, `eravon-chain`, `eravon-scan`, `eravon-send`, `eravon-net` | Chain access: the one adapter to the standard contract, endpoint tables and reads agreed across nodes, chain scans, sending transactions, the one transport (HTTP, HTTPS and proxies) |
| `crates/eravon-store`, `eravon-vault`, `eravon-seal`, `eravon-glue`, `eravon-os` | Storage and keys: the key store, passcode and recovery, sealing local files, storage primitives, what differs by operating system |
| `crates/eravon-goods`, `eravon-cands`, `eravon-payways`, `eravon-watch`, `eravon-orders`, `eravon-deliver`, `eravon-dispute`, `eravon-pay`, `eravon-import`, `eravon-after`, `eravon-wallet`, `eravon-home`, `eravon-export`, `eravon-statement`, `eravon-recheck` | One crate per product area: products and payment links, judges and guilds, payment methods and opening settings, arrival watch and deployment, orders, delivery, disputes, buyer payment, import, after-sale actions, wallet, home and notifications, dossier export, statements, the dossier's chain re-check |
| `crates/eravon-galeed`, `eravon-galeed-scan`, `eravon-roster`, `eravon-evidence`, `eravon-face`, `eravon-zikaron` | Thin layers over the family libraries: `galeed/1` and judge ledgers, guild rosters and candidate pools, evidence manifests, an identity's faces, and ZIKARON disclosure kits read only |
| `crates/eravon`, `eravon-literals`, `eravon-qr` | Shared basics (cryptography, hex, JSON), constants and the known network table, QR codes made and read back |
| `crates/eravon-ui` | The widget library and skin |
| `crates/eravon-pack` | Packaging pieces: the third-party notices generator, the steps that keep the building machine out of a package, laying out the Windows package, checking the AppImage runtime |
| `vendor/` | Frozen snapshots of the galeed and ZIKARON family libraries the product builds on |
| `base/` | The specifications the product implements (`base/docs/`) with their reference implementations and conformance corpora, the standard's contracts with their pinned identity and tests, and the Galeed contracts and conformance suite the product reads. One corpus file is not in the repository, because Windows cannot check out its name: `base/eravon-conformance/dossier-corpus/dossiers/d032_ok_file_name_dots/...`; `gen.py` beside the corpus writes it |
| `android/` | The Android host project (Kotlin) and the phone library (`android/rust/`, UniFFI bindings) |
| `examples/` | Integration example: `shop-return/` is a minimal seller server (manual 5.13) |
| `packaging/` | Packaging scripts for macOS and Linux, and the icons |
| `docs/` | The user manual in English and Chinese, the complaint file format (`complaint.md`) and engineering notes |
| `CLI-SCHEMA.md` | Output shapes, exit codes, refusals and flags of the command line |
| `BASE-LOCK.json` | The base lock: digests of the frozen base the product was built against |
| `FAMILY.md`, `family-components.json` | Components shared with the sister apps, and their versions |

No crate depends on `base/` by path.

## Specifications

| Specification | File |
|---|---|
| `eravon.terms/1` (terms documents, offers, orders, signatures, fees) | `base/docs/eravon-terms-v1.md` |
| `eravon.link/1` (payloads, receipts, case packs, settlement offers) | `base/docs/eravon-link-v1.md` |
| `eravon.dossier/1` (dossiers) | `base/docs/eravon-dossier-v1.md` |
| `eravon.standard/1` (the Eravon standard: the on-chain contracts as a `galeed.venue/1` venue) | `base/docs/eravon-standard-v1.md` |
| `galeed/1`, `galeed.roster/1`, `galeed.venue/1`, `galeed.papers/1` | `base/docs/galeed-v1.md`, `base/docs/galeed-roster-v1.md`, `base/docs/galeed-venue-v1.md`, `base/docs/galeed-papers-v1.md` |
| `galeed.payout/1` (referral shares and guild dues; carried with the base, not used by Eravon) | `base/docs/galeed-payout-v1.md` |
| `courtevidence/2` (evidence manifests and judge recipient keys; manifests in either `spec` literal are read, `courtevidence/1` is written; evidence is encrypted only to a post-quantum hybrid recipient key) | `base/docs/courtevidence-v2.md`, `base/docs/courtevidence-v1.md` |
| `eravon.complaint/1` (complaint files) | `docs/complaint.md` |

## License

The specification texts, standard contracts, conformance corpora and reference implementations under `base/`, wherever
the copyright in them belongs to Kaptonia, are dedicated to the public domain: the copyright holder, Kaptonia, waives
all copyright and related rights in them under CC0 1.0, see [`LICENSE-CC0`](LICENSE-CC0). The waiver applies whatever
licence line a file there carries. Third-party material there is not covered and keeps its own licence:
`base/contracts/lib/forge-std` (the Foundry test library). Code and documents outside `base/` are under the MIT licence,
see [`LICENSE`](LICENSE). The bundled fonts keep their own licences: Inter and JetBrains Mono (SIL Open Font License
1.1, `crates/eravon-ui/fonts/OFL-Inter.txt` and `OFL-JetBrainsMono.txt`), and Noto Sans SC (SIL Open Font License 1.1,
`OFL-NotoSansSC.txt`, embedded on systems other than macOS). The BIP-39 English word list in `vendor/galeed-crates`
(from the BIP-39 specification, MIT) keeps its own licence. The full licence texts of the Rust dependencies and other
third-party parts ship inside every package and as `THIRD-PARTY-LICENSES.txt` at the root of the source; the app's
Settings > About lists them too.
