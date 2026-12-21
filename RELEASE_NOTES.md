# Belka Desktop 0.9.5

Belka Desktop 0.9.5 fixes the concrete runtime and parity issues found in
0.9.0, including macOS capture, popup positioning, emoji rendering, call status
and tile centering, legacy history loading, native menus, account layout,
remembered-session keychain prompts and window chrome. Full root-cause notes
are in `docs/SUPER_PROMPT_SELF_REGRESSION_095.md`.

## Fixes

- **macOS screen share and webcam frames:** capture frames are timestamped
  after JPEG encoding, oversized Retina/4K frames use fast bounded downscaling,
  and native frames are not upscaled, keeping every frame inside the relay's
  150 ms freshness window. macOS bundle `Info.plist` now declares camera and
  microphone usage descriptions.
- **Popover no longer follows the cursor:** profile popup position is captured
  from the click anchor and stays fixed with clamped placement.
- **Color emoji:** reaction picker/chips, avatars, voice tiles, profile badges
  and account identity use the embedded Noto Color Emoji family for emoji-only
  content, so ❤️ and similar symbols render as emoji instead of monochrome text.
- **History loading:** removed the obsolete “Load previous messages” button;
  reaching the top of the message scroll automatically loads older history once
  per armed scroll cycle.
- **Call UI:** added visible in-panel call status pill (connecting,
  reconnecting, media failure, in-voice) and explicit centered row grid with
  computed vertical/horizontal centering; tiles remain visible in normal and
  focused-stage layouts.
- **Sound and video in call:** fixed `open_dialog(MediaSettings)` returning
  before pushing the dialog; the media settings dialog now opens from call
  toolbar/settings.
- **Themed dropdown menus:** `pick_list` menus for presence, DM policy,
  language, devices, roles and channels use website surface/border/radius/text/
  selected tokens instead of the default palette.
- **Account panel:** nickname is a full-width single-line ellipsis row with
  presence dot; microphone, headphones, bell, settings, 2FA, What's new,
  optional Badge requests and Log out wrap strictly below it.
- **Remembered sessions on macOS:** device-session generic-password item is
  stored/read with `security add-generic-password -U -A` (any-application ACL),
  so auto-restore happens silently in the login keychain without an Allow
  prompt; other platforms keep keyring behavior.
- **Custom window chrome:** undecorated window with a 28px draggable title bar
  and Discord-style custom minimize (`—`), maximize (`□`) and close (`×`)
  buttons, red close hover, workspace padded below the title bar.
- **Cleanup and assets:** removed repository junk (`.DS_Store`, local build
  debris), kept canonical website SVG icon paths.

## Preserved behavior

- Native Rust/iced rendering only; Belka 2.56 server contract; v2.39 logo;
  Yggdrasil certificate pinning; RU/EN/ZH/HI localization.

## Verification

- `cargo check --workspace --locked --all-targets`
- Linux AppImage, macOS arm64/x64 app bundles and Windows ZIP/MSI built for
  0.9.5; checksums published with the GitHub release.
