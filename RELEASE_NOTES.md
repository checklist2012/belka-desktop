# Belka Desktop 0.7.0

Belka Desktop 0.7.0 implements the concrete website-parity audit captured in
`docs/SUPER_PROMPT_WEB_PARITY_REMAINING_200.md`. It keeps the native Rust/iced
renderer (no WebView/CEF/Electron/Tauri), the Belka 2.56 server contract, the
v2.39 logo, Yggdrasil certificate pinning, keyring session restore and the
v0.4.2 connection/server picker.

## Shell, overlays, profile and lists

- Single full-window layer stack with viewport-clamped modal widths, prompt
  autofocus, canonical modal title/field/action structure and consistent
  legacy-dialog migration.
- Toast queue with explicit error severity, independent 3s lifetimes, fade
  alpha and error borders independent of message language; settings/admin
  statuses no longer suppress unrelated toasts.
- Profile card width/height clamping, single-line name ellipsis, bold admin
  heading, fixed hint token, eyebrow weight, disabled secondary hover mix and
  active-press behavior.
- Bordered startup cards, 15px secondary actions, clickable checkbox labels,
  shared mini-button styling, account identity ellipsis/tooltip, account box
  minimum height and spacing, compact link buttons, and centered presence DND
  dot with localized tooltips.
- Conversation activity sorting, localized untitled fallback, named
  group/DM delete confirmations, friend rows with independent hit targets, and
  a read-only compact server roster with header close link and banned-member
  filtering.
- Debounced generation-guarded user search, loading/current-query empty state,
  search refresh after friend requests, clear placeholders and refreshed voice
  room headers.

## Server console, roles and channels

- Console Overview no longer sticks on “Loading…” and synchronizes the server
  name when reopening; console list rows stay visible while a single inline
  status/error line reports loading, action results and failures.
- Internal 46vh console list scrolling and bounded role form/permissions with a
  58vh form scroll region and fixed title/actions.
- Role deletion confirmation includes the role name, channel kind labels use
  website adjectives, new-channel form state resets after success, role color
  swatch focuses the editable hex field instead of cycling presets, rank input
  preserves invalid text for validation, and permissions collapse to one column
  on narrow windows.

## Chat, messages, reactions and voice messages

- History-floor/weekly-history headers are honored: older loading is shown only
  when available, loading indicators animate and overlay existing messages,
  history notices appear on floor changes, and new-message error status is
  inline in the message area.
- Reply quotes and timestamps shrink to content; highlight flashes any author;
  message/file/invite card layout; direct external link opening; DM Block/Unblock
  state; reply banner and recording bar order/geometry; 46px composer input and
  send/attach/voice disable states; upload percentage status; inline message
  status pipeline.
- Voice messages distinguish loading from playback, localize playback failures,
  avoid autoplay after replaying your own clip, and show the website waveform
  and duration states.
- Reaction buttons disable while pending, message actions/copy/reply use
  displayed body semantics (reply envelope stripped, voice/file/invite cards
  labelled), and the chat scroll area keeps a thin themed scrollbar.

## Calls, media and capture

- Asynchronous camera/screen capture startup with pending guards, readiness
  only after the monitor recorder actually starts, localized unexpected-end
  errors, immediate stale-frame/zoom cleanup and inline screen-share status.
- Screen-share audio is enabled by active screen capture, uses a live-updated
  loopback device selection for each share, and no longer snapshots stale relay
  settings.
- Live microphone/output/screen-audio device reconfiguration without tearing
  down the relay or dropping the room; camera capture raises quality/rate within
  the bounded relay JPEG transport.
- Remote media `media`/`screen_watch` signals update per-peer camera/screen
  visibility and screen-watch state; camera focus shows the waiting-for-image
  affordance; trackless camera tiles use compact avatar layout; camera stage
  reset and auto-focus only run in direct/group active calls.
- PTT is gated by window focus/modal state, clears on focus loss/pointer exit,
  does not color the microphone button as muted, and toolbar mic state follows
  persistent mute/deafen/admin-mute controls.
- Reconnect dots animate; tile name pill reserves only icon space and nests the
  profile link styling; own fallback tile uses session username/empty avatar;
  participant menu uses neutral website action labels; leave-voice-channel copy,
  zoom overlay black backdrop/tile toggle/expand glyph, terminal media failure
  copy with explicit retry, avatar emoji in key fingerprints, and group-call
  previews use `/calls` member snapshots with profile links, mute icons and
  speaking borders.

## Settings, admin, dialogs and localization

- Bio editor resyncs when profile data arrives; dirty flags survive failed
  saves; dedicated profile/admin/media/console status fields with 1.8s profile
  success clearing; notification enable flow attempts a real OS notification and
  reports granted/denied.
- Settings status reserves 16px; admin numeric fields show constraints/step
  hints and default values; clear-all uses danger-surface hover/spacing; admin
  section has no loading placeholder; theme swatches use 10px top margin; the
  connection footer sits outside the scrolling website sections; MediaSettings
  has a dedicated status line.
- Invite-to-group, TOTP instruction localization, plain visible login TOTP with
  autofocus on 428, raw self-delete password prompts, key dialog avatar emoji,
  stale-cache loading states for Public Servers/Donation/Badge Requests, pending
  Public Server join state, public-server delete keeping the modal open,
  12px donation footer buttons, badge review error title semantics, and missing
  RU/ZH/HI keys for TOTP instructions, badge actions, capture states and dialogs.

## Verification

- `cargo check --workspace --locked --all-targets`
- `cargo test --workspace --locked`
- CI packaging workflow bumped to `BELKA_VERSION=0.7.0` for Linux AppImage,
  Windows portable ZIP/MSI and macOS app bundles.
