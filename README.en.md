<p align="center">
  <img src="assets/logo.png" width="140" alt="Belka">
</p>

<h1 align="center">Belka Desktop</h1>

<p align="center">
  <strong>The native Belka client for Windows, macOS and Linux — an open-source Discord alternative you run yourself.</strong><br>
  End-to-end encrypted chats, calls with camera and screen sharing with audio,
  voice messages and both Belka networks — Clearnet and Yggdrasil — in one app.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-native%20iced%20%E2%80%94%20no%20Electron-8a5a2b?style=flat-square" alt="Rust native">
  <img src="https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-2b6cb0?style=flat-square" alt="Windows macOS Linux">
  <img src="https://img.shields.io/badge/Yggdrasil-built--in%20yggstack-718096?style=flat-square" alt="Yggdrasil">
  <img src="https://img.shields.io/badge/E2E-ECDH%20%2B%20AES--GCM-276749?style=flat-square" alt="E2E">
</p>

<p align="center"><a href="README.md">Русский</a> · <strong>English</strong> · <a href="README.zh.md">中文</a> · <a href="README.hi.md">हिन्दी</a></p>

> **Can't install it manually?** Ask your AI agent to follow this README step by step.

Belka Desktop is a native Rust + iced client with no Electron and no WebView,
built for Belka 2.60.1 servers (compatible with 2.60; legacy unencrypted voice remains playable). It supports Clearnet
and Yggdrasil, per-instance accounts, E2E chats, servers with channels and
roles, calls, screen sharing with system audio and voice messages. Current
version: **1.12.0**. Downloads for every platform: <https://checklist2012.github.io/belka-yggdrasil/>.

## Features

- **Two networks in one app.** Clearnet is the normal internet; Yggdrasil is a
  mesh network on top of it with no public IP or VPN required. The bundled
  `yggstack` sits next to the client, reuses a system node/local SOCKS5, and
  asynchronously rebuilds the node with rotated peers when a branch dies.
- **Fast calls with traffic economy.** Camera and screen sharing run at up to
  **30 fps** under an adaptive byte budget (camera 280 KB/s, screen 240 KB/s):
  JPEG quality drops first, excess frames are skipped, and static frames are
  not encoded (900 ms keepalive). Adaptive 60–320 ms audio jitter buffer,
  in-place media WebSocket reconnect, separate audio/video lanes.
- **Native capture.** macOS camera uses AVFoundation via `objc2` (format
  selection 640×480/640×360, 32BGRA or 420v/420f output); screen uses
  ScreenCaptureKit with a `CGWindowListCreateImage` fallback. Linux/Windows use
  nokhwa and xcap.
- **macOS permissions that survive updates.** Bundles are signed with the
  stable `designated => identifier "space.djparkour.belka.desktop"` requirement;
  a stale Screen Recording TCC entry is reset once via `tccutil` and requested
  again. The Media settings dialog has buttons that open the Camera and Screen
  Recording privacy panes, with RU/EN/ZH/HI guidance.
- **End-to-end encryption.** ECDH P-256, PBKDF2-SHA-256 (600,000 iterations),
  AES-256-GCM for messages, media and new voice notes (Belka 2.60+, key carried in the E2E marker), per-user key pins with explicit reset.
- **Servers, roles, friends, groups.** Text/voice channels, roles with
  permissions and colors, invites, public servers, server console, artist and
  sponsor badges, badge requests, moderation.
- **Chat like the website.** Replies, message reactions (10 emoji), file cards,
  voice messages up to 30 seconds, embedded missed/ended call cards, timestamps
  in every message.
- **Interface.** Three themes, square geometry option, embedded Noto Sans/CJK/
  Devanagari/Color Emoji fonts, canonical website SVG icons, RU/EN/ZH/HI UI.
- **Security.** HTTPS-only (except loopback), no redirects, pinned built-in
  Yggdrasil router certificate (only for its address and validity period),
  external links restricted to http(s) without credentials, secrets only in the
  OS keyring (macOS keychain v2 item bound to the app signature, migrating the
  legacy `-A` item), local SQLite 0600 in a 0700 directory.
- **Resource efficiency.** Reused RGB/JPEG buffers, 9×16 frame signature,
  byte-budgeted encoding, compact decrypted messages, precomputed timestamps,
  history shrinking and borrowed strings in the UI.

- **People search.** By nickname/name, emoji avatar (“панда”/“panda” → 🐼) and registration number `#1`, `#2`…, matching web, Android and server 2.60.1.

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="docs/reference-screenshots/web-login.png" alt="Belka login"><br><sub>Login screen: nickname and password only</sub></td>
    <td width="50%"><img src="docs/reference-screenshots/web-chat.png" alt="Belka chat"><br><sub>Encrypted chat interface</sub></td>
  </tr>
  <tr>
    <td width="50%" colspan="2" align="center"><img src="docs/reference-screenshots/web-call.png" alt="Belka call" width="65%"><br><sub>Call UI: voice, camera and screen sharing over relay or WebRTC</sub></td>
  </tr>
</table>

Screenshots are reference captures of the web client whose visual language the
desktop client follows; real release captures live in the release assets.

## How it works

```
Belka Desktop (Rust/iced)
  UI (iced) -> App state -> Api (reqwest + rustls, cookie jar, pinning)
  App state -> SQLite 0600 (settings, key pins, routes) + OS keyring
  Api -> HTTPS/WSS: REST + /ws (events, signaling) + /voice-media/{room}
  Media crate: AVFoundation (macOS camera), xcap (screen), cpal/opus,
               budgeted JPEG encoder, adaptive jitter, Relay
  Yggdrasil: system SOCKS5 / BELKA_YGGSTACK / bundled yggstack + peer rotation
```

On first launch pick **Clearnet — quick entry** or **Yggdrasil**, wait for the
transport, then choose a server (or **Add your server**). Sessions, key pins and
custom entries are scoped to the instance. The built-in router certificate
(`assets/router_certificate.pem`, identical to Android) is trusted only for the
built-in Yggdrasil address while valid; all other hosts use normal WebPKI and
hostname verification. For Yggdrasil the client checks for an existing system
route/SOCKS5 (`BELKA_SYSTEM_SOCKS`, `YGGDRASIL_SOCKS`, `127.0.0.1:1080`), then
`BELKA_YGGSTACK`/adjacent `yggstack`/`PATH`. The watchdog probes every 15 s and
rebuilds after two failures; alternate routing races external routes against a
fast embedded rebuild.

Calls use `/ws` for signaling and a separate `/voice-media/{room}` WebSocket for
binary encrypted media. The server separates audio (24 kHz PCM) and video (JPEG)
lanes, keeps only the latest video frame, and clients apply a VAD silence gate,
skip static frames and enforce the byte budget. With `media_transport=webrtc`
enabled by an admin, the client negotiates bidirectional WebRTC audio via
`voice_signal` while keeping the relay for video/bridge/fallback.

## Security and privacy

- Messages and media are encrypted on-device; the server stores ciphertext and
  wrapped keys only. The password is never stored; token and device key live in
  the OS keyring.
- On macOS the device key is written through the system keyring API as item v2
  (ACL bound to the stable app signature); legacy `-A` items are read, migrated
  and deleted after a successful v2 write. The CLI fallback passes secrets via
  stdin only.
- Local SQLite is 0600 inside a 0700 directory. External links must be
  `http(s)` without credentials. Frame decoding is capped (1920×1080, 32 MB,
  52 KB per frame).
- Full audit and residual risks: [`docs/SUPER_PROMPT_SELF_REGRESSION_111.md`](docs/SUPER_PROMPT_SELF_REGRESSION_111.md)
  and [`docs/SUPER_PROMPT_SELF_REGRESSION_100.md`](docs/SUPER_PROMPT_SELF_REGRESSION_100.md).

## Download and install

Get builds from [Releases](https://github.com/checklist2012/belka-linux-rust-client/releases/latest)
or <https://checklist2012.github.io/belka-yggdrasil/>:

- **Windows:** `Belka-Windows-x86_64.zip` (portable) or `Belka-Windows-x86_64.msi`.
- **macOS:** `Belka-macos-arm64.zip` (Apple Silicon) or `Belka-macos-x64.zip` (Intel).
  Unpack `Belka.app` into `/Applications`, allow Camera/Microphone/Screen Recording
  in System Settings → Privacy & Security, then restart Belka.
- **Linux:** `Belka-x86_64.AppImage`:

```sh
sha256sum -c SHA256SUMS
chmod +x Belka-x86_64.AppImage
./Belka-x86_64.AppImage
APPIMAGE_EXTRACT_AND_RUN=1 ./Belka-x86_64.AppImage   # without FUSE
```

## Build from sources

Install Rust stable and the native toolchain. Debian/Ubuntu dependencies:

```sh
sudo apt-get install -y libasound2-dev libwayland-dev libxkbcommon-dev libdbus-1-dev \
  libopus-dev libpipewire-0.3-dev libxcb-randr0-dev libclang-dev libgbm-dev libegl-dev nasm
```

```sh
cargo build --locked --release -p belka-desktop
cargo test --locked -p belka-media -p belka-desktop
```

For Yggdrasil build `yggstack` from pinned commit
`dd5b2b2356da8dd8330ccdf6e9f6a83eef24ff63` (`CGO_ENABLED=0 go install
github.com/yggdrasil-network/yggstack/cmd/yggstack@…`) and place it next to
`belka-desktop` or set `BELKA_YGGSTACK`. AppImage packaging lives in
`packaging/appimage/build.sh`; CI packaging and macOS signing live in
`.github/workflows/desktop.yml`.

## Repository map

- `crates/app` — iced UI, state, settings, calls, keyring/SQLite, Yggdrasil.
- `crates/media` — camera/screen capture, budgeted JPEG pipeline, audio, jitter, Relay.
- `crates/api` — HTTP/WS client, TLS pinning, SOCKS/proxy, media tickets.
- `crates/crypto`, `crates/protocol`, `crates/webrtc` — E2E, protocol types, WebRTC.
- `assets/` — logo, fonts, SVG icons, router certificate; `packaging/` — native packages;
  `docs/` — parity matrix, audits, reference screenshots.

## Support and license

BTC `bc1qtt67fvj2r8g9u60dxnlvp9q7h4r4cctl0ar7vp` · ETH
`0x09a404df79d3521e6a317d8a455416e442b0a8a9` · USDT TRC-20
`TBz6d1yGetZfkA9a4C1KphKYtTTjnTS5Zx`. MIT license; third-party notices are in
`packaging/appimage/`.
