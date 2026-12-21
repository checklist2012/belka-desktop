# Belka Desktop

Native Rust and iced client for the [Belka 2.57 server](https://github.com/checklist2012/belka-clearnet).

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

The connection footer in **Settings** shows the current network and instance, with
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

## Interface

The desktop shell follows the website client: the left rail contains Home,
servers, create server, Donation, Workshop and Join by invitation; the Home
sidebar has website-style group/DM prompts, conversations, friends, requests,
invitations and friend search; the server sidebar shows channels and opens a
tabbed **Server console** (Overview, Members, Roles, Channels). Usernames and
avatars open an anchored profile popover and its admin/self-delete submodals.
Right-clicking a message, a conversation, a call participant or a public server
opens the matching action flow. Message replies, the ten-emoji reaction picker
with the website 4-column dialog, live reaction chips and copy/delete/revoke
actions match the web client. Badge emojis appear only inside the profile
popover, never beside message authors or other nickname lists.

The client embeds Noto Sans, Noto Sans CJK, Noto Sans Devanagari and Noto Color
Emoji fonts for consistent website-matched typography on Linux, Windows and
macOS; `BELKA_FONT_DIR` is no longer required. Scrollable panes hide the native
scrollbar while keeping wheel/trackpad/touch/keyboard scrolling, matching the
clean website/Android look. All icons are canonical assets extracted from the
website's inline symbols and inline SVG paths. Settings, privacy, language and
Sound and video controls use native dropdown selectors where the website uses
`<select>`.

The settings button opens the website-style right-side drawer: Profile,
Privacy, Notifications, Voice messages, Theme, Nickname, Badge, Language,
Administration (instance admins), Sound and video, and a compact Connection
section. Donation, Workshop and public servers open from the rail/sidebar.
Presence dots use one effective-presence rule, so offline friends are never
shown as online from their stored preference alone. All new strings are
localized in Russian, English, Chinese and Hindi.

## Messaging and calls

Voice-message recording is available in direct messages. The existing Belka 2.57 endpoint stores the voice file without end-to-end encryption; the chat marker is encrypted. The client shows this distinction before recording and acknowledges listening after playback completes.

Settings can enable or disable two-factor authentication. The setup dialog shows the key for a time-based authenticator. Changing this setting revokes old sessions; sign in again using a fresh code if required.

The server uses `/ws` for events and signaling, and a separate `/voice-media/{room}` WebSocket for media relay. When `/rtc-config` reports `mediaTransport: "webrtc"`, the desktop negotiates **bidirectional WebRTC audio** through `voice_signal`: it sends microphone Opus audio and receives remote audio with `caps: { send: true, recv: true }`, offer watchdog, ICE restart and deterministic offerer selection. The WebSocket relay stays available for camera and screen video, Android bridge compatibility (`bridgeWebRtcToWs`) and fallback; duplicate relay audio is muted only once WebRTC audio is actually arriving. The call panel shows **WebRTC audio**, **WebSocket relay**, or **WebRTC audio + WebSocket relay**.

Calls show website-style incoming/outgoing overlays with 30-second timeouts, call and voice status in the header, a floating **Return to call** button and group-call preview/join. The call toolbar has mic, deafen, optional push-to-talk, camera, screen share, **Sound and video**, hangup and add-friend actions. **Sound and video** selects microphone, camera, audio output and monitor/screen-audio devices, toggles a native noise gate, and enables push-to-talk (hold Space outside text fields, or use the toolbar button). Per-person volume/local mute and moderator mute are in the participant right-click dialog. The operating system handles capture permissions.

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

The crypto tests include a Web Crypto interoperability fixture generated with the reference `crypto.js`. The ignored API integration test requires a fresh local Belka 2.57 database; it creates two test accounts, exchanges encrypted messages, checks server-owned unread counts, sends a relay audio frame, and accepts a server voice-channel invitation. When `BELKA_WEB_CRYPTO_JS` points to the reference `crypto.js`, it also runs that script in Deno to decrypt a Rust message and send a reply back to Rust. GitHub Actions starts the pinned reference server and uses an isolated database.

Tagged builds publish Linux, Windows and macOS assets only after CI passes.
Platform artifacts are built on their native GitHub runners; signing credentials
are not part of this repository.

The desktop distributions bundle the standalone [yggstack executable](https://github.com/yggdrasil-network/yggstack/tree/dd5b2b2356da8dd8330ccdf6e9f6a83eef24ff63) under LGPLv3 with its upstream exception. See [`packaging/appimage/THIRD_PARTY_NOTICES`](packaging/appimage/THIRD_PARTY_NOTICES) for the corresponding source.
