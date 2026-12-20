# Belka Desktop 0.8.0 — Self-Review Regression Prompt

You are fixing the native Rust/iced desktop client in
`/Users/logininto/Documents/Default Project/belka-linux-rust-client` after the
0.7.0 parity release. The 0.7.0 layout refactor introduced concrete runtime
regressions that make the core UI unusable. Fix the root causes below, verify
every affected surface, and publish 0.8.0 without reintroducing the 0.7.0
layout failures.

Rules: modify only this repository; keep native Rust/iced (no WebView/CEF/
Electron/Tauri); preserve the Belka 2.56 server contract, v2.39 logo,
Yggdrasil certificate pinning, keyring restore and the v0.4.2 connection/server
picker; keep all visible strings routed through `text.rs` with RU/EN/ZH/HI.

## Confirmed root causes from source review

**1. Desktop workspace row collapses the chat column to zero width.**
- Buggy code: `desktop()` in `crates/app/src/view.rs` returns
  `row![rail(app), sidebar(app), chat(app)].height(Length::Fill)` without
  `.width(Length::Fill)`.
- Why it breaks: iced's `layout::flex::resolve` resolves `Length::Shrink` rows
  by giving `Fill` children `remaining = 0`. `rail` and `sidebar` have fixed
  widths, while `chat(app)` is a `Fill` child, so the entire chat/call area is
  laid out at `0px` width. This makes messages unreadable, text-channel clicks
  appear broken because the right pane stays blank, and call tiles have no
  visible width.
- Required fix: make the workspace row explicitly fill the window
  (`.width(Length::Fill).height(Length::Fill)`), including when the roster is
  appended. Audit every top-level row/column/container that relies on a Fill
  child but itself defaults to Shrink.

**2. The message bubble builds a Fill message body inside a Shrink row.**
- Buggy code: `bubble()` in `crates/app/src/view.rs` creates
  `msg_body = container(body).width(Length::Fill)` inside a `row![...]` that
  has no `.width(Length::Fill)`, then wraps an inner `column![]` with no width
  and a `container(inner)` with no width before `.max_width(max_message)`.
- Why it breaks: even after the chat pane gets width, the Shrink bubble row
  gives its Fill child zero available width, so message text/layout collapses.
- Required fix: give the inner column, row and `container(inner)` explicit
  `width(Length::Fill)` while keeping `max_width(max_message)` so bubbles use
  the intended message width and align left/right correctly.

**3. The account panel is pinned to a 58px height even though its controls wrap.**
- Buggy code: sidebar bottom in `crates/app/src/view.rs` wraps identity,
  microphone, headphones, bell, settings, 2FA, What's new, optional Badge
  requests and Log out in a wrapping row inside
  `container(...).height(Length::Fixed(58.0))`.
- Why it breaks: at the 260px sidebar width the wrapped row is taller than
  58px; the container keeps the 58px layout height while children overflow
  downward past the bottom edge, so the user panel appears to fly below the
  screen and controls become clipped/unclickable.
- Required fix: remove the fixed height, split controls into a non-wrapping
  top row (identity + icon buttons) plus a compact wrapped links row, let the
  bordered panel size to its content, and keep it anchored above the bottom
  inset inside the sidebar.

**4. Focus-stage tile strip pushes its tiles below the viewport.**
- Buggy code: `call()` in `crates/app/src/view.rs` builds the stage side strip
  as `column![Space::new(0.0, Length::Fill)]` inside a vertical scrollable
  before pushing the participant tiles.
- Why it breaks: a `Fill` height spacer inside scrollable content can consume
  the viewport height and push the fixed-size tiles out of the visible scroll
  area; call participants then appear missing in focused/stage layouts.
- Required fix: render the stage strip as a plain vertical column of tiles with
  gap 12 and no Fill spacer, keep the strip width bounded, and ensure both the
  normal grid and stage strip show avatar/video tiles for every participant.

## Acceptance checklist for 0.8.0

- Logging in opens a full-width workspace: left rail, sidebar and remaining
  chat width fill the window; no pane is 0px wide.
- Clicking a text channel or DM selects it, loads history and renders readable
  message bubbles with author, body, timestamp, reactions and composer visible.
- The sidebar account/control panel stays fully inside the window at the bottom
  with identity, mic, headphones, bell, settings, 2FA, What's new, optional
  Badge requests and Log out clickable.
- Voice-channel and DM call panels render participant tiles visibly in normal
  grid, focused camera/screen stage and zoom overlays; no tile strip is pushed
  off-screen by a spacer.
- Startup, login, settings drawer, profile popover, modals, server console,
  roster and toasts remain full-size/full-width and interactive; no overlay
  regresses to zero width/height.
- `cargo check --workspace --locked --all-targets` and
  `cargo test --workspace --locked` pass.
- Bump version to 0.8.0, update release notes/metainfo/workflow, commit, tag
  `v0.8.0`, build Linux AppImage, macOS arm64/x64, Windows ZIP/MSI, publish
  the GitHub release with checksums (CI packaging may fail before steps as in
  0.7.0, so publish locally if needed).
