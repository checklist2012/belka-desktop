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

On first launch, choose **Clearnet** or **Yggdrasil**. Belka checks the selected
instance before showing login. On later launches it starts with the last
reachable instance on the selected network. If Clearnet is unreachable during
startup, Belka tries Yggdrasil. If a Yggdrasil instance is unreachable, Belka
can try one alternative from the cached or bundled list. Credentials stay
scoped to each instance even during fallback. Use **Cancel** to stop
preparing a connection or **Instances** to choose a different address.

The instance picker groups named entries by network. It requests
`/instances.json` from the current instance (or the default Clearnet instance
before a connection is ready) and the lists from the Belka Android, Clearnet,
and Yggdrasil repositories in parallel. After about four seconds, cached
entries cover sources that did not respond. An `instances.json` in the Belka
data directory takes priority over saved custom entries and remote lists. It
uses the same `clearnet` and `ygg` arrays of `{"name": "...", "url": "https://..."}`
as [`assets/instances.json`](assets/instances.json).

Use **Settings → Connection → Switch instance** to change networks, servers,
or advanced settings. An active or pending call must end before switching.
Accounts, sessions, key pins and trust settings are scoped to the network and
instance. For a private CA, choose its PEM certificate in the picker and
connect. If the file changes later, select it again to approve the change.
HTTPS and WSS always verify the server certificate and hostname.

**Remember this session** saves the token and local identity unlock material
in the operating system keyring (Secret Service on Linux, Credential Manager
on Windows, Keychain on macOS). On a later launch, Belka validates the saved
session and the account's public key through `/me` before opening chat. If
the session has expired, the keyring is unavailable, or the identity cannot
be validated, sign in with your password and TOTP if required. Older saved
sessions need the password once before they can be used for automatic restore.
The password is never saved, and the token and private key are not written to
the settings database. Signing out disables automatic restoration for that
instance.

## Messaging and calls

Voice-message recording is available in direct messages. The existing Belka 2.56 endpoint stores the voice file without end-to-end encryption; the chat marker is encrypted. The client shows this distinction before recording and acknowledges listening after playback completes.

Settings can enable or disable two-factor authentication. The setup dialog shows the key for a time-based authenticator. Changing this setting revokes old sessions; sign in again using a fresh code if required.

The server uses `/ws` for events and signaling, and a separate `/voice-media/{room}` WebSocket for primary media relay. On WebRTC-enabled instances, the desktop can also receive Opus audio over WebRTC, with signaling in `voice_signal` and relay fallback. Microphone audio, camera and screen video are sent over the relay. The operating system handles capture permissions.

You can enter any number of comma-separated SOCKS5 addresses for the same
Yggdrasil instance. Without an explicit proxy, Belka checks for a system
route or a local SOCKS5 listener (`BELKA_SYSTEM_SOCKS`, `YGGDRASIL_SOCKS`, or
`127.0.0.1:1080`) before starting `yggstack`. The distributed packages ship it
next to the client. A source build can use an adjacent executable, an explicit
`BELKA_YGGSTACK` path, or `yggstack` on `PATH`. Embedded startup allows up to
180 seconds per attempt to reach an instance, rotating groups of four peers.
Belka reuses a working node when switching between Yggdrasil instances.
**Yggdrasil log** opens the rotating `yggstack.log` in the Belka data directory.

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
