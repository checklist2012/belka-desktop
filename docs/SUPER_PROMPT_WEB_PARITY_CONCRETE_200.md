# Belka Desktop — 200 Concrete Website UI/UX Mismatches (English Super Prompt)

You are fixing the native Rust/iced desktop client in `/Users/logininto/Documents/Default Project/belka-linux-rust-client`. The canonical website client is in `../belka-clearnet/belka-0.1.0/static/` (`index.html`, `style.css`, `app.js`, `ui.js`, `directory.js`, `console.js`, `voice-ui.js`, `voice-media.js`, `webrtc.js`, `i18n.js`, `watch.js`); server contracts are in `../belka-clearnet/belka-0.1.0/src/main.rs`. Every numbered item below is a concrete mismatch or incorrect implementation that currently exists in the desktop client (`crates/app/src/view.rs`, `state.rs`, `text.rs`, `store.rs`, `main.rs`, `crates/media/src/`). Fix all 200 items so the desktop client matches the website's DOM structure, CSS geometry/colors/borders/typography, copy, loading/error states, and interaction behavior.

Rules: modify only `belka-linux-rust-client`; keep native Rust/iced (no WebView/CEF/Electron/Tauri webview, no fake controls); preserve Belka 2.56 server contracts, v2.39 logo, Yggdrasil certificate pinning, keyring restore and the v0.4.2 connection/server picker; route every visible string through `text.rs` with RU/EN/ZH/HI; use canonical website SVG assets; match website computed runtime theme variables (the site runs `applyUiTheme()` at startup, `app.js:3649-3678`, not only `:root` defaults); run formatting, `cargo check --workspace --locked --all-targets`, `cargo test --workspace --locked`, and real Xvfb screenshots before finishing.

## A. Overlays, account/profile modals, global UI primitives (1-35)

**1. Account/subdialogs use nested full-window stacks.**
- Desktop: `view()` (`crates/app/src/view.rs:887-938`) wraps `desktop()` (which already stacks `profile_popover` from `:1385-1458`) in `modal()` (`stack![page, shade, outer]`, `:5816-5851`); `profile_popover` itself is `stack![mouse_area(Space::new(Fill,Fill)), full-size transparent layer]` (`:1699-1705`) with a full-window container around the card. This causes profile/account dialogs to render in the wrong layer, collapse, or lose clicks.
- Website: `ui.js:15-133` has one `.ui-layer` z-index 200 modal stack; `directory.js:36-86` has one `.profile-popover` at z-index 90; account prompts push onto that single stack.
- Fix: make `view()` own one full-window `stack!` with layers in z-order workspace → call overlay → floating return-to-call → settings drawer/backdrop → profile → modal shade/dialog → toast; never nest a full-window overlay stack inside one that is later wrapped by another `stack!`. Make the popover card the only hit-tested popover surface.

**2. Modal dialog body collapses/clips because scroll height is not bounded.**
- Desktop: `modal_frame()` (`view.rs:5816-5851`) puts `clean_scrollable(inner)` directly in `container(...).width(width).max_height(660)` and centers via a full-window `outer` container; iced Scrollable has no explicit content/intrinsic height constraint here, so account/prompt/reaction dialogs can collapse or clip instead of showing all content.
- Website: `.ui-layer{display:grid;place-items:center;padding:20px}` and `.ui-dialog{width:min(460px,100%);max-height:86vh;overflow:auto;padding:20px;border-radius:18px}` (`style.css:1568-1587`), with per-dialog widths at `:1044-1049,1645-1650,1994-2005,2345-2354,874-884`.
- Fix: give the dialog frame a bounded responsive width and explicit height strategy (intrinsic shrink-to-content up to `max_height`, bounded scrollable only when content exceeds it), verify every `Dialog` variant renders non-zero content; do not rely on a zero-sized child or unbounded Scrollable inside Stack.

**3. Profile popover position ignores the clicked trigger.**
- Desktop: `profile_popover()` uses hard-coded padding per `ProfileAnchor` (`view.rs:1686-1692`: Sidebar left76/top120, Chat left360/top96, Roster right250/top84, Voice center/top120, Settings right430/top84).
- Website: `positionProfile()` (`directory.js:53-70`) reads `anchor.getBoundingClientRect()`, places left=anchor.left/top=anchor.bottom+8, flips above if bottom would overflow, clamps 12px to viewport on all sides, and repositions on resize/scroll.
- Fix: track the clicked widget's rect/anchor point for each profile trigger, implement website below/flip/clamp logic, clamp width to `min(340, viewport-24)`, max-height `viewport-24`, and update position on resize/scroll. Show the card in the correct place for sidebar, message, roster, voice tile, settings and console triggers.

**4. Profile popover shows nothing while loading.**
- Desktop: `Ui::Profile` sets `profile_requested` and waits for `ProfileLoaded` (`state.rs:1641-1671`) before rendering any popover; the click gives no loading feedback.
- Website: `openProfile()` (`directory.js:94-108`) immediately appends `<section class="profile-popover">` with `<p class="profile-loading">Loading…</p>` (`.profile-loading{color:var(--text-muted);font-size:13px}`, `style.css:1359`), then replaces it.
- Fix: add pending profile state and render an anchored popover immediately with localized loading text styled like `.profile-loading`, then swap to loaded content keeping position.

**5. Empty profile badge row still occupies vertical space.**
- Desktop: `profile_badge_pills()` returns `Space::new(0,0)` when there are no badges (`view.rs:845-854`), but `profile_popover()` unconditionally pushes it into a `column!` whose spacing is 10 (`:1513-1518`), leaving an extra gap/zero child.
- Website: `directory.js:124-131` sets `badges.hidden = pills.length === 0`; `.profile-badges[hidden]{display:none}` (`style.css:1337-1338`).
- Fix: omit the badge row entirely when no badges/admin, preserving website gap 10 only between rendered blocks.

**6. Profile badge pills lack website accent-tinted background.**
- Desktop: `profile_badge_pills()` (`view.rs:865-881`) fills pills with solid `c.surface`, 1px border `color`, radius `c.radius(12)`.
- Website: `.profile-badge` uses `background: color-mix(in srgb, var(--accent) 14%, var(--surface)); border:1px solid var(--accent); color:var(--accent); border-radius:12px`; tester swaps color/border to `var(--green)` (`style.css:1339-1355`).
- Fix: compute badge background as accent mixed 14% into surface (and keep tester green), matching border/radius/color.

**7. Profile badge pill typography/weight differs.**
- Desktop: `profile_badge_pills()` uses `size(10).font(Weight::Bold).line_height(1.0)` and `.to_uppercase()` (`view.rs:864-871`).
- Website: `.profile-badge` is 10px, letter-spacing 1.15px, line-height 1, weight 750 overridden by calm rule `.profile-badge{font-weight:500;letter-spacing:.06em}` (`style.css:1348-1352,2505`), uppercase via `text-transform`.
- Fix: use weight 500/website hierarchy, letter-spacing equivalent, 7px 10px padding, line-height 1, uppercase; keep emoji label content localized.

**8. Profile field title/value spacing is too large.**
- Desktop: `profile_popover()` concatenates each title and value as independent children of the outer spacing-10 column (`view.rs:1513-1560`), so title→value gap is 10px.
- Website: `.profile-popover{display:grid;gap:10px}`, each `.profile-field{display:grid;gap:2px}`, `.profile-field-title{padding:6px 0 4px}` (`style.css:1305-1312,1356-1358`).
- Fix: wrap every field in `column![title, value].spacing(2)` with title top padding ~6/bottom ~4, outer gap 10.

**9. Profile field titles are not uppercase/tracked.**
- Desktop: `profile_field_title()` (`view.rs:1460-1467`) renders `app.language.get(key)` in original case at size 10 Bold, no letter-spacing or padding.
- Website: `<h4 class="section-title profile-field-title">` inherits `.section-title{font-size:10px;font-weight:750/500;letter-spacing:1.15px;text-transform:uppercase}` (`style.css:359-366,1357`), overrides padding to `6px 0 4px`.
- Fix: uppercase localized field labels (", "About me"/"Role on the server"/"Shared servers"/"Registration date`), apply weight/tracking and 6/4 padding.

**10. Profile administration block lacks top separator.**
- Desktop: admin column has only `padding(top(12))` on its heading container (`view.rs:1590-1598`), with no divider line.
- Website: `.profile-admin{display:grid;gap:8px;padding-top:12px;border-top:1px solid var(--border)}` (`style.css:1362-1368`).
- Fix: insert a 1px `c.border` top divider above the localized bold "Administration" heading, gap 8.

**11. Profile admin actions do not update or preserve the open profile.**
- Desktop: `Action::RemoveBadge/GrantBadge/GrantAdmin` handlers (`state.rs:3873-3879,4001-4014`) never mutate `show_profile`; `Ui::Run(action)` clears dialogs because `keep_dialog` is false (`state.rs:3658-3671`), so profile data/buttons remain stale or the popover disappears.
- Website: `directory.js:179-259` keeps the profile open, disables clicked button during request, updates `profile.badge`/`profile.is_admin` from response, removes the button, calls `renderBadges()`, `positionProfile()`, reloads own profile when needed, and toasts localized success/error.
- Fix: keep profile state alive for admin mutations, add busy flags, apply response/local state updates (badges, is_admin, artist link), remove or add corresponding actions, rerender/reposition, reload `/me` and lists when target is self, show localized toast/error.

**12. Remove-badge confirmation copy/username is wrong.**
- Desktop: `confirm_labels(Action::RemoveBadge(_,_))` (`view.rs:4322`) returns `("Remove this badge from the user?", "Remove")`, with no username or badge kind.
- Website: `directory.js:185-206` asks `Remove badge from {username}?` with danger confirm and okLabel Remove, then removes the clicked badge button and updates pills.
- Fix: include the target username/badge kind in localized confirm text/title, use danger OK/Cancel order, disable while pending, update profile on success.

**13. Grant-tester badge flow is a fire-and-forget action button.**
- Desktop: profile renders `label_action("Grant tester badge", Ui::Run(Action::GrantBadge(id,"tester")), Plain)` (`view.rs:1616-1626`); `Ui::Run` clears dialogs, closing the popover, with no busy state and no badge/button update.
- Website: `directory.js:210-231` keeps popover open, disables button, POSTs `/admin/users/{id}/badge/grant {kind:"tester"}`, updates `profile.badge=data.badge ?? "tester"`, rerenders pills/repositions, toasts success, re-enables and toasts on error.
- Fix: migrate profile admin mutations to profile-aware actions/state (same as item 11); keep popover open, disable button, update badge pills/button visibility, localized success/error.

**14. Make-administrator success does not update the open profile.**
- Desktop: prompt submit validates phrase and dispatches `Action::GrantAdmin` (`state.rs:2435-2441`); success handler only sets generic status toast and does not update `show_profile.is_admin`, profile pills, or remove the grant/delete buttons.
- Website: `directory.js:233-259` sets `profile.is_admin=true`, removes the grant button, rerenders badges, repositions, and toasts `{username} is now an administrator`.
- Fix: after successful grant, update open profile `is_admin`, recompute badge pills/admin action buttons (remove Make admin; keep self/admin conditions as site), reposition, show localized toast; keep modal above popover until closed and inline error feedback on phrase mismatch.

**15. Admin delete-user flow closes the profile too early.**
- Desktop: dispatching `Action::AdminDeleteUser(id)` runs a pre-action block that clears `show_profile`/`profile_requested` (`state.rs:3648-3657`) before the DELETE response arrives, so the profile disappears even on failure; dialog wrapper also closes on dispatch.
- Website: `directory.js:264-289` keeps the profile open and button disabled during DELETE, closes profile/refreshes lists only after success, and on failure re-enables button and toasts the server error.
- Fix: do not clear `show_profile` until DELETE succeeds; keep profile/button busy state, handle errors without closing, close and refresh conversations/friends/requests/servers only after success.

**16. Admin delete-user confirmation lacks typed-username context.**
- Desktop: after `PromptAction::DeleteUser` matches username, code pushes generic `Dialog::Confirm(Action::AdminDeleteUser)` with `confirm_labels` text "Delete this account?" / "Delete account" (`view.rs:4321`, `state.rs:2443-2451`).
- Website: `directory.js:264-272` prompts title "Delete account", label `Type the nickname {username} to confirm` maxlength32, then confirms `Delete account {username} permanently?` with danger okLabel Delete.
- Fix: carry username into a dedicated delete confirmation title/body/action text and warning styling; keep prompt max length 32 and trim comparison.

**17. Self-delete is one combined modal instead of website prompt→confirm→optional TOTP retry.**
- Desktop: `Dialog::DeleteAccount` (`view.rs:4391-4415`) shows title 20, body text, password input, conditional TOTP input, Delete/Cancel row all at once; `delete_account()` (`state.rs:5635-5657`) validates both from cached `profile.totp_enabled`.
- Website: `directory.js:292-325` asks password via prompt title "Delete my account", label "Account password", maxlength128; then `BelkaUI.confirm("Delete account and all data on the server permanently?", {danger:true, okLabel:"Delete"})`; then DELETE; only on a TOTP-required server error prompts title "TOTP", label "TOTP code", and retries with `totp_code`.
- Fix: implement the three-stage website flow on the single modal stack, keep password/TOTP zeroized, close profile/reload only on success, re-enable on failure.

**18. Self-delete has no server-error TOTP follow-up retry.**
- Desktop: when cached profile says TOTP disabled (or profile missing), the single delete modal sends no TOTP and `Finished` error just sets global toast; user cannot supply a code without reopening.
- Website: `directory.js:307-315` inspects error text `/TOTP/i`, re-enables button, opens TOTP prompt, and retries `send(code)` with `{password, totp_code}`.
- Fix: on self-delete error matching TOTP, prompt for a code and retry the DELETE with `totp_code`, preserving localized error flow; keep existing server-correct `login_secret` hashing (`state.rs:3968-3978`).

**19. DeleteAccount dialog typography/actions are off-system.**
- Desktop: `Dialog::DeleteAccount` uses title `size(20)`, body `size(14)`, column spacing12, left-aligned generic `action` buttons with padding 9×12; site generic dialog/prompt uses `.ui-title` 16px, `.ui-body` 14px bottom margin, `.ui-actions` right-aligned gap14 and `.ui-button`/prompt fields.
- Website: `ui.js:68-133,156-198`, `style.css:1568-1623,1666-1681`.
- Fix: replace hand-built DeleteAccount layout with standard modal title/body/actions-style widgets (or website prompt/confirm widgets from item17), right-aligned button order and website padding/fonts.

**20. Prompt label/counter placement differs and over-limit counter is duplicated.**
- Desktop: `Dialog::Prompt` puts label + `{len} / {max}` in one row above input (`view.rs:5101-5116`) and appends a second counter line when over max (`:5117-5123`).
- Website: `ui.js:156-198` renders `.ui-field` flex column gap6: label 12px muted, `.ui-input`, then `.ui-counter` 11px right-aligned below input (turns danger only with `.over`); no second counter line.
- Fix: move counter below input right-aligned (always one counter), keep label above, danger color when over limit, remove duplicate over-limit label.

**21. Prompt max-length validation differs from website.**
- Desktop: `Dialog::Prompt` match caps donation/artist prompts at 64 (`view.rs:5085-5099`), while state does not enforce website lengths for several inputs.
- Website: artist badge URL/note max 200 each (`app.js:3870-3882`), donation proof URL/name max 200 each (`app.js:4068-4071`), make-admin confirm max 64 (`directory.js:242`), join invite max 200 (`app.js:4287-4294`), nickname input min2/max32 (`index.html:449`), channel/new name max 32 (`console.js:769-772`), patch version 32/title 160/body 20000 (`index.html:356-358`), self-delete password 128 (`directory.js:298`).
- Fix: centralize per-action prompt metadata (title, label, placeholder, max length, multiline, validation) and enforce these exact limits/counters client-side; prevent invalid submission or show localized error.

**22. Prompt inputs do not use website input geometry/autofocus.**
- Desktop: Prompt field uses `.size(15).padding([11,12])`, no explicit `.width(Length::Fill)`, no initial focus/selection (`view.rs:5064-5084`).
- Website: `.ui-input{width:100%;padding:10px 12px;background:var(--bg);border:1px solid var(--border);border-radius:12px;color:var(--text);font:inherit}`, and `BelkaUI.prompt` focuses and selects the input on open (`ui.js:125-131,168-174`); modal also focuses first input/primary button.
- Fix: full-width website input style (correct padding/border/background/focus ring), autofocus and select text for prompt dialogs, focus primary/action button for non-input modals.

**23. Generic dialog title typography is inconsistent across variants.**
- Desktop: titles vary: `DeleteAccount` 20px, `PublicServers` 20px, `PatchNotes` 20px, `Donation` 20px, `Workshop` 20px, `Keys` 20px, `InviteGroup` 19px, `RoleEditor` 19px, `Prompt` 16 Bold, `Confirm` 17px normal, `Totp` 20px, `Attach` missing title (`view.rs:4348-5795`).
- Website: standard `.ui-title{font-size:16px;margin-bottom:14px}` (`style.css:1593`); special #patch-dialog h2 19px (`:2360`); body `.ui-body` margin-bottom14 (`:2466`).
- Fix: introduce reusable `modal_title` (16px/weight/site spacing)/`modal_body`/`modal_actions` helpers and migrate every dialog to them, retaining special patch title 19px only where site does.

**24. Confirm dialogs put confirm first/left and use Danger for non-danger actions.**
- Desktop: `Dialog::Confirm` renders `[confirm(Danger), Cancel]` left-aligned with top? spacing10 (`view.rs:4930-4952`); every confirm uses `ButtonKind::Danger` including OpenLink/ResetPin/generic.
- Website: `BelkaUI.confirm` (`ui.js:143-152`) actions are `[Cancel, okLabel(kind danger? 'danger':'primary')]`, `.ui-actions` justify-content:flex-end gap14 margin-top22; non-danger succeeds use primary, cancel default.
- Fix: order Cancel then confirm right-aligned, choose danger/primary per action (danger for Delete/Kick/Ban/Block/RemoveBadge/etc., primary for OpenLink/ResetPin/Install/cleanup confirm maybe site uses danger flag per callers), focus primary/danger, use website button styles.

**25. Generic `.ui-button` actions use wrong background/padding/font.**
- Desktop: `action()`/`label_action()` (`view.rs:325-351`) use 13px Medium, padding `[9,12]`, `button_style(Plain)` = surface fill + visible c.border + radius12 (`:203-240`).
- Website: `.ui-button{padding:9px 15px;border:1px solid var(--border);background:var(--bg-hover);color:var(--text);font:inherit}` plus `button` radius12/global, `.ui-button:disabled{opacity:.55}`, and dialog buttons have 6px margin (`style.css:1666-1681,2467`).
- Fix: add a dedicated website `ui_button` style helper (bg-hover default, padding9×15, border/radius/site hover) and use it for modal/menu/list actions instead of generic `action()`.

**26. Primary button style conflates two different website systems.**
- Desktop: `ButtonKind::Primary` (`view.rs:203-240`) always uses `mix(surface,accent,0.74)` fill and `mix(border,accent,0.62)` border.
- Website: `button.primary` (login/send) uses that 74% mix (`style.css:161-169`), but `.ui-button.primary` (modals, profile, workshop, public server etc.) uses solid `background:var(--accent);border-color:var(--accent);color:var(--accent-ink)` (`:1674-1679`), and `.call-accept` is green (`:637-641`).
- Fix: split primary styles into `button.primary` mix, `ui_button primary` pure accent, and call-accept green; update all call sites according to their website class.

**27. Generic selected state is reused across unrelated controls.**
- Desktop: `ButtonKind::Selected` (`view.rs:203-240`) = bg_hover fill + accent-mix border, reused for selected server, active conversation, channel, console tab, account settings icon, profile thumbnail? theme etc.
- Website: distinct states: `.server-icon.selected` accent74% fill/ink (`style.css:257-260`), `.list-item.active` bg-hover + accent45% border (`:393-397`), `.channel.active` rgba(255,255,255,.07) + border, `.console-tab.active` accent bg + ink (`:2028-2032`), `.account-controls button[aria-pressed=true]` danger text + bg-hover (`:1185`).
- Fix: create component-specific selected/pressed style helpers rather than one generic `Selected`; update all controls to their website state.

**28. Disabled buttons use blended colors instead of website opacity.**
- Desktop: `button_style` (`view.rs:215-231`) and `circle_button_style`/`call_control_style` mix disabled background toward c.bg and switch text to muted; `icon_button`/`glyph_button` disabled (`event=None`) still paint normal hover/background and cursor affordance.
- Website: `button:disabled{opacity:.45;cursor:not-allowed;transform:none}` (`style.css:1873-1877`), `.ui-button:disabled{opacity:.55}` (`:1681`).
- Fix: preserve base colors/geometry with website opacity for disabled controls and ensure disabled visual state is actually applied when `on_press_maybe(None)` or state busy/muted/sending.

**29. Focus-visible keyboard ring is missing on inputs/selects/checks/buttons.**
- Desktop: `input()` and `select_choice()` only change border color to c.accent on `Focused/Hovered/Opened` (`view.rs:493-574`); checkbox/buttons have no focus-visible outline.
- Website: `button:focus-visible,input:focus-visible{outline:2px solid var(--accent);outline-offset:2px}` (`style.css:65-69`), `.ui-input:focus{outline:2px solid var(--accent);outline-offset:1px}` (`:1608`), `input[type=checkbox]:focus-visible{outline:2px solid var(--accent);outline-offset:2px}` (`:2544`).
- Fix: add visible 2px accent keyboard focus ring/offset on text inputs, pick lists, checkboxes, and buttons (using focus state/wrappers as iced allows), with autofocus management for modals/forms.

**30. `surface()` outlines all four sides of flat regions.**
- Desktop: `surface(c,color,rounded)` (`view.rs:171-181`) always sets `Border{color:c.border,width:1.0}`; used for rail (`:1795-1800`), sidebar (`:2277-2282`), chat header (`:2565-2586`), bottom composer (`:2779-2783`), group preview (`:2811-2815`), call panel (`:3713-3716`), roster (`:3323-3328`), settings drawer (`:4284-4296`).
- Website: uses only single edges: `.server-rail` border-right (`style.css:225-231`), `.sidebar` border-right (`:200-208`), `.chat-header` border-bottom (`:462-470`), `.composer` border-top (`:776-783`), `.server-roster` border-left (`:1286-1293`), `.settings-drawer` border-left (`:1723-1735`), `.video-panel` no border (`:941-950`).
- Fix: replace `surface` with edge-specific helpers/no-border styles per component; draw a border on all four sides only where the website selector does.

**31. `plain_container()` adds box outlines/radius to flat website blocks.**
- Desktop: `plain_container` (`view.rs:183-193`) applies 1px full border + radius12; used for e.g. file card (`:2984-2988`), voice card (`:3042-3047`), invite card (`:3083-3088`), public server card (`:4503-4507`), badge request card (`:4765-4770`), workshop platform (`:4860-4863`), donation developer box (`:4662-4666`), console member/role/channel rows (`:5584-5589,5642-5654,5693-5698`).
- Website: `.file-card`/`.voice-card`/`.invite-card`/`.console-row` have distinct backgrounds, border colors/alphas, radii 12/14/16; `.donation-dev` has only `margin-top:14px;border-top:1px solid var(--border);padding-top:10px` and no box border (`style.css:1788`); `.workshop-platform`/`.donation-method` have no border/background box (`:1055-1079`).
- Fix: define per-component styles from exact website CSS and stop using universal `plain_container` for cards/rows/platforms.

**32. Toast host is a single unbounded status style without website error/queue/timeout behavior.**
- Desktop: `view()` (`view.rs:904-937`) renders one container for `app.status` at bottom-right padding18 with background `c.bg_dark`, border `c.border`, max-width460, radius12, no severity and no timeout (status persists until overwritten/cleared).
- Website: `toast()` creates `#toast-host.toast-host{position:fixed;right:18px;bottom:18px;z-index:260;display:flex;flex-direction:column;gap:8px}` and `.toast{padding:10px 14px;background:var(--bg-darker);border:1px solid var(--border);border-radius:12px;color:var(--text);font-size:13px}`, `.toast-error{border-color:var(--danger)}`, `.toast.out{opacity:0;transform:translateY(6px)}`, auto out after 2.6s (ok)/2.8s (error), removal at 3.2/3.0s (`app.js:3560-3575`, `style.css:1685-1704`).
- Fix: add toast queue/severity/expiry in state and render stacked host with website tokens, error border, transition/removal timing; keep persistent form errors inline at their website locations (see item 114/128/179/etc).

**33. Eyebrow text lacks uppercase/weight/tracking/margin.**
- Desktop: `eyebrow()` (`view.rs:41-46`) returns size9 Bold line-height1.3 with no uppercase transform, no bottom margin/gap, no tracking.
- Website: `.eyebrow{display:block;margin-bottom:3px;color:var(--text-muted);font-size:9px;font-weight:800/500;letter-spacing:1.35px}` and source strings are uppercase (e.g. "СООБЩЕНИЯ") (`style.css:477-484,2505`, `index.html:183`).
- Fix: apply uppercase localized eyebrow text, correct margin/spacing and tracking-equivalent, weight per calm rules; use it in chat header and call overlay.

**34. Control/heading font weights conflict with website calm typography.**
- Desktop: `heading()` forces Bold700, `section_title()` Bold, `profile_badge_pills` Bold, `header_call_button` Bold, `tool_action` Bold, sidebar/server brand text Normal/22px (`view.rs:37-46,353-363,651-658,845-881,2359-2448,1806-1822`).
- Website: calm rules set weight 500 for `.button.primary/.secondary/.server-icon`, `.call-actions button`, `.invite-button`, `.voice-button`, `.reaction-chip`, `.current-user`, `.file-card-actions a`, `.section-title`, `.eyebrow`, `.profile-badge`, `.unread-badge`, `.https-upgrade`, `.sidebar-brand`, `.chat-header h1`, `.file-card-name` (`style.css:2501-2506`), while h2 headings use bold per base rules.
- Fix: define helpers per website role and stop using Bold700 universally; match weight/letter-spacing per selector.

**35. Avatar fallback/truncation differs across components.**
- Desktop: `avatar()` returns `chars().take(12)` even when empty (`view.rs:700-703`), `avatar_for()` substitutes fallback when empty (`:692-698`), `identity_avatar()` hardcodes `"🙂"` (`:705-707`), profile avatar uses `"👤"` (`:1476`).
- Website: message avatar renders raw `m.avatar_emoji || ''` in a span (`app.js:2598`), profile avatar uses `profile.avatar_emoji || '👤'` (`directory.js:112-113`), voice avatar uses `member.avatar_emoji || '👤'` and screen `▣` (`voice-ui.js:224-225`), identity renders raw `account.avatar_emoji` (`app.js:3634-3644`), friend/list avatars render raw stored emoji.
- Fix: align fallback/empty/truncation behavior per component with website JS, preserving full emoji sequences instead of indiscriminate 12-char slicing.

## B. Rail, sidebar, home lists, account shell (36-68)

**36. Server buttons are generic padded chips, so letters are not centered.**
- Desktop: `rail()` calls `chip(app, letter, ..., selected).width(42).height(42)` (`view.rs:1724-1733`); `chip()` uses `padding([8,11])`, font-size13, natural text alignment (`:374-386`).
- Website: `renderServers()` (`app.js:1809-1824`) builds `button.server-icon`; CSS `display:grid;place-items:center;width:42px;height:42px;padding:0;border:1px solid var(--border);background:var(--surface);color:var(--text);font-weight:750/500;border-radius:12px` (`style.css:239-250`).
- Fix: add `server_icon_button()` 42×42 padding0 with centered content container, website font/weight/radius, zero line-box drift; use for server initials and rail actions.

**37. Server initials are not uppercased.**
- Desktop: `let letter: String = server.name.chars().take(2).collect()` (`view.rs:1725`).
- Website: `[...server.name].slice(0, 2).join('').toUpperCase()` (`app.js:1821`).
- Fix: uppercase the first two Unicode code points (`chars().take(2).collect::<String>().to_uppercase()`), preserving extent.

**38. Rail server list has no grouped block separators/padding.**
- Desktop: servers are pushed directly into one rail column with `.spacing(9)` and no wrapper (`view.rs:1710-1734`).
- Website: Home is separate, then `#server-list.server-list`; `.server-list:not(:empty){flex:none;padding:8px 0;border-block:1px solid var(--border)}` separates server icons (`style.css:217-237`, `index.html:91-101`).
- Fix: wrap servers in a container that gets vertical padding 8 and 1px top/bottom divider only when nonempty; match Home→list→actions grouping.

**39. Rail padding/gap geometry differs.**
- Desktop: rail column `.spacing(9)`, container width62, `.padding(9)` (`view.rs:1708-1800`).
- Website: `.server-rail{display:flex;flex-direction:column;align-items:center;gap:8px;padding:12px 6px;background:var(--bg);border-right:1px solid var(--border)}` (`style.css:217-231`), width62 via `.sidebar` grid first column.
- Fix: rail padding 12px vertical/6px horizontal, gap8, align center, width62; ensure 42px buttons center with calculated inset rather than shifted by larger padding.

**40. Rail has full border instead of right edge only.**
- Desktop: rail container `.style(surface(c,c.bg,false))` draws 1px top/bottom/left/right (`view.rs:1795-1800`).
- Website: `.server-rail` only `border-right:1px solid var(--border)` with background `var(--bg)` (`style.css:225-231`).
- Fix: draw only the right-edge border (and keep sidebar outer right edge), no top/bottom/left borders around rail.

**41. Home button icon color/states differ.**
- Desktop: Home uses `icon_button(... svg_bytes!("icon-belka"), 42, Primary when server.is_none() else Plain)` (`view.rs:1710-1721`); icon ink uses `c.ink` for Primary and `c.text` for Plain (`:409-414`), with generic Plain background/hover.
- Website: `#btn-home` is `.server-icon` with `color:var(--accent)` unselected and `#btn-home.selected{color:var(--accent-ink)}`, selected background accent74% mix; SVG 28×28; aria-pressed/selected toggled in `renderServers()` (`style.css:121-123,239-260`, `app.js:1811-1812`).
- Fix: use a dedicated server icon style for Home: unselected accent icon, selected accent-ink on selected server background, 28px SVG, 42×42 centered, correct hover border accent.

**42. Selected server button uses generic selected colors instead of accent fill/ink.**
- Desktop: selected server chip gets `ButtonKind::Selected` = bg_hover fill + mixed accent border (`view.rs:374-386,203-240`).
- Website: `.server-icon.selected{background:color-mix(in srgb,var(--accent) 74%,var(--surface));color:var(--accent-ink)}` (`style.css:257-260`); border stays border color unless hover? base border var border.
- Fix: dedicated server-icon selected style with accent74% surface fill and accent-ink text/glyph, no bg-hover fallback.

**43. Server button hover border/background differ.**
- Desktop: Plain button hover sets border `mix(border,accent,0.30)` and bg `c.bg_hover` (`view.rs:216-220`).
- Website: `button.server-icon:hover{border-color:var(--accent);background:var(--bg-hover)}` and social calm hover overrides background mix accent14% bg-hover/border mix accent30%? (server-icon hover explicit accent at `style.css:252-255`; check cascade: later generic hover rule at `:2462` applies too? `.server-icon:hover` specificity 0,2,1 vs `button:hover` 0,1,1, so server-icon wins border accent, generic hover may set background color-mix(accent14%,bg-hover)? `.server-icon:hover` specificity higher so background var(--bg-hover) wins.) Use explicit server-icon hover border accent/bg-hover.
- Fix: set server action hover border to pure accent and background bg-hover.

**44. Donation/Workshop rail icons are 28px instead of website 23px.**
- Desktop: `icon_button(... size 42 ...)` maps `42 => 28` SVG size for all rail icons (`view.rs:415-420`), so donation_hand and hammer render 28px.
- Website: `button.server-icon svg{width:28px;height:28px}` for Home, but `#btn-donation svg, #btn-workshop svg{width:23px;height:23px}` (`style.css:121,1023`).
- Fix: let server action buttons use explicit icon size 23 for Donation/Workshop while Home stays 28; center both in 42×42 server icon style.

**45. Create-server rail "+" glyph size/style differs.**
- Desktop: create server button uses `container(text("+").size(20))` width/height42 padding0 style `ButtonKind::Plain` (`view.rs:1738-1754`).
- Website: `#btn-new-server` is `button.server-icon.server-action` text `+`, `.server-action{font-size:19px}` in 42×42 grid centered default `.server-icon` style/border/hover (`index.html:93`, `style.css:239-264`).
- Fix: use server action button style 42×42 padding0 centered text size19 (not 20), default surface/border/hover exact, localized title/aria.

**46. Join-by-invitation glyph is not optically centered.**
- Desktop: `glyph_button(app, "↪", ..., 42, Plain)` (`view.rs:1779-1793`); `glyph_button()` puts `text(glyph).size(19).line_height(1.0)` directly in zero-padding button without centered container (`:439-465`), unlike `icon_button` which wraps in centered container.
- Website: `#btn-join-server` is `.server-icon.server-action` text `↪` with `display:grid;place-items:center;line-height:1` and `font-size:19px` (`index.html:100`, `style.css:239-264,2455`).
- Fix: wrap glyph in `container(text(glyph)...).width(Fill).height(Fill).center_x(Fill).center_y(Fill)` (or equivalent centering), keep exact website glyph `↪` no custom join.svg, apply server action style.

**47. Tooltips are nested/duplicated on rail and icon buttons.**
- Desktop: `icon_button()` and `glyph_button()` always return `tooltip(button, ..., tooltip::Position::Top)` (`view.rs:431-435,459-463`); `rail()` then wraps the returned Element again in `tooltip(..., tooltip::Position::Right)` (`:1727-1732,1738-1754,1756-1762,1767-1778,1779-1792`).
- Website: server rail buttons use native `title`/`aria-label` only (one tooltip); no double hover bubble.
- Fix: remove baked-in tooltips from icon_button/glyph_button, add a single tooltip wrapper helper with explicit position, ensure exactly one tooltip per icon/glyph control (Right in rail, Top in composer/chat/call toolbar).

**48. Sidebar outer surface has wrong padding/background/border.**
- Desktop: sidebar container `.width(260).padding(12).style(surface(c,c.surface,false))` (`view.rs:2277-2282`) gives four-sided 1px border, solid surface background, 12px all-around padding around `clean_scrollable(items)` and bottom account box (network/header inside same column).
- Website: `.sidebar{display:grid;grid-template-columns:62px minmax(0,1fr);width:322px;border-right:1px solid var(--border);background:color-mix(in srgb,var(--surface) 88%,transparent);overflow:hidden}`; `.sidebar-content{overflow-y:auto;padding:14px 12px}`; rail is first grid column, sidebar-content second (`style.css:200-215`, `index.html:89-176`).
- Fix: reproduce outer sidebar as left rail + 260px content column, total width322, right-edge border only, translucent surface88% background, content area padding14px 12px; avoid double rail/content borders.

**49. Sidebar brand adds a non-website network badge pill.**
- Desktop: sidebar top row renders `text("Belka").size(22)` + `network_badge(app, network)` (`view.rs:1806-1815`), where `network_badge` is a raised bordered pill containing Clearnet/Yggdrasil text (`:1049-1058`).
- Website: `.sidebar-brand` contains only `<span id="sidebar-title">Belka</span>` (updated to active server name or Belka); no network badge (`index.html:103-105`, `app.js:1825`).
- Fix: remove the network badge pill from the website parity sidebar header; keep network/instance switching in Settings→Connection (native chooser), not as an extra sidebar outline/pill.

**50. Sidebar brand title/typography/structure differs.**
- Desktop: header `text("Belka").size(22)` Normal weight in a column spacing12; when a server is active it separately pushes `text(server.name).size(17)` below (`view.rs:1806-1822`), with no brand padding/color/tracking.
- Website: `.sidebar-brand{display:flex;align-items:center;gap:11px;padding:5px 8px 17px;color:#f4f3ff;font-size:18px;font-weight:750/500;letter-spacing:-.5px;overflow-wrap:anywhere}`; `#sidebar-title` shows `active?.name || 'Belka'` (`style.css:271-281,2506`, `app.js:1825`).
- Fix: render one `.sidebar-brand` with padding [5,8,17,8], 18px weight500/750, color #f4f3ff, letter-spacing approximation, wrap; set text to localized "Belka" or active server name; remove separate duplicate server heading.

**51. Server summary shows channel limits instead of website role/member summary.**
- Desktop: sidebar server panel appends `"Text {n} / {limit} · Voice {n} / {limit}"` after channel rows (`view.rs:1916-1931`); no role/member count line.
- Website: `#server-summary.section-title` displays localized role label (`owner/admin/member/banned`) + ` · {member_count} / 64` (`index.html:142`, `app.js:54,1829`).
- Fix: show localized role + member count / 64 as the website `.section-title` below channel list; move channel count sentence into console Channels tab footer only.

**52. Server action buttons are above channels instead of below the summary.**
- Desktop: wrapping row of `Members`, `Server settings`, `Create invite` appears immediately after server name and before the "Channels" header/list (`view.rs:1822-1856`).
- Website: DOM order in `#server-panel`: `.server-head` (Channels + `+`), `#channel-list`, `#server-summary`, then `#server-members`, `#server-settings`, `#server-invite`, `#server-add-friend` (`index.html:132-152`).
- Fix: render server panel in website order: channels header/list first, summary, then stacked server action buttons; remove duplicate heading row before actions.

**53. Server action controls are inline generic boxes rather than full-width secondary blocks.**
- Desktop: uses `label_action` (13px Medium, padding9×12, Plain surface/border radius12) inside a wrapping row spacing6 (`view.rs:1823-1856`).
- Website: server action buttons have class `secondary`, and `#server-panel .secondary{width:100%;margin-bottom:6px}` (`style.css:266-269`, `index.html:148-151`), using `button.secondary` min-height/padding/border/bg/hover styles (`:171-180`).
- Fix: stack full-width secondary buttons with 6px bottom margin, website padding/height/font/hover, matching DOM order.

**54. Invite-friend server action is missing.**
- Desktop: server actions include only Members, Server settings (conditional), Create invite (if `server.permissions.invite`) (`view.rs:1823-1856`); no Invite friend control.
- Website: `#server-add-friend.secondary.hidden` is visible when server exists and `perms.invite` (`console.js:224-227`), handler `inviteFriend` (`app.js:4283`).
- Fix: add localized "Invite friend" full-width secondary button after Create invite under same `perms.invite` rule, implement website inviteFriend flow and errors with text.rs strings.

**55. Home "+ Group"/"+ DM" buttons use generic action layout instead of `.sidebar-actions`.**
- Desktop: two `label_action` Plain buttons in row spacing7 wrap, font13 Medium padding9×12 (`view.rs:1934-1957`).
- Website: `.sidebar-actions{display:flex;gap:8px;padding:2px 0 13px}` with two `button.secondary` buttons `min-height:37px;padding:8px;font-size:12px` (`style.css:347-357`, `index.html:107-110`).
- Fix: dedicated sidebar-actions row gap8/padding top2 bottom13, secondary buttons min-height37 padding8 font12 weight500, localized "+ Group"/"+ DM" labels, natural widths (no fill or wrap unless narrow).

**56. "All Belka servers" button misses website secondary button margins/typography.**
- Desktop: custom button `Container(text(size13)).center_x(Fill)`, padding `[9,12]`, width Fill, `ButtonKind::Plain` (`view.rs:1959-1963`); no margin top4/bottom12, Normal weight, surface fill/border.
- Website: `button.secondary.public-servers-button` with `.public-servers-button{margin:4px 0 12px;font-family:var(--font-ui);font-size:13px;font-weight:500!important;letter-spacing:.015em}` and secondary colors/hover/min-height (`style.css:171-180,1832,2547-2548`, `index.html:111-113`).
- Fix: use secondary style with margin4/12, font13 weight500, correct padding/min-height/border/bg/hover.

**57. Sidebar section headings lack `.section-title` padding/tracking.**
- Desktop: `section_title()` is uppercase 10px Bold muted line-height1.3 with zero padding (`view.rs:651-658`), placed as direct child of column spacing12.
- Website: `.section-title{padding:17px 9px 7px;color:var(--text-muted);font-size:10px;font-weight:750/500;letter-spacing:1.15px;text-transform:uppercase}` (`style.css:359-366,2505`).
- Fix: give section headings 17px top/9px horizontal/7px bottom padding, uppercase localized text, weight500/tracking approximation, and adjust surrounding column spacing so Groups/Friends/Requests/Invitations/Find friends match website.

**58. Conversation rows omit the 30×30 `.avatar` box.**
- Desktop: conversation content uses raw `text("#"/"@")` size13 muted next to name in one row (`view.rs:1972-1982`), no avatar cell.
- Website: each `.list-item` has `<span class="avatar">#|@</span>` with `.list-item .avatar{display:grid;place-items:center;flex:none;width:30px;height:30px;border:1px solid var(--border);border-radius:12px;background:var(--bg);font-size:12px}` (`app.js:2036-2042`, `style.css:399-409`).
- Fix: render 30×30 centered bordered rounded12 bg `var(--bg)` avatar cell carrying #/@ at 12px before label.

**59. Conversation rows are filled bordered buttons instead of transparent `.list-item` rows.**
- Desktop: row button `.padding([8,10]).width(Fill).style(button_style(Plain))` (`view.rs:1987-1998`), so every row has surface fill, visible 1px border, radius12, no vertical margins/hover color behavior.
- Website: `.list-item{display:flex;align-items:center;cursor:pointer;min-height:43px;gap:10px;margin:2px 0;padding:6px 9px;border:1px solid transparent;border-radius:14px;color:var(--text-muted);font-size:13px}`, hover border var border + bg-hover + text color text (`style.css:372-391`).
- Fix: implement list-item row style with transparent default fill/border, min-height43, gap10, margin2px vertical, padding6/9, radius14, hover border/bg/text; apply active state per item 60.

**60. Active conversation uses generic Selected colors instead of website `.list-item.active`.**
- Desktop: selected row uses `ButtonKind::Selected` = bg_hover + accent-mix border; unselected uses surface fill (`view.rs:1991-1998,203-240`).
- Website: `.list-item.active{border-color:color-mix(in srgb,var(--accent) 45%,var(--border));background:var(--bg-hover);color:var(--text)}` while inactive background is transparent (`style.css:387-397`).
- Fix: default transparent row, active bg_hover + accent45% border + text color; keep hover behavior distinct on inactive rows.

**61. Unread badge geometry/typography is too small and has no min box.**
- Desktop: `unread_pill()` text size10, padding `[1,6]`, radius9 (0 square), no min-width/height, bg c.button, ink c.ink (`view.rs:803-826`).
- Website: `.unread-badge{margin-left:auto;min-width:20px;height:20px;padding:0 6px;border-radius:10px;background:var(--accent);color:var(--accent-ink);font-size:11px;font-weight:700;display:inline-flex;align-items:center;justify-content:center}` (`style.css:2407`).
- Fix: min-width20/height20, horizontal padding6, centered content, font11 weight700, radius10/0 square, accent/ink colors, right-aligned, 99+ cap.

**62. Friend rows include an extra chat icon button not on website.**
- Desktop: friend row pushes `icon_button(svg_bytes!("chat"), "Direct message", Some(Ui::Run(Action::Dm(...))), 30, Plain)` (`view.rs:2028-2053`).
- Website: `loadFriends()` (`app.js:2092-2109`) row contains avatar, profile-link label, presence dot, actions with only `button.btn-decline` "×" title Delete; no chat/DM icon.
- Fix: remove chat icon from friend rows; retain row-click DM and label profile link/remove button semantics per website.

**63. Friend row background does not start a DM when clicked.**
- Desktop: row is non-interactive `row![...]`; DM starts only from extra chat icon or Operations button, while avatar/name open profile (`view.rs:2012-2053`).
- Website: `item.onclick = () => startDm(f.username)` on the `.list-item` row (`app.js:2103`); label profile link stops event propagation to open profile, remove button stops propagation to remove friend (`:2099-2107`).
- Fix: make row click start DM, preserve label/avatar profile action without triggering DM, remove button stops propagation, ensure hover style.

**64. Friend avatar container/remove button sizes and borders differ.**
- Desktop: avatar is a button wrapping text size16 in 30×30 generic Plain style (`view.rs:2012-2023`); remove uses `glyph_button(...27, Plain)` with fixed glyph text size19 and border c.border (`:439-465,2042-2049`).
- Website: `.list-item .avatar` is non-button styled 30×30 border1 var border radius12 bg var(--bg) font-size12; `.list-item .actions button` is 27×27 padding `0 0 2px 0` border1 `rgba(255,255,255,.07)` text font15 Helvetica/Arial centered, `.btn-decline` bg surface/text (`style.css:399-440`).
- Fix: avatar 30×30 visual container font12 border/radius/bg; remove button 27×27, border rgba white .07, surface bg/text, 15px centered × with 2px bottom optical padding.

**65. Friend request rows lack avatars/list-item and use text action buttons instead of ✓/✗.**
- Desktop: plain `text(request.display_name).size(13)` followed by `action("Accept",Primary)` + `action("Decline",Plain)` (`view.rs:2059-2080`).
- Website: `loadRequests()` (`app.js:2129-2145`) list-item rows with 30×30 avatar emoji, profile-link label, `.actions` two 27×27 buttons: `btn-accept` text `✓` (accent74% bg/ink), `btn-decline` text `✗` (surface bg/text), titles Accept/Decline.
- Fix: build list-item rows with avatar, profile link label, ✓/✗ 27×27 buttons with exact styles/titles, and call accept/decline handlers reloading requests/friends as website does.

**66. Group invitation rows use concatenated names and text buttons instead of localized sentence/✓✗ controls.**
- Desktop: `text(format!("{} {}", request.display_name, request.inviter_name)).size(13)` then Accept/Decline text action buttons (`view.rs:2085-2105`).
- Website: `loadRoomInvites()` (`app.js:2149-2187`) uses localized sentence `{inviter} invited you to "{room}"` in `.label` of `.list-item` plus 27×27 ✓/✗ buttons; accept reloads room invites and conversations.
- Fix: add localized templates (EN/RU/ZH/HI) with `{inviter}`/`{room}` placeholders, render list-item label sentence with ✓/✗ accept/decline buttons, reload lists after actions.

**67. Search has an extra Search button and does not run debounced live search.**
- Desktop: renders input with `.on_submit(Ui::Search)` plus separate `action("Search", Ui::Search, Plain)` (`view.rs:2107-2110`); typing only updates `app.search`, search runs on submit/button (`state.rs`).
- Website: `.search-box` input (padding9×11, min-height38, font12, margins) listens to `input` with 300ms debounce calling `searchUsers(query)` (`app.js:4334-4340`); no Search button; empty query clears results (`:2194-2197`).
- Fix: remove Search button, debounce live search 300ms from field updates with stale query guard, clear results/loading for empty query, apply website search-box/input styles/focus/placeholder.

**68. Search results use chip + DM/Add friend text buttons instead of avatar/list-item/+ control.**
- Desktop: shows `chip(profile.display_name, selected:false)` then row of `action("Direct message")` and `action("Add friend")` (`view.rs:2111-2137`); no avatar, no list-item, no empty-results message.
- Website: `searchUsers()` (`app.js:2191-2224`) creates `div.list-item` with 30px avatar emoji, `.label` profile link, `.actions` single 27×27 `.btn-accept` text `+` title "Add friend"; empty results show `<div class="placeholder" style="padding:8px">No one found</div>` (`:2205-2207`); no DM button.
- Fix: render list-item avatar/profile link/single 27×27 `+` accept button; remove chip box and Direct message action; show localized no-results placeholder; re-run search after sending request and surface error alert/status.

## C. Server sidebar and Server Console (69-92)

**69. Selecting a server does not open its first text channel.**
- Desktop: `Ui::Server(id)` (`state.rs:1414-1424`) clears channels/roles/chat and only starts `load_channels` + `load_roles`; `Ui::Channels` handler (`:1425-1429`) just stores channels; no active conversation is selected automatically.
- Website: `selectServer()` calls `BelkaConsole.openServer(server)` (`app.js:1841-1851`); `openServer()` loads channels then opens first non-voice channel via `openConversation(first.id, "# "+first.name, "server")`, or opens server empty scene `openConversation(null, server.name, "server")` when none (`console.js:257-272`).
- Fix: after loading channels for a newly selected server, auto-select first text channel with `# {name}` title (or set empty server conversation), cancel stale loads by generation/server id, and clear previous selection.

**70. Channel rows use generic chips instead of website `.channel` styling.**
- Desktop: each channel is `chip(app, label_text, event, current).width(Length::Fill)` (`view.rs:1876-1903`), inheriting button Plain/Selected surface fill, visible border, padding `[8,11]`, font13, aligned left, no icon/name flex structure.
- Website: `.channel{display:flex;align-items:center;gap:8px;width:100%;padding:7px 10px;border:1px solid transparent;background:transparent;color:var(--text-muted);font-size:14px;text-align:left}`, hover background bg-hover + text color text, `.channel.active{background:rgba(255,255,255,.07);border-color:var(--border);color:var(--text)}`, `.channel-icon{width:1.1em;flex:none;text-align:center;font-size:13px;opacity:.75}`, `.channel-name{ellipsis nowrap}` (`style.css:1920-1958`).
- Fix: dedicated channel row container with icon span + ellipsized name, transparent default border/bg, padding7/10 gap8 font14 muted, hover/active website colors, no chip padding/fill.

**71. Voice channel icon/count logic and format differ.**
- Desktop: icon chosen by `channel.voice_members.is_empty()` (🔈/🔊), and if nonempty `label_text.push_str(" · N")` into the channel name (`view.rs:1883-1895`); no capacity.
- Website: icon is `current ? '🔊' : '🔈'` based on active voice view (`console.js:118`), and `.voice-count` span appended showing `${people.length}/${rtcConfig.voiceCapacity || 8}` with margin-left:auto/font11 muted (`console.js:143-144`, `style.css:1171`).
- Fix: choose voice icon by current joined/viewed voice channel state, render count as separate right-aligned `${count}/${capacity||8}` span, keep channel name clean and ellipsized.

**72. Voice channel participant rows are missing entirely.**
- Desktop: sidebar voice channel row shows only icon/name/count; `channel.voice_members` is never rendered (`view.rs:1876-1915`).
- Website: `renderChannels()` wraps voice channel button in `.voice-channel-entry` and for each member renders `.voice-person` with `.voice-avatar` (speaking class), profile link name, mute indicator icon, plus admin mute mini button when `permissions.kick`; context menu on others opens participant menu (`console.js:145-170`, `style.css:1172-1174`).
- Fix: render participant rows indented under each voice channel using `channel.voice_members`: avatar/emoji box with speaking state, clickable profile link, mute/deafen/admin-mute icons, right-click participant menu for non-self, and localized mute/unmute mini button gated by `permissions.kick`; match website row spacing/font/ellipsis.

**73. Sidebar channel "+" button style/size differs from website `.mini`.**
- Desktop: uses `icon_button(svg add, "New channel", ..., 30, Plain)` (`view.rs:1859-1870`): 30×30 rounded12 surface fill+border box with 18px SVG icon.
- Website: `#channel-new.mini` is a text/button `.mini{padding:4px 9px;border:1px solid var(--border);background:transparent;color:var(--text-muted);font-size:12px;line-height:1.4}` with title "Create text channel", hidden unless `perms.manage_channels` (`index.html:138-140`, `style.css:1961-1975`, `console.js:228-232`).
- Fix: render transparent mini button with `+` text size12, padding4/9, border border, muted text, hover bg-hover/text, visibility by manage_channels; trigger website `quickAddChannel` prompt.

**74. Channel right-click lacks permission toast and name/type-aware confirmation copy.**
- Desktop: context menu handler only attached when `can_delete`; right-click does nothing for unprivileged users; privileged uses generic `Ui::Confirm(Action::DeleteChannel)` → "Delete this channel?"/"Delete" with no channel name/kind (`view.rs:1904-1914`, `:4302-4303`).
- Website: channel `oncontextmenu` always prevents native menu; without permission shows toast "Only server owner or administrator can delete channels"; otherwise opens title=channel name, body localized "Delete {text|voice} channel permanently? Messages and all information will be deleted from server for all participants.", danger action "Delete {kind}" (`console.js:131-141`, `app.js:1992-2004`).
- Fix: attach context handler for all channels, show localized permission toast when not allowed, use title channel name and kind-specific localized body/action with danger/cancel order, close/reset active channel state on success.

**75. Server Console title, size, and close action bar differ.**
- Desktop: builds title inside column as `text(format!("{}: {}", t.get("Server"), server.name)).size(19)` (`view.rs:5748-5754`), with Close button as plain action at bottom-left inside body.
- Website: `BelkaUI.modal({title: 'Сервер «'+server.name+'»', body: console, actions:[{label:'Закрыть', value:null, kind:'primary'}]})` (`console.js:330-334`); modal uses `.ui-title` 16px, `.ui-body` margin-bottom14, `.ui-actions` right-aligned gap14 margin-top22, primary Close button.
- Fix: use standard modal title template `Server "{name}"` (localized quotes via text.rs), body `.console` wrapper, bottom-right `.ui-actions` with `.ui-button.primary` Close per website.

**76. Server Console tabs lack website border-bottom/tab geometry/active colors.**
- Desktop: tabs row spacing6 uses `label_action` buttons 13px Medium padding9×12 Plain/Selected (`view.rs:5444-5468`); no bottom divider/padding bottom8.
- Website: `.console-tabs{display:flex;gap:4px;padding-bottom:8px;border-bottom:1px solid var(--border)}`, `.console-tab{padding:7px 12px;border:1px solid transparent;background:transparent;color:var(--text-muted);font-size:13px}`, hover bg-hover/text, `.console-tab.active{background:var(--accent);border-color:transparent;color:var(--accent-ink)}` (`style.css:2007-2032`, `console.js:286-301`).
- Fix: dedicated console-tab style: gap4 row, 1px bottom divider container padding-bottom8, transparent default border/bg, padding7×12 font13 muted, hover bg-hover/text, active accent bg + accent-ink; labels localized through text.rs.

**77. Server Overview includes an extra "Danger zone" heading and wrong field layout/save/delete styling.**
- Desktop: Overview renders `label("Server name")`, separate `input()`, primary save label_action, then container with "Danger zone" heading + delete server button (`view.rs:5477-5500`).
- Website: `drawOverview()` (`console.js:338-377`) body `.console-form` starts with `<label class="ui-label">Server name<input class="ui-input" minlength=2 maxlength=48 required></label>`, primary button "Save name", inline status, and if owner a danger button "Delete server" directly (no Danger zone heading); delete confirm text includes `Delete "{name}" and its history?`.
- Fix: remove Danger zone heading, wrap label/input in website console-field/label style (label text above input, input `.ui-input` padding10×12 bg bg border1 border radius12 font15 with 2–48 limit), primary/danger buttons with website styles, confirm copy with server name, reload servers/status on save/delete.

**78. Console Members/Roles/Channels rows use wrong card padding/radius/background/list gaps.**
- Desktop: rows use `container(...).padding(7).width(Fill).style(plain_container(c,c.bg))` (`view.rs:5584-5589,5642-5654,5693-5698`): padding7, radius12, background c.bg, border c.border; pane column has no spacing/gap; no list gap6 or max-height.
- Website: `.console-pane{display:flex;flex-direction:column;gap:10px;min-height:120px}`, `.console-list{display:flex;flex-direction:column;gap:6px;margin:0;padding:0;max-height:46vh;overflow-y:auto}`, `.console-row{padding:8px 10px;border:1px solid var(--border);border-radius:14px;background:rgba(255,255,255,.02)}` (`style.css:1994-2061`).
- Fix: wrap tab content in `.console-pane`-equivalent gap10/min-height120 and lists with gap6/max-height~46vh hidden scrollbar, row cards padding8×10 radius14 border var border background rgba white .02.

**79. Member role assignment uses a chip pile instead of website `<select class="role-select">`.**
- Desktop: for `my_perms.manage_roles && !locked && !banned`, renders `chip("No role", ...)` plus one `chip(role.name, ...)` per eligible role inline under member header (`view.rs:5533-5552`).
- Website: renders `<select class="role-select">` max-width190 padding6×8 border1 border background var(--bg-dark) color text font12, aria-label `Role {name}`, options "No role" + eligible roles, selected member.role_id; on change disables select, POST role, toasts `{name}: role updated`, awaits loadServers + drawMembers; error writes status and re-enables select (`console.js:421-460`, `style.css:2109-2116`).
- Fix: use pick_list/custom select styled like `.role-select` with eligible options/selected role, busy disabled state, success toast/reload servers+members, error status/revert.

**80. Member moderation/action controls are generic padded buttons with generic confirm text.**
- Desktop: uses `label_action` Plain/Danger 13px Medium padding9×12 for kick/ban/unban and Edit/Delete role (`view.rs:5559-5582,5628-5640`); confirm strings are generic "Kick this member from the server?" etc without username (`:4335-4337`).
- Website: `.mini` buttons padding4×9 border1 var border background transparent color muted font12 line-height1.4, hover bg-hover/text; `moderate()` confirm text `"${label}: ${member.display_name||member.username}?"` danger; disables button during request, awaits loadServers/drawMembers, error in `console-status`; `mini.danger` variant has danger text/border tint (`style.css:1961-1989`, `console.js:462-492`).
- Fix: add mini button style (normal/danger), right-aligned actions row wrapping responsive, confirm copy includes action label + member name, busy disable, keep pane open/reload on success, inline error status on failure.

**81. Roles list owner tag/role-color dot/granted permissions formatting differ.**
- Desktop: owner shown with `pill("Owner")` (soft bg, border, radius12), role dot is 10×10 radius5 without inner border, granted summary text size10 c.muted not lowercased (`view.rs:5597-5646`); no `.console-row-actions` right-side layout.
- Website: `.role-dot{width:10px;height:10px;border:1px solid rgba(255,255,255,.18);background:transparent}` filled role color or text-muted; owner tag `.member-tag{padding:1px 6px;border:1px solid var(--border);color:var(--text-muted);font-size:11px}`; `.role-perms` flex-basis100 color muted font11, granted localized titles `.map(...).toLowerCase().join(' · ')`; actions right side; footer `.console-footer` flex justify-between (`console.js:512-523`, `style.css:2086-2105`).
- Fix: match role dot inner border/color fallback, member-tag plain bordered transparent tag, lowercased localized permission summary 11px muted wrapping, right-side mini Edit/Delete buttons, footer layout.

**82. Roles footer "+ New role" uses primary button/inline row instead of secondary footer button.**
- Desktop: can_edit pushes `label_action("+ New role", Ui::OpenRoleEditor(None), ButtonKind::Primary)` directly into pane with no `.console-footer` layout (`view.rs:5656-5668`); else pushes plain text size11.
- Website: `.console-footer` flex wrap align center justify-between gap10 contains `<button class="secondary">+ New role</button>` if canEdit else `<p class="console-hint">Only someone with "Manage roles" can change role permissions.</p>` (`console.js:548-556`, `style.css:2118-2143`).
- Fix: render a console-footer row with secondary "+ New role" button (website padding/colors/weight) or console-hint 12px muted line-height1.45 in the else case.

**83. Channels tab count sentence/footer structure differs.**
- Desktop: after channel rows pushes `text(format!("{} {text_count} / {}, {} {voice_count} / {}.", ...))` size11 muted as plain body text (`view.rs:5700-5712`).
- Website: counts live in `.console-footer` as `.console-hint` `Text {text} of {textLimit}, voice {voice} of {voiceLimit}.` font12 muted line-height1.45, with add-channel form in same footer if canEdit (`console.js:674-677,713-718`, `style.css:2118-2143`).
- Fix: build console-footer container with localized count sentence using `.console-hint` styling and place channel creation form inside footer below/alongside, not as loose text.

**84. Channels tab add form is stacked labels/chips/primary while website uses inline input + select + secondary button.**
- Desktop: renders `label("New channel")`, `input(...)`, row of `chip("Text"/"Voice")` plus `label_action("Create", ..., Primary)` (`view.rs:5713-5745`).
- Website: `form.channel-form{display:flex;flex:1 1 260px;align-items:center;gap:8px}` with `input.ui-input` placeholder "Channel name" maxlength32, `<select class="role-select">` options Text/Voice, `button.secondary` "Create" submit; on submit disables add, POSTs `{name,kind}`, reloads channels/tab, error status + re-enable (`console.js:720-757`, `style.css:2222-2233`).
- Fix: inline form row with input (fill/maxlength32), role-select pick_list Text/Voice, secondary Create button, busy disabled state, reload channels/tab on success and inline error on failure.

**85. Channels tab kind tags use soft pill instead of website `.member-tag`.**
- Desktop: channel row uses `pill(app, t.get(voice?"Voice":"Text"))` (`view.rs:5676-5682`), where `pill` gives soft fill, border c.border, radius c.radius(12), text 11.
- Website: channel row renders `<span class="member-tag">{voice?'голосовой':'текстовый'}</span>` with `.member-tag{padding:1px 6px;border:1px solid var(--border);color:var(--text-muted);font-size:11px}` transparent background, no extra radius override (button/global? span radius default 0; if theme perhaps none), plus `.channel-icon` and `.member-name` inside `.member-who` (`console.js:682-688`, `style.css:2086-2092`).
- Fix: use transparent bordered `member-tag` styling 1px 6px font11 muted (respect square/global), place icon/name/tag in `.member-who` flex row with gap8/flex-wrap, not soft pill.

**86. Console loading/error states do not replace/show inline pane status.**
- Desktop: Members/Roles only show `label(app,"Loading…")` if arrays empty (`view.rs:5503-5505,5594-5595`); Channels always shows empty/no channels or stale rows while loading; fetch/action errors go to global status toast (`state.rs`), pane keeps stale content; no `.console-status` element.
- Website: `draw()` replaces pane content with `statusLine('Loading…')` on every tab switch, catches/renders `p.console-status.error` with error message on fetch failure; action errors write to `.console-status` line at bottom (`console.js:316-327,452-479,536-543,656-660,703-707,750-754`; `style.css:2118-2135`).
- Fix: add per-tab pending/error/loaded state; show pane-level localized Loading status while fetching, replace/show danger error text on failure, render `.console-status` line (12px danger, hidden when empty) for action errors, keep pane/dialog open and workspace statuses separate.

**87. Role editor title/body/actions layout differs from website modal form.**
- Desktop: `Dialog::RoleEditor` renders `text(title).size(19)` where title `Role: {name}` or `New role`, column spacing9, Cancel/Save row at bottom left, no `.role-form` wrapper/scroll max-height (`view.rs:5757-5795`).
- Website: `editRole()` opens modal title `Role "{role.name}"` or `New role` (`.ui-title`16), body `form.role-form{display:flex;flex-direction:column;gap:10px;max-height:58vh;overflow-y:auto;padding-right:2px}`, actions Cancel (default) + Save (primary) right-aligned `.ui-actions` (`console.js:563-661`, `style.css:2213-2220`).
- Fix: standard modal title template localized with quotes, scrollable role-form gap10 max-height~58vh hidden scrollbar, right-aligned Cancel/Save actions with website button styles.

**88. Role editor color field lacks website color picker row/sync.**
- Desktop: Role editor shows a single text `input(... "#99aab5 or empty", Field::RoleColor)` (`view.rs:5768-5769`).
- Website: `.color-row{display:flex;align-items:center;gap:8px}` contains native `<input type="color">` (38×30, border1 var border bg bg-dark, default `#99aab5` or valid role color) synced bidirectionally with text `.ui-input` maxLength7 placeholder `#99aab5 or empty`; color input updates text, valid hex text updates swatch (`console.js:579-599`, `style.css:2199-2211`).
- Fix: render a color swatch/picker control beside hex text input, keep values synchronized and preserve empty-color support; style 38×30 bordered bg-dark color input, 7-char limit.

**89. Role editor rank field is plain text without website number constraints.**
- Desktop: rank shown as text input placeholder `"0–99"` (`view.rs:5770-5771`) and parsed in state with unwrap_or(0).clamp(0,99) (`state.rs:3694-3699`).
- Website: `<input class="ui-input" type="number" min="0" max="99" value="{role.rank ?? 1}">` under label `Rank (higher means higher role)` (`console.js:601-610`).
- Fix: use numeric input/stepper semantics with default rank 1 for new roles, visible 0–99 bounds/validation, label exact localized text, reject invalid/NaN and show localized status rather than silently defaulting.

**90. Role editor permissions use one-line check labels instead of fieldset 2-column grid with title/hint hierarchy.**
- Desktop: iterates `permission_keys()` rendering `check_with(app, format!("{} — {}", title, hint), ...)` (`view.rs:5778-5786`) in a single vertical list; checkbox style is iced size17 no fieldset box.
- Website: `fieldset.permission-box{border:1px solid var(--border);display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:8px 14px;margin:0;padding:12px}` with `legend.ui-label` "Permissions"; each `.permission` label flex align-start gap8 font12 checkbox + `.permission-text` column gap1 with `<strong>` title and `<small>` hint (muted11 line-height1.35); responsive 1 column under 640px (`console.js:612-627`, `style.css:2164-2197,2235-2238`).
- Fix: render fieldset-style bordered padded 2-column grid (single column on narrow windows), legend/heading, each row checkbox + stacked bold title and muted 11px hint, preserving locked/disabled states and website checkbox style.

**91. Switching console tabs uses cached data instead of re-fetching like website.**
- Desktop: `Ui::ConsoleTab(tab)` only mutates `*current = tab` in dialog stack (`state.rs:2006-2008`); roles/members/channels are not reloaded on tab selection (only fetched once in `open_dialog` `state.rs:2364-2381`), so other-admin changes remain stale.
- Website: each `.console-tab` click calls `select(id)` → `draw()`, which re-fetches members/roles/channels for the chosen tab (`console.js:294-327`).
- Fix: on tab change dispatch appropriate refresh task(s) (roles → load_roles + console_members; members → load_console_members + roles; channels → load_channels), maintain loading/error flags, generation guards, and keep dialog open tab synced.

**92. Console header/body spacing and Close button styling are flat column instead of `.console` wrapper + primary action.**
- Desktop: final console column uses `.spacing(10)` containing title, tabs, scrollable pane padded top4, and `action("Close", Plain)` (`view.rs:5748-5755`); no `.console` class gap12; Close is default surface button left aligned.
- Website: `.console{display:flex;flex-direction:column;gap:12px;min-width:0}` (`style.css:1994-1999`); modal actions Close is `kind:'primary'` in `.ui-actions` bottom-right (`.ui-button.primary` accent background/ink, padding9×15) (`console.js:330-334`, `style.css:1612-1623,1674-1678`).
- Fix: wrap body in gap12 console column, use standard modal title/actions helper with right-aligned primary Close button, remove stray bottom4 pane padding unless website requires (site pane uses gap10/min-height120), ensure outer dialog width720.

## D. Chat header, messages, composer, attachments, voice messages (93-124)

**93. Chat header container has full outline and no 78px min-height.**
- Desktop: header `container(...).padding([13,26]).width(Fill).style(surface(c,c.surface,false))` (`view.rs:2565-2586`) draws top/left/right/bottom borders and no min-height78, relying on content height.
- Website: `.chat-header{min-height:78px;display:flex;align-items:center;gap:14px;padding:13px 26px;border-bottom:1px solid var(--border);background:var(--surface)}` (`style.css:462-470`).
- Fix: dedicated chat-header style with only bottom border, surface bg, min-height78 (fixed/container height centered), padding13×26, row gap14/align center.

**94. Chat title lacks website ellipsis/nowrap and eyebrow uppercase/margin.**
- Desktop: `heading(title.clone()).size(17).color(#f3f2fa)` has no truncation/nowrap (`view.rs:2568-2573`); eyebrow call `eyebrow(t.get("Messages")).color(c.muted)` no uppercase/margin-bottom3; subtitle wraps freely with `Wrapping::WordOrGlyph` at size11.
- Website: `.eyebrow{display:block;margin-bottom:3px;...}`; `.chat-header h1{overflow:hidden;color:#f3f2fa;font-size:17px;font-weight:700/500;letter-spacing:-.25px;text-overflow:ellipsis;white-space:nowrap}`; `#chat-subtitle{margin-top:3px;color:#86868c;font-size:11px}` (`style.css:477-500`).
- Fix: uppercase localized eyebrow with 3px bottom margin; truncate title with nowrap/ellipsis/clip and correct weight/color/spacing; subtitle top margin3 color #86868c size11 and allow wrap only as website; match heading/subtitle spacing.

**95. Header call-button icon size and label/hover typography differ.**
- Desktop: `header_call_button()` renders `icon(svg_bytes!("phone"), 18, ...)`, label size11 Bold line-height1.2 (`view.rs:2407-2424`), hover fill `mix(bg_color,text_color,0.14)` (`:2426-2432`).
- Website: `.call-icon{width:15px;height:15px;flex:none}`, `.call-label{line-height:1}`, `.call-button{...gap:7px;padding:7px 11px;border:1px solid rgba(66,211,146,.22);background:rgba(66,211,146,.1);color:#8be5ba;font-size:11px;font-weight:750/500;white-space:nowrap}`, hover `background:rgba(66,211,146,.18)`, calling red tint (`style.css:529-551,1516-1523`).
- Fix: icon 15px, label size11 weight500/calm line-height1, hover green/red rgba increase (not mix white), correct calling/disabled/padding/gap semantics; labels localized.

**96. Header Members tool uses Selected filled style when roster open.**
- Desktop: `tool_action(app, "Members", Some(Ui::Roster), if app.show_roster {Selected} else {Plain})` (`view.rs:2511-2521`), adding surface/border accent highlight when roster visible.
- Website: `#btn-server-roster` is an `.invite-button` with `aria-controls`/`aria-expanded`; CSS has no selected/expanded visual rule, it stays default invite-button styling (`index.html:189`, `style.css:647-661`, `directory.js:372-389`).
- Fix: keep Members button visual state identical whether roster is open or closed (default invite-button style), expose expanded semantic/tooltip only; do not switch to selected button colors.

**97. Header contains an extra Leave voice button instead of website quick-leave placement.**
- Desktop: chat tools pushes `tool_action("Leave voice", Some(Ui::Hangup), Plain)` whenever active group call room matches current conversation (`view.rs:2552-2563`).
- Website: chat header has `#voice-quick-leave.invite-button.hidden` only when in voice, viewing a different view than voice room and `callState==='idle'` (`app.js:1033,3485`); active call/voice room leave control lives in voice toolbar `#voice-leave` (aria label dynamic Leave group call/End call/Leave voice channel) (`index.html:205,244-246`, `app.js:1022-1032`).
- Fix: remove extra header Leave voice action; place primary leave action in voice toolbar with dynamic localized label/tooltip; show quick-leave only in background-voice state matching website condition.

**98. Call/voice status lines expose technical transport wording and differ from website strings/states.**
- Desktop: `call_status_text()` returns `"Reconnecting to voice…"`, `"WebRTC audio + WebSocket relay"`, `"WebRTC audio"`, `"WebSocket relay"` (`view.rs:2292-2327`); `voice_status_text()` returns `"WebRTC audio · In voice · N"` etc (`:2329-2357`), shown in header tools.
- Website: `renderCallUi()` sets call-status only Calling…/Incoming call…/idle temporary notice/empty; `renderVoiceUi()` sets voice-status: requesting mic access, Voice off, Reconnecting to voice…, BelkaMedia status, Media isn't connecting…, Connecting audio and video…, or `In voice · N` with `.connected` green class; no transport names shown (`app.js:707-737,1022-1068`, `style.css:663-671`).
- Fix: replace technical transport text with localized website states/copy, green class only when connected/In voice, hide empty status without leftover spacing, temporary notices 3s; keep diagnostics out of visible header UI.

**99. Group-call preview is a simple banner row instead of website video-panel preview.**
- Desktop: `group_call_preview()` renders bordered surface row with phone icon, column "Group call in progress"/hint, spacer, primary Join call button (`view.rs:2788-2816`), inserted above messages.
- Website: when idle group conversation has available group call, `#video-panel.voice-preview` shows a `.video-panel.voice-dm.voice-preview` (bg bg, padding14, flex column) with participant avatar tiles from `available.members`, toolbar hidden, centered bottom `#voice-join-group` primary button "Connect" (`voice-ui.js:269-377`, `index.html:209-251`, `style.css:941-967,1084-1086`).
- Fix: render website preview video-panel with wrapped centered participant tiles/avatars (from available-call members), voice-dm height constraints/bottom border, hidden toolbar, centered bottom join button disabled when socket disconnected; localize button text/tooltip.

**100. Messages container horizontal padding is fixed 40px instead of responsive website clamp.**
- Desktop: chat wraps messages in `clean_scrollable(container(messages).padding([24,40]))` (`view.rs:2773-2776`) — fixed 40px horizontal padding.
- Website: `.messages{padding:24px clamp(16px,4vw,56px);gap:10px;...}` (`style.css:707-718`), so horizontal inset varies with viewport width.
- Fix: compute/apply responsive horizontal padding equivalent to `clamp(16px, 4vw, 56px)` for message container (or use layout percentage/padding strategy) while preserving vertical padding24 and hidden scrollbar scrolling; match at min 880 and 1200 widths.

**101. Message content is not constrained to 76% of chat width.**
- Desktop: `bubble()` gives `msg_body = container(body).width(Fill).max_width(720)` (`view.rs:3125-3132`) and row avatar + fill + spacer (`:3167-3174`); no 76% chat-width cap, so wide windows let bubbles/rows stretch far past website layout.
- Website: `.message{max-width:min(76%,720px)}` (`style.css:732-739`) caps every message row including avatar/meta to the smaller of 76% of message area or 720px.
- Fix: constrain each message row/bubble block to `min(76% of message container width, 720px)`, preserving left/right alignment for other/own messages and wrapping; ensure long words wrap inside bubble.

**102. Message grouping uses minute buckets and no negative grouped margin.**
- Desktop: grouping requires same `created_at.div_euclid(60)` minute (`view.rs:2622-2634`), and grouped messages use normal column spacing `gap` with spacing 10/12 (`:2600-2636`).
- Website: `applyMessageAuthorGrouping()` (`app.js:3003-3016`) groups consecutive messages by same positive userId with no reply regardless of minute; `.message.grouped{margin-top:-6px}` tightens spacing, hides avatar via visibility hidden and removes author link (`style.css:2403-2404,2438-2439`).
- Fix: remove minute condition, group by consecutive same author + no reply as website, hide avatar/author for grouped rows, and apply negative ~6px spacing adjustment between grouped row instead of normal gap.

**103. Message avatar is a clickable profile button instead of static avatar span.**
- Desktop: message avatar is a `button` calling `Ui::Profile(user_id, Chat)` with hover bg change (`view.rs:3134-3165`), while author name is also a profile button (`:2903-2922`).
- Website: `messageElement()` (`app.js:2597-2600`) renders `<span class="message-avatar">` only, non-interactive; only the author `BelkaDirectory.link` is a profile trigger (`:2629-2630`), hover underline.
- Fix: remove button/click/hover behavior from message avatar; render static container 32×32 bordered rounded11 bg `var(--surface)` font13 centered emoji, hiding via visibility-preserving spacer for grouped messages.

**104. Message author profile link hover/typography differs.**
- Desktop: author button uses size11 Normal muted/role color, transparent style whose only hover change is text color `mix(name_color, white, 0.25)` (`view.rs:2903-2922`).
- Website: `.profile-link{display:inline-flex;align-items:center;gap:5px;padding:0;border:0;background:transparent;color:inherit;text-align:left}` and `:hover{text-decoration:underline}`; `.msg-body>.profile-link{font-size:11px;font-weight:400;color:var(--text-muted);padding:0;background:none;border:0;line-height:1.4}` (`style.css:1263-1273,2441`).
- Fix: keep profile click and role-color validation, match font/padding/transparent styles/line-height and use underline hover (closest iced decoration/underline if supported) rather than color mix; align author above bubble with minimal gap.

**105. Reply quote is inside message body with wrong geometry/border/ellipsis.**
- Desktop: reply is pushed into `body` column after author and before bubble (`view.rs:2926-2943`), rendered as `"↪ author: text"` button size11 padding `[1,3]`, no left border/nowrap/ellipsis, wrapped text.
- Website: quote `div.message-reply` inserted before `.message-row` (outside avatar/bubble flex row), `margin:0 0 5px;padding:4px 8px;border-left:2px solid var(--accent);color:var(--muted);font-size:.88em;white-space:nowrap;overflow:hidden;text-overflow:ellipsis`, clickable `[data-reply-to]:hover{color:var(--text);background:var(--bg-hover)}` (`app.js:2609-2627`, `style.css:797-808`).
- Fix: render quote outside row above avatar/bubble with 2px accent left edge, 4×8 padding, bottom margin5, muted 88% font, single-line ellipsis/nowrap, hover bg/text; click jumps to original message; align with own/other message sides like website.

**106. Own bubble colors differ and bubble layout is column instead of wrap flex.**
- Desktop: `bubble_card` uses `background = c.raised` for own messages (c.surface for others) and border always `rgba(1,1,1,0.055)` (`view.rs:2882-2888,3098-3109`), so own bubble border has no accent mix; bubble content is a `column` spacing7 (`:2890,2945`).
- Website: `.bubble{display:flex;flex-wrap:wrap;align-items:flex-end;row-gap:7px;padding:11px 14px;border:1px solid rgba(255,255,255,.055);border-radius:14px;background:var(--surface);color:var(--text);font-size:13px;line-height:1.55;overflow-wrap:anywhere}`, `.message.own .bubble{border-color:color-mix(in srgb,var(--accent) 45%,var(--border));background:color-mix(in srgb,var(--accent) 12%,var(--surface))}` (`style.css:748-767`).
- Fix: compute own background `mix(c.surface,c.accent,.12)` and own border `mix(c.border,c.accent,.45)`, keep other border rgba(255,255,255,.055), radius14 (0 square), padding11×14, row-gap7, font13/line-height1.55, flex-wrap/end layout semantics for timestamp/preview attachments.

**107. Bubble timestamp lacks full-row width, top margin and right alignment.**
- Desktop: timestamp is pushed as last `text(timestamp).size(10).color(Color{a:.75,..c.muted})` in bubble column (`view.rs:3091-3097`), relying on spacing7, default column/text alignment; no full-width right-align or 8px top margin.
- Website: `.message .bubble .message-time{display:block;flex:0 0 100%;width:100%;margin:8px 0 0 0;font-size:10px;color:var(--text-muted);opacity:.75;text-align:right;white-space:nowrap}` (`style.css:2442`), appended after text/media inside bubble.
- Fix: put timestamp in its own full-width container aligned End with top margin/spacing8, text size10 muted opacity.75 nowrap; keep localized `dd.mm.yy HH:MM` format matching site helper.

**108. Reaction chip geometry/colors/hover differ.**
- Desktop: `reaction_chip()` padding `[5,9]`, radius `c.radius` (12, not pill), border1 border, mine border `mix(border,accent,.5)` and fill `c.soft` (=mix surface accent .16), text accent if mine, no min-height30, no hover lift/border accent (`view.rs:2848-2876`).
- Website: `.reaction-chip{display:inline-flex;align-items:center;justify-content:center;gap:5px;min-height:30px;padding:4px 10px;border:1px solid var(--border);border-radius:999px;background:color-mix(in srgb,var(--surface) 88%,var(--accent));color:var(--text);font-size:12px;font-weight:600;line-height:1.2}`, hover translateY(-1px)+border accent, `.mine{border-color:color-mix(in srgb,var(--accent) 70%,var(--border));background:color-mix(in srgb,var(--accent) 22%,var(--surface))}` (`style.css:818-840`).
- Fix: implement pill radius999 (0 square theme), min-height30, padding4×10, font12 weight600, website default/mine background/border mixes, text always c.text, hover border accent/lift; keep count format emoji + space + count.

**109. Message reactions row uses 5px gaps and no top margin.**
- Desktop: `row![].spacing(5)` pushed into the outer message body column with gap 10/12 (`view.rs:3112-3122`), so chips are closer than website and lack explicit margin-top10.
- Website: `.message-reactions{display:flex;flex-wrap:wrap;gap:8px;margin-top:10px}` (`style.css:810-815`), separate full-width wrap container appended to msg-body.
- Fix: render reactions in full-width wrap container with gap8 and top margin/spacing10, only when nonempty, preserving click add/toggle reaction behavior.

**110. Reaction picker cells are rectangular 64×56 with wrong radius/hover/grid spacing.**
- Desktop: loops 4 emoji chunks in rows spacing12 with buttons `container(...).width(64).height(56)`, radius12 via generic Plain button_style, hover only bg_hover/border mix (`view.rs:5208-5257`).
- Website: `.ui-reaction-dialog` width340 hidden overflow bg bg-darker; `.ui-reaction-dialog .ui-actions{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:12px;margin-top:18px}`; `.ui-actions .ui-button.reaction{display:grid;place-items:center;aspect-ratio:1;min-height:56px;padding:8px;border-radius:16px;background:var(--surface);border-color:var(--border);font-size:27px;line-height:1}`, hover translateY(-2px) scale(1.04)+border accent+background accent20% surface (`style.css:1624-1665`); preview max-height64 padding9×11 radius11 bg surface font12 line-height1.45 muted (`:1653-1664`), title margin-bottom14, actions margin-top18.
- Fix: use square aspect cells filling 4 equal columns gap12, min-height56, radius16 (0 square? site square-ui lists .voice-reaction-button but not reaction? keep radius via c.radius? website `.ui-actions .ui-button.reaction` radius16 overrides global; match 16 unless square body rule `body.square-ui :is(...)` includes? check CSS; implement website radius16), padding8, font27 centered, website hover accent border/bg/lift, preview/title/grid margins 14/18; remove Cancel action, close on pick/Escape/outside.

**111. Messages loading state lacks animated dots, absolute centering and website text style.**
- Desktop: when `loading && messages.is_empty()` pushes centered 12px muted label container padding20 inside message scroll column (`view.rs:2602-2607`), no dots/animation/absolute overlay; server may show empty/old messages simultaneously differently.
- Website: `#messages-loading.messages-loading` is absolutely positioned centered at top45% (`left:0;right:0;top:45%;transform:translateY(-50%);display:flex;flex-direction:column;align-items:center;gap:12px;color:var(--text-muted);font-size:13px`), contains `.loading-dots` with three 9px accent dots animated `belka-dot 1.15s` delays .18/.36s and text "Please wait, the conversation is loading"; toggled via `.hidden` while `#messages` is `is-loading` (`index.html:273-276`, `style.css:1204-1237`, `app.js:2431-2439`).
- Fix: implement website-style centered loading block with three dots (animated if feasible, consistent fallback) and localized text, positioned above messages; hide/show with loading state, avoid duplicate placeholder during loading.

**112. "Older messages" control is inside messages and always shown when messages exist.**
- Desktop: if `!app.messages.is_empty()`, pushes `action("Older messages", Ui::More, Plain)` as first child inside scrolling messages column (`view.rs:2608-2614`), always visible even if no older page; uses generic modal button style.
- Website: `#older-messages.invite-button.hidden` is a separate button **above** `#messages` outside the scroll box (`index.html:272`), shown only when `weeklyHistory && hasOlderMessages` (`app.js:2482-2483,2538-2540`), disabled while loading, label localized "Load previous messages" (`index.html:272`), sticky scroll offset preserved on prepend (`app.js:2510-2523`).
- Fix: move older-messages control above messages container using invite-button style, visibility driven by older-history availability/loading, disable while fetching, preserve viewport scroll position on prepend; localize key.

**113. History-cleared floating notice is absent.**
- Desktop: no view/state element renders the website cleanup/history-reset notice; old messages remain or are cleared silently (`state.rs` refresh/cleanup paths).
- Website: `#history-reset.history-reset` fixed bottom86px left50% translateX(-50%), width min(460, viewport-24), padding13×15, background surface, border1 accent, radius7, grid gap4, z-index42; shows bold "History cleared" + explanatory span for 3000ms via `showHistoryNotice()` when `history_reset` event/older expired messages occur (`index.html:278-281`, `style.css:1247-1261`, `app.js:382-394,2492-2496`).
- Fix: add cleanup/history-reset state and timed floating notice matching website geometry/colors/text (localized bold title + explanation), show on history_reset/cleanup events and remove old messages below floor like website.

**114. No-active-conversation empty state uses a small centered label instead of website `.messages` placeholder.**
- Desktop: `chat()` when `active` is None returns `column![header, container(label("Choose a conversation")).center_x(Fill).center_y(Fill)]` (`view.rs:2588-2598`), showing 12px muted text only.
- Website: no active conversation leaves `#messages` empty; `.messages:empty::before{content:attr(data-empty-hint);max-width:290px;margin:auto;color:#777a8d;font-size:14px;line-height:1.7;text-align:center}` uses data-empty-hint "Choose a conversation on the left or find a friend to start chatting" (`index.html:277`, `style.css:722-730`), and body title/subtitle update separately.
- Fix: render website-style centered empty placeholder within messages area: max-width290, margin auto, color #777a8d, font14 line-height1.7, centered, localized hint matching site wording; keep header tools/visibility consistent.

**115. Composer input uses generic sign-in sizing instead of `.composer input`.**
- Desktop: composer uses `input()` helper (`view.rs:2714-2716,493-520`): `.size(15)`, `.padding([13,14])`, placeholder c.muted, no explicit min-height46/flex sizing.
- Website: `.composer input{flex:1;min-width:0;min-height:46px;padding:12px 15px;font-size:13px}` with generic input border1 var border, background var bg, color text, radius12, placeholder color #707386 (`style.css:125-145,842-854`).
- Fix: add composer-specific input style/helper: font13, min-height46, padding12×15, full-flex width/min-width0, placeholder #707386 (theme-aware if needed), radius12/0 square, accent focus border; keep website count and button spacing.

**116. Composer button row lacks website 6px left margins/order sizing.**
- Desktop: row spacing8 contains input, count container, attach icon button, optional voice button (DM), send button; buttons have no margin-left6 beyond row spacing (`view.rs:2714-2757`).
- Website: `.composer{gap:8px}` plus `#btn-attach,#btn-voice,#btn-send{min-width:48px;width:48px;height:48px;flex:0 0 48px;padding:0;margin-left:6px;display:inline-flex;align-items:center;justify-content:center}` (`style.css:2377-2388`), order input, message-count span, attach, hidden voice button, send.
- Fix: reproduce input/count/buttons order and spacing: each 48×48 icon button gets extra left margin6 over container gap8, center via flex container, 21px canonical SVG; hide voice button except DM non-muted; send button `.primary` style, attach/voice invite-button style.

**117. Muted composer layout/colors differ from website `.message-muted` inside composer.**
- Desktop: muted branch renders a separate outer container row with `"You are temporarily muted"` text size13 color c.muted, attach icon button disabled, padding `[12,20]` (`view.rs:2688-2712`), not inside website composer padding/gap and wrong text/color.
- Website: `updateComposer()` (`app.js:3034-3055`) keeps `.composer` container styling; hides input/count/send/voice; shows `<div id="message-muted" class="message-muted" role="status">You are muted for flood/spam</div>` with `.message-muted{flex:1;align-self:center;color:var(--danger);padding:8px}`; attach button remains disabled at 48×48 with margin-left6 and invite-button disabled opacity; composer padding stays 15 clamp(16,4vw,56) 20, border-top only (`index.html:295-303`, `style.css:1196`).
- Fix: render muted state as website composer row: message-muted flex1 danger color padding8 with site-equivalent localized text, disabled attach 48×48 invite-button style/margin, no input/count/send/voice, same composer container/padding/border-top.

**118. Message character count styling/placement differs.**
- Desktop: count container uses text size11, line-height1.0, padding left6 only, color danger token when over limit (`view.rs:2717-2727`), placed before attach with generic spacing8.
- Website: `#message-count.message-count{white-space:nowrap;font-size:12px}` (color inherits error class #ff8291 when over limit via `.error`), placed directly between input and attach in composer flex row; hidden when muted; updates from code-point count (`style.css:861-868`, `app.js:3035-3044`).
- Fix: size12 nowrap, over-limit color matching `.error` (#ff8291 or local error token), align in composer row with gap/layout matching site, hidden entirely in muted state, count Unicode code points like JS spread.

**119. Reply banner uses wrong background/full border/margins/cancel button.**
- Desktop: pre-composer reply container `padding([7,20])` full `surface(c,c.bg_dark,false)` border on all sides, text size12 width Fill wraps, cancel via custom `reply_cancel()` 28×28 font16 generic Plain (`view.rs:2670-2686,365-372`).
- Website: `.reply-banner{display:flex;align-items:center;gap:10px;margin:0 16px 6px;padding:8px 12px;border-left:3px solid var(--accent);border-radius:8px;background:var(--surface);color:var(--muted)}`, label span flex1 overflow hidden text-overflow ellipsis white-space nowrap, cancel `<button id="reply-cancel" class="invite-button" aria-label="Cancel reply">×</button>` (`style.css:785-796`, `index.html:291-294`).
- Fix: reply banner styled with left 3px accent edge/radius8/bg surface/margins `0 16px 6px`/padding8×12/gap10, single-line ellipsis label flex1 (site text style/inherit), cancel invite-button style with × and localized aria/title; ensure it sits outside composer as sibling.

**120. Voice recording bar styling/dot animation/button hierarchy differs.**
- Desktop: pre-composer recording container row padding `[10,26]`, full `surface` border, static 10×10 danger dot no animation, time text size13, Cancel generic Plain action, Send Primary action (`view.rs:2643-2669`); composer voice button remains present/enabled-looking while recording.
- Website: `#voice-rec.voice-rec{display:flex;align-items:center;gap:10px;padding:10px 26px;border-top:1px solid var(--border);background:var(--surface);font-size:13px}`, `.rec-dot{width:10px;height:10px;border-radius:50%;background:var(--danger);animation:voice-dot 1s infinite alternate}`, cancel `invite-button`, send `primary` (button.primary), visible only during recording; `#btn-voice` disabled while recording (`index.html:285-290`, `style.css:2364-2365`, `app.js:3414-3424`).
- Fix: style top-border-only recording bar outside composer, pulsing rec dot (opacity animation via tick/fallback), localized time `m:ss / 0:30`, invite-button Cancel, button.primary Send, hide/disable voice record button state during recording, auto-send at 30s.

**121. Attach flow shows warning before picking file and copy/title differ from website.**
- Desktop: clicking attach opens `Dialog::Attach` (`state.rs:1725`) first, body text "Attachments are not end-to-end encrypted. The file will be uploaded to GoFile." and buttons "Choose file and upload"/"Cancel" (`view.rs:4349-4355`), then `Ui::Upload` opens rfd file picker.
- Website: attach button click immediately calls hidden `#file-input.click()` (native picker first, no modal); after file chosen, `BelkaUI.confirm("File will be uploaded to public external file host. It will not be encrypted with Belka end-to-end encryption and may be accessible to anyone with link. Belka does not store files itself: ... Do not send confidential files.", {title:"Public file sharing", okLabel:"Continue"})`; progress text writes into `#message-status`; cancel clears selection (`app.js:3353-3378`).
- Fix: change order to picker first then website-titled/worded confirmation with Cancel/Continue (or if native pre-warning kept due constraints, match title/copy/order and route status inline); show upload progress/errors in inline message-status, disable attach/send while uploading/sending, clear pending state on cancel/error.

**122. File cards have wrong background/warn color/name/link styling.**
- Desktop: file block is `container(column![...]).padding(10).style(plain_container(c,c.surface))` (`view.rs:2945-2988`), warning text color c.muted size11, name plain text size13 Normal, actions `action()` buttons with 9×12 padding/radius12/Medium; no margin-top6.
- Website: `.file-card{display:flex;flex-direction:column;gap:6px;margin-top:6px;padding:10px 12px;background:var(--bg-dark);border:1px solid var(--border);border-radius:12px}`, `.file-card-name{font-weight:600;word-break:break-all}` (inherits 15px), `.file-card-warn{margin:0;color:var(--danger,#ff9aa8);font-size:11px;line-height:1.35}`, `.file-card-actions{gap:8px}`, links `padding:5px 12px;border:1px solid var(--border);border-radius:8px;color:var(--text);font-size:12px;text-decoration:none`, hover border accent (`style.css:2273-2304`, `app.js:2920-2949`).
- Fix: style file card bg `--bg-dark`/border c.border/radius12/padding10×12/gap6/top margin6, name weight600/wrap, warning danger color size11 line-height1.35, action controls as compact bordered radius8 padding5×12 font12 links (not generic buttons), and ensure previewable Open shown only when site allows.

**123. Voice message is wrapped in an extra bubble and uses wrong card/play styling.**
- Desktop: `bubble()` pushes voice card into `bubble_content` and then always wraps in `bubble_card` container padding11×14 with bubble background/border/radius (`view.rs:2989-3047,3098-3109`), so voice messages have nested borders; voice card uses `plain_container(c,c.surface)` radius12 full c.border, play is square 38×38 `icon_button` Plain (play/pause SVG), non-own played shows separate square check box (`:2994-3016`).
- Website: `appendVoiceCards()` (`app.js:2789-2879`) removes `.bubble` entirely and renders only `.voice-card` inside `.msg-body`: flex row gap10 padding10×13 border1 `rgba(255,255,255,.055)` radius14 background `var(--surface)`; `.voice-play` 38×38 circle (radius50%, border var border, background var bg-hover, color text, font14) text ▶/⏸/✓, disabled/non-own played opacity card `.voice-played{opacity:.65}`; bars 14× width3 radius2 bg var muted heights formula; dur/status 12 muted.
- Fix: skip bubble wrapper for voice messages and render voice-card directly under msg-body with exact card/play-circle/bars/status styling; support own replay, non-own played check/disabled state/card opacity .65, loading/error/listened states and autoplay next behavior per website JS; keep delete/revoke action flow.

**124. Invite cards in messages use wrong card/background/border/typography and fallback rendering.**
- Desktop: invite codes loop renders `container(card).padding(10).style(plain_container(c,c.surface))` (`view.rs:3061-3089`), text `"server · count participants"` size13 Normal inside column with Join primary button; shows generic "Invitation" card even if preview unavailable; wraps card inside outer bubble except invite_only hiding body condition.
- Website: `appendInviteCards()` (`app.js:2881-2913`) fetches `/invites/{code}`, on success builds `div.invite-card` with `<strong>{server_name} · {member_count} участников</strong>` and `<button class="ui-button primary">Join</button>`, CSS `.invite-card{display:flex;flex-wrap:wrap;gap:10px;align-items:center;padding:12px;background:var(--bg-dark);border:1px solid var(--border);border-color:color-mix(in srgb,var(--accent) 24%,var(--border));border-radius:14px}`, `.message .invite-card{margin-top:5px}`, bubble removed only when message text is exactly that invite URL via `matchOnlyInvite` (`:2910,2951-2955`); fetch failure/no card leaves message text intact.
- Fix: render invite card only when preview exists, style bg bg-dark, accent24%-border, radius14 padding12 gap10 flex row wrap, strong bold text and primary UI Join button; keep original text for non-pure invite messages, remove bubble only for pure single invite URL, cap two invite codes like website.

## E. Calls, voice panel, camera/media, screen sharing, PTT (125-160)

**125. Camera capture forces MJPEG 1280×720, which fails on native backends.**
- Desktop: `camera()` builds `CameraFormat::new(Resolution::new(1280,720), FrameFormat::MJPEG, 30)` and requests nokhwa `RequestedFormatType::Closest` (`crates/media/src/video.rs:147-173`), opening `CameraIndex::Index(camera_index)`.
- Website: `toggleVisual('camera')` calls `navigator.mediaDevices.getUserMedia({video:{deviceId: selected ? {exact: deviceId}:undefined,width:{ideal:1280},height:{ideal:720}}})` without forcing MJPEG/pixel format (`app.js:1492-1499`).
- Fix: negotiate native camera formats robustly (try supported/default format families rather than forcing MJPEG, convert decoded frames to RGB/JPEG), test on Linux/macOS/Windows; surface backend error details instead of silent thread exit.

**126. Camera select is hard-coded to "Camera 1–4" instead of real video devices.**
- Desktop: `Dialog::MediaSettings` builds camera options Default + `("0","Camera 1")`..`("3","Camera 4")` (`view.rs:5342-5350`), values are raw indexes; `crates/media` has no video device enumeration (only `input_devices()`/`output_devices()` audio at `lib.rs:609-629`).
- Website: `showMediaSettings()` calls `navigator.mediaDevices.enumerateDevices()`, fills each select with "Default" empty + actual `videoinput` devices labeled `device.label || "Device N"` using stable `deviceId` values (`app.js:1532-1554`), and passes `deviceId:{exact: mediaSettings.camera}` when opening camera (`:1496`).
- Fix: add native video device enumeration returning label/stable id/index, populate camera select with real devices each open, store/select stable device id (fallback label/index), map to camera backend opening; refresh on device change and show localized error if list unavailable.

**127. Empty camera selection maps to device index 0 instead of system default.**
- Desktop: empty `settings.camera` parses via `.parse().unwrap_or(0)` into `call.camera_index` and always opens `CameraIndex::Index(camera_index)` (`state.rs:1096-1101,4969,4994,5305`).
- Website: empty `mediaSettings.camera` passes `deviceId: undefined`, which selects the browser/system default camera (may not be device index 0) (`app.js:1495-1498`).
- Fix: represent default camera explicitly (unset/default flag), use backend's default device when empty, use selected stable id/device otherwise, validate existence and fall back to default with localized status if missing.

**128. Camera/screen controls are disabled unless audio relay is ready.**
- Desktop: call toolbar builds camera/screen events with `call.ready.then_some(Ui::Capture(...))` (`view.rs:3651-3670`), and `capture()` only starts if `call.video_tx.clone().filter(|_| call.ready)` exists (`state.rs:5305-5306`); if audio output/mic/relay isn't ready, camera/screen cannot be enabled.
- Website: `renderVoiceUi()` shows camera/screen buttons whenever in voice and getUserMedia/getDisplayMedia available, disabling only while `mediaBusy.has(kind)` (camera `hidden` if no getUserMedia, screen if no getDisplayMedia) (`app.js:1043-1052,1481-1490`); visual capture starts via getUserMedia/getDisplayMedia independent of audio stream readiness (`:1492-1505`).
- Fix: create/maintain video capture transport independent of audio `call.ready` (or start capture independently and attach when relay connects), enable controls based on in-call state + native device/API availability + capture-busy, not audio stream state; show localized unavailable reason if no device/API.

**129. Camera toggle broadcasts success and inserts capture before the device actually opens; errors are generic.**
- Desktop: `capture()` calls `video::start()` (which returns `Ok` after merely spawning a thread, `video.rs:68-95`), immediately inserts handle into `call.captures`, sets toggled=true and broadcasts `camera:true` (`state.rs:5298-5329`); if camera open fails inside thread, later `ended` triggers `Ui::CaptureEnded` and generic status "Camera capture ended or permission was denied" (`:2189-2208`).
- Website: `toggleVisual` awaits `getUserMedia`/`getDisplayMedia`; on failure shows specific message `Could not enable camera[: access not granted].` or screen message and keeps `visualTracks` off (no state broadcast); only on success calls `setVisualTrack` and sends state (`app.js:1481-1519`).
- Fix: have `video::start` handshake readiness/error from worker thread to App; keep pending capture state, only insert handle/broadcast camera/screen true after successful open, map errors to localized specific messages (permission denied/no device/busy/unsupported), clear state on failure without transient on/off flicker.

**130. Media relay reinitialization clears active camera/screen captures.**
- Desktop: `relay()` unconditionally `call.captures.clear()` and replaces `call.video_tx = Some(video_tx)` (`state.rs:5244-5248`) whenever relay starts on roster/media notice; dropping `CaptureHandle` stops capture threads (`video.rs:58-66`), so active camera/screen stop on roster reconnect/relay restart.
- Website: `visualTracks` persist across `voice_roster` updates/reconnects; `setVisualTrack` stops tracks only on user toggle/replace, and `updatePeerTracks` renegotiates active tracks to peers (`app.js:530-549,1401-1450`).
- Fix: keep capture lifecycles independent from relay generation (stable forwarding channel or App-owned capture state), only stop on explicit toggle/leave call, reattach active captures to new relay after reconnect and re-broadcast media state; add tests for roster update while camera/screen active.

**131. Own camera/screen preview depends on relay echoing frames instead of local capture.**
- Desktop: `video::start` sends frames only to `call.video_tx` consumed by relay; `media_notice(Notice::Video)` inserts own preview into `call.video` (`state.rs:5435-5455`) only when relay/media socket yields own frame back (own insertion condition tied to relay output); own tile otherwise waits for network roundtrip/echo.
- Website: `cameraTrack(id)`/`screenTrack(id)` return `visualTracks.camera`/`visualTracks.screen` directly for `myId`, so the local `<video>` shows own camera/screen immediately via MediaStream (`voice-ui.js:290-294,309-311`, `voice-ui.js:122-149`).
- Fix: add local preview path from capture worker directly into App state (`call.video[(own,wire_kind)]`) immediately on frames/start, independent of relay echo; stop preview on toggle/end; keep relay broadcast to peers; validate own tile appears immediately and disappears on off.

**132. Screen sharing captures only the primary monitor with no source picker.**
- Desktop: `screen()` calls `xcap::Monitor::all()`, picks monitor where `is_primary()==true` else first monitor, calls `monitor.video_recorder()`, no monitor/window/tab selection UI or cancellation (`crates/media/src/video.rs:175-206`).
- Website: `captureDisplay()` calls `navigator.mediaDevices.getDisplayMedia({video:{width:{max:1920},height:{max:1080},frameRate:{ideal:30,max:30}},audio:!input,systemAudio:'include',windowAudio:'system'})`, letting user choose screen/window/tab (or cancel) and/or system audio before capture (`app.js:1452-1479,1491-1505`).
- Fix: add native screen-source picker listing available monitors (names/resolutions/primary) and windows where platform APIs allow, with Cancel; pass selected source id into capture; handle user cancel/permission errors as localized non-error status/message; show status when screen audio unavailable; document only unavoidable platform limits.

**133. Screen-audio setting change reconnects full media instead of deferred source selection.**
- Desktop: `Field::ScreenAudio` saves value and immediately calls `self.restart_media()` (`state.rs:1091-1094`), and MediaSettings lists `audio_inputs` as screen audio choices; no deferred `#media-status` note shown on change (`view.rs:5385-5409`).
- Website: `#media-screen-audio.onchange` only sets `mediaSettings.screenAudio` and writes `#media-status` "Source will be used on next screen share."; source is used when `captureDisplay()` picks loopback device, current audio stream untouched (`app.js:3507-3510,1454-1478`). Also screen audio label hidden on Android only; in browser always shown.
- Fix: store screen-audio device selection without reconnecting current call; show localized deferred-status message in media dialog on change; apply loopback capture device only when starting next screen share and report if unavailable; list appropriate input/monitor devices with clear labels.

**134. Screen-share tiles are cropped like camera instead of contained with dynamic aspect.**
- Desktop: `call_tile()` renders every video frame with `image(handle).width(width).height(160).content_fit(ContentFit::Cover)` (`view.rs:3376-3382`), including screen shares (kind 2), fixed 215×160 aspect.
- Website: `.voice-tile-screen video{object-fit:contain;background:#000}` and `bindTrack()` sets tile `aspectRatio = videoWidth / videoHeight` for screen tiles on resize/loadeddata/playing so full rotated/portrait/ultrawide shares are visible without cropping (`style.css:994-999`, `voice-ui.js:122-149,183-184`).
- Fix: track frame dimensions/aspect per `(user,kind)` on decode, render screen tiles with ContentFit::Contain over black/dark background and dynamic tile aspect ratio bounded by layout, keep camera tiles object-fit cover; handle screen tile label/sizing accordingly.

**135. Clicking a screen tile zooms inline instead of selecting screen focus/watch.**
- Desktop: `call_tile()` attaches `mouse_area(tile).on_press(Ui::Zoom(key))` to all tiles including screen (`view.rs:3446-3457`), and `Ui::Zoom` just toggles `call.zoom` set (`state.rs:2227-2233`).
- Website: screen tiles are `<button class="voice-tile voice-tile-screen">` with `onclick = () => selectScreen(member.user_id)`; selecting toggles focus, sends `screen_watch enabled:true/false` signals to remote peer when focus changes, retries audio playback on second click of selected screen; camera tiles instead use separate `.voice-camera-expand` overlay button to toggle zoom (`voice-ui.js:102-120,180-250`).
- Fix: implement separate interactions: screen tile click focuses/selects screen and sends screen_watch enable/disable; repeated click retries playback/keeps selected; camera tile gets expand button/hover affordance for zoom; remove ZOOM on whole camera/screen tile.

**136. Camera zoom renders as inline 440px tile instead of fixed full-viewport overlay.**
- Desktop: `call_tile()` uses `let width = if zoomed {440.0} else {215.0}` (`view.rs:3347-3350`), keeping height160 and leaving other tiles visible in the wrapping row; hover overlay says "Zoom in/Zoom out" text (`:3411-3432`).
- Website: `.voice-tile.zoomed{position:fixed;inset:3vh 3vw;width:94vw;height:94vh;aspect-ratio:auto;z-index:120;background:#000}`, `.voice-tiles:has(.voice-tile.zoomed) .voice-tile:not(.zoomed){display:none}`, expand button is absolute inset0 transparent overlay with hover rgba(255,255,255,.08), aria labels Expand/Collapse camera; zoom toggles by member user set (`style.css:984-992,2408-2411,2550-2554`, `voice-ui.js:204-220`).
- Fix: implement fixed full-viewport-like zoom layer (94% width/height, dark background) showing only zoomed camera contain/cover as site, hide other tiles while zoomed, use overlay expand control with subtle hover background instead of text "Zoom in", toggling per user and closing appropriately.

**137. Website full-stage voice focus/spotlight is not implemented.**
- Desktop: voice panel has no `#voice-focus` equivalent; call() only shows a wrapping row of tiles plus toolbar/reaction controls (`view.rs:3460-3718`).
- Website: `voice-ui.js:290-354` computes `stage` (selected screen focus, otherwise automatic camera focus: first remote camera else own when inCall && !showCameraGrid), renders `#voice-focus` overlay with large `<video>` object-fit contain, waiting label "Waiting for image…", and `.voice-focus-close` grid-icon button to collapse screen (`selectScreen(null)`) or camera (`cameraFocus=null; showCameraGrid=true`); adds `.voice-focused` class shrinking `.voice-tiles` into a right-side column strip width min(25%,165px), hides/shows spotlight class (`.voice-focus` CSS `style.css:1100-1122`).
- Fix: implement stage/focus state (screen focus, camera focus, showCameraGrid) and render full-stage video panel with waiting state, close/grid button (canonical grid icon, localized aria/tooltip), and focused side strip layout matching website CSS; wire screen/camera focus updates on focus/call/state changes.

**138. Active call panel is a bordered card with title header instead of website video-panel.**
- Desktop: `call()` returns `container(controls).width(Fill).padding([12,22]).style(surface(c,c.surface,false))` (`view.rs:3713-3716`); top rows show heading "Group call"/"Join voice"/"Voice call" + call label + call status text, then voice status (`:3477-3490`).
- Website: `#video-panel.video-panel{display:flex;flex:1;min-height:0;gap:12px;overflow:auto;padding:14px;background:var(--bg)}` with no border and no title/header block inside panel (call title/status appear in `.chat-header` and voice-status in header; panel holds focus/tiles/reaction rail/toolbar/status). In DM/active call `.voice-dm{flex:0 1 43dvh;max-height:43dvh;min-height:115px;border-bottom:1px solid var(--border)}` (`style.css:941-967`).
- Fix: rebuild call panel as website `.video-panel` with background c.bg, padding14, gap12, scrollable bounded area; remove internal heading/call label/status rows from panel; implement voice-dm flex/size constraints and border-bottom only for DM/group active call preview modes.

**139. Voice toolbar is an inline row instead of bottom-centered floating pill.**
- Desktop: call controls push `buttons = row![].spacing(4).align_y(Center)` into column flow after tiles/reactions (`view.rs:3613-3712`).
- Website: `.voice-toolbar{position:absolute;z-index:3;left:50%;bottom:12px;transform:translateX(-50%);display:flex;gap:5px;padding:5px;border-radius:14px;background:var(--surface)}`; panel `position:relative`, toolbar floats bottom center over tiles (`style.css:1123-1134`, markup `index.html:220-250`).
- Fix: place toolbar as bottom-centered overlay inside relative video panel (bottom12, padding5, gap5, bg surface, radius14), ensure panel bottom padding/space avoids obscuring tiles, support horizontal overflow/max-width on narrow windows per responsive CSS.

**140. Toolbar controls use auto-width padded pills with 18px icons instead of 38px grid cells/19px icons.**
- Desktop: `call_control()` builds button with icon size18, `.height(38).padding([8,13])`, no fixed width/centering grid, `call_control_style` radius c.radius (`view.rs:467-491,280-323`).
- Website: `.voice-toolbar button{display:grid;place-items:center;padding:7px}` and `.voice-toolbar svg{width:19px;height:19px;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}`; buttons inside toolbar use `.voice-button` min-height38, square-ish content (19px icon + padding7 => ~33px width, min-height38; mobile media min-width42). Website toolbar buttons have no text labels.
- Fix: toolbar buttons centered grid/flex 38px min-height, padding7, 19px canonical SVG icons with website stroke props; no extra horizontal 13px padding making wide pills; keep localized tooltips/title; match responsive min-width/overflow rules.

**141. Pressed camera/screen/PTT/voice controls use green highlight instead of website red/danger toolbar state.**
- Desktop: `call_control_style`: Selected = green tint bg rgba(66,211,146,.17) text #8be5ba; Danger = subtle rgba(255,101,122,.10) bg/border text #ff9aa7 (`view.rs:280-323`); camera_on/screen_on/ptt_held pass `ButtonKind::Selected` (`:3642-3665`), mic muted/deafen/hangup pass Danger.
- Website: base `.voice-button` green tint border rgba(66,211,146,.22) bg rgba(66,211,146,.1) color #8be5ba, hover border .42/bg .17; `.voice-button.in-voice` soft red border rgba(255,101,122,.25)/bg .1/text #ff9aa7; `.voice-toolbar button[aria-pressed="true"], .voice-toolbar .voice-hangup{color:#ff9aa7;background:#48232e}` (pressed state uses solid-ish danger bg #48232e) (`style.css:673-697,1145`).
- Fix: add toolbar button style with base green rgba, pressed aria-pressed state text #ff9aa7/bg #48232e (and PTT held border red25 via in-voice where applicable), hangup button always pressed danger style, mic/deafen pressed when muted/deafened/admin-muted, camera/screen pressed when active, disabled opacity .45; map callers accordingly.

**142. Toolbar stays permanently visible instead of website hover/focus reveal.**
- Desktop: toolbar row always rendered visible in panel column (`view.rs:3613-3712`); no hovered/focused panel state controlling toolbars or focus close button.
- Website: `@media (hover:hover){ .voice-toolbar,.voice-focus-close{opacity:0;pointer-events:none;transition:opacity .16s ease} .video-panel:hover :is(.voice-toolbar,.voice-focus-close), .video-panel:has(:focus-visible) :is(.voice-toolbar,.voice-focus-close){opacity:1;pointer-events:auto} }` (`style.css:1163-1169`), so controls fade in on panel hover or keyboard focus-visible.
- Fix: track video panel hover/focus state (mouse_area on_enter/exit + keyboard focus events) and render toolbar/close focus button faded/disabled until hovered/focus-visible on hover-capable desktops, matching opacity/transition; provide keyboard accessible focus path and keep controls usable/touch fallback.

**143. Call reaction buttons are inline horizontal instead of right-center vertical floating rail.**
- Desktop: when `has_stage` (any remote video key kind 1/2), pushes reaction row spacing6 left-aligned into controls column before toolbar (`view.rs:3574-3609`), with tooltip-wrapped buttons.
- Website: `#voice-reactions.voice-reactions` is absolutely positioned vertical flex column `right:12px;top:50%;transform:translateY(-50%);z-index:4;gap:8px`, toggled hidden unless stageReactions (`Boolean(stage) && (room || inCall)`, where stage comes from focused screen/camera selection including own tracks) (`style.css:2413-2414`, `voice-ui.js:295-305`).
- Fix: move reactions to absolute right-center vertical rail gap8 inside video panel above stage content, visible only when a screen/camera stage/focus exists (mirror website stage logic rather than any remote video frame key), buttons 46×46 circular (radius0 square theme), website border/surface/hover.

**144. Call reaction colors ignore website per-button palette and never update visually on click.**
- Desktop: reaction buttons render heart/laugh SVGs with fixed `c.text` color and `circle_button_style(Plain)` (bg surface, hover bg_hover) (`view.rs:3579-3608`); state cycles `heart_color`/`laugh_color` for payload (`state.rs:1935-1962`) but view never uses those colors.
- Website: heart button inline `--reaction-color:#ff4d6d`, laugh `--reaction-color:#ffd166`; `.voice-reaction-button{color:var(--reaction-color,var(--text));border:1px solid var(--border);background:var(--surface);width:46px;height:46px;border-radius:50%}` hover border accent only; clicking `react()` cycles `--reaction-color` through palette `['#ff4d6d','#ff8fab','#ffd166','#8ce99a','#74c0fc','#e599f7']` and sends `{emoji,color,kind}`; SVG 22×22 fill/stroke currentColor (`index.html:213-214`, `voice-ui.js:252-265`, `style.css:2414,2464`).
- Fix: render reaction icons with state-driven initial/current palette colors (heart #ff4d6d, laugh #ffd166), update visual color index on each click in sync with sent payload, hover border accent without bg change, 22px SVG currentColor, circle radius50%/0 square.

**145. Voice tiles use fixed 215×160 rectangles instead of responsive 16:9 clamped tiles.**
- Desktop: `call_tile()` hard-codes `width = if zoomed {440} else {215}` and height160 everywhere (`view.rs:3347-3350,3379-3381,3403-3409,3433-3436`); tiles laid out in `row![].spacing(10).wrap()` (`:3494,3567`).
- Website: `.voice-tiles{flex:1;display:flex;flex-wrap:wrap;align-content:center;justify-content:center;gap:12px;overflow:auto}` and `.voice-tile{position:relative;display:grid;place-items:center;width:clamp(110px,24vw,270px);aspect-ratio:16/9;overflow:hidden;border:1px solid var(--border);border-radius:16px;color:var(--text);background:var(--surface)}` (`style.css:959-980`).
- Fix: responsive tile sizing equivalent to clamp(110,24vw,270) based on window/panel width, 16:9 aspect ratio, radius16 (0 square), background c.surface, border1 c.border, centered wrap content gap12; update sizes on window/panel resize and focused strip mode.

**146. DM/group call panel lacks voice-dm height constraints and square non-video tiles.**
- Desktop: `call()` always renders intrinsic-height bordered container between header and messages with same tile sizes (`view.rs:2761-2772,3460-3718`), regardless active DM/group call vs voice room.
- Website: for active call (`inCall`) or preview, `#video-panel` gets `.voice-dm{flex:0 1 43dvh;max-height:43dvh;min-height:115px;border-bottom:1px solid var(--border)}`, `.voice-dm .voice-tile{width:clamp(82px,18vw,160px)}`, `.voice-dm .voice-tile:not(.voice-tile-video){aspect-ratio:1}` (`style.css:952-983`, `voice-ui.js:279-281`).
- Fix: distinguish voice-room mode (flex-fill large panel) from DM/group-call mode (compact panel capped 43dvh, min-height115, border-bottom only, smaller clamped tiles 82–160px, avatar/non-video tiles square); ensure chat messages/composer take remaining space without overflow.

**147. Voice avatar tile lacks website avatar box and speaking border treatment.**
- Desktop: no-handle tile is centered `column![text(avatar_emoji).size(36), name_row].spacing(8)` directly on tile background; speaking sets whole tile border width3 accent (`view.rs:3350-3351,3392-3409`).
- Website: every tile contains `.voice-avatar` span 2em×2em grid centered, border2 solid transparent, radius12, background bg-hover, font-size27 for tile; `.voice-avatar.speaking{border-color:var(--accent)}` and `.voice-tile:has(.speaking){border-color:var(--accent)}`; tile border remains 1px (accent when speaking, var(--border) otherwise) (`style.css:969-980,1088-1099`, `voice-ui.js:186-196,224-226`).
- Fix: render centered 2em avatar box bg c.bg_hover/font27/border2 transparent (accent when speaking) above/near name, tile border stays 1px c.border (accent when speaking not width3), keep screen avatar `▣` and member emoji fallback `👤`.

**148. Voice tile name is a bottom full-width bar with wrong wording/order instead of bottom-left pill.**
- Desktop: for video tiles name row is full-width bottom bar background black .55 padding4×7 containing button text size12; screen label format `"{display} · Screen sharing"` (`view.rs:3357-3389,3535-3539`); non-video tiles center name row inside info column.
- Website: `.voice-tile-name{position:absolute;inset:auto auto 7px 7px;display:flex;align-items:center;gap:5px;max-width:calc(100% - 14px);padding:2px 6px;background:var(--bg-darker);border-radius:12px;font-size:11px;color:#fff}`, `.voice-tile-nick{display:block;min-width:0;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}`, `.voice-tile .profile-link{padding:2px 6px;background:color-mix(in srgb,var(--bg) 82%,transparent)}`; screen label `Watch screen · {name}` (`style.css:1001-1020,1274`, `voice-ui.js:191-195,232-236`).
- Fix: place bottom-left pill bg c.bg_darker radius12 padding2×6 gap5 font11 white max-width constrained with ellipsis/nowrap; clickable name profile link for non-screen tiles; screen label localized `Watch screen · {name}` (add key), all tiles including avatar tiles use this overlay pill.

**149. Tile mute indicators ignore local per-user mute and add non-website moderator text.**
- Desktop: shows mic_off/headphones_off only if `admin_muted || deafened || self_muted` (`view.rs:3368-3375`), not local playback mute; admin_muted also adds separate text line "Muted by a moderator" size10 DANGER in avatar info (`:3396-3402`); icon color same pink `#ff9aa7` for all reasons.
- Website: `muteIcon(member)` returns icon if `deafened || self_muted || admin_muted || mixes.get(id)?.muted` (local mute), uses headphonesOff for deafened else microphoneOff, title/aria per reason ("Turned off sound and mic", "Microphone muted by moderator", "Microphone off", "Muted for you"), `.voice-mute-icon` color #ff9aa7, `.voice-admin-muted` color var(--danger); no moderator text line inside tile (`voice-ui.js:24-36,237-239,1080-1081`).
- Fix: include local `playback.is_muted(member)` state in tile mute icon logic, render one canonical icon with reason tooltip/aria and admin-specific danger tint, remove "Muted by a moderator" text line from tile; keep speaking state styling unaffected.

**150. Reconnecting voice tiles miss avatar dimming and animated three-dot overlay.**
- Desktop: `call_tile()` has no use of member reconnecting state (`call.roster` user `reconnecting` only used in recipient filtering in state), no `.voice-reconnecting` class/overlay/opacity, no awaiting-frame hidden state controls beyond handle presence (`view.rs:3331-3458`).
- Website: `tile()` toggles `.voice-reconnecting` when non-screen and (`member.reconnecting || (member.user_id===myId && !wsConnected)`), sets `aria-busy`, `.voice-reconnect-dots` absolute overlay with three 6px white `<i>` dots animated `voice-dot` opacity .28→1 .95s alternate delays .16/.32s, `.voice-reconnecting .voice-avatar{opacity:.35}`; video waits hidden with `.awaiting-frame` until loadeddata/playing (`voice-ui.js:122-149,180-250`, `style.css:1110,1188-1195`).
- Fix: track/use member reconnecting and own socket-disconnected state per tile, dim avatar box, render centered 3-dot animated overlay (or tick-driven opacity fallback) with localized aria/busy, hide video frame until valid frame available while showing avatar/placeholder; stop overlay on reconnect.

**151. Participant menu layout differs from website `.voice-mix` slider/modal actions.**
- Desktop: `Dialog::ParticipantMenu` (`view.rs:5258-5317`) builds a title `display` size19 + column spacing10 with label text `"Volume for you: N%"`, slider, full-width `label_action` mute button, optional admin mute `label_action`, Close `action` left row; generic modal width460.
- Website: `participantMenu()` (`voice-ui.js:38-71`) opens generic modal title=display name and body `<div class="voice-mix"><label>Volume for you<input type="range" min="0" max="100" value="..."></label></div>`; CSS `.voice-mix label{display:grid;gap:8px}` `.voice-mix input{width:100%}` (`:1082-1083`); actions row bottom-right has Close + local mute/unmute (toggle) and optional admin mute/unmute action only when allowed.
- Fix: render website-structured voice-mix body (label above full-width range, live value update), use standard modal title 16px and bottom-right `.ui-actions` with Close and localized mute/unmute actions (danger/primary semantic), no extra percent text line.

**152. Participant menu admin-mute action uses wrong visibility condition/server scope.**
- Desktop: shows admin mute action whenever `call` exists, `!call.direct`, and current `app.server` permissions.kick (`view.rs:5295-5313`); it does not require viewing that voice channel (`voiceChannelView === channel`) or that the current server owns the call room.
- Website: adds admin mute action only when `channel === voiceChannelView && servers.find(id===activeServerId)?.permissions?.kick`, and only for active voice channel view; clicking POSTs `/voice/{channel}/mute/{id} {muted: !voiceMember(id)?.admin_muted}` then toasts error on failure (`voice-ui.js:56-69`, `app.js:3487`).
- Fix: gate admin mute to viewing that voice channel and matching server permissions.kick; hide for direct calls, self, or when viewing another conversation/server; send correct room/user id and localized failure feedback.

**153. Media device changes perform a full relay reconnect instead of live website updates.**
- Desktop: `Field::AudioOutput`, `Field::Microphone`, `Field::ScreenAudio` each call `self.restart_media()` (`state.rs:1080-1095`); `Ui::NoiseSuppression` also calls `restart_media()` (`:1381-1385`), tearing down/rejoining the whole media relay and risking audio drop.
- Website: microphone change calls `replaceMicrophone()` (gets new audio track, swaps into stream/monitor/peers, stops old track, error in `#media-status`); output change calls `setSinkId` on each peer audio (no reconnect); screen audio change only stores setting and prints deferred message; noise change attempts `applyConstraints` on local track and shows error if unsupported; push-to-talk only updates UI/mic state (`app.js:3499-3530,1557-1583`).
- Fix: implement live reconfiguration: replace mic track/stream without leaving call, switch output sink live (or minimal audio-only restart preserving room/state), apply noise suppression live if backend supports (else targeted mic refresh with status), defer screen-audio source until next capture with message; keep call/session/capture state intact.

**154. Push-to-talk Space handling and toolbar button gesture differ from website.**
- Desktop: subscription listens for any ignored `Space` key press/release (`state.rs:1028-1061`) and sends `Ui::Ptt(true/false)` without checking `settings.push_to_talk`, active call/inVoice, localVoiceStream, input/modal/button focus, or window blur/hidden; call toolbar PTT button uses normal click `on_press` toggling `!ptt_held` (`view.rs:3636-3648`).
- Website: Space handler runs only if `mediaSettings.push && localVoiceStream`, ignores targets inside `input, textarea, select, button, [contenteditable], dialog` unless target is `#voice-ptt`, prevents default, and keyup/blur/visibilitychange hidden clear PTT; toolbar `#voice-ptt` uses pointerdown button0 with pointer capture setPtt(true), pointerup/lostpointercapture setPtt(false), hidden unless `inVoice && mediaSettings.push`, and `.in-voice` pressed state (`app.js:1039-1046,1396-1399,3526-3550`).
- Fix: gate Space shortcut on push_to_talk + active voice/call + non-text/non-modal focus, use press/release pointer gestures for toolbar PTT button (hold to talk, release/cancel/blur resets held false), show/hide button by enabled+inVoice state, clear held on connect/leave/modal/focus loss; update controls gate atomics/tests.

**155. Incoming/outgoing call dialog titles/subtitles/copy differ from website.**
- Desktop: `call_overlay()` (`view.rs:940-1047`) uses eyebrow keys "Incoming call"/"Voice channel invitation"/"Outgoing call"; heading `call.label` or fallback `"Belka"`; subtitle hard-coded keys "Direct audio call"/"Voice channel invitation"/"Waiting for answer…".
- Website: incoming `<h2 id="incoming-call-title">` is `data.title || data.caller_name`; subtitle is `{caller_name} invites you to a group call` for group or `calling you` for direct (`app.js:809-843`); outgoing h2 is chat title (`#chat-title` for started call / owner_name for restored outgoing) and paragraph "Waiting for answer…"; eyebrows are uppercase "INCOMING CALL"/"OUTGOING CALL" (`index.html:365-391`, `app.js:707-737,768-843`).
- Fix: render incoming title from available title/caller name (never generic "Belka" when absent unless website would be empty), dynamic localized subtitle templates with caller/group distinction, outgoing title caller/chat title, uppercase localized eyebrows with exact copy; add placeholder templates in text.rs.

**156. Call overlay Accept/Decline/Cancel button colors/sizes differ from website.**
- Desktop: `call_overlay()` uses `action("Decline", Danger)` / `action("Accept", Primary)` / `action("Cancel call", Danger)` with generic danger fill #48232e/bright border, Primary 74% accent mix for Accept, widths128/156/height42, 13px Medium padding9×12 (`view.rs:997-1018`, `action` `:325-339`).
- Website: `.call-actions button{min-width:128px;min-height:42px;font-size:13px;font-weight:750/500}`; `.call-decline{border:1px solid rgba(255,101,122,.22);background:rgba(255,101,122,.12);color:#ff9aa7}` hover bg rgba(...,.2); `.call-accept{background:var(--green);border:1px solid var(--green);color:var(--bg)}` hover brightness; incoming actions Decline(call-decline)+Accept(call-accept), outgoing only Cancel call(call-decline) (`style.css:612-645`, `index.html:371-389`).
- Fix: dedicated call action styles: soft translucent red decline/cancel style, solid green accept with bg-colored text, min-width128 (cancel button width auto/min128), min-height42, font13 weight500/calm, centered labels, hover states; keep Accept/Decline order.

**157. Call overlay avatar/eyebrow/title/subtitle spacing and animation differ.**
- Desktop: avatar container 76×76 background bg_hover/border rgba white .15/radius18/text ☎ size30 placed as first child of `column![avatar].width(Fill)` with no margin-bottom, followed immediately by eyebrow (no 8px gap), heading size23 via helper line-height1.5, subtitle immediately after heading with no top margin (`view.rs:968-1035`); card padding top30/right26/bottom24/left26 width360.
- Website: `.call-dialog{width:min(360px,100%);padding:30px 26px 24px;border:1px solid var(--border);border-radius:18px;background:var(--surface);text-align:center}`, `.call-avatar{display:grid;width:76px;height:76px;place-items:center;margin:0 auto 18px;border:1px solid rgba(255,255,255,.15);border-radius:18px;background:var(--bg-hover);color:white;font-size:30px;animation:ring-pulse 1.8s ease-in-out infinite}`, `.call-dialog .eyebrow{margin-bottom:8px}`, h2 23px letter-spacing-.5px, p margin-top7 color #999bad font13, `.call-actions{margin-top:25px;gap:10px}` (`style.css:564-625`).
- Fix: set avatar bottom margin18 centered, eyebrow bottom margin8, h2 line-height/letter-spacing 23px, subtitle margin-top7 font13 #999bad, actions top margin25 gap10 centered; keep card width360/padding30 26 24/border1 border/radius18/bg surface and implement ring-pulse effect if animation supported (opacity/scale fallback acceptable).

**158. Return-to-call button is a large labeled primary button instead of fixed 52×52 icon-only control.**
- Desktop: floating button built in `desktop()` (`view.rs:1404-1435`) is `button(row![icon(phone,20,c.text), optional text("· label").size(11)]).padding(12).style(ButtonKind::Primary)` inside container padding18 aligned bottom-right; shows label text, wide pill, no fixed 52px dimensions/min-height/fixed positioning, no hidden rule under settings/dialogs beyond `dialogs.is_empty` check.
- Website: `#return-to-call.return-to-call` contains only 22px phone SVG; CSS `position:fixed;z-index:36;right:max(16px,env(safe-area-inset-right));bottom:max(76px,calc(env(safe-area-inset-bottom)+60px));display:grid;place-items:center;width:52px;height:52px;border:1px solid var(--border);border-radius:12px;color:var(--accent-ink);background:color-mix(in srgb,var(--accent) 74%,var(--surface))`; hidden when visibleCall or body `.ui-modal-open` (`style.css:1029-1043,2406`, `app.js:1070-1072`).
- Fix: render fixed-position 52×52 icon-only square button centered phone SVG 22px, accent74% surface fill, ink color, border/radius12, right16 bottom~76, no label text; hide when call visible in active room, when any modal/dialog open, and under settings/profile overlays; clicking returns/selects call destination (restore server voice destination like website `#return-to-call` handler).

**159. Changing camera while active removes the existing capture before new device succeeds.**
- Desktop: `Field::Camera` saves setting, sets `call.camera_index`, then if active removes capture and own video entry and calls `capture(Camera)` (`state.rs:1096-1117`); if new camera fails to open, previous working camera is already stopped and `ended` error path resets capture.
- Website: `#media-camera.onchange` updates setting and if `visualTracks.camera` active calls `toggleVisual('camera', true)` (`app.js:3503-3506`); `toggleVisual(kind, replace=true)` obtains new getUserMedia stream first; on failure keeps previous track/state and shows camera error, only on success `setVisualTrack` stops previous track and replaces/renames (`:1481-1519,1423-1436`).
- Fix: capture new device first, on success swap handle/replace old capture and own preview/broadcast state, stop old capture after swap; on failure keep old camera running and show localized error/status, revert/keep UI selection consistent with active device.

**160. Own participant tile is only a fallback when no tiles were rendered instead of always included.**
- Desktop: `call()` iterates only `call.roster` to add tiles; own tile is created only in `if !rendered_any && own != 0` fallback (`view.rs:3496-3568`), so when other participants/roster entries exist without an own roster entry, no own tile appears.
- Website: `BelkaVoice.render()` builds `const current = preview ? available.members : [me, ...members.filter(m => m.user_id !== myId)]` (using `voiceMember(myId)` or fallback `{user_id:myId, username:session.username||"You", avatar_emoji:""}`) and renders tiles for `ordered` including self always (`voice-ui.js:284-313`).
- Fix: construct a current participant list that always includes self (with own profile/avatar/name fallback "You"/localized placeholder) followed by roster members excluding self, matching website order/rotation/focus behavior; avoid duplicate own tile if roster already contains self.

## F. Settings drawer (161-182)

**161. Settings drawer uses wrong background token and draws full border instead of left edge only.**
- Desktop: settings container `.width(400).style(... background:c.bg_dark, border width1 c.border radius0, all sides)` (`view.rs:4284-4296`), with `Colors::from` hard-coded bg_dark #171210 for OLED (`:150-154`).
- Website: `.settings-drawer{width:min(400px,92vw);padding:18px;overflow:auto;background:var(--bg-dark);border-left:1px solid var(--border)}` (`style.css:1723-1735`); runtime `applyUiTheme()` sets `--bg-dark` to theme background (`#110e0d` for OLED) and `--bg-darker` to surface (`#1a1513`) (`app.js:3649-3678`).
- Fix: derive `bg_dark` from runtime theme semantics (theme bg) and style drawer background = c.bg with only left-side 1px c.border; remove top/right/bottom borders; width min(400, 92vw) responsive via fixed/anchor layout in iced.

**162. Settings close button is 34px glyph button with 19px × instead of 38px icon-button/22px ×.**
- Desktop: header uses `glyph_button("×", "Close", Ui::Panel(Chat), 34, Plain)` (`view.rs:3762-3774`), giving 34×34 generic Plain button, `text("×").size(19)` and no centered container (`glyph_button` `:439-465`).
- Website: `#settings-close.icon-button` is `.icon-button{width:38px;height:38px;padding:0;border:1px solid var(--border);background:var(--surface);color:var(--text)}` plus `display:inline-flex;align-items:center;justify-content:center;line-height:1;font-size:22px` (`style.css:502-510,2455-2456`), glyph `×` as content; `.settings-head h2{font-size:16px}` (`:1739-1745`).
- Fix: 38×38 close button, padding0, surface bg/border c.border/radius12 (0 square), centered × font-size22 line-height1 optically centered, hover border accent/bg-hover; keep standard `Settings` h2 16px and header margin-bottom14.

**163. Settings sections are flat column spacing14 instead of bordered padded sections with gap8.**
- Desktop: `settings()` appends all controls into one `column` with `.spacing(14)` (`view.rs:3762-4297`); `settings_heading()` inserts a 1px line container + heading with top16/bottom2 padding (`:3720-3742`); controls inside sections share 14px gaps, no section bottom padding16/gap8.
- Website: every `<section class="settings-section">` uses `padding:16px 0;border-top:1px solid var(--border);display:flex;flex-direction:column;gap:8px` with `h3{font-size:11px;letter-spacing:.14em;text-transform:uppercase;color:var(--text-muted)}` (`index.html:398-500`, `style.css:1747-1759`).
- Fix: introduce settings_section helper/wrapper with top/bottom padding16, 1px top border, column gap8, heading 11px uppercase tracking .14em muted; build each website section separately (Profile, Privacy, Notifications, Voice messages, Interface theme, Nickname, Badge, Language, Administration, Sound and video) preserving order.

**164. Settings identity is a bordered clickable button opening profile instead of non-interactive website identity row.**
- Desktop: `button(row![avatar size18, display/username size15, "#id" size12 muted]).padding([5,7]).style(Plain).on_press(Ui::Profile(...))` (`view.rs:3782-3807`).
- Website: `#settings-identity` is a plain `<div class="settings-identity">` filled with `${avatar_emoji} <strong>${display_name||username}</strong> <small class="settings-id">#${account_no ?? id}</small>` (`app.js:3700-3704`), CSS `.settings-identity{display:flex;align-items:center;gap:6px;font-size:15px}`, `.settings-id{color:var(--text-muted);font-size:12px}` (`style.css:1777-1778`); no button/border/click handler.
- Fix: render non-clickable flex row (avatar emoji, bold/strong 15px display name, small muted 12px `#account_no` fallback id), no visible button border/background, remove profile-popover trigger from settings identity (or keep profile access via non-parity native affordance only if explicitly documented; website parity = non-clickable).

**165. Bio editor is single-line input without website textarea geometry/maxlength/count alignment.**
- Desktop: `input(app, "A few words...", &app.bio, Field::Bio)` (`view.rs:3808-3829`): generic single-line `text_input` size15 padding13×14 radius12, no max_length(100)/rows3, count in row with label size11.
- Website: `<label class="settings-label" for="settings-bio">About me <span id="settings-bio-count" class="settings-count">0 / 100</span></label><textarea id="settings-bio" maxlength="100" rows="3" placeholder="...">`; CSS `.settings-drawer textarea{width:100%;padding:9px 11px;background:var(--bg);border:1px solid var(--border);color:var(--text);font:inherit;resize:vertical}`, `.settings-label{font-size:12px;color:var(--text-muted);display:flex;justify-content:space-between}`, `.settings-section .ui-input{margin:2px 0 10px}` (`index.html:401-405`, `style.css:1760-1776,1784`).
- Fix: implement multi-line textarea (rows3 min height, padding9×11, bg bg/border c.border/radius12/font15/resize support or auto-grow) with maxlength100/validation, label row 12px muted with right-aligned count 12px and bottom margin10; save button below.

**166. Artist link in settings is plain non-clickable text instead of accent anchor column.**
- Desktop: when `profile.badge_url` starts http(s), pushes `label(app, "Artist link")` and `text(profile.badge_url.clone()).size(11).color(c.muted)` (`view.rs:3830-3836`); not clickable, 11px muted.
- Website: `#settings-link-row.settings-link` shown when `myProfile.badge_url` truthy (regardless scheme in JS): `<span class="settings-label">Artist link</span><a id="settings-link" href=url target="_blank" rel="noopener noreferrer nofollow">{url}</a>`; CSS `.settings-link{display:flex;flex-direction:column;gap:4px}`, `.settings-link a{color:var(--accent);font-size:13px;word-break:break-all}` (`index.html:406-409`, `app.js:3754-3761`, `style.css:1780-1781`).
- Fix: render artist-link column with muted 12px label and accent 13px clickable link/wrapped text that opens URL (safe external link policy/confirmation or direct if consistent), show whenever badge_url nonempty as site; allow word-break wrapping.

**167. Changing DM privacy select immediately saves unsaved bio instead of staging until Save Profile.**
- Desktop: Privacy DM select on_select dispatches `Ui::Run(Action::UpdateDmPolicy(...))` immediately (`view.rs:3888-3896`); `Action::UpdateDmPolicy` posts `/profile {bio: self.bio.trim(), dm_policy:value}` (`state.rs:4036-4039`), silently persisting unsaved bio edits in field; Save button separately posts `UpdateBio(app.bio.trim())` with current `dm_policy` (`view.rs:3837-3843`, `state.rs:4029-4034`).
- Website: `#settings-privacy` has no onchange handler; `saveProfile()` reads both `#settings-bio.value` and `#settings-privacy.value` and sends one `POST /profile {bio, dm_policy}` only on Save (`app.js:3830-3851`), reloads profile and shows inline `#settings-status` "Saved" clearing after 1.8s, errors in status.
- Fix: make DM policy select a staged local value; Save Profile sends one request with current bio + dm_policy, validates bio length/links client-side, disables/updates status, reloads profile fields and clears status; remove immediate DM policy API dispatch/unsaved overwrite.

**168. Privacy section includes an extra hint line not present on website.**
- Desktop: under presence select adds text `"Invisible — others see you offline"` size11 muted (`view.rs:3867-3871`).
- Website: Privacy section markup contains only `<h3>Privacy</h3>`, `<label class="settings-label">Presence status</label><select id="settings-presence">...`, and `<label ...>Who can message me</label><select id="settings-privacy">...` (`index.html:413-426`), no hint paragraph.
- Fix: remove that extra hint paragraph from Privacy section (or move information to docs/tooltip only if required); keep section gap8 rhythm matching site.

**169. Presence select change lacks website failure rollback and immediate own-status updates.**
- Desktop: select on_select dispatches `Ui::Run(Action::SetPresence(key))` (`view.rs:3856-3866`); Action SetPresence POSTs `/me/presence {status}` and only on error sets global status (`state.rs:3836-3839`), with no local previous-value snapshot/rollback or guaranteed update of own presence/profile/friends lists/roster/status dot; selected value derives `own_raw_status()`.
- Website: `$('#settings-presence').onchange` (`app.js:3853-3868`) stores `previous = myProfile?.presence_status || 'online'`, POSTs, on !res.ok resets `select.value = previous` and toasts server error, on success updates `myProfile.presence_status`, `presenceState`, calls `refreshStatusDot()`, `loadFriends()`, `BelkaDirectory.refresh()`/serverPresence.
- Fix: stage/update presence with previous value tracking; on failure restore select/state and show localized error toast/status; on success update own profile/presence source, friends/roster presence, status dot/identity without full reload, and reject/disable while pending if needed.

**170. Notifications button toggles a mute setting instead of requesting/enabling notifications with result feedback.**
- Desktop: Notifications section renders `action("Allow notifications", Ui::Mute(false), ButtonKind::Plain)` (`view.rs:3899-3907`); `Ui::Mute(mute)` sets `settings.mute=false` and saves (`state.rs:1369-1372`), no OS permission request or granted/denied feedback.
- Website: `#settings-notify-permission.secondary` handler (`app.js:3716-3721`) checks `Notification` support, awaits `Notification.requestPermission()`, and toasts localized "Notifications enabled"/"Notifications denied"; markup button text "Allow notifications" (`index.html:427-430`).
- Fix: implement native notification permission/enable flow (request OS permission or enable native notification channel where supported), report localized result status/toast, and avoid conflating with hidden mute toggle; keep button as website secondary style.

**171. Theme swatches show a checkmark overlay and wrong grid/border mechanics.**
- Desktop: settings theme choices builds row spacing10 align center; each swatch is a `stack!` of 34×34 colored container with border only selected (2px #d6d6d6) wrapped in transparent button, plus a selected `icon(check,16,dark)` overlay; wrapper uses tooltip and radius `c.radius`/10 (`view.rs:3920-3975`).
- Website: `.theme-swatches{display:grid;grid-template-columns:repeat(3,34px);gap:10px;margin-top:10px;justify-content:start}`; `.theme-swatch{width:34px;height:34px;border:2px solid transparent;border-radius:10px;cursor:pointer;background:var(--swatch)}` with colors #d6d6d6/#6fae88/#8fb9db and `.theme-swatch.selected{border-color:#d6d6d6}`; **no checkmark element** (`index.html:435-444`, `style.css:2422-2431`).
- Fix: render left-aligned 3-column grid of 34×34 swatches with 10px gap/10px top margin, 2px transparent border/selected #d6d6d6 border, radius10 (0 square? site square rule includes theme-swatch radius0), no checkmark icon overlay; preserve localized tooltip/aria titles.

**172. Theme hint text size is 9px instead of website `.ui-hint` 12px with spacing.**
- Desktop: hint under theme checkboxes uses `text(...).size(9).color(c.muted)` (`view.rs:3977-3984`), no top margin/gap sizing, and checkboxes follow directly in column spacing14.
- Website: hint `<p class="ui-hint">Background and accent change together — there is no separate color picker.</p>` with `.ui-hint{font-size:12px;color:var(--text-muted);margin-top:8px}` (`index.html:442`, `style.css:1595`, `app.js:3674` string), inside `.settings-section` gap8.
- Fix: render hint 12px muted line-height1.5 with 8px top margin/spacing; keep localized copy matching site, remove 9px styling.

**173. Square-buttons checkbox uses iced default-like styling instead of website custom checkbox geometry/colors.**
- Desktop: `check()`/`check_with()` use iced checkbox size18 with background c.bg unchecked, c.button checked, border c.border width1 radius4/0, text c.text (`view.rs:576-649`); Square buttons uses `check(app,"Square buttons",...)` inside section column spacing14 (`:3985-3990`), label text default checkbox size/color.
- Website: custom `input[type=checkbox]{appearance:none;width:18px;height:18px;margin:0 8px 0 0;vertical-align:-4px;border:1px solid var(--border);border-radius:5px;background:var(--surface);position:relative;cursor:pointer}`; checked `background:color-mix(in srgb,var(--accent) 78%,var(--surface));border-color:var(--accent)` with checkmark accent-ink; square-ui checkbox radius0; settings label `.settings-label` 12px muted with flex layout (`style.css:2527-2545,1760-1765`) and markup `<label class="settings-label"><input id="settings-square" type="checkbox"> Square buttons</label>` (`index.html:443`).
- Fix: style checkboxes 18×18, radius5/0 square, unchecked background c.surface, checked accent78%-mix surface + accent border + accent-ink check mark, 8px right margin; wrap settings checkboxes in `.settings-label` 12px muted regular row with correct vertical alignment; toggle behavior saves/applies immediately.

**174. Nickname section layout/hint/input/save button differs from website stacked form.**
- Desktop: `settings_heading(Nickname)`, hint size10 muted, label Display name, then single row `[input(size15 padding13×14), action("Save nickname", Plain 13px Medium padding9×12)]` spacing8 align center (`view.rs:3992-4014`); input has no min/max length attributes/UI.
- Website: section gap8 with `<p class="ui-hint">Login stays the same — only the display name changes. Once per hour.</p>` (12px muted, line-height1.5, margin-top8), `<label class="settings-label" for="settings-nickname">Display name</label>`, `<input id="settings-nickname" class="ui-input" type="text" minlength="2" maxlength="32" autocomplete="off">` (`.ui-input` full width padding10×12 bg bg border1 radius12 font15, margin2px 0 10px), then `<button id="settings-nickname-save" class="secondary">Save nick</button>` below (left aligned column) (`index.html:445-451`, `style.css:1760-1776,1599-1607`).
- Fix: stack hint/label/full-width nickname input/secondary Save button below (not inline row), enforce min2/max32 client-side (maxlength/validation), website hint 12px muted with top8 spacing, input padding10×12 margin bottom10, button secondary label matching site wording/localized keys, disable pending, update profile/identity on success via API.

**175. Badge request prompt copy/titles/maxlength/errors differ from website two-step flow.**
- Desktop: settings Badge button opens `PromptAction::BadgeArtistUrl`; `Dialog::Prompt` maps both ArtistUrl and ArtistNote to title "Request artist badge", labels "Link to your work (SoundCloud, DeviantArt, …)" and "Note for admins (optional)", MaxLength 64 for both (`view.rs:5051-5062,5085-5099`, `state.rs:2501-2517`); empty URL submission silently returns in prompt_submit; success status "Request sent to the administrators" and errors global toast.
- Website: `openBadgeRequest()` (`app.js:3870-3889`) prompts title "Artist badge request", label "Link to your work (SoundCloud, DeviantArt, …)", placeholder "https://", maxlength200; second prompt title "Note for admins", label "What do you do (optional)", maxlength200 (empty note allowed); if URL canceled/falsy returns; empty URL trim returns; POST `/badge/request {url,note}`; on failure alert title "Application not sent" with server error; on success toast "Application sent to Belka admins".
- Fix: give Artist URL/Note prompts distinct website titles/labels/placeholder/maxlength200, allow empty note cancellation/empty note behavior as site, disable submit/avoid duplicate requests while pending, show localized error alert/status on failure and success toast wording.

**176. Language section heading duplicated, auto option wording and select font differ.**
- Desktop: `settings_heading(app, "Interface language")` followed by `label(app, "Interface language")` (`view.rs:4046-4062`), duplicate identical heading+label; options labels `t.get("System")` vs site "System (auto)"; hint size11; select uses `pick_list` `text_size(13)`, padding9×11 (`:543-573,4047-4079`).
- Website: `<section><h3>Language</h3><label class="settings-label" for="settings-lang">Interface language</label><select id="settings-lang"><option value="">System (auto)</option><option value="en">English</option>...<option value="hi">हिन्दी</option></select><p class="ui-hint">Applied immediately, without reloading.</p></section>` (`index.html:457-468`); `.settings-drawer select{width:100%;padding:9px 11px;background:var(--bg);border:1px solid var(--border);color:var(--text);font:inherit}` with body 15px font (`style.css:1767-1776`).
- Fix: heading key "Language" localized separately from label "Interface language"; auto option label "System (auto)" (localized EN/RU/ZH/HI); select full width padding9×11 bg bg border c.border font15 (not 13), hint `.ui-hint` 12px muted line-height1.5; keep immediate language apply/persist behavior.

**177. Administration inputs use generic text fields/placeholders instead of website labeled number inputs with min/max/step constraints.**
- Desktop: when `admin && app.admin_loaded`, renders heading + raw `input(...)` controls using labels as placeholders (message limit, history limit, text channels, voice channels, voice limit, group limit, voice message limit) with generic size15 padding13×14, no numeric input/range/step enforcement (`view.rs:4081-4126`); admin section absent before loaded (only Loading label).
- Website: `#admin-limits-section.settings-section` (hidden until profile.is_admin, then `loadAdminLimits()` fills values) has `.settings-label` stacked display block margin-top8 labels with `<input class="ui-input" type="number">` constraints: msg 50–100000 step50; history 0–100000 step50; text channels 1–100; voice channels 1–100; voice room limit 2–200; group limit 2–500; voice message limit 0–100 step1 default10; then checkboxes weekly/autoupdate/webrtc and hint (`index.html:469-494`, `style.css:1785`).
- Fix: render website-stacked label + full-width `.ui-input` numeric fields (padding10×12 bg bg border c.border radius12 font15) with correct min/max/step defaults/validation, show values only after admin settings load, handle invalid input with localized status; keep checkboxes inline in settings-label rows; hiding section for non-admins.

**178. Administration action button classes/order/spacing differ from website.**
- Desktop: after admin fields pushes wrapping row `[Save limits Primary, Clear all messages now Danger]` and second row `[Check GitHub updates now Plain, Install GitHub updates Primary]` with `.spacing(8).wrap()` (`view.rs:4151-4181`), using generic action button styles.
- Website: `#admin-limits-section` buttons are `<button id="adm-save" class="primary">Save limits</button>` then `<button id="adm-clean-now" class="secondary adm-danger">Clear all messages now</button>` then `<button id="adm-check-updates" class="secondary">Check GitHub updates now</button>` then `<button id="adm-install-updates" class="primary">Install GitHub updates</button>`, each block/inline in section column gap8; `.adm-danger{color:var(--danger);border-color:var(--danger);margin-top:8px}` hover danger surface (`style.css:1786-1787`, `index.html:489-492`).
- Fix: render four buttons in website order/classes: primary Save limits, secondary danger-styled Clear all messages now (danger text/border, danger hover, top margin8), secondary Check updates, primary Install updates; ensure spacing/alignment/wrapping per settings column and busy/disabled feedback.

**179. Admin status line uses accent color/size12 instead of muted `.settings-status` line.**
- Desktop: `if !app.admin_status.is_empty()` pushes `text(status).size(12).color(c.accent)` (`view.rs:4182-4184`), color bright accent and rendered only when nonempty.
- Website: `<p id="adm-status" class="settings-status" role="status"></p>`; `.settings-status{min-height:16px;font-size:12px;color:var(--text-muted)}` (`index.html:493`, `style.css:1779`), always reserved 16px height, muted text (success/failure both muted/inline); errors shown there on failed save.
- Fix: render reserved min-height16 status line color c.muted 12px below admin buttons, populate from admin save/cleanup/update feedback with localized messages, clear after timeout as site behavior; avoid accent/hidden collapse.

**180. Sound and video button style differs and drawer appends a large non-website Connection section.**
- Desktop: Sound and video section uses `action("Devices, noise suppression, push-to-talk", Ui::OpenDialog(Dialog::MediaSettings), Plain)` 13px Medium padding9×12 (`view.rs:4239-4247`), then appends a full custom "Connection" section with heading, current connection text 14, explanation 11, switch buttons, extra hint 10 (`:4249-4282`) not present on website drawer.
- Website: `#settings-media` is `<button class="secondary">Devices, noise reduction, push-to-talk</button>` inside the final `.settings-section`; drawer ends after Sound and video; no Connection section in settings (`index.html:495-500`, `style.css:1597-1607,171-180`). Native connection switching must remain accessible from v0.4.2 flow.
- Fix: style Sound and video button as secondary (padding/colors/font/radius, localized exact wording), and move native Connection controls out of the website-parity section flow into a compact native footer/link or separate native dialog styled with website tokens so website sections/order/spacing remain 1:1; keep network/instance switching functional and documented.

**181. MediaSettings dialog frame/labels use generic modal layout instead of native #media-dialog styling.**
- Desktop: `Dialog::MediaSettings` rendered through `modal_frame` width620 bg_dark max-height660 padding20, body column gap12 with title `text("Sound and video").size(16).font(Bold)`, 12px label text above each `pick_list` (`view.rs:5318-5429`).
- Website: `<dialog id="media-dialog">` CSS shared `#key-dialog,#totp-dialog,#media-dialog{width:min(620px,calc(100vw - 32px));max-height:85dvh;margin:auto;padding:20px;border:1px solid var(--border);background:var(--surface);color:var(--text)}`, backdrop `color-mix(var(--bg) 82%, transparent)`; markup `<form method="dialog"><h2>Sound and video</h2><label>Microphone<select ...></select></label>...` each label display block margin12px 0, select display block width100% padding8px border1 border background bg color text; Close is `<button class="secondary">Close</button>` (`index.html:334-348`, `style.css:874-884,923-939`).
- Fix: render MediaSettings with website native-dialog dimensions/padding20/bg surface-runtime/border1/radius appropriate, h2 title per website text, labels block/stacked with nested full-width selects styled padding8px bg bg border c.border (or closest pick_list equivalent), checkboxes labels display block margin12px 0, Close as secondary button, backdrop shade matching color-mix bg82%; preserve device selection/status behaviors.

**182. Admin auto update-check banner is missing.**
- Desktop: no `/admin/update-check` call on profile load or `.admin-update-banner` rendering in view/state; admin updates only visible after manually clicking Settings "Check GitHub updates now" and reading text lines (`view.rs:4164-4231`).
- Website: `loadProfile()` calls `checkAdminUpdates()` once for admins: fetches `/admin/update-check`; if `server_update` or `apk_update`, appends `.admin-update-banner` fixed top14px left50% translateX(-50%) z-index1200 max-width min(92vw,520px) background var(--raised,var(--bg-dark)) color text border1 accent radius14 padding12×16 font14 line-height1.45 centered, showing localized lines for new server version/Android app version, click dismiss, auto-remove after 10s (`app.js:3604-3629`, `style.css:1793-1801`).
- Fix: add admin profile-load update check state/task (once per login/generation), render fixed top-center banner overlay with website geometry/colors/border/radius/click-dismiss and 10s timer, localized version templates through text.rs; keep Settings manual update buttons working and separate.

## G. Donation, Workshop, Public servers, Patch notes, Badge admin, Keys, TOTP, invites, login, native dialogs (183-200)

**183. Donation dialog is a generic modal column instead of website `.donation-page` and `.donation-method` structure.**
- Desktop: `Dialog::Donation` (`view.rs:4528-4667`) is a plain `column![text("Support Belka").size(20), hint(size12), method, hint, ...]` with spacing10, no `.donation-page` grid gap12, title styling size20, and the payment method is rendered as a full-width `button(...).padding(10).style(button_style(c, ButtonKind::Plain))` inside the column, so it gets generic surface/border padding rather than the website's border-top methods list and transparent row geometry; the hint texts use size11/12 and global modal width only (`Dialog::Donation => 520.0` at `:5799`).
- Website: `openDonation()` (`app.js:4002-4113`) creates `div.donation-page` and `div.donation-methods`; CSS `.donation-page,.donation-config{display:grid;gap:12px}`, `.donation-methods{display:grid;border-top:1px solid var(--border);padding-top:8px}`, `.donation-method{display:grid;grid-template-columns:35px minmax(0,1fr) auto;align-items:center;gap:9px;min-height:47px;padding:5px 4px 5px 0;border:0;border-radius:12px;background:transparent;color:var(--text);text-align:left}`, `.donation-icon{display:grid;place-items:center;width:35px;height:35px;border-radius:12px;background:var(--bg)}`, button `disabled` opacity `.53` with hidden arrow, `.donation-page .ui-hint{margin:0;line-height:1.4}`, `.ui-dialog:has(.donation-page,.donation-config)` background surface padding `clamp(14px,4vw,22px)` (`style.css:1044-1079`).
- Fix: render the Donation body as a website `.donation-page`-equivalent gap12 layout under the standard `.ui-title` modal header; wrap the method in a border-top padded container with a transparent min-height47 grid row, 35×35 bg `--bg` icon box, 18px stroke SVG, strong label + small detail (`margin-top:3`, muted), right `›` arrow; disable the row and hide arrow/opacity .53 when no template, use website hint margins/line-height, and remove the extra "Loading…" label by using the website status line for loading/errors.

**184. Donation developer section adds non-website Copy buttons and uses wrong code typography/layout.**
- Desktop: `Dialog::Donation` (`view.rs:4627-4665`) wraps BTC/ETH/USDT rows in a plain `container(column![heading size12 c.muted, rows]).spacing(5).padding(9).width(Fill).style(plain_container(c, c.bg))`; each row has token label size11 accent, address size10, `horizontal_space()`, and a `label_action("Copy")` button; rows use spacing6 and no border-top divider.
- Website: `.donation-dev{margin-top:14px;border-top:1px solid var(--border);padding-top:10px}`, `.donation-dev-row{display:flex;gap:8px;align-items:baseline;font-size:12px;margin:4px 0}`, `.donation-dev-row span{color:var(--text-muted);min-width:40px}`, `.donation-dev-row code{color:var(--text);word-break:break-all}` (`style.css:1788-1791`); markup uses plain `<span>BTC</span><code>...</code>` rows with no Copy controls and no bordered card (`app.js:4014-4019`).
- Fix: render a border-top developer block with 14px top margin/10px top padding, muted 12px token labels (`min-width:40px` alignment), 12px normal text-colored `code` addresses that wrap anywhere, 8px row gap/4px vertical margin, and remove the Copy buttons/card padding (or, if native copy convenience is required, keep it visually outside the parity layout without altering row geometry).

**185. Donation proof prompts use 64-character limits, generic completion wording, and lack website sequential prompt semantics.**
- Desktop: `PromptAction::DonationProofUrl` and `DonationProofName` use shared modal prompt (`view.rs:5039-5049,5095-5098`) with `max_length = 64`, generic Cancel/Done actions, title `Prove donation` and fields `Where did you send the donation?` / `With what name did you send it?`; state pops the first prompt and pushes the second only after non-empty value (`state.rs:2474-2505`), then dispatches `Action::RequestBadge("sponsor")`; success toast is the generic `"Request sent to the administrators"` (`state.rs:3721,3728`) and errors use the generic global failure toast.
- Website: donation proof handler `body.querySelector('.donation-proof').onclick` (`app.js:4067-4075`) calls `BelkaUI.prompt({title:'Пожертвовать', label:'Куда отправили пожертвование?', maxlength:200})`, returns if cancelled/empty, then `BelkaUI.prompt({title:'Доказать пожертвование', label:'С каким именем отправили?', maxlength:200})`, returns if cancelled/empty, then `POST /badge/request {kind:'sponsor', url:trim, note:trim}`; success `toast('Пожертвование отправлено на проверку')`, failure `toast(await errorText(reply), 'error')`.
- Fix: set both donation proof prompts max length 200 with the website's distinct titles/labels, preserve cancel-vs-empty behavior, send trimmed values, show localized donation-specific success toast ("Donation submitted for review") and error feedback instead of the generic badge request message; keep the second prompt skipped on cancel/first-empty as website does.

**186. ConfigurePayment dialog uses separate generic modal/input styling, misses legacy-link prefill, and lacks website maxLength/prefill/flow semantics.**
- Desktop: `Dialog::ConfigurePayment` (`view.rs:4670-4689`) renders title size20, hint size12, generic `input(app,"Donation link",...)` (no 1000-char limit, generic padding13×14), and left-aligned Save/Cancel generic action buttons; `open_dialog(ConfigurePayment)` sets `self.donation_url = info.url.clone()` (`state.rs:2356-2361`), ignoring legacy `links` (`sbp/card/eur/usd`) that the website would prefill.
- Website: admin "Configure payment" opens a modal titled `Настроить оплату` with body `div.donation-config` containing `.ui-hint` hint and `<label>Donation link<input class="ui-input" maxlength="1000"></label>` (min-width0/min-height44 grid label gap4 13px muted), prefilled from `effectiveChoice()[2]` so the currently effective URL from `url` or legacy `sbp/card/eur/usd` is shown; actions are Cancel then Save(primary), and Save sends `POST /donation {url, links:{sbp:'',card:'',eur:'',usd:''}}`, updates method row and toasts saved (`app.js:4082-4113`, `style.css:1050-1054`).
- Fix: use standard modal `.ui-title` title, grid gap12 config body with label above full-width min-height44 input capped at 1000 chars, prefill from effective donation choice (url else first legacy link), right-aligned Cancel/Save actions, disable/update busy state, post cleared legacy links, and refresh the underlying donation method/status with localized success/error feedback.

**187. Workshop modal uses generic card/button layout, undersized feature bullets, and only arrow clickable instead of full clickable `.workshop-platform` anchor.**
- Desktop: `Dialog::Workshop` (`view.rs:4809-4871`) renders title as `text(format!("🔨 {}", ...)).size(20)`, hint size12, three separate `text("• …").size(11)` paragraphs, a plain card `container(row![icon(android,34), column![...], label_action("›", Ui::Link(download), Primary)])` with padding10/style `plain_container(c, c.bg)`, version line format `"Android version: X (Y)"` size12 muted, footer size11 and generic Close action; only the arrow button is clickable.
- Website: `openWorkshop()` (`app.js:3965-4001`) uses standard modal title `🔨 Belka Workshop`, body `.workshop-page` grid gap12: `.ui-hint` paragraph, `<ul class="workshop-features">` with `padding-left:18;color:muted;font-size:13;line-height:1.55` bullets, `.workshop-platforms` grid gap10, each platform an `<a class="donation-method workshop-platform" download>` with `display:flex;align-items:center;gap:12px;width:100%;text-align:left;text-decoration:none`, `.donation-icon` 35×35 box + 34px Android SVG, `<strong>` download label and `<small>` detail, right `›`; version line `.workshop-version` loaded async from `/updates/android` in sentence form `Сейчас на сервере Android-версия {versionName} ({versionCode}).`; footer `.ui-hint`; modal Close action only (`style.css:1024-1028,1078-1079`, `app.js:3980-3996`).
- Fix: rebuild Workshop body as website workshop-page grid gap12 with a real bullet list at 13px/1.55/muted/padding-left18, platform link rows matching donation-method flex/grid geometry with icon box and strong/small copy, make the entire platform row open the APK download (native external/download handler), format the version sentence with localized template and loading/error behavior, and use the standard modal title/action layout.

**188. Public servers dialog card layout, loading/error states, and extra Refresh button differ from website `.public-servers`/`.public-server`.**
- Desktop: `Dialog::PublicServers` (`view.rs:4459-4526`) puts title inside a scrolling column as `"Belka public servers"` size20, spacing8, cards as vertical columns (`name size15`, owner/members size11, action row underneath) wrapped in `container(card).padding(10).style(plain_container(c,c.bg))`; when list empty it always shows "No servers yet. Create the first one!" with no loading or load-error state, fetch errors only become global status (`state.rs:2254-2257`); footer has an extra `Refresh` action button not present on website.
- Website: `openPublicServers()` (`app.js:4115-4190`) opens a modal title `Публичные серверы Belka`; body `div.public-servers` starts `Загрузка…`, on failure `Не удалось загрузить список.`, empty `Пока ни одного сервера. Создайте первый!`; CSS `.public-servers{display:flex;flex-direction:column;gap:8px;max-height:54vh;overflow:auto}`, `.public-server{display:flex;align-items:center;justify-content:space-between;gap:10px;padding:10px 12px;border:1px solid var(--border);border-radius:14px;background:var(--bg)}`, `.public-server-copy{display:flex;flex-direction:column;gap:2px}`, copy `<strong>` name + `<small>` owner · N participants; actions are inline right-aligned buttons (Open/Join + admin/owner Delete), no Refresh button; modal has only Close action (`style.css:1819-1831`).
- Fix: render modal title/body/actions via standard helpers with loading, error, empty and loaded states; lay out each server as horizontal space-between row with bordered radius14 bg `--bg` card, strong/small copy column, right-aligned Open/Join and Delete buttons; remove extra Refresh button (reload on open and after actions instead) and use localized strings for all states.

**189. Public servers Join keeps the dialog open, does not select the joined server, and lacks website joined-delete/confirm behavior.**
- Desktop: `Ui::Run(Action::JoinPublicServer(id))` posts `/public-servers/{id}/join` (`state.rs:3976-3979`); on `Ui::Finished` it refreshes lists, then because the last dialog is still `PublicServers`, it pushes `load_public_servers()` and leaves the modal open (`state.rs:1615-1618`), shows generic toast `"You joined the server"` (`state.rs:3722`) and does not select/open the newly joined server; the Open action uses `Action::OpenServer` which is a no-op in `Action::OpenServer(_) | CreateInvite(_) => Ok(None)` (`state.rs:3986`) leaving modal open and relying on refresh.
- Website: `openPublicServers()` (`app.js:4148-4180`) for joined servers calls `closePublicServers()` then finds `servers` and `selectServer(known)` or `await loadServers()`; for Join disables the button, POSTs join, on error alerts title `Не удалось вступить` and re-enables, on success `await loadServers()`, closes modal via `BelkaUI.closeAll()`, then selects the joined server (`selectServer(joined)`).
- Fix: implement OpenServer to close the dialog and select the server/conversation like website; on Join disable pending button, on error show localized alert/status and re-enable, on success refresh servers, close the dialog, select the joined server and show joined success feedback; remove generic join toast/open-modal behavior.

**190. Patch notes modal lacks website loading/error/article divider formatting and uses non-preline small body text.**
- Desktop: `Dialog::PatchNotes` (`view.rs:4416-4458`) renders title size20 in a column spacing10, shows "No patch notes yet" whenever vector empty (including during load), fetch errors only go to global status toast (`state.rs:2249-2252`), each note renders heading size15 and body size12 muted without list separators, article padding, or preserved newlines; loading admin form is always shown immediately below if `is_admin`, and Close is generic Plain action inside the scroll column.
- Website: `openPatchNotes()` (`app.js:3230-3295`) modal title `Что нового` (standard `.ui-title`16), `#patch-list` starts with `.ui-hint` `Загружаем…`, replaces with `Патчноутов пока нет` or error text in `#patch-list`; each note is `<article class="patch-note">` containing `<h3>` `{version||'Обновление'} — {title}` and `<div class="patch-note-body">`; CSS `.patch-note{padding:10px 0;border-bottom:1px solid var(--border)}`, `.patch-note h3{margin:0 0 6px;font-size:15px}`, `.patch-note-body{white-space:pre-line;color:var(--text-muted);font-size:13px;line-height:1.45}`; dialog `#patch-dialog` width `min(92vw,440px)` max-height82dvh padding20×22 bg surface border1 radius `var(--radius,18px)`, h2 19px margin0 0 6px, h3 14px margin14 0 4px; body scrolls inside dialog (`style.css:2316-2361`, `index.html:350-362`).
- Fix: add explicit loading/error/empty/loaded patch state rendered inside the dialog at website hint/error colors; render notes as separated articles with 10px vertical padding, bottom border, 15px heading margin-bottom6, 13px muted pre-line body with line-height1.45; preserve version/title fallbacks and standard modal title/actions/backdrop sizing.

**191. Patch notes admin controls lack website textarea/edit-existing flow, char limits, inline status, and empty-body guard.**
- Desktop: `Dialog::PatchNotes` admin block (`view.rs:4438-4456`) places a single label `"Add patch note"` then single-line generic `input`s for Version/Title/Text (body is not a multi-line textarea, no 32/160/20000 limits) and a primary `Add patch note` button that dispatches `Action::PatchNoteCreate` directly with trimmed values; there is no button to edit an existing note even though `Action::PatchNoteSave` exists in state (`state.rs:4043-4058`), no client check for empty body, and no admin status line (feedback goes to global toast via `pending_success`/status).
- Website: `openPatchNotes()` (`app.js:3262-3295`) renders admin edit button `Изменить (админ)` on every article; clicking replaces it with `<textarea class="ui-input patch-edit-area" rows="8" maxlength="20000">` prefilled with note.body plus primary `Сохранить`; Save ignores empty trimmed text, disables button while awaiting `POST /patch-notes/{id} {body}`, reloads notes on success, on error re-enables and toasts error. Admin create form `#patch-admin-form` has heading `Новая запись (админ)`, labels+inputs with maxlength32 (`#patch-version`, placeholder 2.10), maxlength160 (`#patch-title`), `textarea rows=6 maxlength20000` (`#patch-body`), button `Добавить запись`, and `#patch-admin-status.settings-status`; create handler (`app.js:3319-3336`) shows `Текст пустой` in admin status when body empty, posts trimmed version/title/body, clears body and reloads, shows error in admin status (`style.css:2326-2343`).
- Fix: implement website admin create form with h3 heading, labeled version/title inputs at 32/160 limits and multi-line 6-row body textarea capped at 20000, inline reserved status line; guard empty body with localized "Text is empty"; add per-note admin Edit control that swaps in 8-row 20000-cap textarea plus primary Save, disables while pending, updates/restores note list on success and reports errors inline/toast as website.

**192. Badge admin requests list uses flat concatenated cards instead of website `.badge-request` panel/loading/row structure.**
- Desktop: `Dialog::BadgeRequests` (`view.rs:4719-4778`) renders title size20 inside scrollable list spacing8, empty `"No pending requests"` with no loading/error state (fetch error goes global status at `state.rs:2267-2270`), each card is a column of `format!("{avatar} {name} · {kind} · {status}")` size14, plain muted url size11, optional note size11, padding10 `plain_container(c,c.bg)`; actions are inline when admin+pending.
- Website: `openBadgeAdmin()` (`app.js:3891-3963`) opens modal title `Проверка заявок на значки` with host `.badge-admin-panel` initially `Загрузка заявок…`; error replaces host text with message; empty shows `<p class="ui-hint">Заявок нет.</p>`; each request is `div.badge-request` with `.badge-request-head` flex space-between (avatar + display name, right `.badge-request-status` muted 11px uppercase), sponsor rows show `Пожертвование · url` paragraph plus hint `Имя: note`, artist rows show accent `<a class="badge-request-link" target=_blank rel=noopener noreferrer nofollow>url</a>` and optional hint note; CSS `.badge-admin-panel{display:grid;gap:8px;max-height:60dvh;overflow:auto}`, `.badge-request{padding:10px;border:1px solid var(--border);border-radius:14px;margin-bottom:8px;display:flex;flex-direction:column;gap:6px}`, `.badge-request-link{color:var(--accent);font-size:12px;word-break:break-all}`, `.badge-request-actions{display:flex;gap:6px}` (`style.css:1369,1802-1814`).
- Fix: add loading/error/empty states inside the panel, style requests as bordered radius14 10px cards with gap6, separate header row with status uppercase 11px right aligned, sponsor vs artist content formats with clickable accent link for artist URLs and localized kind/name/status labels, and keep actions row at bottom.

**193. Badge review buttons use generic action styling, have no busy disable state, and show generic review feedback instead of website approve/decline behavior.**
- Desktop: `Dialog::BadgeRequests` (`view.rs:4749-4766`) renders `action("Approve", Primary)` and `action("Decline", Plain)` buttons (13px Medium, padding9×12 generic action style) with no disabled/busy state; on click dispatches `Action::ReviewBadge`, and success maps to generic toast `"Badge request reviewed"` (`state.rs:3727`) then `Finished` reloads badge requests if last dialog (`state.rs:1617-1618`) while errors go global status toast.
- Website: `loadBadgeRequests()` (`app.js:3935-3959`) renders `.badge-request-actions` with two `.ui-button` controls: Approve class `primary` label `Принять`, Decline class `danger` label `Отклонить`; on click disables every control in the actions row, POSTs `/badge/requests/{id}/review {approve}`; on failure re-enables all controls and shows `BelkaUI.alert(await errorText(res), {title:'Ошибка'})`; on success toasts specific `Значок выдан` or `Заявка отклонена`, calls `loadBadgeRequests(host)` and `loadProfile()`.
- Fix: style review controls as website `.ui-button primary` and `.ui-button danger`, disable both during the request, on failure restore them and show localized error alert/status, on success show approve-specific vs decline-specific toast, reload the requests panel and profile; keep modal open and current list scroll position.

**194. Keys dialog adds non-website reset-pin buttons, splits peer fields across lines, and misses website `.ui-dialog`/`#key-list` formatting.**
- Desktop: `Dialog::Keys` (`view.rs:4953-4981`) shows title `Verify keys` size20, intro text size12 muted, then for each `app.key_peers` displays `text(peer.username).size(14)` and fingerprint `text(key).size(12).color(c.muted)` as separate column children, followed by a second loop of `label_action("{username}: Reset pinned key", Ui::Confirm(Action::ResetPin(...)))` buttons; list is in a generic scrollable column spacing10 with generic Close action; peers are stored from the conversation key fetch and dialog is pushed only after fetch success (`state.rs:1880-1887,4075-4100`), with fetch errors shown as global status toast.
- Website: `showKeys()` (`app.js:2413-2428`) fetches `/conversations/{id}/keys`, builds `<li>` rows with text `${member.avatar_emoji} ${member.username}: ${fingerprint}`, replaces `#key-list` children and opens `<dialog id="key-dialog">`; dialog markup `<form method="dialog"><h2>Ключи участников</h2><p>Сверьте отпечатки с участниками через другой доверенный канал.</p><ul id="key-list"></ul><button class="secondary">Закрыть</button></form>` (`index.html:311-318`); CSS `#key-dialog,#totp-dialog,#media-dialog{width:min(620px,calc(100vw - 32px));max-height:85dvh;margin:auto;padding:20px;border:1px solid var(--border);background:var(--surface)}`, backdrop `color-mix(in srgb,var(--bg) 82%,transparent)`, `#key-list{padding:12px 0;list-style:none;overflow-wrap:anywhere}`, `#key-list li{padding:6px 0}` (`style.css:874-900`); on fetch error message is written to `#message-status`, no reset-pin controls in dialog.
- Fix: render a single formatted line per member including avatar emoji, username, colon and fingerprint in a 12px vertical padded list (6px item padding, wrap anywhere) matching website dialog body and Close secondary action; remove the inline Reset pinned key controls from this parity dialog (keep key-pin management in a separate native/security surface if required), and surface fetch errors inline/toast consistently rather than altering row structure.

**195. TOTP dialog has wrong form structure/instructions, masked numeric code, no inline status, and logs the user out on success instead of website reconnect flow.**
- Desktop: `Dialog::Totp` (`view.rs:4367-4390`) renders title size20, password input first, optional label `"Enter this setup key in your authenticator app."` plus secret as plain text size18, then when enabled or secret present a `Two-factor code` input with `.secure(true)`; submit label varies `Show setup key`/`Enable two-factor authentication`/`Disable two-factor authentication`, and actions are submit + Close Plain in a wrapping row; there is no instructions paragraph, no status line inside dialog, and state pushes the dialog with `{enabled, secret:None}` (`state.rs:1829-1843`); prepare result stores secret (`state.rs:1846-1861`), errors set global `self.status` toast (`state.rs:1864-1866`), and successful enable/disable calls `disallow_restoration/reset/forget_saved` and tells the user to log in again (`state.rs:1852-1860`).
- Website: `#totp-dialog` form (`index.html:321-331`, `showTotp()` `app.js:1685-1745`) has h2 `Двухфакторная аутентификация`, `#totp-instructions` text (`Для отключения введите пароль и новый код...` or `Приложение-аутентификатор будет создавать одноразовые коды...`), hidden `code#totp-seed` accent select-all block, password label/input, hidden conditional label `Код из приложения` with plain numeric text input `inputmode=numeric maxlength=6`, `#totp-status` error line, primary submit, secondary Close; prepare updates instructions to `Добавьте ключ в аутентификатор: TOTP, 6 цифр, 30 секунд. Затем введите код.`, shows seed/code and submit `Включить 2FA`; success sets `totpEnabled`, closes dialog, closes/reopens WS (`connectWs()`), sets `#message-status` `2FA включена.`/`2FA отключена.`, never logs out; errors write inline `#totp-status` (`app.js:1699-1745`; `style.css:874-922`).
- Fix: implement website TOTP form structure/copy with instructions paragraph, hidden seed `<code>` styled accent/selectable, password field, conditional numeric code label/input (not password-masked), inline status line, primary/secondary buttons; show seed/instructions/labels per prepare/enable/disable state; on success update profile/totp state, reconnect control socket, show localized 2FA enabled/disabled message without clearing session/keyring, and show errors inline in dialog.

**196. Join server invite prompt joins immediately without website preview confirmation card, does not select joined server, and uses generic failure toast.**
- Desktop: `PromptAction::JoinInvite` prompt (`view.rs:5003-5008,5093`) validates non-empty then `self.dialogs.pop(); self.invite = value; self.action(Action::JoinServer)` (`state.rs:2422-2430`), which parses URL/query or code and directly POSTs `/invites/{code}/join` (`state.rs:3807-3835`); on success `Finished` refreshes lists (`state.rs:1615-1622`) and shows generic `"You joined the server"` toast (`state.rs:3722`) without fetching preview, showing confirm modal, selecting the server, or clearing invite query; errors use generic global status.
- Website: `joinServer(code, confirmed=false)` (`app.js:1961-1992`) first GETs `/invites/{code}`, builds `.invite-card` with `${server_name} · ${member_count} участников`, shows modal title `Приглашение на сервер` with actions Cancel(danger? default) + Join(primary), returns on cancel; then POSTs `/invites/{code}/join`, reads returned server, prepends to `servers` list, calls `selectServer(server)`, removes `invite` query param from history; on any error `BelkaUI.alert(e.message, {title:'Не удалось вступить'})`; `#btn-join-server` prompt (`app.js:4287-4297`) trims value, extracts `invite` query via URL.canParse/searchParams else treats value as code, then calls `joinServer(code)`.
- Fix: after prompt submit fetch `/invites/{code}` preview, keep prompt/modal state busy, then push a website-style confirmation modal with `.invite-card` preview (`server name · N participants`) and Cancel/Join actions; on confirm POST join using returned server to refresh and select/open that server, close confirmation, show localized joined feedback and clear stale invite state; on errors show localized join alert/status with title "Could not join" and do not show generic joined toast.

**197. Login screen adds an extra native back button inside the card, duplicates errors in inline + toast, and uses non-website hint/spacing/button details.**
- Desktop: `login()` (`view.rs:1149-1285`) always pushes a full-width `"Go back to instances"` Plain button after the login/register row, uses height40/padding8×12 for all three buttons, puts hint (`size12 c.hint line-height1.7`), `error_line` and `stats_line` into the same `column` with spacing13, and uses inline `error_line` sourced from `app.status` (only when non-empty, else zero-height `Space`); `view()` independently renders `app.status` as a bottom-right toast whenever non-empty (`view.rs:903-938`), so authentication errors appear both in the card and as a toast; Register is disabled whenever `needs_totp` (`view.rs:1203`), unlike website.
- Website: `#login-screen` markup (`index.html:54-84`) has `.login-box` (width `min(420px,100%)`, padding38, border1 border, radius18, bg surface), centered `.login-brand` logo+Belka h1 size30 letter-spacing -1.2 margin-bottom30, standard inputs width100% padding13×14 margin-bottom13, `.login-buttons{display:flex;gap:10px;margin-top:5px}` with `.login-buttons button{flex:1}`, `button.primary` Login and `button.secondary` Register (min-height40, weight650), then `.hint` `margin-top:20px;color:#a3a3a9;font-size:12px;line-height:1.75`, `#login-error.error` inline status color `#ff8291`, `#login-stats.login-stats` `margin-top:10px;font-size:12px;color:var(--text-muted)`; no back-to-instances button inside card, no toast duplicate; Register remains clickable except during in-flight busy (`app.js:1589-1641,3339-3340`; `style.css:72-191,852,1561`).
- Fix: keep the v0.4.2 server picker reachable from a native affordance outside the website login card (e.g. small footer/link outside `.login-box` styled with website muted link tokens) instead of the extra full-width button inside the card; suppress status toast while on login/startup and render only inline `#login-error`-equivalent; match button group flex/gap5 margin, button weight650/min-height40, hint margin-top20 12px/1.75 `#a3a3a9`, stats margin-top10, input margins/focus; allow Register when not busy even if TOTP prompt is shown; match website auth error/loading inline text.

**198. Logout resets local state and forgets credentials before server logout, shows misleading busy Connecting state, and does not leave active calls/voice as website does.**
- Desktop: `Ui::Logout` (`state.rs:1139-1162`) snapshots `online`, calls `disallow_restoration()`, `reset()` (which immediately `stop_call()`/`clear_chat()`, clears dialogs/lists, `self.ctl=None`, `busy=false` etc. `state.rs:3155-3238`), then if old online exists sets `self.busy = true` and spawns `forget_saved(network, online.clone()).await` BEFORE `post_empty("/logout")` with a 4-second timeout; while this runs view shows login with `busy=true`, so Login button reads `"Connecting…"`; `SignedOut` only clears busy (`state.rs:1163`); local `reset()` does not explicitly send website leave/end-call notices before clearing (only drops local call/media), and subsequent status clearing can erase login-error context.
- Website: `logout()` (`app.js:1644-1684`) first ends active call or leaves voice (`if (callState !== 'idle') endCall(); else if (voiceConversationId !== null || voiceJoining) leaveVoiceChat();`), then awaits `POST /logout` BEFORE `BelkaCrypto.forget()` (comment notes server must recognize token first; failure still proceeds locally), then forgets key/session, clears `cryptoSession/myId/availableCalls/messageMute/servers`, resets home, clears key list, closes key/totp dialogs, clears search/results, closes ws, stops polling/social sync, shows `#login-screen` / hides chat screen, clears password/totp fields and hide TOTP input/error; login screen shows normal `Войти` button with no Connecting state; logout button is a muted `.link` in account controls (`index.html:174`, `.link` styles).
- Fix: on logout first notify active call/voice leave/end using existing media/session commands while online, then perform `POST /logout` before deleting keyring/device session (best-effort with timeout; always finish local cleanup on failure), do not set login `busy`/Connecting label during cleanup, suppress residual toast/status on login, clear password/TOTP/search/dialogs/WS/media state like website, and reset to clean login screen with normal Login/Register buttons; audit guest-account behavior remains compatible.

**199. Native AddServer/SwitchNetwork dialogs and instances picker ignore website modal title/action ordering/button hierarchy.**
- Desktop: `Dialog::AddServer` (`view.rs:4902-4929`) renders title `"Your server"` size20, generic input, then actions in left-to-right order `This is Clearnet`(Primary), `This is Yggdrasil`(Plain), `Cancel`(Plain), all generic `action` padding9×12 Medium; `Dialog::SwitchNetwork` (`view.rs:4873-4901`) uses title `switch_to_question` size20, multiline text size13, then `switch_to` Primary followed by `Cancel`; `instances()` (`view.rs:1290-1401`) builds a 560px card padding28 with header title size24 + top-right Plain Back button and generic full-width Plain list buttons/Add server button; modal frames use `bg_dark` + generic `action`/heading sizes rather than website `.ui-dialog` `.ui-title` `.ui-actions` conventions/order (Cancel left, primary/danger right, gap14, margin-top22, title16 margin-bottom14, body margin-bottom14; `style.css:1568-1623,1665,2466`, `ui.js:82-150`).
- Website: all Belka modals and confirms use `BelkaUI.modal`/`confirm` with title16 `.ui-title`, body `.ui-body` margin-bottom14, right-aligned `.ui-actions` gap14 margin-top22, Cancel on left then primary/danger on right (`ui.js:82-150`, `style.css:1593,1612-1623`); native-only server chooser/network switching has no website DOM, so its parity reference is the website's modal surface/button typography/tokens and left-to-right Cancel → confirm ordering, with `button.primary`/`button.secondary` min-height40 weight650 and input `.ui-input` width100% padding10×12 bg bg border1 border radius12 font15.
- Fix: style these native dialogs and instances picker with website `.ui-dialog`/`.ui-title`16/`.ui-body`/`.ui-actions` geometry and runtime theme tokens, use standard right-aligned actions with Cancel left and confirm action right (danger only for destructive), use `.ui-input` sizing and button primary/secondary visuals consistently, align instances picker header/actions/rows with the same type scale/spacing/button hierarchy, while preserving all v0.4.2 server-selection, add-server, switch-network and confirmation behaviors.

**200. Invite link dialog uses generic title/hint/input/button layout and generic copy feedback instead of website `.ui-invite` modal.**
- Desktop: `Dialog::InviteLink(link)` (`view.rs:4779-4808`) renders title `text("Invitation link").size(20)`, hint `"Valid for 24 hours, single use."` size12 muted, a custom read-only-looking `text_input` size13 padding10×12, then `Copy link` Primary + `Close` Plain actions in a left row; `Ui::Copy(text)` only sets `self.status = "Copied"` (`state.rs:2315-2316`), with no failure/manual-selection fallback or website-specific copy wording, and opening it pushes the dialog directly on top of the server list (`state.rs:2271-2277`).
- Website: `showInviteLink(link)` (`app.js:1926-1955`) opens a standard modal titled `Server invitation` whose body is `div.ui-invite` (`display:flex;flex-direction:column;gap:6px`, `style.css:1682`) containing a read-only `.ui-input` (width100%, padding10×12, bg bg, border1 border, radius12, font inherit) plus `.ui-hint` `"One-time link, valid for 24 hours."`; modal actions are right-aligned `Copy`(primary) then `Close`(default). Copy uses `navigator.clipboard.writeText`, toasts `"Link copied"` on success, and on failure selects the field and toasts `"Select and copy manually"`.
- Fix: use website modal title/body/actions with `.ui-invite` gap6 column, full-width read-only `.ui-input` field and `.ui-hint` one-time/24-hour wording, right-aligned Copy(primary)+Close; implement copy with localized `"Link copied"` success toast and clipboard-failure fallback that focuses/selects the link field and shows localized manual-copy guidance instead of generic `"Copied"`.
