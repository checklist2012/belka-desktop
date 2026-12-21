# Belka Desktop 0.9.0

Belka Desktop 0.9.0 fixes the systemic iced dimension-propagation bugs that
kept message bubbles, modals/popovers, the sidebar and call participant tiles
broken after 0.8.0. The root-cause audit is recorded in
`docs/SUPER_PROMPT_SELF_REGRESSION_090.md`.

## Root causes fixed

- **`center_x/center_y(Length::Fill)` overwrote fixed dimensions.** In iced,
  `center_x(length)` sets `width` and `center_y(length)` sets `height`; using
  them after fixed `width`/`height` silently converted 32×32 avatars, 48×48
  profile/call avatars, 38×38 close buttons, 35×35 donation/workshop icons,
  24×24 voice avatars, unread badges, PTT and reaction buttons into huge
  Fill-by-Fill boxes. All 34 fixed-size overrides were replaced with real
  `.align_x(Alignment::Center)` / `.align_y(Alignment::Center)` alignment while
  preserving the explicit dimensions.
- **Message bubbles and history are no longer stretched vertically.** The
  author avatar's accidental Fill height propagated through Row/Column/Container
  into each bubble and then into the chat scrollable. With the avatar fixed at
  32×32 and explicit Fill widths preserved for the inner bubble row, messages
  render at readable content width and normal height with visible text,
  timestamps, reactions and composer.
- **Sidebar and account controls no longer collapse or fly off-screen.**
  Conversation/friend/voice-participant avatars no longer force Fill height into
  the sidebar scroll content; the account panel keeps its content-sized
  two-row controls and remains anchored inside the bottom viewport.
- **Call participant tiles are visible again.** The normal call tile grid no
  longer places `height(Length::Fill)` content (and vertical centering inside
  an infinite-height scrollable) around participant tiles; it renders as a
  height-auto centered grid inside the filling scrollable. Voice-tile avatars
  also keep their computed fixed dimensions. Focus-stage side strip remains a
  plain vertical tile column without a Fill spacer.
- **Modals and popovers fit their content instead of stretching to viewport
  height.** Profile avatar, call dialog avatar, donation icon, Workshop icon
  and badge review Approve/Decline button dimensions are fixed; approve/decline
  buttons now have explicit 40px height. All scrollable modal/popover content
  has non-Fill height, so only long content scrolls.
- **Debug layout verification.** Mock scenarios for chat, call, prompt modal,
  profile popover and settings were run against the iced debug layout engine;
  all previously panicked with `scrollable content must not fill its vertical
  scrolling axis` and now start without that panic.
- **SVG/icon audit.** Every `assets/icons/*.svg` path was checked against the
  canonical website symbols/inline SVGs in `belka-clearnet/.../static/`;
  existing canonical assets are preserved, and no custom-drawn replacement
  icons are introduced.

## Preserved behavior

- Native Rust/iced rendering only; Belka 2.56 server contract; v2.39 logo;
  Yggdrasil certificate pinning; keyring session restore; v0.4.2 connection and
  server picker; RU/EN/ZH/HI localization.

## Verification

- `cargo check --workspace --locked --all-targets`
- Debug mock layout runs for chat, call, modal, profile and settings scenarios
  without the scrollable Fill-height panic.
- Linux AppImage, macOS arm64/x64 app bundles and Windows ZIP/MSI built for
  0.9.0; checksums published with the GitHub release.
