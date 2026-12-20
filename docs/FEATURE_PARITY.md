# Belka 2.56 feature parity matrix

This matrix describes the observable behavior of the native Rust desktop client
relative to the web client (belka-clearnet static assets) and the Android
reference client at version 2.56. It is kept truthful: items that are still
limited or platform-dependent are marked as such.

Legend: **Yes** — implemented in the client; **Limited** — implemented with a
documented platform or library limitation; **No** — not implemented.

## Transport and server contract

| Feature | Web | Android | Rust desktop |
|---|---|---|---|
| HTTPS/WSS API, no transmitted password | Yes | Yes | Yes |
| Cookie session plus Bearer support | Yes | Yes | Yes |
| P-256 ECDH, PBKDF2 600000, HKDF pair keys | Yes | Yes | Yes |
| AES-256-GCM messages and media AAD | Yes | Yes | Yes |
| Key pinning by user id + explicit reset | Yes | Yes | Yes |
| Primary media relay `/voice-media/{room}` | Yes | Yes | Yes |
| Optional receive-only WebRTC via `voice_signal` | Yes | Yes | Yes |
| Relay fallback when WebRTC is unavailable | Yes | Yes | Yes |
| Local HTTP fallback for loopback tests | Yes | Limited | Yes |
| Yggdrasil SOCKS routes, peer rotation, failover | Limited | Yes | Yes |
| Existing system Yggdrasil node autodetection | n/a | Yes | Yes |
| Bundled yggstack node | n/a | Yes | Yes |
| First-run network chooser and cancellable connection check before login | n/a | Yes | Yes |
| Grouped instance picker, local overrides and cached discovery | Limited | Yes | Yes |
| Last reachable instance remembered independently for each network | n/a | Yes | Yes |
| Built-in router certificate pinned for the default Yggdrasil instance | Browser TLS | Yes (bundled certificate) | Yes (bundled certificate, exact cert + address + validity) |
| Idle Yggdrasil watchdog and same-network node reuse | n/a | Yes | Yes |
| Connection settings with an active/pending-call switch guard | n/a | Limited | Yes |

## Calls and media

| Feature | Web | Android | Rust desktop |
|---|---|---|---|
| Direct and group call invitations | Yes | Yes | Yes |
| Server voice-channel invitations | Yes | Yes | Yes |
| 24 kHz 480-sample Opus/PCM frames | Yes | Yes | Yes |
| Jitter queue: prime 5, max 10, 150 ms age | Yes | Yes | Yes |
| Fractional resampling | Yes | Yes | Yes |
| VAD speaking edge and silence keepalive | Yes | Yes | Yes |
| Deafen stops microphone transmission | Yes | Yes | Yes |
| Reconnecting peers excluded from sends | Yes | Yes | Yes |
| Admin mute enforcement and moderation | Yes | Yes | Yes |
| Per-person local mute and volume | Yes | Yes | Yes |
| Camera and screen video over relay | Yes | Yes | Yes |
| Screen audio (media kind 3) | Yes | Yes | Limited (system monitor input device) |
| Camera switching | Yes | Yes | Yes (right-click tile or button) |
| WebRTC receive and relay duplicate muting | Yes | Yes | Yes |
| ICE restart watchdog | Yes | Yes | Yes |
| Real participant tiles, hover overlay, per-camera zoom | Yes | Yes | Yes |
| Output-device selection | Yes | Yes | Yes |
| Voice reactions (`voice_reaction`) | Yes | Yes | Yes |

## Messaging and social features

| Feature | Web | Android | Rust desktop |
|---|---|---|---|
| E2E direct, group and server channel text | Yes | Yes | Yes |
| Replies, jump to original, flash highlight | Yes | Yes | Yes |
| Reactions and empty-state heart affordance | Yes | Yes | Yes |
| Stacked author grouping | Yes | Yes | Yes |
| Unread pill with `99+` from server state | Yes | Yes | Yes |
| Read receipts throttled to 700 ms while visible | Yes | Yes | Yes |
| File cards with full external-host warning | Yes | Yes | Yes |
| GoFile upload (not end-to-end encrypted) | Yes | Yes | Yes |
| Voice messages, waveform, listened state, autoplay chain | Yes | Yes | Yes |
| Own voice-message replay | Yes | Yes | Yes |
| Revoke voice message | Yes | Yes | Yes |
| Invite cards with preview and join | Yes | Yes | Yes |
| Server invite creation and copyable link | Yes | Yes | Yes |
| Desktop notifications only when unfocused | Yes | Limited | Yes |
| Notification activation opens the conversation | Yes | Yes | Yes |
| Friends, requests, blocking any DM peer | Yes | Yes | Yes |
| Server channels, public servers, roles/moderation | Yes | Yes | Limited (channels, invites, role create/delete/assign, kick/ban/promote/demote; no role permission editor) |
| Profile popover with role, shared servers, date, badges | Yes | Yes | Yes |
| Artist badge link, badge requests and admin review | Yes | Yes | Yes |
| Themes (OLED, Steam 2004, Ice) and square mode | Yes | Yes | Yes |
| Russian, English, Chinese, Hindi localization | Yes | Yes | Yes |
| Synchronized watch-together room | Yes (Clearnet) | Limited | No |

## Updates, security and packaging

| Feature | Web | Android | Rust desktop |
|---|---|---|---|
| Admin update check localised results | Yes | Yes | Yes |
| Force install latest GitHub update | Yes | Yes | Yes |
| TOTP setup, enable and disable | Yes | Yes | Yes |
| Self account deletion with password and TOTP | Yes | Yes | Yes |
| Manual key-pin reset | Yes | Yes | Yes |
| OS keyring sessions and secrets | Browser storage | Keystore | Yes |
| Automatic passwordless restore after server and identity validation | Yes | Yes | Yes (requires an available, unlocked OS credential store) |
| Native rendering without WebView | n/a | Yes | Yes |
| Linux AppImage with yggstack | n/a | APK | Yes |
| Windows and macOS native release artifacts | n/a | No | Yes (portable ZIP + MSI, ad-hoc signed `.app` bundles; no Developer ID/Authenticode signing yet) |
| Windows executable/MSI icon and macOS Finder/Dock icon | n/a | n/a | Yes (v2.39 artwork) |

## Known limitations and future milestones

- Windows packaging produces a portable ZIP and an MSI installer; Authenticode
  release signing is not included yet.
- macOS packaging produces ad-hoc signed `.app` ZIPs; Developer ID signing and
  notarization are not included yet.
- During a call, automatic rerouting is limited to the same network and HTTPS
  origin on a working transport. The client does not infer a shared server
  identity from addresses in the discovered instance list.
- The built-in Yggdrasil router certificate is pinned only for the default
  Yggdrasil address and is checked for validity. Custom self-hosted instances
  require a certificate trusted by the public WebPKI roots; manual private-CA
  file selection is not exposed in the simplified desktop connection UI.
- Screen audio capture uses a system monitor/loopback input device exposed by
  the OS audio stack (for example a PipeWire/ALSA monitor source). Systems that
  do not expose one will share screen video without screen audio, and the
  client does not fabricate audio.
- Synchronized watch-together rooms are Clearnet-only in the web client and are
  not rendered in the desktop UI; the client parses `watch_changed` without
  crashing and exposes no fake player.
- Server role permission flags are not yet editable in the desktop UI; roles can be
  created/deleted with a name and color, assigned to members, and members can be
  promoted, demoted, kicked, banned or unbanned.
