# Belka Desktop

Native Rust and iced client for the [Belka 2.56 server](https://github.com/checklist2012/belka-clearnet).

## Linux preview

Download the x86-64 AppImage and `SHA256SUMS` from [Releases](https://github.com/checklist2012/belka-linux-rust/releases).

```sh
sha256sum -c SHA256SUMS
chmod +x Belka-x86_64.AppImage
./Belka-x86_64.AppImage
```

On systems that do not provide FUSE, launch it with:

```sh
APPIMAGE_EXTRACT_AND_RUN=1 ./Belka-x86_64.AppImage
```

Use **Instances** to select Clearnet, Yggdrasil, or a custom HTTPS address. For Yggdrasil, the client can use a running system node, explicit SOCKS5 addresses, or the AppImage's bundled `yggstack`. For instances with a private CA, select its PEM certificate in the picker. Local overrides go in `instances.json` in the Belka data directory.

The preview includes registration, login (including login with a TOTP code), encrypted conversations, replies, reactions, file links, voice messages, themes, and calls and server voice-channel invitations. Settings and public identity pins are stored per instance where applicable. In v0.3.0, the optional **Remember this session** checkbox saves the server token and password-wrapped identity in the OS keychain, scoped to the network, instance, and account. Enter the password again to unlock the saved identity. The password and unlocked private key are never persisted by the client.

Voice-message recording is available in direct messages. The existing Belka 2.56 endpoint stores the voice file without end-to-end encryption; the chat marker is encrypted. The client shows this distinction before recording and acknowledges listening after playback completes.

Settings can enable or disable two-factor authentication. The setup dialog shows the key for a time-based authenticator. Changing this setting revokes old sessions; sign in again using a fresh code if required.

The server uses `/ws` for events and signaling, and a separate `/voice-media/{room}` WebSocket for primary media relay. On WebRTC-enabled instances, the desktop can also receive Opus audio over WebRTC, with signaling in `voice_signal` and relay fallback. Microphone audio, camera and screen video are sent over the relay. The operating system handles capture permissions.

You can enter up to four comma-separated SOCKS5 addresses for the same Yggdrasil instance. If the current tunnel fails, the client probes the other routes in parallel and reconnects to the same TLS origin without transferring the session to a different instance. Outgoing screen audio and signed platform installers remain open.

## Development

```sh
cargo check --workspace --locked
cargo test --locked -p belka-crypto -p belka-api -p belka-media -p belka-webrtc
```

The crypto tests include a Web Crypto interoperability fixture generated with the reference `crypto.js`. The ignored API integration test requires a fresh local Belka 2.56 database; it creates two test accounts, exchanges encrypted messages, checks server-owned unread counts, sends a relay audio frame, and accepts a server voice-channel invitation. When `BELKA_WEB_CRYPTO_JS` points to the reference `crypto.js`, it also runs that script in Deno to decrypt a Rust message and send a reply back to Rust. GitHub Actions starts the pinned reference server and uses an isolated database.

Tagged builds publish a Linux prerelease only after CI passes. The Windows and macOS jobs check native compilation.

The AppImage bundles the standalone [yggstack executable](https://github.com/yggdrasil-network/yggstack/tree/dd5b2b2356da8dd8330ccdf6e9f6a83eef24ff63) under LGPLv3 with its upstream exception. See `packaging/appimage/THIRD_PARTY_NOTICES` for the corresponding source.
