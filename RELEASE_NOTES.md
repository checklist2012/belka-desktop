# Belka Desktop 0.5.0

This release is a website UI/UX parity pass for the native Rust/iced client.
The Belka 2.56 server contract and the Android-style Clearnet/Yggdrasil
connection flow from 0.4.2 are preserved.

## Interface and interaction parity

- The left rail now matches the website order and actions: Home, server list,
  **+ Create server**, Donation, Workshop and **Join by invitation**.
  Donation and Workshop were moved out of the sidebar footer.
- The Home sidebar uses website-style **+ Group**, **+ DM**, **All Belka
  servers**, Groups, Friends, Friend requests, Group invitations and Find
  friends sections. Conversation deletion is a right-click action instead of
  a permanent `×`; friends have direct-message, profile and remove actions.
- The bottom account area now contains the clickable identity, connection /
  presence dot, mic, deafen, notification-sound, 2FA, Settings, What's new,
  admin Badge requests and Log out controls.
- Chat headers show the website eyebrow, title, group-participant or
  end-to-end-encryption subtitle, block, roster, call status, state-aware call
  button, participant invite, E2E keys, voice status and quick voice leave.
- Profile access uses clickable names/avatars and a non-dimming anchored
  popover instead of a separate Profile icon button or fixed bottom-right
  card. The admin actions use typed confirmation prompts for **Make
  administrator** and account deletion.
- Modals are now stackable: Escape and outside clicks close only the top
  window, and prompt/confirm/reaction/role-editor dialogs can be nested.
- Messages match the website action model: right-click opens Reply, Copy
  message, Add reaction and Delete (plus Revoke voice for own voice messages).
  Permanent reaction/Reply/Delete rows and the empty default heart were
  removed. The reaction picker offers the ten website emojis and stays open
  for multiple reactions; live `message_reactions` updates and toggleable
  chips are preserved.
- Message layout puts the clickable author above the bubble, reply quotes and
  timestamps in the website hierarchy, and removes always-visible action
  clutter. Voice recording starts directly from the DM mic button.
- Friend, roster, profile and own presence now use one effective-presence
  rule. Offline users are never shown online merely because their stored
  preference is `online`; DND and invisible are handled like the website.

## Calls, signaling, and bidirectional WebRTC

- Calls now show website-style incoming and outgoing overlays with 30-second
  timeouts (**No answer** / **Missed call**), caller context opening, call
  status text in every phase, the floating **Return to call** button, group
  call preview/join panel, and website call-button labels.
- The active call panel appears only in the active call/voice room. The
  toolbar follows the website order (mic, deafen, push-to-talk when enabled,
  camera, screen, device settings, hangup, add friend). Per-participant volume,
  local mute and moderator mute moved into the participant right-click dialog.
- Call reactions use the website heart and laugh buttons with cycling colours
  and the correct `emoji`/`color`/`kind` payloads. Incoming reactions are not
  animated, matching the web client.
- **WebRTC is now fully bidirectional for audio.** When `/rtc-config` reports
  `mediaTransport: "webrtc"`, the desktop adds a local Opus audio track,
  advertises `caps: { send: true, recv: true }`, negotiates send/receive SDP,
  and sends microphone audio over RTP while receiving remote audio. The
  microphone gate (mute, deafen, moderator mute, push-to-talk) applies to both
  relay and WebRTC paths.
- The WebSocket media relay remains available for video/screen capture,
  bridge-to-Android compatibility (`bridgeWebRtcToWs`), and fallback. Relay
  audio for a participant is muted only when WebRTC actually delivers audio;
  the call UI reports **WebRTC audio**, **WebSocket relay**, or the bridge
  combination.
- **Sound and video** opens a media dialog with microphone, camera, audio
  output and screen-audio source choices, native noise suppression (a light
  gate), and push-to-talk (Space outside text fields or the toolbar button).
  Settings changes reconnect active media.

## Settings, administration, and social features

- Settings is now a right-side drawer over the workspace. It contains
  Profile (bio with live 0/100 counter and client-side link rejection),
  Privacy (presence and DM policy), Notifications, Voice messages, Theme,
  Nickname, Badge, Language, Administration, Sound and video, and the compact
  Connection section from 0.4.2.
- Administrators get the website limit fields (message, history, text/voice
  channels, voice room, group, voice messages), weekly cleanup, auto-update
  and WebRTC transport toggles, **Save limits**, **Clear all messages now**,
  GitHub update check/install, version status and token status.
- Donation and Workshop open from the left rail. Donation includes the payment
  method row, proof flow, BTC/ETH/USDT developer addresses with copy buttons,
  and a separate **Configure payment** dialog. Workshop includes the platform
  card, download action and current server Android version.
- Public servers support owner/admin deletion with confirmation and
  right-click. The new tabbed **Server console** provides Overview (rename and
  owner delete), Members (role assignment, kick/ban/unban), Roles (name,
  colour, rank and all eight permission flags with rank/grant checks) and
  Channels (create/delete text and voice channels). Inline role/channel forms
  were removed from the sidebar.
- Login keeps the 0.4.2 network chooser/server picker and adds the website
  hint and live `/stats` line. All new UI text is localized in Russian,
  English, Chinese and Hindi.

## Preserved behavior and packaging

- The v2.39 logo, native iced rendering (no WebView/Electron/Tauri
  webview/CEF), bundled Yggdrasil router certificate pinning, automatic
  Clearnet/Yggdrasil failover, keyring session restore and call-safe network
  switching are unchanged.
- Watch Together remains a documented desktop limitation: it is not emulated
  with a WebView or a fake player. The website's animated canvas background is
  likewise not reproduced in the native renderer.
- Windows packages remain unsigned portable ZIP/MSI builds; macOS packages
  remain ad-hoc signed and not notarized. See `ALL_SHA256SUMS` and
  [`FEATURE_PARITY.md`](docs/FEATURE_PARITY.md) for details and limitations.
