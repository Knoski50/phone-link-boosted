# MobSync 0.1.6

**Two devices. One connection.**

MobSync is a local-first Windows desktop foundation for pairing one PC with one Android phone. This release targets Windows 10 and 11 on x64.

## Install and review

Download the versioned Windows setup executable supplied with the review build. Run setup as your normal Windows user, then launch **MobSync** from Start. The portable executable also runs directly for review. In-app installation requires the setup-installed copy.

Open **Settings → About & updates → Diagnostics → Demo device** to preview a disconnected sample phone. The demo shows battery, charging, storage, Wi-Fi, recent transfers, notification privacy modes, and local transfer controls. Turn it off to see the production disconnected state. Files selected or dropped are staged in memory for the current session.

| Implemented | Demo | Planned |
| --- | --- | --- |
| Native pages, themes, DPI-aware layout, tray, launch at sign-in, persistent preferences | Clearly labeled phone, notification icons/counts, and file transfer states | Android app, QR pairing, mutual authentication, live transfer and mirroring |
| Windows DPAPI-protected Ed25519 identity, opt-in mDNS browse, clipboard event monitoring and duplicate suppression | Notification dismissal and transfer cancel/retry/resume | Android Keystore, authenticated LAN, WebRTC, signaling, relay |
| Signed GitHub Releases updater, installer handoff, atomic binary replacement | Local signed-artifact verification tests | Official release repository and production signing key provisioning |

## Build on Windows

Install stable Rust with the MSVC target, Visual Studio Build Tools with Desktop development with C++, and NSIS 3.11 or newer. Run these commands from the repository root in PowerShell.

```powershell
cargo test --workspace --locked
cargo build --release --locked
.\target\release\mobsync.exe
New-Item -ItemType Directory -Force artifacts
& "${env:ProgramFiles(x86)}\NSIS\makensis.exe" "/DVERSION=0.1.6" "/DAPP_EXE=$pwd\target\release\mobsync.exe" "/DOUTPUT=$pwd\artifacts\MobSync-0.1.6-windows-x64-setup.exe" packaging/installer.nsi
```

GNU cross-builds require an x64 MinGW toolchain with `windres` and a Rust `x86_64-pc-windows-gnu` standard library. The workflow in [.github/workflows/windows.yml](.github/workflows/windows.yml) checks and packages the Windows release.

Settings and the protected device identity live under `%LOCALAPPDATA%\MobSync`. The installer manages only the program subdirectory, Start shortcut, and uninstall registration. Sign-in launch uses the current user's Windows Run key. Uninstall removes the program and its startup entry and leaves local data available for recovery.

- [Architecture and Windows behavior](docs/architecture.md)
- [Protocol v1](docs/protocol.md)
- [Release and update instructions](docs/releases.md)
- [Changelog](CHANGELOG.md)
