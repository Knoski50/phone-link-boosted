# MobSync wire protocol v1

Frames contain one UTF-8 JSON object with `version`, `sequence`, and `message`. The message uses a snake_case `type` discriminator. Send one complete frame per reliable ordered Data Channel message or use a four-byte unsigned big-endian length prefix over the future authenticated LAN stream. Validate the length before allocating. The maximum encoded frame size is 384 KiB, including JSON. `sequence` is an unsigned 64-bit integer, scoped to one direction of one authenticated session. The future session layer must reject repeats and gaps and prevent sequence reuse between sessions. The frame codec alone does not establish trust.

`hello` declares a supported inclusive version range. v0.1 supports v1 only, rejects unknown fields and message variants, and rejects a range that excludes v1. Incompatible peers must close without processing feature frames. Share the Rust codec's limits with Kotlin and build interoperability fixtures before deploying a peer.

| Message types | Purpose |
| --- | --- |
| `hello`, `pairing`, `authenticate`, `negotiate` | Version and identity metadata, pairing offer correlation, and selected route. Authentication and proof of key possession belong to the future secure channel. |
| `device_status`, `battery` | Phone name, model, network, optional free bytes, silent mode and DND. Battery percent must be a multiple of 10 from 0 to 100. |
| `clipboard` | Ephemeral text (32 KiB UTF-8 max) with an ID for duplicate and echo suppression. |
| `notification_policy`, `notification_counts`, `notification_title`, `notification_full`, `dismiss_notification` | Sender privacy policy, tier-specific notification frames and dismissal by ID. |
| `file_offer`, `file_accept`, `file_chunk`, `file_progress`, `file_cancel` | One file at a time per transfer ID. Byte offsets and acknowledged bytes are unsigned 64-bit integers. Chunks contain 1 to 65,536 bytes as JSON byte arrays. |
| `error`, `disconnect`, `reconnect` | Bounded machine-readable reason or error code and last acknowledged sequence for reconnection hints. |

The codec bounds identifiers to 128 ASCII characters and accepts letters, digits, underscores, hyphens and periods. Phone names and models use up to 256 UTF-8 bytes. Notification titles and bodies are capped at 1 KiB and 8 KiB respectively. Receiver-side file policy must additionally validate Windows reserved names and the canonical destination before performing writes. Only the future transfer session may open files, approve offsets, track integrity and confirm completion. Folder handling will enumerate bounded relative paths in the transfer layer, without following filesystem links by default.

## Notification privacy

Apply exclusions and the active mode at the Android source **before serializing a notification**. Start in App & title mode. Disabled sends nothing. Icons only sends an application ID and an active count; a future bounded icon cache resolves IDs to app icons. App & title sends an ID, app ID, app name and title. Its schema has no body field and rejects one if present. Full also carries the message body. Windows must enforce the active mode on receipt and permit native pop-ups only in Full. The Android collector is a future feature, so v0.1 sends no phone notification frames.

## Battery and storage

After authentication, send a battery snapshot and report floor-rounded 10% thresholds using Android system events. Send charging transitions immediately and refresh every 10 minutes as a fallback. A disconnected snapshot is stale. Fetch free storage only on interface open or explicit refresh. Keep clipboard text, notification bodies and private keys out of logs and diagnostics.
