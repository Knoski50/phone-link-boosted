# MobSync Android 0.1.9

First Android ARM64 release for Android 14 and newer, based on NectarLink. Includes MobSync branding, Material You integration, a connection and transfer widget, and notification privacy set to App and title by default. Uses the upstream pairing, clipboard, transfer, and Android share paths.

Enable notification access only if you want notification mirroring. Android restricts clipboard access from the background. MobSync respects those restrictions. If POCO battery management interrupts a user-enabled background connection, check MobSync’s battery settings in Android.

Install the signed APK and pair with MobSync on Windows. The Android updater checks the MobSync releases and verifies the APK and matching signing identity before asking Android to install it. Existing installations update in place with that identity.

Independent fork based on NectarLink by the NectarLink contributors. See the repository’s LICENSE, LICENSES, and TRADEMARKS files. Corresponding source and build instructions are available from this release’s tagged source.
