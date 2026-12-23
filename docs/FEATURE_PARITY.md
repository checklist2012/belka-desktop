# Belka 2.60.1 / Desktop 1.12.3 feature parity matrix

This matrix describes the observable behavior of the native Rust desktop client
relative to the web client (belka-clearnet static assets) and the Android
reference client at version 2.60.1. It is kept truthful: items that are still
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
| AES-256-GCM voice blobs (`blob-v1`, key in E2E marker, Belka 2.60+) | Yes | Yes | Yes |
| Key pinning by user id + explicit reset | Yes | Yes | Yes (E2E keys dialog) |
| Primary media relay `/voice-media/{room}` | Yes | Yes | Yes |
| Optional bidirectional WebRTC audio via `voice_signal` (`send + recv`) | Yes | No | Yes |
| WebRTC `caps.send`/`recv`, offer/answer/ICE, offer watchdog, ICE restart | Yes | No | Yes |
| WebRTC bridge/relay coexistence and relay duplicate muting | Yes | n/a | Yes |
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
| Incoming/outgoing call overlays, caller context, 30-second timeout | Yes | Limited | Yes |
| Call/voice status text in header and panel for every phase | Yes | Limited | Yes |
| Floating **Return to call** and group-call preview/join | Yes | Limited | Yes |
| State-aware call button labels (Call / Cancel call / Incoming call / End call / Join call / Return to call) | Yes | Limited | Yes |
| Active call panel limited to the call/voice room | Yes | Yes | Yes |
| 24 kHz 480-sample Opus/PCM frames | Yes | Yes | Yes |
| Jitter queue: prime 5, max 10, 150 ms age | Yes | Yes | Yes |
| Fractional resampling | Yes | Yes | Yes |
| VAD speaking edge and silence keepalive | Yes | Yes | Yes |
| Deafen stops microphone transmission | Yes | Yes | Yes |
| Push-to-talk (toolbar button or Space outside text fields) | Yes | Limited | Yes |
| Native noise suppression option | Browser | Limited | Yes (light noise gate) |
| Microphone, camera, audio output and screen-audio device selection | Browser pickers | Limited | Yes |
| Reconnecting peers excluded from sends | Yes | Yes | Yes |
| Admin mute enforcement and moderation | Yes | Yes | Yes |
| Per-person local mute and volume in participant right-click dialog | Yes | Limited | Yes |
| Camera and screen video over relay | Yes | Yes | Yes |
| Screen audio (media kind 3) | Yes | Limited | Limited (system monitor/loopback input device) |
| Camera switching | Yes | Yes | Yes (right-click tile or button) |
| Real participant tiles, hover overlay, per-camera zoom | Yes | Yes | Yes |
| Speaking highlight and mute/deafen/moderator indicators | Yes | Yes | Yes |
| Call reactions: heart/laugh, colour cycling, non-animated incoming | Yes | Limited | Yes |
| Voice-channel occupant counts and quick join from sidebar | Yes | Limited | Yes |

## UI, messaging, and social features

| Feature | Web | Android | Rust desktop |
|---|---|---|---|
| Website rail order: Home, servers, create, Donation, Workshop, Join | Yes | n/a | Yes |
| Website-style account controls and connection/presence dot | Yes | Limited | Yes |
| Effective presence truth (offline/DND/invisible/online) | Yes | Yes | Yes |
| Clickable names/avatars with anchored non-dimming profile popover | Yes | Limited | Yes |
| Stacked modal layer with top-only Escape/outside-click close | Yes | Limited | Yes |
| Prompt/confirm flows for creation, invite, admin and moderation | Yes | Limited | Yes |
| Right-click message actions: reply, copy, reaction, delete/revoke | Yes | Limited | Yes |
| Right-click conversation delete, participant menu, public-server delete | Yes | Limited | Yes |
| Ten-emoji reaction picker, toggleable `mine` chips, live `message_reactions` | Yes | Yes | Yes |
| E2E direct, group and server channel text | Yes | Yes | Yes |
| Replies, jump to original, flash highlight | Yes | Yes | Yes |
| Stacked author grouping, clickable author, timestamp inside bubble | Yes | Yes | Yes |
| No permanent message action row or empty default heart | Yes | n/a | Yes |
| Unread pill with `99+` from server state | Yes | Yes | Yes |
| Read receipts throttled to 700 ms while visible | Yes | Yes | Yes |
| File cards with full external-host warning | Yes | Yes | Yes |
| GoFile upload (not end-to-end encrypted) | Yes | Yes | Yes |
| Voice messages, waveform, listened state, autoplay chain | Yes | Yes | Yes |
| Direct mic-button recording with timer/cancel/send, 30 s limit | Yes | Yes | Yes |
| Own voice-message replay and revoke | Yes | Yes | Yes |
| Invite cards with preview and join | Yes | Yes | Yes |
| Server invite creation and copyable link | Yes | Yes | Yes |
| Desktop notifications only when unfocused | Yes | Limited | Yes |
| Notification activation opens the conversation | Yes | Yes | Yes |
| Friends, requests, removal, blocking any DM peer | Yes | Yes | Yes |
| Home sidebar groups/friends/requests/invitations/search flows | Yes | Limited | Yes |
| Server sidebar channel list without inline admin forms | Yes | Limited | Yes |
| Settings right-side drawer with website section order (incl. Account) | Yes | Limited | Yes |
| Profile bio counter/validation, privacy, notifications, autoplay, theme, nickname, badge, language | Yes | Limited | Yes |
| Admin limits, weekly/auto-update/WebRTC toggles, cleanup, update check/install | Yes | No | Yes |
| Server channels, public servers, roles/moderation | Yes | Yes | Yes |
| Leave server via right-click server rail (owner rejected) | Yes | Yes (server page button) | Yes |
| Instance admin can create/delete channels on any server | Yes | Yes | Yes (server 2.57) |
| Server console tabs: Overview, Members, Roles (all eight permissions), Channels | Yes | Limited | Yes |
| Public-server owner/admin delete with confirmation/right-click | Yes | Limited | Yes |
| Donation modal with payment method, proof flow, developer addresses and admin configure | Yes | No | Yes |
| Workshop modal with platform card, download and server Android version | Yes | n/a | Yes |
| Profile popover with role, shared servers, date, badges, typed admin confirms | Yes | Limited | Yes |
| Artist badge link, badge requests and admin review | Yes | Yes | Yes |
| Themes (OLED, Steam 2004, Ice) and square mode | Yes | Yes | Yes |
| Russian, English, Chinese, Hindi localization | Yes | Yes | Yes |
| Animated wind/pointer canvas background | Yes | n/a | No (documented native limitation) |
| Synchronized watch-together room | Yes (Clearnet) | Limited | No (documented; no WebView/fake player) |

## Updates, security and packaging

| Feature | Web | Android | Rust desktop |
|---|---|---|---|
| Admin update check localised results | Yes | Yes | Yes |
| Force install latest GitHub update | Yes | Yes | Yes |
| TOTP setup, enable and disable | Yes | Yes | Yes |
| Self account deletion with password and TOTP | Yes | Yes | Yes |
| Settings Account section with Log out and Delete account | Yes | Yes | Yes |
| Manual key-pin reset | Yes | Yes | Yes (in E2E keys dialog) |
| OS keyring sessions and secrets | Browser storage | Keystore | Yes |
| Automatic passwordless restore after server and identity validation | Yes | Yes | Yes (requires an available, unlocked OS credential store) |
| Native rendering without WebView | n/a | Yes | Yes |
| Linux AppImage with yggstack | n/a | APK | Yes |
| Windows and macOS native release artifacts | n/a | No | Yes (portable ZIP + MSI, ad-hoc signed `.app` bundles; no Developer ID/Authenticode signing yet) |
| Windows executable/MSI icon and macOS Finder/Dock icon | n/a | n/a | Yes (v2.39 artwork) |

## WebRTC transport details

When `/rtc-config` reports `mediaTransport: "webrtc"`, the desktop client:

1. attaches a local Opus audio track to each WebRTC peer connection and
   advertises `caps: { send: true, recv: true }` (`send: false` fallback is
   retained by the compatibility `receive` API);
2. sends local microphone PCM through the same mute/deafen/moderator-mute/
   push-to-talk gate as the relay and receives decoded remote Opus frames into
   the shared playback mixer;
3. uses the deterministic higher-user-id offerer rule, buffered ICE, an offer
   watchdog and ICE restart on disconnect;
4. keeps the WebSocket relay running for camera/screen video,
   `bridgeWebRtcToWs` compatibility and fallback, while playback mutes a
   participant's relay audio only after WebRTC frames for that participant are
   actually arriving;
5. reports the active transport in the call UI (**WebRTC audio**,
   **WebSocket relay**, or **WebRTC audio + WebSocket relay** in bridge mode).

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
  client does not fabricate audio. The media dialog lets the user choose which
  input/monitor device is used when one is available.
- Noise suppression is a lightweight native noise gate, not a browser-grade
  adaptive DSP; it can be disabled in **Sound and video**.
- In non-bridge WebRTC mode the desktop still keeps the relay connection for
  video, screen sharing and fallback. Duplicate relay audio is muted by the
  receiving web client once WebRTC audio arrives; the desktop also gates its
  local track and does not leak microphone audio when muted, deafened,
  moderator-muted or push-to-talk is released.
- Synchronized watch-together rooms are Clearnet-only in the web client and are
  not rendered in the desktop UI; the client parses `watch_changed` without
  crashing and exposes no fake player. Adding it would require a native media
  integration rather than a WebView.
- The website's animated wind/pointer canvas background is not reproduced in
  the native iced renderer; the flat themed surface remains intentional.
- The website link-upgrade/HTTPS prompts and mobile sidebar hamburger are
  browser-only controls and are intentionally not shown in the native desktop.


## v0.6.0 website 1:1 UI/UX pass

- **Overlay and modal system:** desktop layers use one full-size stack in
  website z-order; settings drawer, profile popover, floating Return to call
  and modal stack are visible and hit-testable. Modal frames use website
  colors/radius/padding, per-dialog widths and hidden-scroll bodies.
- **Typography and fonts:** Noto Sans, Noto Sans CJK, Noto Sans Devanagari and
  Noto Color Emoji are embedded in the executable and registered unconditionally
  at startup; `Noto Sans` is the default iced font with website-matched
  weights/line-height and no `BELKA_FONT_DIR` dependency.
- **Canonical icons:** all `assets/icons/*.svg` come from the website inline
  `<symbol>` definitions or exact inline SVG paths (workshop hammer, donation
  hand/arrow, Android icon, laugh reaction, mic-off/headphones-off indicators).
  Text glyph controls use the website glyphs (`×`, `↪`).
- **Scrollbars:** every scrollable pane uses a hidden zero-width scrollbar
  direction while keeping wheel/trackpad/touch/keyboard scrolling.
- **Profile and emoji placement:** clickable names/avatars open a 340px,
  18px-radius anchored profile card with exact header/fields/badge row/full-width
  actions and nested admin/self-delete prompts. Badge emojis are never rendered
  beside message authors or other nickname rows; only the profile popover shows
  badge pills.
- **Website modal catalog:** message actions, 340px four-column reaction picker
  with close-after-pick, profile prompts, two-step donation-proof and
  artist-badge prompts, media selects, keys/TOTP/patch dialogs, donation/payment,
  workshop, public servers, server console tabs/role editor and profile
  submodals use the shared stack/frame.
- **Chat/composer parity:** website header hierarchy/tool sizing, message
  avatar/bubble/author/reply/timestamp/reaction-chip geometry, 48px composer
  buttons with 21px SVGs, reply banner and voice recording bar outside composer,
  muted-state visibility matrix, clickable profile links.
- **Settings/admin parity:** 400px right drawer with website section rules,
  select-style privacy and language controls, Sound and video select controls,
  loading state for admin fields, website button/hint/status wording and
  two-step badge/donation requests.
- **Calls:** website 360px call dialog with 76px avatar and 23px title,
  workspace-level call overlay layering, green-tinted call toolbar controls,
  SVG mute/deafen icons, reaction rail buttons with canonical heart/laugh SVG,
  and a 0–100 participant volume slider mapped to the 0–1 mix range.
- **Preserved/native limits:** Watch Together and the animated wind/pointer
  canvas background remain documented native limitations (no WebView or fake
  controls). Screen audio still requires an OS monitor/loopback device.

## v0.7.0 remaining-200 parity pass

- Implemented the concrete shell/overlay, sidebar/list, console/role/channel,
  chat/message/reaction/voice-message, call/media/capture, settings/admin and
  dialog/localization items from
  `docs/SUPER_PROMPT_WEB_PARITY_REMAINING_200.md`.
- Added a single non-nested overlay layer stack, toast queue with explicit
  severity, viewport-clamped dialogs, prompt autofocus and compact website
  confirmations for conversations/channels/servers/roles.
- Reworked console state/status handling, internal list scrolling, role editor
  form geometry and permission responsiveness; cleared channel/Overview stale
  form state.
- Added header-aware message history paging, animated loading overlays,
  loading-vs-playing voice messages, pending reaction/invite join states and
  displayed-body semantics for message actions/copy/reply.
- Moved capture startup off the UI thread, fixed screen readiness/error paths,
  enabled screen-share audio with dynamic loopback selection, added remote media
  signals/visibility, trackless camera tiles, waiting labels, PTT/focus safety,
  terminal media failure retry, live audio device reconfiguration and grouped
  preview member snapshots.
- Isolated settings/admin/media/console status lines, added numeric hints,
  notification enable flow, async monitor enumeration, public-server loading/
  delete/join semantics, plain TOTP login with focus, raw password prompt values
  and full RU/ZH/HI coverage for new keys.

## v0.8.0 layout regression hotfix

- Fixed the 0.7.0 zero-width workspace row (`desktop()` lacked
  `width(Length::Fill)`) that collapsed the chat/call pane and made messages,
  text channels and call tiles unusable.
- Restored explicit `Fill` sizing inside message bubble inner wrappers so text
  and timestamps render at the intended message width.
- Rebuilt the sidebar account panel as content-sized two-row controls instead
  of a clipped 58px fixed-height box, keeping identity/mic/headphones/bell/
  settings and account links inside the bottom viewport.
- Removed the Fill-height spacer from the focused call tile strip so participant
  tiles are not pushed out of the visible scroll area.
- Added `docs/SUPER_PROMPT_SELF_REGRESSION_080.md` with root-cause analysis and
  acceptance checks.

## v0.9.0 iced dimension-propagation hotfix

- Fixed all fixed-size containers that used `center_x/center_y(Length::Fill)`
  after fixed width/height, which silently turned avatars, badges, icons, PTT
  and reaction buttons into Fill×Fill boxes. Those now use explicit
  `align_x/align_y(Alignment::Center)`.
- Restored normal message bubble height/width and readable chat history;
  author avatars are 32×32 again and no longer propagate Fill height into the
  messages scrollable.
- Removed `height(Length::Fill)` from normal call-grid scroll content and
  centered tiles horizontally in a height-auto padded grid, making participant
  tiles visible in voice channels and DM/group calls.
- Fixed profile popover, call dialog avatar, donation/workshop icons, settings
  close button and badge-request buttons; modal/popover content now shrinks to
  its content and scrolls only when needed.
- Verified debug mock scenarios (chat, call, modal, profile, settings) no
  longer trigger `scrollable content must not fill its vertical scrolling axis`.
- Added `docs/SUPER_PROMPT_SELF_REGRESSION_090.md` with root-cause analysis and
  acceptance checklist.

## v0.9.5 runtime/parity fixes

- Fixed macOS capture frame staleness (post-encode timestamps, no upscaling,
  fast bounded Retina/4K downscale) and added camera/microphone Info.plist
  descriptions; screen share and webcam previews now produce frames.
- Anchored profile popover to stored click coordinates so it no longer follows
  the cursor.
- Added Noto Color Emoji font helper for emoji-only UI (reaction picker/chips,
  avatars, tiles, badges, account identity).
- Removed obsolete “Load previous messages” button and auto-load older history
  when scrolling to the top.
- Added in-panel call status pill and centered explicit-row call tile grid.
- Fixed MediaSettings dialog early-return bug so call toolbar Sound and video
  opens the dialog.
- Styled pick_list dropdown menus with runtime website tokens.
- Restructured account panel: single-line nickname row, all buttons below.
- macOS remembered device session uses login keychain item with any-app ACL to
  restore without the per-launch Allow prompt.
- Added undecorated custom title bar with drag and Discord-style custom
  minimize/maximize/close controls.
- Removed repository junk and kept canonical website SVGs.

## v0.9.6 runtime/parity fixes

- Message bubbles keep website 14px radius/surface/border; the translucent
  non-own border is pre-blended to the CSS composite (`#272220`) instead of
  linear-space bright gray, and a subtle same-surface outer feather smooths
  Retina corners.
- Webcam/screen capture matched to website limits: 640×360 camera (15 fps) /
  854×480 screen (11 fps), single fit-within downscale, 50→30 JPEG quality with
  40 KB frame budget, eliminating camera-thread backlog and preview stutter.
- `voice_presence` now syncs `channels[].voice_members`, so voice-channel
  participant counts and sidebar member list update immediately on join/leave.
- Speaking activity (`voice_activity`) is sent even when alone in a voice
  channel, uses the website-equivalent loudness threshold, and
  `voice_speaking` updates call tiles plus sidebar member rings including self.
- Account panel link/icon hover uses website accent-mixed `--bg-hover`/`--border`
  tokens and `--text` ink instead of red; pressed/muted uses `--danger`.
- Removed duplicate header Leave voice action while viewing another conversation
  from an active voice channel.
- Custom title bar controls use inline SVG minimize/maximize/restore/close icons;
  stage collapse button and camera expand badge polished.
- Emoji uses system `Apple Color Emoji` on macOS and `Segoe UI Emoji` on
  Windows; embedded `Noto Color Emoji` remains Linux-only.
- Public server join parses `{ok, server_id}` correctly and clears pending join
  state on error, removing the spurious HTTP error after joining.
- Language `pick_list` uses advanced shaping so 中文/हिन्दी render without tofu.
- Left server rail no longer wraps buttons in custom hover tooltips.

## v0.9.8 runtime/parity fixes

- macOS camera checks/requests nokhwa AVFoundation permission before opening
  and tries MJPEG/YUYV/NV12/GRAY across common resolutions at 15 fps; decode
  failures are retried instead of ending capture.
- macOS screen capture checks/requests CoreGraphics screen-recording access,
  uses xcap's 11 fps logical-size single-frame recorder queue on macOS/Windows,
  and bundles `NSScreenCaptureUsageDescription`.
- Idle UI timer removed: the clock runs only for animations/transient state;
  cursor movement updates shared state without UI messages; notification
  clicks drain on focus with a 1 Hz unfocused fallback; Yggdrasil watchdog uses
  a dedicated 10 s tick. Static video frames skip JPEG encoding until pixels
  change (900 ms keepalive).
- Buttons center labels in fixed-height website-matched containers with
  `.ui-button`, `button.primary/secondary` and `.secondary.adm-danger` styles.
- Active channel is a 12 px rounded pill with 7% white pre-blended over the
  sidebar background and the border token.
- Settings Account section adds Log out and Delete account (password + TOTP).
- Right-clicking a server icon opens the Discord-style leave-server modal;
  owner sees delete-server guidance, member confirms `POST /servers/{id}/leave`.
- `server_membership_changed` and owner/admin channel management work with
  Belka server 2.57 and Android 2.57 (code 80).

## v0.9.9 capture, call and optimization fixes

- macOS camera uses native AVFoundation via `objc2` (device discovery, format
  mapping, 32BGRA/420v/420f output, 15 fps throttle); nokhwa only requests
  permission. macOS bundles are signed with a stable designated requirement so
  TCC permissions persist across updates.
- macOS screen capture falls back to `CGWindowListCreateImage` when the
  ScreenCaptureKit recorder fails to create/start; permission errors are
  classified and the Media settings dialog links to the System Settings camera
  and screen-recording panes.
- Belka 2.58 embedded call system messages render as missed/ended call cards
  with duration; server voice-channel invitations are unchanged.
- Voice relay reconnects media in place with backoff, keeps captures across
  transport/roster changes, uses an adaptive 60–320 ms audio jitter buffer and
  faster control heartbeat/reconnect.
- Yggdrasil watchdog recovers after 2 failures every 15 s; alternate routing
  races external routes against a fast rotated-peer embedded rebuild while the
  old node stays alive.
- Capture RGBA/JPEG buffers are reused, notification frames are moved, chat
  messages drop ciphertext/envelope strings, timestamps are precomputed, the
  history buffer shrinks after clearing, and view labels borrow instead of
  cloning.
- Accompanies Belka server 2.58 and Android 2.58 (code 81).

## Desktop 1.0.0 — security audit and final optimization pass

- macOS Screen Recording recovery: a stale TCC entry left by older ad-hoc
  builds (cdhash requirement) is reset once via `tccutil`, then the native
  permission request runs again and stores the stable identifier requirement.
  The one-time marker avoids resetting a grant that is only waiting for restart.
- macOS device session is written through `security` stdin prompts instead of
  process arguments; the local SQLite settings/pin database is user-only
  (0700 directory, 0600 file).
- Call and screen-sharing emoji reactions (heart/laugh) were removed from the
  desktop client and completely removed from both website 2.58 builds and the
  server WebSocket handler. Message reactions in chats are unchanged.
- Server 2.58 also hardens voice-note MIME handling, GitHub update token
  passing, updater process spawning, badge URLs and security headers, and
  removes N+1 queries from the conversation list plus per-subscriber event
  string cloning.
- See `docs/SUPER_PROMPT_SELF_REGRESSION_100.md` for the full vulnerability
  register, fixes, residual risks and future roadmap.

## Desktop 1.12.2 — Belka 2.60.1 contract, voice E2EE, smooth controls

- New voice notes are encrypted end to end as `application/vnd.belka.encrypted`
  (12-byte nonce || AES-256-GCM, AAD `["Belka v1", "blob-v1", "voice"]`); the
  raw key is carried only in the E2E-encrypted chat marker and wiped from the
  rendered message body. Legacy plaintext voice messages remain playable.
  File attachments stay on GoFile (attachment E2EE in 2.60 was reverted in
  2.60.1), matching web and Android.
- Registration prompts for the first administrator code when the server
  returns `bootstrap_required:`.
- Translucent 1 px rounded borders are pre-blended in sRGB before drawing, so
  circular buttons and cards no longer show a bright stair-stepped outline;
  MSAA remains enabled.

## Desktop 1.11.0 — 30 fps, adaptive traffic budget, horizontal toolbars

- Camera and screen capture run up to 30 fps (AVFoundation 33 ms throttle,
  ScreenCaptureKit fps 30, fallback 40 ms) under a per-source token bucket:
  camera 280 KB/s, screen 240 KB/s, JPEG quality 50 -> 32 when the budget is
  low, 40 KB frame cap and 900 ms static keepalive. Website 2.59 and Android
  2.59 use the same 280/240 KB/s budgets.
- Header toolbars, reaction chips and account links use intrinsic-width labels
  so wrapped rows flow horizontally like the website; the sidebar account bar
  wraps horizontally instead of stacking one button per line.
- macOS device sessions move to a keyring v2 item bound to the stable app
  signature; legacy `-A` items are migrated and deleted after a successful
  write, with a stdin-only `security` fallback.
- README rewritten in RU/EN/ZH/HI; new audit in
  `docs/SUPER_PROMPT_SELF_REGRESSION_111.md`; download site at
  https://checklist2012.github.io/ and a PC client entry in Belka Workshop.
- Accompanies Belka servers/website 2.59 and Android 2.59 (code 82):
  pinned Yggdrasil TLS in Android, voice upload rate limit, dummy Argon2 login
  timing, real APK SHA-256 verification, token file permissions, tighter CSP
  `img-src`, and removal of all screen-sharing reaction code.

- Call invitations use a friend picker on website, Android and desktop in
  both DM/group calls and server voice channels; server-channel invites go
  through `/call-invites` and open the channel on accept, DM/group additions
  through `call_add` and `call_moved`. Invites are cross-client compatible
  (PC/web ↔ Android).


## Desktop 1.12.3 — history layout and role controls

- Call history cards retain their fixed 38 px icon size so they cannot make
  an unbounded vertical message scrollable expand to Fill height.
- Loading an additional history page no longer replaces the visible list with
  a stack overlay; the header indicates loading while existing history stays
  visible and interactive.
- Server console rows use two filled rounded rectangles rather than stroked
  borders. Role selection keeps the native picker with stroke-free rendering.
- All hover hints use a shared passive iced widget with a 500 ms delay, an
  adaptive system appearance, edge-aware placement outside the hovered control,
  and dismissal on click/scroll. KDE reads its tooltip palette; other platforms
  use system light/dark preferences with appropriate fonts, padding and colors.
  Appearance is initialized at application launch; hints are not native OS windows.
- Added layout regression tests using mixed history and the console role picker,
  and hover-state, placement, and KDE palette parsing tests.
- Server 2.60.1 / E2EE protocol, target platforms and release assets are unchanged.
