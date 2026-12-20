# Belka Desktop 0.3.0 — native client for Belka 2.56

This release is the native Rust desktop client (iced + wgpu, no WebView,
Electron, Tauri or CEF) brought to feature parity with the Belka 2.56 website
and Android client.

## Highlights

- **Server contract**: cookie + Bearer session handling, full route coverage,
  admin actions, forced GitHub update install, patch notes, donations, badge
  requests, public servers, invite previews/creation, and self account deletion
  with password and TOTP confirmation.
- **Cryptography**: P-256 ECDH, PBKDF2-HMAC-SHA256 600000 iterations, HKDF pair
  keys, AES-256-GCM message/media encryption with byte-exact AAD labels, and
  pinning keyed by stable user id with an explicit fingerprint reset path.
- **Calls**: direct and group calls, server voice-channel invitations, and both
  transports — the primary `/voice-media/{room}` WebSocket relay and optional
  receive-only WebRTC with SDP/ICE inside `voice_signal.signal.rtc` and relay
  fallback. Includes fractional 24 kHz resampling, jitter/age dropping, VAD
  keepalive, speaking indicators, deafen/mute gating, per-person mix controls,
  admin mute, camera/screen switching, hover overlays, per-camera zoom and
  output-device selection.
- **Messaging**: replies, jump-to-original flash, reactions, server unread
  pills, read throttling, grouped bubbles, role colors and badges, file cards
  with the full external-host warning, voice message waveform/listened/autoplay
  chains, revoke, invite cards, and actionable desktop notifications.
- **Profiles and settings**: profile popover with roles, shared servers,
  registration date and badges; nickname rules; block/unblock for any DM peer;
  themes and square mode; full Russian, English, Chinese and Hindi translation;
  workshop and donation entry points.
- **Network and storage**: separate per-instance sessions/keys, OS keyring
  storage for sessions, routes and Yggdrasil identity, full SOCKS route
  rotation, system Yggdrasil node autodetection, and preserved 180-second
  convergence with soft call retargeting.
- **Packaging**: Linux x86-64 AppImage with yggstack and AppStream metainfo,
  plus portable Windows x86-64 and macOS (Apple Silicon and Intel) builds.

## Platform assets

- `Belka-x86_64.AppImage` — Linux x86-64 AppImage, verified by smoke tests with
  both the tiny-skia and default wgpu renderers.
- `Belka-Windows-x86_64.zip` — portable Windows x86-64 binary.
- `Belka-Windows-x86_64.msi` — per-user Windows installer.
- `Belka-macos-arm64.zip` — ad-hoc signed macOS `.app` bundle for Apple Silicon.
- `Belka-macos-x64.zip` — ad-hoc signed macOS `.app` bundle for Intel.
- `SHA256SUMS` — checksums for the Linux release artifacts.
- `FEATURE_PARITY.md` — truthful web/Android/Rust feature matrix and remaining
  limitations.
- `belka-desktop-live.png` — real Xvfb capture of the Linux AppImage login
  window produced during smoke validation.

Windows and macOS artifacts do not yet carry a Developer ID / Authenticode
certificate; the macOS bundles are ad-hoc signed, and Gatekeeper or SmartScreen
confirmation may be required until release signing credentials are configured.

## Verification

This release was validated from the locked sources with local toolchains:

- `cargo check --workspace --all-targets` and `cargo test` for `belka-crypto`
  (Web Crypto vectors), `belka-api` (typed HTTP errors, cookie jar, Android wire
  contract, control socket reconnect and a live reference-server run covering
  registration, encrypted messages, a Web Crypto reply, relay media and calls),
  `belka-media`, `belka-webrtc` (receive-only negotiation and Opus decode) and
  `belka-desktop` (key-pin reset against SQLite, defaults and localization).
- The Linux x86-64 AppImage was built in Ubuntu 24.04 with the bundled X11,
  Wayland, EGL/GL/Vulkan loaders and yggstack, then launched under Xvfb with
  both the tiny-skia and wgpu Vulkan renderers; a live window capture was
  validated by `scripts/validate_screenshots.py`.
- The macOS arm64 and x86-64 `.app` bundles were built on macOS and ad-hoc
  signed. The Windows binary, portable ZIP and MSI were cross-built from the
  same sources.

The included GitHub Actions workflow mirrors these checks and publishes the
same platform assets. On this release the repository account's Actions minutes
quota was exhausted (jobs failed at startup before executing steps), so assets
were produced locally from the same commit and verified as described above.
