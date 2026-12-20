# Belka Desktop 0.8.0

Belka Desktop 0.8.0 fixes the layout regressions introduced in 0.7.0 that
collapsed core interface areas to zero width/height. The diagnosis and
acceptance checklist are captured in
`docs/SUPER_PROMPT_SELF_REGRESSION_080.md`.

## Fixed layout regressions

- **Chat column restored to full width.** `desktop()` returned a
  `Length::Shrink` row containing a `Fill` chat child. iced allocates `Fill`
  children of a Shrink row `0px`, so the whole conversation/call pane was laid
  out at zero width. The workspace row now explicitly fills the window.
- **Message bubbles readable again.** The bubble's `Fill` message body sat
  inside Shrink inner column/row/container wrappers, collapsing message text to
  zero width even inside a correctly sized chat pane. Inner bubble layout now
  fills the available message width while retaining `max_width(max_message)`.
- **User account panel stays inside the window.** The sidebar bottom panel was
  forced to `58px` height while its wrapped identity/actions row grew taller,
  causing controls to overflow below the screen. It now uses a dedicated
  non-wrapping identity + icon row and a compact wrapped links row with
  content-sized height anchored above the bottom inset.
- **Call/focus tiles visible.** The focused-stage side strip no longer starts
  with a `Length::Fill` spacer inside a vertical scrollable, which could push
  participant tiles outside the visible area. Tiles render as a normal vertical
  column with 12px gaps, alongside the full-window workspace fix.
- **Startup, login, settings, profile, modal, console, roster and toast
  surfaces** were audited for the same Shrink-parent/Fill-child sizing pattern.

## Preserved behavior

- Native Rust/iced rendering only; Belka 2.56 server contract; v2.39 logo;
  Yggdrasil certificate pinning; keyring session restore; v0.4.2 connection and
  server picker; RU/EN/ZH/HI localization; canonical website SVG assets.

## Verification

- `cargo check --workspace --locked --all-targets`
- `cargo test --workspace --locked`
- Linux AppImage, macOS arm64/x64 app bundles and Windows ZIP/MSI built for
  `0.8.0`; checksums published with the GitHub release.
