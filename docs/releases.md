# Windows releases and the in-app updater

## Configure trust

The default update source is `Knoski50/phone-link-boosted` and the default trusted public key is in `packaging/update-public-key.hex`. To override the defaults at build time, set `MOBSYNC_RELEASE_REPO` to the official `owner/repository` and `MOBSYNC_UPDATE_PUBLIC_KEY` to the 32-byte Ed25519 public key as 64 hex characters. A runtime `MOBSYNC_RELEASE_REPO` override can select a staging repository. It cannot override the compiled key. Invalid repository or key configuration fails closed in **Settings → About & updates**.

Provision the release signing key offline or through the release owner's controlled signing service. Keep the private key outside the checkout. OpenSSL supports generating an Ed25519 key with `openssl genpkey -algorithm ED25519` and exporting its public component with `openssl pkey -pubout -outform DER`. The final 32 bytes of the Ed25519 SubjectPublicKeyInfo DER are the raw public key. Set the corresponding GitHub Actions repository variable before building distribution artifacts. Rotate keys with a trusted bridge release compiled to trust the replacement key.

## Package and sign

1. Set the workspace version, assemble release notes, build the executable with the official public key, and use NSIS to create `MobSync-windows-x64-setup.exe`.
2. If the publisher uses Authenticode, sign the final installer before creating the signed manifest. The mandatory updater signing mechanism is independent of Windows Authenticode.
3. Use Python 3.11+ and OpenSSL 3 to sign the manifest.
4. Publish all three resulting files as assets on the stable GitHub Release with tag `v<VERSION>`.

```bash
python packaging/sign-release.py 0.1.5 notes.md artifacts/MobSync-windows-x64-setup.exe /secure/location/release-key.pem
```

The workflow builds the x64 setup file and attaches it to the workflow run. Signing and publishing are release-owner operations. Install the first signed GitHub release manually to enroll its public key if you previously installed a review build. Future release manifests must use the same private key. Keep a secure backup of that key outside the checkout.

## Checks, installation and recovery

The application checks asynchronously five seconds after launch and every 24 hours, with a manual check under About & updates. It retrieves public GitHub metadata over HTTPS, validates the stable tag, then authenticates bounded release notes and release metadata using the compiled Ed25519 public key. GitHub rate limits honor the retry or reset headers within a bounded cooldown, without automatic retry loops. A newer signed release can trigger a tray notification. Skip and 24-hour postpone preferences are local.

Install requires a user click. Download progress is shown in Updates. The installer is streamed to a randomly named user-private stage, checked against the signed size and SHA-256, and locked and reverified by a transient helper before execution. The helper waits for the desktop process to exit, starts the per-user installer and relaunches the installed executable. The installer commits its single program binary through an atomic same-volume replacement. If the commit fails, the existing executable is still available and the helper relaunches it. Settings, device identity and future transfer history are outside the installer payload. First-time setup can choose an application folder. An upgrade uses the registered install location or the original default, and silent updater mode bypasses the setup pages. Failed or interrupted download stages are cleaned up on startup. The application rejects same-version and older manifests.

Portable tests exercise the signature and installer digest with local generated fixtures, including tampering, unauthorized keys, truncation, wrong architecture and downgrades. For manual testing use a staging public repository with a disposable signing key and two locally built versions. Publish the test release in staging, install the older setup build, check release notes and download progress, then validate relaunch and that settings and identity persisted. Also test a corrupt installer asset and a supported rollback case by locking the old executable during replacement.
