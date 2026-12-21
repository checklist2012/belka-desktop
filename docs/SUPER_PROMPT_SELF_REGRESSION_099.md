# Belka Desktop 0.9.9 — Root-Cause Fixes and Optimization Pass

Scope: native Rust/iced client at
`/Users/logininto/Documents/Default Project/belka-linux-rust-client`. Preserve
the Belka 2.58/2.57 server contract, v2.39 logo, Yggdrasil certificate pinning,
native Rust/iced rendering, keyring/session restore, RU/EN/ZH/HI localization,
and canonical website SVG icon paths. Never write tokens, passwords or keys to
files, logs, docs or remotes.

## Reported defects, root causes and fixes

**1. macOS arm64 camera reports "could not enable camera".**
- Root cause: nokhwa's `RequestedFormatType::Closest` prefers 640×360, but
  built-in MacBook cameras expose 640×480 and 1280×720; a `420v` pixel format
  was also mapped to `YUYV`, so decoding failed and the stream aborted.
- Fix in `crates/media/src/video/mac_camera.rs` (new, macOS-only): native
  AVFoundation capture through `objc2` — `AVCaptureDevice` discovery,
  `AVCaptureDeviceInput`, `AVCaptureVideoDataOutput` with 32BGRA preferred and
  biplanar 420v/420f fallback, format selection mapped to the closest device
  format, delegate callbacks converted to RGB and throttled to 66 ms (~15 fps),
  delivered through a small sync channel into the existing capture sender.
  nokhwa remains only for permission check/request. Wired in
  `crates/media/src/video.rs`; macOS-only dependencies added in
  `crates/media/Cargo.toml` (`objc2`, `objc2-foundation`,
  `objc2-core-media`, `objc2-core-video`).

**2. macOS TCC permission does not persist across builds.**
- Root cause: ad-hoc `codesign --sign -` produced a designated requirement of
  `cdhash H"..."`, so every rebuild was a different app identity and macOS
  ignored/forgot camera and screen-recording grants.
- Fix in `.github/workflows/desktop.yml`: sign `yggstack` plain ad-hoc, then
  sign `Belka.app` with an explicit requirement file
  `designated => identifier "space.djparkour.belka.desktop"`, then verify
  `--deep --strict`. Users upgrading from 0.9.8 may need to toggle permission
  once; later builds keep the same identity.

**3. macOS screen sharing fails even when permission is granted.**
- Root cause: xcap ScreenCaptureKit recorder creation/start errors were
  returned directly.
- Fix in `crates/media/src/video.rs`: `screen_fallback()` captures a frame with
  `monitor.capture_image()` (`CGWindowListCreateImage`) when the recorder fails
  to create or start; `capture_error_text` in `crates/app/src/state.rs` now
  classifies `declined`, `tcc`, `authorized`, `screen recording/capture` as
  permission failures. Media settings on macOS gains buttons that open the
  exact System Settings privacy panes (`x-apple.systempreferences:...`),
  with localized restart instructions in `crates/app/src/text.rs`.

**4. Embedded call messages on server 2.58.**
- Protocol: `SystemMessage` (`kind`, `status`, `duration`, `caller_id`,
  `caller_name`, `group`) and `Message.system` in `crates/protocol/src/lib.rs`.
- State: `ChatMessage` carries `system` and a preformatted `stamp`, bypasses
  decryption for call cards and exposes localized `display_text`.
- View: `call_embed_card` renders a Discord/phone-dialer style card with
  missed/ended accent, caller, group flag and duration. Server voice-channel
  invitations are not affected. Android and website render the same cards.

**5. Call stability on worst networks and during failover.**
- Relay (`crates/media/src/lib.rs`): `Relay::run` reconnects the media
  WebSocket in place up to 8 times with 250 ms→2.5 s backoff for transient
  errors, keeping playback state; only auth/forbidden/TOTP/crypto errors are
  fatal.
- Adaptive audio jitter (`crates/media/src/lib.rs`): `Queue` starts at a 60 ms
  prebuffer (`PRIME = 3`), tracks inter-arrival gaps and raises the target up
  to `MAX_QUEUE - 2` (16 frames / 320 ms) under jitter, decays it on steady
  arrivals and resets to 60 ms after outages >500 ms. Audio max age is 650 ms;
  video still uses 150 ms. Mirror change in Android `VoiceAudio.kt`.
- Control socket (`crates/api/src/lib.rs`): reconnect backoff 300 ms×failures
  (cap 4 s), heartbeat 2 s, dead-link timeout 7 s and 3 s ping timeout.
- State (`crates/app/src/state.rs`): media-notice retry starts at 300 ms
  (cap 3 s, up to 12 attempts); capture maps are preserved and resumed across
  transport switches and roster events via `resume_sources`.

**6. Yggdrasil branch failover.**
- `crates/app/src/ygg.rs`: `embedded_with` parameterizes deadlines/intervals;
  `embedded()` keeps the 180 s baseline, new `embedded_fast()` uses 30 s total,
  4 s initial / 8 s max per peer group, 8 attempts with 6 rotated peers per
  group, keeping the previous child until the new listener is reachable.
  `alternate_prepared()` races external routes against `embedded_fast()`.
- `crates/app/src/state.rs`: watchdog probe interval 15 s, recovery after 2
  failures; alternate throttle 2 s; recovery uses `embedded_fast`.

**7. Further RAM/CPU reduction without quality loss.**
- `crates/media/src/video.rs`: downscale into a reused RGB buffer
  (`fit_rgb_into`) with a fast nearest-neighbour path, reuse a JPEG scratch
  buffer (`std::mem::take` + recycle on `TrySendError::Full`), signature and
  bounded re-encode operate on the scaled buffer.
- `crates/media/src/lib.rs`: decoded notification RGBA is a `Vec<u8>` moved
  into `Notice::Video` and then into `image::Handle::from_rgba` (removes an
  `Arc` allocation + conversion copy).
- `crates/app/src/state.rs`: `ChatMessage::new` takes `&Message`, stores a
  compact wire copy with empty payload strings/envelopes, precomputes the
  timestamp with `chrono` once (`format_stamp`), clears leftover payload
  strings, `shrink_to(256)` when history was larger than 512, and caps the
  invite preview cache at 512 entries.
- `crates/app/src/view.rs`: borrowed `&str` text labels instead of cloning
  channel/member/server/role names, status strings, patch notes and badges.

## Verification

- `cargo check --workspace --locked --all-targets --target aarch64-apple-darwin`
- `cargo test --workspace --locked --target aarch64-apple-darwin`
- Local macOS probe (`belka-media` screen capture) received ~40 KB frames;
  camera permission denial mapped to the localized permission message; camera
  enumeration listed built-in and OBS virtual cameras.
- Local release builds: macOS arm64, macOS x64, Linux AppImage (Docker),
  Windows portable ZIP and MSI; all 12 assets published on v0.9.9.
