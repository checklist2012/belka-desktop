# Belka Desktop 0.9.8

Belka Desktop 0.9.8 fixes macOS camera and screen sharing after 0.9.6, brings
buttons and channel selection back in line with the website, adds the account
and leave-server flows from the website/Android clients, and cuts idle resource
use. It keeps the native Rust/iced client, Belka 2.57 (2.56-compatible) server
contract, v2.39 logo, Yggdrasil certificate pinning, keyring restore and
RU/EN/ZH/HI localization. Full root-cause notes are in
`docs/SUPER_PROMPT_SELF_REGRESSION_098.md`.

## Fixes

- **macOS camera:** camera permission is checked and requested through
  nokhwa/AVFoundation before any device is opened, with enough time for the
  system prompt. Format selection tries MJPEG/YUYV/NV12/GRAY across 640×360,
  640×480 and 1280×720 at 15 fps, and tolerates isolated decode failures.
- **macOS screen sharing:** capture checks `CGPreflightScreenCaptureAccess` and
  requests access with `CGRequestScreenCaptureAccess` before touching xcap.
  On macOS/Windows the ScreenCaptureKit/DXGI recorder is configured for 11 fps,
  logical-size frames and a one-frame queue, dropping stale frames instead of
  accumulating them. macOS bundles now include a screen-capture usage string.
- **Capture errors:** permission, missing-device and timeout failures show
  localized, actionable messages instead of a generic stop notice.
- **Idle performance:** the always-on 250 ms UI timer is gone. Animations and
  transient notices run on a timer only while loading, recording, uploading,
  calling or showing a toast; notification clicks are drained on window focus
  with a 1 Hz unfocused fallback; the Yggdrasil node watchdog has its own
  lightweight 10-second subscription instead of waking the whole view.
- **Cursor performance:** mouse movement updates a shared cursor coordinate and
  no longer sends a UI message that rebuilt the complete view for every pixel.
- **Capture performance:** static frames are detected from a 9×16 signature
  before JPEG encoding (with a 900 ms keepalive), sent frames are no longer
  cloned, and screen pacing relies on the recorder instead of dropping fresh
  frames through a second timer.
- **Buttons:** action, dialog, tool, console-tab, profile-admin and link buttons
  use centered label containers with fixed heights and website padding/fonts.
  Plain/primary/danger hover states follow the website `.ui-button`,
  `button.primary`, `button.secondary` and `.secondary.adm-danger` tokens.
- **Selected channel:** the active text/voice channel is now the website's
  rounded 12 px pill with the 7% white fill pre-blended over the sidebar
  background and the regular border token, instead of a wide square rectangle.
- **Settings account actions:** the Settings drawer has an Account section with
  Log out and a danger-styled Delete account button that opens the existing
  password + TOTP confirmation flow.
- **Leave server:** right-clicking a server in the left rail opens a
  Discord-style Belka modal with the server icon/name, owner/member subtitle and
  Cancel/Leave server actions. Leaving posts `/servers/{id}/leave`, clears the
  server, its channels/roles and any active voice call or channel chat, and
  handles the `server_membership_changed` event for removals initiated
  elsewhere. Owners cannot leave and are told to delete the server in settings.
- **Admin channel management:** with Belka server 2.57, instance administrators
  receive full server permissions, so the desktop console can delete and create
  channels on other people's servers with the normal confirmation dialog.
- **Android/server cycle:** accompanies Belka servers 2.57 and Android 2.57
  (version code 80), including the refreshed APK embedded in server packages.

## Preserved behavior

- Native Rust/iced rendering only; Belka 2.57/2.56 server contract; v2.39 logo;
  Yggdrasil certificate pinning; keyring restore; RU/EN/ZH/HI localization;
  canonical website SVG icon paths.

## Verification

- `cargo check --workspace --locked --all-targets`
- `cargo test --locked -p belka-media -p belka-desktop`
- macOS arm64/x64 app bundles, Linux AppImage and Windows ZIP/MSI built for
  0.9.8; checksums published with the GitHub release.
