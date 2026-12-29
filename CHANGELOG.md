# Changelog

## 0.1.6

- Fixed startup when Slint creates the Windows window after the event loop starts. Native integrations now wait for the window handle.

## 0.1.5

- Migrated the desktop interface to Slint while preserving MobSync’s layout, branding and Windows services.
- Replaced the custom frame drawing and animation stack with Slint components, transitions and software or FemtoVG rendering.

## 0.1.4

- Added a persistent device rail and horizontal workspace tabs with a dedicated Settings category pane.
- Smoothed rounded surfaces and control edges with antialiased paths.
- Reworked navigation around a short directional slide and fade with an animated tab indicator.

## 0.1.3

- Installed the official transparent MobSync artwork throughout Windows and introduced a layered foreground launch animation using that artwork.
- Separated incoming and outgoing page surfaces and repainted owner-drawn controls from the theme, preventing them from sampling previous page pixels.
- Added directional page motion, animated navigation feedback, notification repositioning, and the Windows accessibility animation preference.
- Preloaded retained page layouts. Added an optional hardware Direct2D presentation setting with a software default and a restart notice.

## 0.1.2

- Retained page layouts, scroll positions, and native controls. Hover and press animation now invalidate only their own controls.
- Integrated the title bar with the adaptive gradient and requested native DWM elevation and rounded corners.
- Reworked Overview with tactile action tiles and a larger phone illustration. Added interruptible page and scrolling transitions.
- Added a two-second foreground launch animation using the existing MobSync branding, with device identity loaded in the background.
- Modernized the Windows setup flow and added a location picker for new installs while retaining the signed update format and existing install locations.

## 0.1.1

- Integrated window chrome, responsive sidebar, grouped notifications, and a unified transfer view.
- System-aware colors, custom accent, adjustable background gradient, and optional interaction animations.
- Seven settings categories with automatic preference saves and a diagnostics section for demo data.
- Preserved existing preference values and the signed-update manifest format.

## 0.1.0

- Native Windows desktop foundation with overview, files, notifications and categorized settings.
- Light and dark appearances, tray controls, close/minimize behavior, current-user startup and single-instance activation.
- Persistent settings, opt-in disconnected demo, clipboard event monitoring, protected desktop identity and opt-in LAN discovery.
- Shared bounded protocol definitions with separate notification privacy tiers and transport interfaces.
- Windows x64 installer and GitHub Releases updater with signed metadata, streamed verification, explicit consent and atomic program replacement.
