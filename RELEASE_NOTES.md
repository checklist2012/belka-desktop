# Belka Desktop 1.0.0

Belka Desktop 1.0.0 is the final major desktop release: it fixes macOS screen
sharing permission recovery after upgrades, removes screen-sharing emoji
reactions everywhere, and ships the security + performance audit across the
desktop client, both server/web 2.58 builds and the protocol. It keeps the
native Rust/iced client, Belka 2.58 server contract, v2.39 logo, Yggdrasil
certificate pinning, keyring restore and RU/EN/ZH/HI localization. Full audit
notes and the maintainer "super-prompt" are in
`docs/SUPER_PROMPT_SELF_REGRESSION_100.md`.

## Fixes and security

- **macOS Screen Recording after upgrade:** System Settings could show the
  toggle enabled while TCC rejected the rebuilt app because the stored
  permission still referenced an old ad-hoc `cdhash` requirement. On first
  failure the client now clears only its own stale ScreenCapture entry with
  `tccutil reset ScreenCapture space.djparkour.belka.desktop` (once, tracked by
  a marker so a freshly granted permission waiting for restart is never wiped),
  then calls `CGRequestScreenCaptureAccess` again. Granting once and restarting
  Belka now makes screen sharing work; future updates keep the stable
  `designated => identifier "space.djparkour.belka.desktop"` requirement.
- **macOS camera:** native AVFoundation capture through `objc2` stays in place
  from 0.9.9 (format negotiation, 32BGRA/420v/420f output, 15 fps throttle).
  nokhwa is now imported only for non-macOS builds, removing dead code.
- **Screen-sharing reactions removed:** the heart/laugh overlay buttons, colors,
  events, commands and protocol types were deleted from the desktop client,
  both website 2.58 versions and the server WebSocket handler. Android already
  had none and was left untouched. Chat message reactions still work.
- **macOS keychain secret exposure fixed:** the device-session token/key was
  passed to `security add-generic-password -w <secret>`, visible in `ps` to
  local processes. It is now written through stdin prompts; the secret never
  appears in argv.
- **Local data permissions:** the desktop settings/pins SQLite directory and
  file are restricted to the OS user (0700/0600 on Unix).
- **Server 2.58 hardening (rebuilt):** GitHub update token passes to curl via
  stdin config instead of argv; the updater runs with safe `$1` argument
  passing in its own process group and logs into the data directory; voice
  notes are limited to known audio MIME types and served with `nosniff`, a
  sandbox CSP and Content-Disposition; badge URLs are revalidated on approval
  and the web client only follows `http(s)` links; security headers
  (`nosniff`, `Referrer-Policy`, `Permissions-Policy`, `COOP`) were added and
  `escapeHtml` also escapes apostrophes.

## Performance and stability

- **Server conversation list:** replaced 1 + 2N per-conversation queries with
  two queries total (plus an indexed correlated `MAX` per conversation), and
  cached asset URLs bumped so fixed/reaction-free JS/CSS loads immediately.
- **Realtime fan-out:** server broadcasts now share `Arc<str>` instead of
  deep-cloning the JSON string for every WebSocket subscriber.
- **Desktop rendering:** avatar emoji helpers borrow stored strings instead of
  allocating new `String`s for every bubble, roster row and list item each
  frame; capture buffers, JPEG scratch, precomputed stamps and compact message
  payloads from 0.9.9 remain.
- **Calls:** adaptive 60–320 ms audio jitter buffer, in-place media relay
  reconnect, faster control heartbeat/reconnect, isolated audio/video lanes and
  latest-frame video relay remain active on both desktop and server 2.58.
- **Yggdrasil:** watchdog recovery after two failed probes and racing external
  routes against a fast embedded rebuild with rotated peer groups remain in
  place.

## Compatibility

- Native Rust/iced rendering only; Belka 2.58/2.57 server contract; v2.39 logo;
  Yggdrasil certificate pinning; keyring/session restore; RU/EN/ZH/HI
  localization; canonical website SVG icon paths.
- Android 2.58 (versionCode 81) is unchanged and remains embedded in both
  server 2.58 packages.

## Verification

- `cargo check --workspace --locked --all-targets` for macOS arm64 and x64.
- `cargo test --workspace --locked`.
- Server `cargo check --locked` and `cargo check --locked
  --no-default-features`; WebSocket smoke test covering missed/ended call
  messages, unread counters, conversation list and voice-note MIME hardening.
- macOS arm64/x64 ZIPs with stable requirement signing and
  `BELKA_CHECK_YGGSTACK=1`; Linux AppImage smoke tests (`tiny-skia`, `wgpu`
  Vulkan) and screenshot validation; Windows ZIP and MSI version 1.0.0.
- 12 release assets published on `v1.0.0` with checksums.
