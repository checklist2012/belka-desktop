# Belka Desktop

Native Rust and iced client for the [Belka 2.56 server](https://github.com/checklist2012/belka-clearnet).

## Downloads

Download the x86-64 AppImage, Windows ZIP/MSI, macOS app bundles and checksums from
[Releases](https://github.com/checklist2012/belka-linux-rust-client/releases).

```sh
sha256sum -c SHA256SUMS
chmod +x Belka-x86_64.AppImage
./Belka-x86_64.AppImage
```

On systems that do not provide FUSE, launch it with:

```sh
APPIMAGE_EXTRACT_AND_RUN=1 ./Belka-x86_64.AppImage
```

## Connecting

On first launch choose **Clearnet — quick entry** or **Yggdrasil**. After the
transport is ready, Belka shows **Server selection** grouped by network: pick a
server or use **Add your server**. Selecting a server connects and opens login
or restores its saved session. On later launches Belka connects the last
reachable network and instance automatically. If Clearnet is unreachable,
Belka tries Yggdrasil; if a Yggdrasil instance is unreachable, it can try one
cached alternative. Credentials stay scoped to each instance. **Cancel** stops
preparing a connection and **Go back to instances** on login returns to the
server list.

The built-in Yggdrasil router certificate (`assets/router_certificate.pem`,
the same certificate bundled in the Android app) is compiled into the client.
It is trusted only for the built-in Yggdrasil address and only while valid, so
the default Yggdrasil instance connects without manual certificate setup. All
other hosts and certificates use normal WebPKI verification and hostname
checking. No manual certificate, SOCKS5 or URL setup is needed for the default
Clearnet and Yggdrasil instances; old saved connection overrides are ignored.

Server lists are requested in parallel from the current instance and the Belka
Android, Clearnet, and Yggdrasil repositories with a four-second deadline, then
merged and cached. An `instances.json` in the Belka data directory takes
priority over saved custom entries and remote lists. It uses the same
`clearnet` and `ygg` arrays of `{"name": "...", "url": "https://..."}` as
[`assets/instances.json`](assets/instances.json).

**Settings → Connection** shows the current network and instance, with
**Switch to Clearnet/Yggdrasil** and **Switch instance** actions. An active or
pending call blocks switching, and network switching asks for confirmation.
Accounts, sessions, key pins and trust settings are scoped to the network and
instance.

Sessions are saved automatically using the operating system keyring (Secret
Service on Linux, Credential Manager on Windows, Keychain on macOS): the token
and local identity unlock material are stored there, while the password is
never saved and the token/private key are not written to the settings database.
On a later launch Belka validates the saved session and the account's public
key through `/me` before opening chat. If the session has expired, the keyring
is unavailable, or the identity cannot be validated, sign in with your password
and TOTP if required. Signing out disables automatic restoration for that
instance.

## Messaging and calls

Voice-message recording is available in direct messages. The existing Belka 2.56 endpoint stores the voice file without end-to-end encryption; the chat marker is encrypted. The client shows this distinction before recording and acknowledges listening after playback completes.

Settings can enable or disable two-factor authentication. The setup dialog shows the key for a time-based authenticator. Changing this setting revokes old sessions; sign in again using a fresh code if required.

The server uses `/ws` for events and signaling, and a separate `/voice-media/{room}` WebSocket for primary media relay. On WebRTC-enabled instances, the desktop can also receive Opus audio over WebRTC, with signaling in `voice_signal` and relay fallback. Microphone audio, camera and screen video are sent over the relay. The operating system handles capture permissions.

For Yggdrasil, Belka checks for an existing system route or local SOCKS5
listener (`BELKA_SYSTEM_SOCKS`, `YGGDRASIL_SOCKS`, or `127.0.0.1:1080`) before
starting the bundled `yggstack` executable shipped next to the client. A
source build can use an adjacent executable, `BELKA_YGGSTACK`, or `yggstack`
on `PATH`. Embedded startup has a 180-second convergence budget and rotates
groups of four peers. Belka reuses a working node when switching between
Yggdrasil instances and writes a rotating `yggstack.log` in the Belka data
directory.

When idle, Belka checks the embedded connection every 30 seconds and attempts
replacement after three failed checks. During calls it can reconnect via
another available route to the same TLS origin and rejoin the existing call.
An address from discovery is a separate instance and never receives another
origin's session.

Screen audio is sent as media kind 3 when the operating system exposes a system
monitor/loopback input device; otherwise screen video is shared without audio.
Windows ships as a portable ZIP and per-user MSI without Authenticode signing.
The macOS `.app` ZIPs are ad-hoc signed, without Developer ID or notarization.

The truthful feature matrix for web, Android and the Rust desktop client is in
[`docs/FEATURE_PARITY.md`](docs/FEATURE_PARITY.md). Real website captures used
for visual reference are in `docs/reference-screenshots/` and validated by
`scripts/validate_screenshots.py`.

## Development

```sh
cargo check --workspace --locked
cargo test --workspace --locked
```

The crypto tests include a Web Crypto interoperability fixture generated with the reference `crypto.js`. The ignored API integration test requires a fresh local Belka 2.56 database; it creates two test accounts, exchanges encrypted messages, checks server-owned unread counts, sends a relay audio frame, and accepts a server voice-channel invitation. When `BELKA_WEB_CRYPTO_JS` points to the reference `crypto.js`, it also runs that script in Deno to decrypt a Rust message and send a reply back to Rust. GitHub Actions starts the pinned reference server and uses an isolated database.

Tagged builds publish Linux, Windows and macOS assets only after CI passes.
Platform artifacts are built on their native GitHub runners; signing credentials
are not part of this repository.

The desktop distributions bundle the standalone [yggstack executable](https://github.com/yggdrasil-network/yggstack/tree/dd5b2b2356da8dd8330ccdf6e9f6a83eef24ff63) under LGPLv3 with its upstream exception. See [`packaging/appimage/THIRD_PARTY_NOTICES`](packaging/appimage/THIRD_PARTY_NOTICES) for the corresponding source.
