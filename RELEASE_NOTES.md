# Belka Desktop 0.9.9

Belka Desktop 0.9.9 fixes macOS camera and screen-sharing permission handling
at the root, adds embedded server call history cards, and makes calls more
resilient on unstable networks and during Yggdrasil failover while cutting RAM
and CPU use further. It keeps the native Rust/iced client, Belka 2.58/2.57
server contract, v2.39 logo, Yggdrasil certificate pinning, keyring restore and
RU/EN/ZH/HI localization. Full root-cause notes are in
`docs/SUPER_PROMPT_SELF_REGRESSION_099.md`.

## Fixes

- **macOS camera on Apple Silicon and Intel:** camera capture now uses
  AVFoundation directly through `objc2` instead of nokhwa's capture pipeline.
  nokhwa's `Closest` format negotiation failed on built-in cameras (640×360 was
  not offered and `420v` was mapped to `YUYV`), which produced "Could not
  enable camera". The native pipeline enumerates devices, prefers
  640×480/640×360, delivers 32BGRA or 420v/420f planes and throttles frames to
  15 fps. nokhwa is still used only for the permission check/request.
- **macOS privacy permissions survive updates:** ad-hoc signing used to embed a
  `cdhash` designated requirement, so every new build looked like a different
  app and macOS TCC dropped or ignored camera/screen grants. Bundles are now
  signed with a stable `designated => identifier "space.djparkour.belka.desktop"`
  requirement. Existing grants may need one re-approval after upgrading from
  0.9.8.
- **macOS screen sharing:** if ScreenCaptureKit recorder creation or start
  fails, capture falls back to `CGWindowListCreateImage` so a granted
  permission still produces a stream. Permission errors are classified
  accurately (`declined`, `tcc`, `authorized`, `screen recording`).
- **Actionable permission UI:** the Media settings dialog on macOS shows
  "Open camera settings" / "Open screen recording settings" buttons that jump
  straight to the matching System Settings privacy pane, with localized
  restart guidance. Russian, English, Chinese and Hindi messages updated.
- **Embedded call messages:** missed calls and ended calls (with duration) from
  Belka server 2.58 render as a Discord/phone-dialer style system card with
  missed/ended accent, caller name, group marker and duration. Only DMs and
  group calls produce them; server voice-channel invitations are unchanged.
- **Call stability:** the voice relay reconnects its media WebSocket in place
  with exponential backoff while keeping the jitter buffer, the control socket
  detects dead links faster (2 s heartbeat, 7 s dead timeout, faster
  reconnect), and camera/screen captures are preserved and resumed across
  transport and roster changes.
- **Unstable networks:** audio playback now uses an adaptive jitter buffer
  (60 ms target on clean links, growing up to ~320 ms with observed jitter and
  resetting after long outages); video continues to drop stale frames.
- **Yggdrasil branch failover:** the watchdog now triggers recovery after two
  failed probes (down from three) and checks every 15 s. `alternate_route` races
  all external SOCKS/direct routes against an asynchronously rebuilt embedded
  node with rotated peer groups and short per-group timeouts, keeping the old
  node alive until the replacement local listener is reachable.
- **Memory and CPU:** camera/screen frames are downscaled in place into reused
  RGB and JPEG buffers (no per-frame allocation), notification frames are moved
  instead of cloned, decrypted chat messages discard ciphertext/envelope strings
  and precompute timestamps, the history vector shrinks after clearing, invite
  preview cache is capped, and many view labels borrow instead of cloning.
- **Android/server cycle:** accompanies Belka servers 2.58 and Android 2.58
  (version code 81): Android now shows a timestamp in every bubble, renders the
  same embedded call cards, appends live messages without full chat reloads and
  updates unread counts locally; servers add call system messages, latest-frame
  video relay and faster SQLite settings.

## Preserved behavior

- Native Rust/iced rendering only; Belka 2.58/2.57 server contract; v2.39 logo;
  Yggdrasil certificate pinning; keyring restore; RU/EN/ZH/HI localization;
  canonical website SVG icon paths.

## Verification

- `cargo check --workspace --locked --all-targets`
- `cargo test --workspace --locked`
- Local screen-capture probe succeeded; camera permission denial maps to the
  localized permission message on macOS arm64.
- macOS arm64/x64 app bundles, Linux AppImage and Windows ZIP/MSI built for
  0.9.9; checksums published with the GitHub release.
