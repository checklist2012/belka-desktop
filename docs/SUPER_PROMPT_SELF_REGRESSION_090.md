# Belka Desktop 0.9.0 — Corrective Self-Review Prompt

You are repairing the native Rust/iced desktop client in
`/Users/logininto/Documents/Default Project/belka-linux-rust-client` after
0.8.0. Runtime verification of the iced layout engine (`BELKA_MOCK_SCENARIO`
debug builds) exposed systemic dimension-propagation bugs that make message
bubbles, modals, popovers and call tiles render incorrectly. Fix the root
causes below, prove them with debug layout runs, and publish 0.9.0.

Rules: modify only this repository; keep native Rust/iced (no WebView/CEF/
Electron/Tauri); preserve the Belka 2.56 server contract, v2.39 logo,
Yggdrasil certificate pinning, keyring restore and the v0.4.2 connection/server
picker; route all visible strings through `text.rs` with RU/EN/ZH/HI. All SVG
assets must be canonical website paths from
`../belka-clearnet/belka-0.1.0/static/` (`index.html` symbols + inline SVGs in
`app.js`/`voice-ui.js`/`console.js`); no custom-drawn replacement icons.

## Confirmed root causes and required fixes

**1. `center_x(Length::Fill)` / `center_y(Length::Fill)` silently overwrite
fixed dimensions.**
- Iced Container semantics: `.center_x(length)` sets `width = length` and
  horizontal alignment; `.center_y(length)` sets `height = length` and vertical
  alignment. They are not alignment-only setters.
- Many call sites used
  `container(x).width(N).height(M).center_x(Length::Fill).center_y(Length::Fill)`
  intending a fixed N×M box with centered content, but actually produced a
  `Fill × Fill` box.
- Diagnosed affected components:
  - `dot()` DND white inner dot (`9×9` + fixed child);
  - `unread_pill()` fixed-width `20px` badge;
  - incoming/outgoing call dialog avatar (`76×76`);
  - profile popover avatar (`48×48`);
  - `list_avatar()` sidebar conversation/friend avatar (`30×30`);
  - sidebar channel icon (`18px`) and voice-member avatar (`24×24`);
  - group-call preview avatar (`48×48`);
  - message bubble author avatar (`32×32`) — this turned every bubble row into
    huge Fill-height layout;
  - voice tile avatar (`avatar_size × avatar_size`);
  - camera focus stage avatar (`54×54`);
  - call reaction rail buttons (`46×46`), PTT hold control (`33×38`),
    zoomed-camera avatar (`108×108`);
  - settings close button (`38×38`), donation method icon (`35×35`),
    Workshop Android icon (`35×35`), console channel icon (`18px`).
- Required fix (implemented): replace those center_x/center_y calls with
  `.align_x(Alignment::Center)` / `.align_y(Alignment::Center)` while keeping
  the explicit fixed width/height. Audit with a chain-aware scan so no chain
  containing a fixed width/height is followed by `center_x/center_y(Fill)`.

**2. Fill-height propagation through `Column::push`/`Row::push`/`Button::new`
violates the iced Scrollable contract and stretches/panics surfaces.**
- Iced `Column::push` and `Row::push` propagate a child’s Fill height into the
  parent’s own size hint (`height.enclose(child.height)`), and `Button::new`
  derives its size hint from its content. A single child that accidentally has
  Fill height turns an entire column/row/button/modal into Fill height.
- A debug build panicked at `iced_widget/src/scrollable.rs:118`:
  `scrollable content must not fill its vertical scrolling axis`. The stack
  traced to `sidebar()` -> `clean_scrollable(content)`. Root cause was the
  sidebar voice-member avatar `24×24` using `center_y(Fill)`.
- In release builds the same condition lays out scrollable content with
  `f32::MAX` height: message bubbles, modals/popovers, sidebar conversation
  lists and modal cards become massively stretched vertically or push content
  out of the visible viewport.
- Diagnosed especially in:
  - sidebar content with conversations/friends/voice participants;
  - message history content because each message avatar forced Fill height;
  - profile popover because its avatar forced Fill height;
  - local/group call dialog because its avatar forced Fill height;
  - badge-request admin modal because `Approve`/`Decline` buttons had Fill
    content height and no fixed button height;
  - settings/media/donation/workshop/keys/patch modal children with fixed-size
    icon boxes using `center_y(Fill)`.
- Required fix (implemented): eliminate all fixed-size center overrides above,
  add explicit `.height(40)` to badge approve/decline buttons, and make the
  normal call tile grid scrollable content height-auto (no `.height(Fill)`
  inside `clean_scrollable`). Verify every scrollable content has non-Fill
  height.

**3. Call participant tiles still invisible because the normal tile grid
centered its content inside an infinite-height scrollable.**
- `call()` built `clean_scrollable(container(...).width(Fill).height(Fill)
  .center_x(Fill).center_y(Fill))` for the non-stage participant grid.
- Vertical Scrollable gives content max height `f32::MAX`; the Fill-height
  content resolved to effectively infinite and `center_y(Fill)` placed all
  tiles around `f32::MAX/2`, far outside the viewport.
- Fix: content is now a height-auto container with 14px padding and centered
  horizontal alignment (`align_x(Alignment::Center)`), while the Scrollable
  itself fills the call panel. Stage strip already uses a plain vertical column
  with no Fill spacer. Both layouts must show avatar/video tiles.
- Also fixed voice-tile avatar `center_y(Fill)` so tiles retain their intended
  compact dimensions instead of becoming 16:9-sized Fill boxes / pushing the
  strip off-screen.

**4. SVG/icon audit.**
- Confirm every `assets/icons/*.svg` path and inline-symbol asset matches the
  website sources (`index.html` `<symbol>` definitions and inline SVGs in
  `app.js`, `voice-ui.js`, `console.js`), including `donation_arrow`,
  `mic_off`, `headphones_off`, `laugh`, `android`, `hammer`/`workshop`,
  `donate_hand`, and the v2.39 `icon-belka` mark.
- Replace any custom-drawn or text/emoji substitute where the website renders
  one of those SVG symbols; keep raw Unicode only where the website itself uses
  text (`+`, `↪`, `×`, `#`, `🔈`, `▶`, `📎`, `☎`).

## Acceptance checklist for 0.9.0

- Debug mock/layout run of chat, call, modal, profile and settings scenarios
  starts without `scrollable content must not fill its vertical scrolling axis`
  panic.
- Message history shows every bubble at readable width with 32×32 author
  avatar, normal row height, text wrapping, right-aligned timestamp for own
  messages, reactions and composer; no bubble fills the vertical viewport.
- Clicking text channel/DM loads and displays conversation history.
- Call panel in voice channel and DM shows all participant tiles in the normal
  grid; focused camera/screen stage shows stage media plus side strip; zoom
  overlay and toolbar controls have correct fixed dimensions.
- Prompt, profile popover, settings drawer, media/keys/donation/workshop/badge
  modals, server console and role editor fit content (scroll only when needed),
  are centered, not stretched to viewport height, and have working close/action
  controls.
- Sidebar bottom user panel stays fully on-screen with identity, mic,
  headphones, bell, settings, 2FA, What's new, optional Badge requests, Log out.
- `cargo check --workspace --locked --all-targets` passes; run workspace tests.
- Bump version to 0.9.0, update release notes/metainfo/workflow/parity docs,
  commit, tag `v0.9.0`, build Linux AppImage + macOS arm64/x64 + Windows ZIP/MSI,
  publish GitHub release with checksums (manual publish if CI packaging skips).
