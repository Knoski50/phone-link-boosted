# MobSync architecture

## Desktop UI

Native Win32 uses a single UI thread with a blocking message pump. GDI draws the integrated title bar and custom surface. The renderer reuses its back buffer, fonts and gradient samples. Native controls provide keyboard and pointer interaction. Per-Monitor V2 DPI awareness comes from the embedded manifest. Window drag, maximize, and edge resize remain Win32 operations. The Windows 11 hover Snap Layout flyout is not integrated with the custom maximize button.

Interaction animations use a single timer only while transitions or hover effects are active. The timer stops when the window is hidden or minimized. The file and color picker dialogs use Windows controls and inherit their platform appearance. The signed updater and transport code remain separate from the view.


WinUI 3 provides modern controls and accessibility, with Windows App SDK deployment and runtime overhead. Slint offers compiled layouts and optional software rendering, with a renderer and platform integration layer. Native Win32 was chosen for its direct system integration and limited runtime footprint. Win32 requires more manual layout and accessibility work. The custom-drawn dashboard labels and metric cards currently have limited screen-reader coverage. There are no measured idle CPU, GPU, or memory numbers for this release.

## Module boundaries

- `crates/protocol` owns bounded, versioned application frames. It runs on a desktop test host and documents the Kotlin interoperability contract.
- `crates/windows/src/platform/ui` presents Windows UI and owns local staging and the disconnected demo. The demo is opt-in and never authenticates a device.
- `platform/settings` handles versioned JSON settings and current-user startup. A coalescing background writer saves preferences using atomic replacement. The existing dark/light preference migrates to an explicit theme selection. Future schemas are refused by older binaries. Version 0 is migrated in memory and written as version 1 when settings next change.
- `platform/identity` creates a unique Ed25519 identity with Windows system randomness and DPAPI current-user protection. It has no hardware-backed credential yet. Windows account protection is the trust boundary for local files.
- `platform/clipboard` observes Win32 clipboard notifications, respects supported privacy markers by default and keeps only a volatile recent digest for duplicate detection. The future remote-apply path will associate incoming IDs and fingerprints with the generated Windows event to prevent echo. Android will use a user-initiated share action.
- `transport` defines the authenticated channel, route selection and capped reconnection backoff. `platform/lan` browses mDNS only when enabled and has a listener binding primitive for the pairing phase. This version opens no inbound application listener, advertises no device, and treats discovery events as unauthenticated hints.
- `update` verifies signed manifests and streamed installer content. The Windows adapter schedules short-lived work off the UI thread. A separate invocation of the same executable applies an authorized update and exits.

## Pairing and trust design for v0.2.0

Use an audited mutually authenticated secure channel with identity pinning. Pairing must require a physical QR scan of an expiring single-use credential and pin both endpoint identities. Bind the pairing transcript, roles and peer identities to the authenticated channel. Persist a single authorized peer, reject concurrent registration, lock pairing after registration, and require explicit user authorization before replacement. Revocation must remove the peer pin and terminate its sessions. IP addresses and MAC addresses cannot authorize a device. Prefer platform key stores, including Android Keystore and eligible Windows hardware-backed keys.

For future remote connectivity, authenticated signaling must bind WebRTC DTLS certificate fingerprints to the existing pairing. ICE selects candidates using LAN, then internet P2P, then optional TURN. The proposed Firebase Realtime Database would exchange short-lived signaling data only. It remains unprovisioned. Use the same application messages across transports. Plan session-specific sequencing and replay rejection over the authenticated connection, and reserve separate domain separation for any cryptographic protocol defined by the chosen library.

## Roadmap

| Version | Scope |
| --- | --- |
| 0.1.0 | Windows foundation, protocol, local identity and updater |
| 0.1.1 | Windows interface and settings overhaul |
| 0.2.0 | Android Kotlin and Jetpack Compose foundation, secure pairing and LAN sessions |
| 0.3.0 | Streamed transfers and clipboard sharing |
| 0.4.0 | Battery, device awareness and notification mirroring |
| 0.5.0 | Internet P2P and optional TURN relay |
| 1.0.0 | Polish, security review and distribution |
