use std::sync::atomic::Ordering;

use chrono::{DateTime, Local};
use iced::{
    Alignment, Background, Border, Color, ContentFit, Element, Length, Shadow, Theme, application,
    font::Weight,
    widget::{
        Space, button, checkbox, column, container, horizontal_space, image, mouse_area, pick_list,
        row, scrollable, slider, stack, svg, text_input, tooltip,
    },
};

use crate::{
    connection::{default_endpoint, network_name},
    state::{
        Action, App, Call, CallPhase, ChatMessage, ConsoleTab, Dialog, Field, Panel, ProfileAnchor,
        PromptAction, PromptState, Startup, TotpAction, Ui, effective_presence,
    },
};
use belka_media::video::Source;
use belka_protocol::Network;

pub fn ui_font(weight: Weight) -> iced::Font {
    iced::Font {
        weight,
        ..iced::Font::with_name("Noto Sans")
    }
}

fn text<'a>(value: impl iced::widget::text::IntoFragment<'a>) -> iced::widget::Text<'a> {
    iced::widget::text(value)
        .font(ui_font(Weight::Normal))
        .line_height(1.5)
        .shaping(iced::widget::text::Shaping::Advanced)
}

fn heading<'a>(value: impl iced::widget::text::IntoFragment<'a>) -> iced::widget::Text<'a> {
    text(value).font(ui_font(Weight::Bold))
}

fn eyebrow<'a>(value: impl iced::widget::text::IntoFragment<'a>) -> iced::widget::Text<'a> {
    text(value)
        .size(9)
        .font(ui_font(Weight::Bold))
        .line_height(1.3)
}

fn clean_scrollable<'a>(content: impl Into<Element<'a, Ui>>) -> scrollable::Scrollable<'a, Ui> {
    scrollable(content).direction(scrollable::Direction::Vertical(
        scrollable::Scrollbar::new().width(0.0).scroller_width(0.0),
    ))
}

const BG: [u32; 7] = [
    0x110e0d, 0x1a1513, 0x241d1a, 0x392f2a, 0xf6efeb, 0xc2b1a7, 0xffffff,
];
const GREEN: [u32; 7] = [
    0x0d1a13, 0x14261c, 0x1d3528, 0x2f5340, 0xd8f0e0, 0x93b9a3, 0x7fc99f,
];
const BLUE: [u32; 7] = [
    0x0b1420, 0x121e2e, 0x1a2b40, 0x2b4562, 0xeaf4ff, 0xa8c1d8, 0xa8d8ff,
];
const DANGER_TEXT: u32 = 0xffa6b0;

#[derive(Clone, Copy)]
struct Colors {
    bg: Color,
    surface: Color,
    raised: Color,
    border: Color,
    text: Color,
    muted: Color,
    accent: Color,
    button: Color,
    ink: Color,
    soft: Color,
    hint: Color,
    bg_dark: Color,
    bg_hover: Color,
    green: Color,
    radius: f32,
    square: bool,
}

impl Colors {
    fn radius(self, value: f32) -> f32 {
        if self.square { 0.0 } else { value }
    }
}

fn rgb(hex: u32) -> Color {
    Color::from_rgb8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn mix(a: Color, b: Color, ratio: f32) -> Color {
    Color::from_rgb(
        a.r + (b.r - a.r) * ratio,
        a.g + (b.g - a.g) * ratio,
        a.b + (b.b - a.b) * ratio,
    )
}

fn luminance(color: Color) -> f32 {
    let linear = |c: f32| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
}

fn hex_color(value: &str) -> Option<Color> {
    let value = value.trim();
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(hex, 16).ok().map(rgb)
}

impl From<&App> for Colors {
    fn from(app: &App) -> Self {
        let theme = app.settings.theme;
        let [bg, surface, raised, border, text, muted, accent] = match theme {
            1 => GREEN,
            2 => BLUE,
            _ => BG,
        }
        .map(rgb);
        let ink = if luminance(accent) >= 0.179 {
            rgb(0x0b0d0e)
        } else {
            Color::WHITE
        };
        let square = app.settings.square;
        Self {
            bg,
            surface,
            raised,
            border,
            text,
            muted,
            accent,
            button: accent,
            ink,
            soft: mix(surface, accent, 0.16),
            hint: if theme == 0 { rgb(0xa3a3a9) } else { muted },
            bg_dark: match theme {
                1 => rgb(0x0a130f),
                2 => rgb(0x081019),
                _ => rgb(0x171210),
            },
            bg_hover: raised,
            green: rgb(0x4ade80),
            radius: if square { 0.0 } else { 12.0 },
            square,
        }
    }
}

pub fn application_style(app: &App, _: &Theme) -> application::Appearance {
    let c = Colors::from(app);
    application::Appearance {
        background_color: c.bg,
        text_color: c.text,
    }
}

fn surface(c: Colors, color: Color, rounded: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color.into()),
        border: Border {
            color: c.border,
            width: 1.0,
            radius: if rounded { c.radius.into() } else { 0.0.into() },
        },
        ..Default::default()
    }
}

fn plain_container(c: Colors, color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color.into()),
        border: Border {
            color: c.border,
            width: 1.0,
            radius: c.radius.into(),
        },
        ..Default::default()
    }
}

#[derive(Clone, Copy)]
enum ButtonKind {
    Plain,
    Primary,
    Selected,
    Danger,
}

fn button_style(c: Colors, kind: ButtonKind) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (base, text_color, border_color) = match kind {
            ButtonKind::Plain => (c.surface, c.text, c.border),
            ButtonKind::Primary => (
                mix(c.surface, c.accent, 0.74),
                c.ink,
                mix(c.border, c.accent, 0.62),
            ),
            ButtonKind::Selected => (c.bg_hover, c.text, mix(c.border, c.accent, 0.45)),
            ButtonKind::Danger => (rgb(0x48232e), rgb(DANGER_TEXT), rgb(DANGER_TEXT)),
        };
        let (fill, border) = match status {
            button::Status::Hovered => match kind {
                ButtonKind::Primary => (c.accent, c.accent),
                ButtonKind::Danger => (rgb(0x572a37), rgb(DANGER_TEXT)),
                _ => (c.bg_hover, mix(c.border, c.accent, 0.30)),
            },
            button::Status::Pressed => (mix(base, c.bg, 0.16), border_color),
            button::Status::Disabled => (mix(base, c.bg, 0.62), c.border),
            _ => (base, border_color),
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: if status == button::Status::Disabled {
                c.muted
            } else {
                text_color
            },
            border: Border {
                color: border,
                width: 1.0,
                radius: c.radius.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

fn circle_button_style(
    c: Colors,
    kind: ButtonKind,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (base, ink, border) = match kind {
            ButtonKind::Plain => (c.surface, c.text, c.border),
            ButtonKind::Selected => (c.soft, c.accent, mix(c.border, c.accent, 0.45)),
            ButtonKind::Danger => (rgb(0x48232e), rgb(DANGER_TEXT), rgb(DANGER_TEXT)),
            ButtonKind::Primary => (c.button, c.ink, c.button),
        };
        let fill = match status {
            button::Status::Hovered => c.bg_hover,
            button::Status::Pressed => mix(base, c.bg, 0.15),
            button::Status::Disabled => mix(base, c.bg, 0.55),
            _ => base,
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: if status == button::Status::Disabled {
                c.muted
            } else {
                ink
            },
            border: Border {
                color: if status == button::Status::Hovered {
                    c.accent
                } else {
                    border
                },
                width: 1.0,
                radius: c.radius(23.0).into(),
            },
            shadow: Shadow::default(),
        }
    }
}

fn call_control_style(
    c: Colors,
    kind: ButtonKind,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (base, ink, border) = match kind {
            ButtonKind::Danger => (
                Color::from_rgba(255.0 / 255.0, 101.0 / 255.0, 122.0 / 255.0, 0.10),
                rgb(0xff9aa7),
                Color::from_rgba(255.0 / 255.0, 101.0 / 255.0, 122.0 / 255.0, 0.25),
            ),
            ButtonKind::Selected => (
                Color::from_rgba(66.0 / 255.0, 211.0 / 255.0, 146.0 / 255.0, 0.17),
                rgb(0x8be5ba),
                Color::from_rgba(66.0 / 255.0, 211.0 / 255.0, 146.0 / 255.0, 0.42),
            ),
            _ => (
                Color::from_rgba(66.0 / 255.0, 211.0 / 255.0, 146.0 / 255.0, 0.10),
                rgb(0x8be5ba),
                Color::from_rgba(66.0 / 255.0, 211.0 / 255.0, 146.0 / 255.0, 0.22),
            ),
        };
        let fill = match status {
            button::Status::Hovered => mix(base, ink, 0.12),
            button::Status::Pressed => mix(base, c.bg, 0.15),
            button::Status::Disabled => mix(base, c.bg, 0.55),
            _ => base,
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: if status == button::Status::Disabled {
                c.muted
            } else {
                ink
            },
            border: Border {
                color: border,
                width: 1.0,
                radius: c.radius.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

fn action<'a>(
    app: &App,
    label: &'static str,
    event: Ui,
    kind: ButtonKind,
) -> button::Button<'a, Ui> {
    button(
        text(app.language.get(label))
            .size(13)
            .font(ui_font(Weight::Medium)),
    )
    .padding([9, 12])
    .on_press(event)
    .style(button_style(app.into(), kind))
}

fn label_action<'a>(
    app: &App,
    label: String,
    event: Ui,
    kind: ButtonKind,
) -> button::Button<'a, Ui> {
    button(text(label).size(13).font(ui_font(Weight::Medium)))
        .padding([9, 12])
        .on_press(event)
        .style(button_style(app.into(), kind))
}

fn tool_action<'a>(
    app: &App,
    label: String,
    event: Option<Ui>,
    kind: ButtonKind,
) -> button::Button<'a, Ui> {
    button(text(label).size(11).font(ui_font(Weight::Bold)))
        .padding([7, 10])
        .on_press_maybe(event)
        .style(button_style(app.into(), kind))
}

fn reply_cancel<'a>(app: &App, event: Ui) -> button::Button<'a, Ui> {
    button(text("×").size(16).line_height(1.0))
        .padding(0)
        .width(28)
        .height(28)
        .on_press(event)
        .style(button_style(app.into(), ButtonKind::Plain))
}

fn chip<'a>(app: &App, label: String, event: Ui, selected: bool) -> button::Button<'a, Ui> {
    button(text(label).size(13))
        .padding([8, 11])
        .on_press(event)
        .style(button_style(
            app.into(),
            if selected {
                ButtonKind::Selected
            } else {
                ButtonKind::Plain
            },
        ))
}

macro_rules! svg_bytes {
    ($name:literal) => {
        include_bytes!(concat!("../../../assets/icons/", $name, ".svg")) as &'static [u8]
    };
}

fn icon<'a>(bytes: &'static [u8], size: u16, color: Color) -> svg::Svg<'a> {
    svg(svg::Handle::from_memory(bytes))
        .width(size)
        .height(size)
        .style(move |_, _| svg::Style { color: Some(color) })
}

fn icon_button<'a>(
    app: &App,
    bytes: &'static [u8],
    label: &'static str,
    event: Option<Ui>,
    size: u16,
    kind: ButtonKind,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let ink = if matches!(kind, ButtonKind::Primary) {
        c.ink
    } else {
        c.text
    };
    let glyph = match size {
        48 => 21,
        52 => 18,
        42 => 28,
        _ => 18,
    };
    let button = button(
        container(icon(bytes, glyph, ink))
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(size)
    .height(size)
    .padding(0)
    .on_press_maybe(event)
    .style(button_style(c, kind));
    tooltip(
        button,
        text(app.language.get(label)).size(12),
        tooltip::Position::Top,
    )
    .into()
}

fn glyph_button<'a>(
    app: &App,
    glyph: &'static str,
    label: &'static str,
    event: Option<Ui>,
    size: u16,
    kind: ButtonKind,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let ink = if matches!(kind, ButtonKind::Primary) {
        c.ink
    } else {
        c.text
    };
    let button = button(text(glyph).size(19).line_height(1.0).color(ink))
        .width(size)
        .height(size)
        .padding(0)
        .on_press_maybe(event)
        .style(button_style(c, kind));
    tooltip(
        button,
        text(app.language.get(label)).size(12),
        tooltip::Position::Top,
    )
    .into()
}

fn call_control<'a>(
    app: &App,
    bytes: &'static [u8],
    label: &'static str,
    event: Option<Ui>,
    kind: ButtonKind,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let ink = match kind {
        ButtonKind::Danger => rgb(0xff9aa7),
        ButtonKind::Primary => c.ink,
        _ => rgb(0x8be5ba),
    };
    let button = button(icon(bytes, 18, if event.is_some() { ink } else { c.muted }))
        .height(38)
        .padding([8, 13])
        .on_press_maybe(event)
        .style(call_control_style(c, kind));
    tooltip(
        button,
        text(app.language.get(label)).size(12),
        tooltip::Position::Top,
    )
    .into()
}

fn input<'a>(
    app: &App,
    label: &'static str,
    value: &str,
    field: Field,
) -> text_input::TextInput<'a, Ui> {
    let c = Colors::from(app);
    text_input(app.language.get(label), value)
        .size(15)
        .padding([13, 14])
        .on_input(move |value| Ui::Field(field.clone(), value))
        .style(move |_, status| text_input::Style {
            background: c.bg.into(),
            border: Border {
                color: if matches!(status, text_input::Status::Focused) {
                    c.accent
                } else {
                    c.border
                },
                width: 1.0,
                radius: c.radius.into(),
            },
            icon: c.muted,
            placeholder: c.muted,
            value: c.text,
            selection: c.soft,
        })
}

#[derive(Clone, PartialEq, Eq)]
struct Choice {
    label: String,
    value: String,
}

impl Choice {
    fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

impl std::fmt::Display for Choice {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.label)
    }
}

fn select_choice<'a>(
    app: &App,
    options: Vec<Choice>,
    selected: Option<Choice>,
    on_select: impl Fn(Choice) -> Ui + 'a,
) -> pick_list::PickList<'a, Choice, Vec<Choice>, Choice, Ui> {
    let c = Colors::from(app);
    pick_list(options, selected, on_select)
        .padding([9, 11])
        .text_size(13)
        .style(move |_, status| pick_list::Style {
            text_color: c.text,
            placeholder_color: c.muted,
            handle_color: c.muted,
            background: match status {
                pick_list::Status::Hovered | pick_list::Status::Opened => c.bg_hover.into(),
                _ => c.bg.into(),
            },
            border: Border {
                color: if matches!(
                    status,
                    pick_list::Status::Hovered | pick_list::Status::Opened
                ) {
                    c.accent
                } else {
                    c.border
                },
                width: 1.0,
                radius: c.radius.into(),
            },
        })
}

fn check<'a>(
    app: &App,
    label: &'static str,
    checked: bool,
    toggle: fn(bool) -> Ui,
) -> checkbox::Checkbox<'a, Ui> {
    let c = Colors::from(app);
    checkbox(app.language.get(label), checked)
        .size(18)
        .text_shaping(iced::widget::text::Shaping::Advanced)
        .on_toggle(toggle)
        .style(move |_, status| {
            let checked = match status {
                checkbox::Status::Active { is_checked }
                | checkbox::Status::Hovered { is_checked }
                | checkbox::Status::Disabled { is_checked } => is_checked,
            };
            checkbox::Style {
                background: if checked {
                    c.button.into()
                } else {
                    c.bg.into()
                },
                icon_color: c.ink,
                border: Border {
                    color: c.border,
                    width: 1.0,
                    radius: if c.radius == 0.0 {
                        0.0.into()
                    } else {
                        4.0.into()
                    },
                },
                text_color: Some(c.text),
            }
        })
}

fn check_with<'a>(
    app: &App,
    label: String,
    checked: bool,
    event: Option<Ui>,
) -> checkbox::Checkbox<'a, Ui> {
    let c = Colors::from(app);
    checkbox(label, checked)
        .size(17)
        .on_toggle_maybe(event.map(|event| move |_| event.clone()))
        .style(move |_, status| {
            let checked = match status {
                checkbox::Status::Active { is_checked }
                | checkbox::Status::Hovered { is_checked }
                | checkbox::Status::Disabled { is_checked } => is_checked,
            };
            checkbox::Style {
                background: if checked {
                    c.button.into()
                } else {
                    c.bg.into()
                },
                icon_color: c.ink,
                border: Border {
                    color: c.border,
                    width: 1.0,
                    radius: if c.radius == 0.0 {
                        0.0.into()
                    } else {
                        4.0.into()
                    },
                },
                text_color: Some(c.text),
            }
        })
}

fn section_title<'a>(app: &App, key: &'static str) -> iced::widget::Text<'a> {
    let c = Colors::from(app);
    text(app.language.get(key).to_uppercase())
        .size(10)
        .font(ui_font(Weight::Bold))
        .color(c.muted)
        .line_height(1.3)
}

fn label<'a>(app: &App, value: &'static str) -> iced::widget::Text<'a> {
    text(app.language.get(value))
        .size(12)
        .color(Colors::from(app).muted)
}

fn format_stamp(timestamp: i64) -> String {
    if timestamp <= 0 {
        return String::new();
    }
    DateTime::from_timestamp(timestamp, 0)
        .map(|time| {
            time.with_timezone(&Local)
                .format("%d.%m.%y %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

fn format_date(timestamp: i64) -> String {
    if timestamp <= 0 {
        return String::new();
    }
    DateTime::from_timestamp(timestamp, 0)
        .map(|time| time.with_timezone(&Local).format("%d.%m.%Y").to_string())
        .unwrap_or_default()
}

fn format_duration(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn avatar_for(value: &str, fallback: &str) -> String {
    if value.is_empty() {
        fallback.into()
    } else {
        value.chars().take(12).collect()
    }
}

/// Browser avatar spans render the server string as-is (empty stays empty).
fn avatar(value: &str) -> String {
    value.chars().take(12).collect()
}

fn identity_avatar(value: &str) -> String {
    avatar_for(value, "🙂")
}

fn presence_online(app: &App, user_id: i64, fallback: bool, fallback_status: &str) -> bool {
    let (online, raw) = match app.presence.get(&user_id) {
        Some(presence) => (
            presence.online,
            presence
                .raw_status
                .as_deref()
                .unwrap_or(presence.status.as_str()),
        ),
        None => (fallback, fallback_status),
    };
    effective_presence(online, raw) != "offline"
}

fn presence_status<'a>(
    app: &'a App,
    user_id: i64,
    fallback_online: bool,
    fallback: &'a str,
) -> &'a str {
    let owned = app
        .presence
        .get(&user_id)
        .map(|presence| {
            (
                presence.online,
                presence
                    .raw_status
                    .as_deref()
                    .unwrap_or(presence.status.as_str()),
            )
        })
        .unwrap_or((fallback_online, fallback));
    match effective_presence(owned.0, owned.1) {
        "dnd" => "dnd",
        "online" => "online",
        _ => "offline",
    }
}

fn dot<'a>(app: &App, presence: &str) -> Element<'a, Ui> {
    let c = Colors::from(app);
    match presence {
        "dnd" => stack![
            container(Space::new(Length::Fixed(9.0), Length::Fixed(9.0))).style(|_| {
                container::Style {
                    background: Some(rgb(0xe34b4b).into()),
                    border: Border::default().rounded(9),
                    ..Default::default()
                }
            }),
            container(Space::new(Length::Fixed(3.0), Length::Fixed(3.0))).style(|_| {
                container::Style {
                    background: Some(Color::WHITE.into()),
                    border: Border::default().rounded(3),
                    ..Default::default()
                }
            }),
        ]
        .into(),
        "online" => container(Space::new(Length::Fixed(8.0), Length::Fixed(8.0)))
            .style(|_| container::Style {
                background: Some(rgb(0x5fbf8a).into()),
                border: Border::default().rounded(8),
                ..Default::default()
            })
            .into(),
        _ => container(Space::new(Length::Fixed(8.0), Length::Fixed(8.0)))
            .style(move |_| container::Style {
                background: Some(c.muted.into()),
                border: Border::default().rounded(8),
                ..Default::default()
            })
            .into(),
    }
}

fn pill<'a>(app: &App, value: String) -> Element<'a, Ui> {
    let c = Colors::from(app);
    container(text(value).size(11))
        .padding([2, 7])
        .style(move |_| container::Style {
            background: Some(c.soft.into()),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: c.radius.into(),
            },
            text_color: Some(c.text),
            ..Default::default()
        })
        .into()
}

fn unread_pill<'a>(app: &App, count: u64) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let label = if count > 99 {
        "99+".to_owned()
    } else {
        count.to_string()
    };
    container(text(label).size(10).color(c.ink))
        .padding([1, 6])
        .style(move |_| container::Style {
            background: Some(c.button.into()),
            border: Border {
                color: c.button,
                width: 0.0,
                radius: if c.radius == 0.0 {
                    0.0.into()
                } else {
                    9.0.into()
                },
            },
            ..Default::default()
        })
        .into()
}

fn badge_names(badge: Option<&str>) -> Vec<&'static str> {
    let mut kinds = Vec::new();
    for kind in badge
        .unwrap_or_default()
        .split('+')
        .filter(|kind| !kind.is_empty())
    {
        match kind {
            "artist" => kinds.push("Artist"),
            "sponsor" => kinds.push("Sponsor"),
            "tester" => kinds.push("Tester"),
            _ => {}
        }
    }
    kinds
}

fn profile_badge_pills<'a>(app: &'a App, badge: Option<&str>, is_admin: bool) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let mut kinds: Vec<&'static str> = Vec::new();
    if is_admin {
        kinds.push("Administrator");
    }
    kinds.extend(badge_names(badge));
    if kinds.is_empty() {
        return Space::new(0, 0).into();
    }
    let mut row = row![].spacing(6).align_y(Alignment::Center);
    for kind in kinds {
        let (icon, tester) = match kind {
            "Administrator" => ("🛡️", false),
            "Artist" => ("🎵", false),
            "Sponsor" => ("💱", false),
            _ => ("🧪", true),
        };
        let color = if tester { c.green } else { c.accent };
        let label = format!("{icon} {}", app.language.get(kind)).to_uppercase();
        let pill = container(
            text(label)
                .size(10)
                .font(ui_font(Weight::Bold))
                .color(color)
                .line_height(1.0),
        )
        .padding([7, 10])
        .style(move |_| container::Style {
            background: Some(c.surface.into()),
            border: Border {
                color,
                width: 1.0,
                radius: c.radius(12.0).into(),
            },
            ..Default::default()
        });
        row = row.push(pill);
    }
    row.wrap().into()
}

pub fn view(app: &App) -> Element<'_, Ui> {
    let page = if let Some(picker) = &app.picker {
        instances(app, picker)
    } else if app.online.is_none() {
        if matches!(app.startup, Startup::Ready) {
            login(app)
        } else {
            startup(app)
        }
    } else {
        desktop(app)
    };
    let page: Element<'_, Ui> = if let Some(dialog) = app.dialogs.last() {
        modal(app, page, dialog)
    } else {
        page
    };
    if app.status.is_empty() {
        page
    } else {
        let c = Colors::from(app);
        let toast = container(
            text(&app.status)
                .size(13)
                .color(c.text)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
        )
        .padding([10, 14])
        .max_width(460)
        .style(move |_| container::Style {
            background: Some(c.bg_dark.into()),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: c.radius(12.0).into(),
            },
            ..Default::default()
        });
        stack![
            page,
            container(toast)
                .padding(18)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::End)
                .align_y(Alignment::End)
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

fn call_overlay<'a>(app: &'a App, page: Element<'a, Ui>) -> Element<'a, Ui> {
    let Some(call) = &app.call else {
        return page;
    };
    if call.phase == CallPhase::Active {
        return page;
    }
    let c = Colors::from(app);
    let t = app.language;
    let incoming = call.phase == CallPhase::Incoming;
    let eyebrow_key = if incoming {
        if call.invite.is_some() {
            "Voice channel invitation"
        } else {
            "Incoming call"
        }
    } else {
        "Outgoing call"
    };
    let subtitle = if incoming {
        if call.invite.is_some() {
            "Voice channel invitation"
        } else {
            "Direct audio call"
        }
    } else {
        "Waiting for answer…"
    };
    let avatar = container(text("☎").size(30).color(Color::WHITE))
        .width(76)
        .height(76)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(move |_| container::Style {
            background: Some(c.bg_hover.into()),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.15),
                width: 1.0,
                radius: c.radius(18.0).into(),
            },
            ..Default::default()
        });
    let mut card = column![avatar]
        .spacing(0)
        .align_x(Alignment::Center)
        .width(Length::Fill);
    card = card
        .push(eyebrow(t.get(eyebrow_key)).color(c.muted))
        .push(
            heading(if call.label.is_empty() {
                t.get("Belka").to_owned()
            } else {
                call.label.clone()
            })
            .size(23),
        )
        .push(text(t.get(subtitle)).size(13).color(rgb(0x999bad)));
    let actions: Element<'a, Ui> = if incoming {
        row![
            action(app, "Decline", Ui::Answer(false), ButtonKind::Danger)
                .width(128)
                .height(42),
            action(app, "Accept", Ui::Answer(true), ButtonKind::Primary)
                .width(128)
                .height(42),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
    } else {
        row![
            action(app, "Cancel call", Ui::Hangup, ButtonKind::Danger)
                .width(156)
                .height(42),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
    };
    card = card.push(
        container(actions)
            .padding(iced::Padding::default().top(25))
            .width(Length::Fill)
            .center_x(Length::Fill),
    );
    let dialog = container(
        container(card)
            .width(360)
            .padding(iced::Padding {
                top: 30.0,
                right: 26.0,
                bottom: 24.0,
                left: 26.0,
            })
            .style(surface(c, c.surface, true)),
    )
    .padding(20)
    .width(Length::Fill)
    .height(Length::Fill)
    .center_x(Length::Fill)
    .center_y(Length::Fill);
    let shade =
        container(Space::new(Length::Fill, Length::Fill)).style(move |_| container::Style {
            background: Some(c.bg.into()),
            ..Default::default()
        });
    stack![page, shade, dialog].into()
}

fn network_badge(app: &App, network: Network) -> Element<'_, Ui> {
    let c = Colors::from(app);
    container(
        text(app.language.get(network_name(network)))
            .size(12)
            .color(c.accent),
    )
    .padding([3, 8])
    .style(plain_container(c, c.raised))
    .into()
}

fn startup(app: &App) -> Element<'_, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let mut body = column![
        row![
            icon(svg_bytes!("icon-belka"), 55, c.text),
            text("Belka").size(30)
        ]
        .spacing(14)
        .align_y(Alignment::Center)
    ]
    .spacing(14);
    match app.startup {
        Startup::Choose => {
            body = body.push(text(t.get("Choose a network")).size(24))
                .push(
                    text(format!(
                        "{}\n{}\n\n{}\n{}",
                        t.get("Clearnet — the regular internet."),
                        t.get("Yggdrasil — a network on top of the internet: if you face censorship and allow-lists, this is your only option."),
                        t.get("Accounts on these servers are different: logins, friends and chats don't carry over."),
                        t.get("You can switch servers anytime: Settings → Connection."),
                    ))
                    .size(14)
                    .color(c.muted)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                )
                .push(row![
                    action(app, "Clearnet — quick entry", Ui::Network(Network::Clear), ButtonKind::Primary),
                    action(app, "Yggdrasil", Ui::Network(Network::Ygg), ButtonKind::Plain),
                ].spacing(8).wrap());
        }
        Startup::Preparing(message) => {
            body = body.push(text(t.get(message)).size(20)).push(action(
                app,
                "Cancel",
                Ui::CancelConnection,
                ButtonKind::Plain,
            ));
        }
        Startup::Restoring => {
            body = body
                .push(text(t.get("Restoring saved session…")).size(20))
                .push(action(
                    app,
                    "Cancel",
                    Ui::CancelConnection,
                    ButtonKind::Plain,
                ));
        }
        Startup::Failed(error) => {
            let ygg = app
                .target
                .as_ref()
                .is_some_and(|target| target.network == Network::Ygg)
                || app.settings.network == Network::Ygg;
            let mut actions = row![
                action(app, "Retry", Ui::RetryConnection, ButtonKind::Primary),
                action(app, "Connection", Ui::CancelConnection, ButtonKind::Plain),
            ]
            .spacing(8);
            if ygg {
                actions = actions.push(action(
                    app,
                    "Choose another server",
                    Ui::Panel(Panel::Instances),
                    ButtonKind::Plain,
                ));
            }
            body = body
                .push(text(t.get("Server unavailable")).size(24))
                .push(label(app, error))
                .push(actions.wrap());
        }
        Startup::Ready => {}
    }
    container(
        container(body)
            .width(460)
            .padding(30)
            .style(surface(c, c.surface, true)),
    )
    .padding(12)
    .center_x(Length::Fill)
    .center_y(Length::Fill)
    .into()
}

fn login(app: &App) -> Element<'_, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let submit = (!app.busy).then_some(Ui::Authenticate(false));
    let password = input(app, "Password", &app.password, Field::Password)
        .secure(true)
        .on_submit_maybe(submit.clone());
    let mut fields = column![
        container(
            row![
                icon(svg_bytes!("icon-belka"), 68, rgb(0xffffff)),
                heading("Belka").size(30).color(c.text)
            ]
            .spacing(14)
            .align_y(Alignment::Center)
        )
        .center_x(Length::Fill)
        .padding(iced::Padding::default().bottom(30)),
        input(app, "Username", &app.username, Field::Username),
        password,
    ]
    .spacing(13);
    if app.settings.endpoint.trim_end_matches('/')
        != default_endpoint(app.settings.network).trim_end_matches('/')
    {
        if let Some(name) = app.instance_name(app.settings.network, &app.settings.endpoint) {
            fields = fields.push(
                text(instance_label(
                    app,
                    app.settings.network,
                    name,
                    &app.settings.endpoint,
                ))
                .size(11)
                .color(c.muted),
            );
        }
    }
    if app.needs_totp {
        fields = fields.push(
            input(app, "Two-factor code", &app.totp, Field::Totp)
                .secure(true)
                .on_submit_maybe(submit.clone()),
        );
    }
    let login = button(
        container(
            text(t.get(if app.busy { "Connecting…" } else { "Log in" }))
                .font(ui_font(Weight::Medium)),
        )
        .width(Length::Fill)
        .center_x(Length::Fill),
    )
    .on_press_maybe(submit)
    .height(40)
    .padding([8, 12])
    .width(Length::Fill)
    .style(button_style(c, ButtonKind::Primary));
    let register = button(
        container(text(t.get("Register")).font(ui_font(Weight::Medium)))
            .width(Length::Fill)
            .center_x(Length::Fill),
    )
    .on_press_maybe((!app.busy && !app.needs_totp).then_some(Ui::Authenticate(true)))
    .height(40)
    .padding([8, 12])
    .width(Length::Fill)
    .style(button_style(c, ButtonKind::Plain));
    let back = button(
        container(text(t.get("Go back to instances")))
            .width(Length::Fill)
            .center_x(Length::Fill),
    )
    .on_press(Ui::Panel(Panel::Instances))
    .height(38)
    .padding([8, 12])
    .width(Length::Fill)
    .style(button_style(c, ButtonKind::Plain));
    let stats_line: Element<'_, Ui> = if let Some(stats) = &app.stats {
        text(
            app.language
                .stats_line(stats.users, stats.servers, stats.messages),
        )
        .size(12)
        .color(c.muted)
        .into()
    } else {
        Space::new(0, 0).into()
    };
    let error_line: Element<'_, Ui> = if app.status.is_empty() {
        Space::new(0, 0).into()
    } else {
        text(&app.status)
            .size(13)
            .color(rgb(0xff8291))
            .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
            .into()
    };
    let box_ = fields
        .push(row![login, register].spacing(10))
        .push(back)
        .push(
            text(t.get("Only a nickname and password are needed."))
                .size(12)
                .color(c.hint)
                .line_height(1.7)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
        )
        .push(error_line)
        .push(stats_line);
    container(
        container(box_)
            .width(420)
            .padding(38)
            .style(move |_| container::Style {
                background: Some(c.surface.into()),
                border: Border {
                    color: c.border,
                    width: 1.0,
                    radius: c.radius(18.0).into(),
                },
                ..Default::default()
            }),
    )
    .center_x(Length::Fill)
    .center_y(Length::Fill)
    .padding(24)
    .into()
}

fn instance_label(app: &App, network: Network, name: &str, url: &str) -> String {
    if url.trim_end_matches('/') == default_endpoint(network).trim_end_matches('/') {
        return app.language.get("Belka (main)").to_owned();
    }
    match name {
        "Clearnet instance" => app.language.get("Clearnet instance").to_owned(),
        "Yggdrasil instance" => app.language.get("Yggdrasil instance").to_owned(),
        _ => name.to_owned(),
    }
}

fn instances<'a>(app: &'a App, target: &'a crate::store::Settings) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let transport_url = app
        .transport_origin()
        .map(|origin| origin.trim_end_matches('/').to_owned());
    let back = if app.online.is_some() {
        Ui::Close
    } else {
        Ui::CancelConnection
    };
    let header = row![
        column![
            text(t.get("Server selection")).size(24),
            text(app.language.server_selection_status(
                t.get(network_name(target.network)),
                app.connection_ready(),
            ))
            .size(13)
            .color(c.muted),
        ]
        .spacing(4),
        horizontal_space(),
        action(app, "Back", back, ButtonKind::Plain),
    ]
    .align_y(Alignment::Center);
    let mut list = column![].spacing(14);
    let other = match target.network {
        Network::Clear => Network::Ygg,
        Network::Ygg => Network::Clear,
    };
    for network in [target.network, other] {
        let entries: Vec<_> = app
            .instances
            .iter()
            .filter(|(net, _)| *net == network)
            .collect();
        if entries.is_empty() {
            continue;
        }
        let mut section =
            column![text(t.get(network_name(network))).size(13).color(c.accent)].spacing(8);
        for (_, instance) in entries {
            let name = instance_label(app, network, &instance.name, &instance.url);
            let connected_now =
                transport_url.as_deref() == Some(instance.url.trim_end_matches('/'));
            let title = if connected_now {
                format!("{name}{}", t.get("· connected now"))
            } else {
                name
            };
            section = section.push(
                button(
                    column![
                        text(title).size(15),
                        text(&instance.url)
                            .size(11)
                            .color(c.muted)
                            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                    ]
                    .spacing(3),
                )
                .width(Length::Fill)
                .padding(10)
                .style(button_style(
                    c,
                    if connected_now {
                        ButtonKind::Selected
                    } else {
                        ButtonKind::Plain
                    },
                ))
                .on_press(Ui::Instance(network, instance.url.clone())),
            );
        }
        list = list.push(section);
    }
    let add = button(container(text(t.get("Add your server"))).center_x(Length::Fill))
        .on_press(Ui::OpenDialog(Dialog::AddServer))
        .padding(10)
        .width(Length::Fill)
        .style(button_style(c, ButtonKind::Plain));
    container(
        container(column![header, clean_scrollable(list).height(Length::Shrink), add].spacing(14))
            .width(560)
            .max_height(720)
            .padding(28)
            .style(surface(c, c.surface, true)),
    )
    .padding(16)
    .center_x(Length::Fill)
    .center_y(Length::Fill)
    .into()
}

fn desktop(app: &App) -> Element<'_, Ui> {
    let mut page = row![rail(app), sidebar(app), chat(app)].height(Length::Fill);
    if app.show_roster
        && app.panel == Panel::Chat
        && app.active.is_some()
        && app.server.is_some()
        && app
            .active
            .as_ref()
            .is_some_and(|(id, _)| conversation_kind(app, *id) == "channel")
    {
        page = page.push(roster(app));
    }
    let base: Element<'_, Ui> = call_overlay(app, page.into());
    // Every layer is pushed directly onto a stack whose first child is the
    // full-size workspace. Do not wrap a zero-sized placeholder in stack!,
    // because iced sizes a Stack from its first child.
    let mut layers = stack![base];

    let call_visible = app
        .call
        .as_ref()
        .is_some_and(|call| call.phase == CallPhase::Active && app.room() == Some(call.room));
    if !call_visible
        && app.dialogs.is_empty()
        && app
            .call
            .as_ref()
            .is_some_and(|call| call.phase == CallPhase::Active)
    {
        let c = Colors::from(app);
        let mut content = row![icon(svg_bytes!("phone"), 20, c.text)]
            .spacing(7)
            .align_y(Alignment::Center);
        if let Some(call) = &app.call {
            if !call.label.is_empty() {
                content = content.push(text(format!("· {}", call.label)).size(11).color(c.muted));
            }
        }
        let button = button(content)
            .padding(12)
            .on_press(Ui::ReturnToCall)
            .style(button_style(c, ButtonKind::Primary));
        let floating = container(button)
            .padding(18)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::End)
            .align_y(Alignment::End);
        layers = layers.push(floating);
    }

    if app.panel == Panel::Settings {
        let shade = mouse_area(
            container(Space::new(Length::Fill, Length::Fill)).style(|_| container::Style {
                background: Some(
                    Color::from_rgba(6.0 / 255.0, 5.0 / 255.0, 5.0 / 255.0, 0.60).into(),
                ),
                ..Default::default()
            }),
        )
        .on_press(Ui::Panel(Panel::Chat));
        let drawer = container(settings(app))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::End);
        layers = layers.push(shade).push(drawer);
    }

    if let Some(profile) = &app.show_profile {
        layers = layers.push(profile_popover(app, profile));
    }
    layers.width(Length::Fill).height(Length::Fill).into()
}

fn profile_field_title<'a>(app: &App, key: &'static str) -> iced::widget::Text<'a> {
    let c = Colors::from(app);
    text(app.language.get(key))
        .size(10)
        .font(ui_font(Weight::Bold))
        .color(c.muted)
        .line_height(1.3)
}

fn profile_popover<'a>(app: &'a App, profile: &'a belka_protocol::Profile) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let mine = app.mine() == Some(profile.id);
    let has_artist_link =
        profile.badge_url.starts_with("https://") || profile.badge_url.starts_with("http://");

    let avatar_box = container(text(avatar_for(&profile.avatar_emoji, "👤")).size(24))
        .width(48)
        .height(48)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(move |_| container::Style {
            background: Some(c.bg_hover.into()),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: c.radius(12.0).into(),
            },
            ..Default::default()
        });
    let header = row![
        avatar_box,
        column![
            heading(if profile.display_name.is_empty() {
                profile.username.clone()
            } else {
                profile.display_name.clone()
            })
            .size(17),
            text(if profile.account_no > 0 {
                format!("#{}", profile.account_no)
            } else {
                String::new()
            })
            .size(12)
            .color(c.muted),
        ]
        .spacing(2)
        .width(Length::Fill),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let mut content = column![header].spacing(10).width(Length::Fill);
    content = content.push(profile_badge_pills(
        app,
        profile.badge.as_deref(),
        profile.is_admin,
    ));
    content = content.push(profile_field_title(app, "About me")).push(
        text(if profile.bio.trim().is_empty() {
            t.get("Nothing yet")
        } else {
            profile.bio.as_str()
        })
        .size(13)
        .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
    );
    if let Some(role) = &profile.role {
        let role_text = text(role.name.clone()).size(13);
        let role_text = match role.color.as_deref().and_then(hex_color) {
            Some(color) => role_text.color(color),
            None => role_text,
        };
        content = content
            .push(profile_field_title(app, "Role on the server"))
            .push(role_text);
    }
    let shared = if profile.shared_servers.is_empty() {
        t.get("None").to_owned()
    } else {
        profile
            .shared_servers
            .iter()
            .map(|server| server.name.clone())
            .collect::<Vec<_>>()
            .join(", ")
    };
    content = content
        .push(profile_field_title(app, "Shared servers"))
        .push(
            text(shared)
                .size(13)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
        );
    let registered = format_date(profile.created_at);
    if !registered.is_empty() {
        content = content
            .push(profile_field_title(app, "Registration date"))
            .push(text(registered).size(13));
    }
    if has_artist_link {
        content = content.push(
            label_action(
                app,
                t.get("Artist link").to_owned(),
                Ui::Link(profile.badge_url.clone()),
                ButtonKind::Plain,
            )
            .width(Length::Fill),
        );
    }
    if !mine {
        content = content.push(
            label_action(
                app,
                t.get("Message").to_owned(),
                Ui::Run(Action::Dm(profile.username.clone())),
                ButtonKind::Primary,
            )
            .width(Length::Fill),
        );
    }
    if profile.viewer_is_admin {
        let kinds = profile
            .badge
            .as_deref()
            .unwrap_or_default()
            .split('+')
            .collect::<Vec<_>>();
        let mut admin = column![].spacing(8).width(Length::Fill);
        admin = admin.push(
            container(
                text(t.get("Administration"))
                    .size(13)
                    .font(ui_font(Weight::Bold)),
            )
            .padding(iced::Padding::default().top(12)),
        );
        for (kind, remove_key) in [
            ("artist", "Remove artist badge"),
            ("sponsor", "Remove sponsor badge"),
            ("tester", "Remove tester badge"),
        ] {
            if kinds.contains(&kind) {
                admin = admin.push(
                    label_action(
                        app,
                        t.get(remove_key).to_owned(),
                        Ui::Confirm(Action::RemoveBadge(profile.id, kind.into())),
                        ButtonKind::Danger,
                    )
                    .width(Length::Fill),
                );
            }
        }
        if !kinds.contains(&"tester") {
            admin = admin.push(
                label_action(
                    app,
                    t.get("Grant tester badge").to_owned(),
                    Ui::Run(Action::GrantBadge(profile.id, "tester".into())),
                    ButtonKind::Plain,
                )
                .width(Length::Fill),
            );
        }
        if !profile.is_admin && !mine {
            admin = admin.push(
                label_action(
                    app,
                    t.get("Make administrator").to_owned(),
                    Ui::OpenDialog(Dialog::Prompt(PromptState {
                        action: PromptAction::MakeAdmin {
                            user_id: profile.id,
                            username: profile.username.clone(),
                        },
                        value: String::new(),
                    })),
                    ButtonKind::Danger,
                )
                .width(Length::Fill),
            );
            admin = admin.push(
                label_action(
                    app,
                    t.get("Delete account").to_owned(),
                    Ui::OpenDialog(Dialog::Prompt(PromptState {
                        action: PromptAction::DeleteUser {
                            user_id: profile.id,
                            username: profile.username.clone(),
                        },
                        value: String::new(),
                    })),
                    ButtonKind::Danger,
                )
                .width(Length::Fill),
            );
        }
        content = content.push(admin);
    }
    if mine {
        content = content.push(
            label_action(
                app,
                t.get("Delete my account").to_owned(),
                Ui::OpenDialog(Dialog::DeleteAccount),
                ButtonKind::Danger,
            )
            .width(Length::Fill),
        );
    }

    let card = container(clean_scrollable(content))
        .width(340)
        .max_height(640)
        .padding(16)
        .style(move |_| container::Style {
            background: Some(c.bg_dark.into()),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: c.radius(18.0).into(),
            },
            ..Default::default()
        });
    let (horizontal, pad) = match app.profile_anchor {
        ProfileAnchor::Sidebar => (Alignment::Start, iced::Padding::default().top(120).left(76)),
        ProfileAnchor::Chat => (Alignment::Start, iced::Padding::default().top(96).left(360)),
        ProfileAnchor::Roster => (Alignment::End, iced::Padding::default().top(84).right(250)),
        ProfileAnchor::Voice => (Alignment::Center, iced::Padding::default().top(120)),
        ProfileAnchor::Settings => (Alignment::End, iced::Padding::default().top(84).right(430)),
    };
    let layer = container(card)
        .padding(pad)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(horizontal)
        .align_y(Alignment::Start);
    stack![
        mouse_area(Space::new(Length::Fill, Length::Fill)).on_press(Ui::Close),
        layer
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn rail(app: &App) -> Element<'_, Ui> {
    let c = Colors::from(app);
    let mut rail = column![icon_button(
        app,
        svg_bytes!("icon-belka"),
        "Groups and friends",
        Some(Ui::Home),
        42,
        if app.server.is_none() {
            ButtonKind::Primary
        } else {
            ButtonKind::Plain
        }
    )]
    .spacing(9)
    .align_x(Alignment::Center);
    for server in &app.lists.servers {
        let letter: String = server.name.chars().take(2).collect();
        let selected = app.server == Some(server.id);
        rail = rail.push(tooltip(
            chip(app, letter, Ui::Server(server.id), selected)
                .width(42)
                .height(42),
            text(server.name.clone()).size(12),
            tooltip::Position::Right,
        ));
    }
    // Website rail order: Home, servers, create server, Donation, Workshop,
    // Join by invite.
    rail = rail
        .push(tooltip(
            button(
                container(text("+").size(20).color(c.text))
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            )
            .width(42)
            .height(42)
            .padding(0)
            .on_press(Ui::OpenDialog(Dialog::Prompt(PromptState {
                action: PromptAction::CreateServer,
                value: String::new(),
            })))
            .style(button_style(c, ButtonKind::Plain)),
            text(app.language.get("Create server")).size(12),
            tooltip::Position::Right,
        ))
        .push(tooltip(
            icon_button(
                app,
                svg_bytes!("donate_hand"),
                "Support Belka",
                Some(Ui::OpenDialog(Dialog::Donation)),
                42,
                ButtonKind::Plain,
            ),
            text(app.language.get("Support Belka")).size(12),
            tooltip::Position::Right,
        ))
        .push(tooltip(
            icon_button(
                app,
                svg_bytes!("hammer"),
                "Belka Workshop",
                Some(Ui::OpenDialog(Dialog::Workshop)),
                42,
                ButtonKind::Plain,
            ),
            text(app.language.get("Belka Workshop")).size(12),
            tooltip::Position::Right,
        ))
        .push(tooltip(
            glyph_button(
                app,
                "↪",
                "Join by invitation",
                Some(Ui::OpenDialog(Dialog::Prompt(PromptState {
                    action: PromptAction::JoinInvite,
                    value: String::new(),
                }))),
                42,
                ButtonKind::Plain,
            ),
            text(app.language.get("Join by invitation")).size(12),
            tooltip::Position::Right,
        ));
    let _ = c;
    container(clean_scrollable(rail).width(Length::Fill))
        .width(62)
        .height(Length::Fill)
        .padding(9)
        .style(surface(c, c.bg, false))
        .into()
}

fn sidebar(app: &App) -> Element<'_, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let mut items = column![
        row![
            text("Belka").size(22),
            network_badge(app, app.settings.network)
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .wrap()
    ]
    .spacing(12);
    if let Some(server) = app
        .lists
        .servers
        .iter()
        .find(|server| app.server == Some(server.id))
    {
        items = items.push(text(server.name.clone()).size(17));
        let mut server_actions = row![].spacing(6);
        server_actions = server_actions.push(label_action(
            app,
            t.get("Members").to_owned(),
            Ui::OpenDialog(Dialog::ServerConsole(ConsoleTab::Members)),
            ButtonKind::Plain,
        ));
        let can_manage = server.owner_id == app.mine().unwrap_or_default()
            || server.permissions.manage_server
            || server.permissions.manage_roles
            || server.permissions.manage_channels
            || server.permissions.kick
            || server.permissions.ban;
        if can_manage {
            server_actions = server_actions.push(label_action(
                app,
                t.get("Server settings").to_owned(),
                Ui::OpenDialog(Dialog::ServerConsole(if server.permissions.manage_server {
                    ConsoleTab::Overview
                } else {
                    ConsoleTab::Roles
                })),
                ButtonKind::Plain,
            ));
        }
        if server.permissions.invite {
            server_actions = server_actions.push(label_action(
                app,
                t.get("Create invite").to_owned(),
                Ui::Run(Action::CreateInvite(server.id)),
                ButtonKind::Plain,
            ));
        }
        items = items.push(server_actions.wrap());

        let mut head = row![section_title(app, "Channels")].align_y(Alignment::Center);
        if server.permissions.manage_channels {
            head = head.push(horizontal_space()).push(icon_button(
                app,
                svg_bytes!("add"),
                "New channel",
                Some(Ui::OpenDialog(Dialog::Prompt(PromptState {
                    action: PromptAction::NewChannel { server: server.id },
                    value: String::new(),
                }))),
                30,
                ButtonKind::Plain,
            ));
        }
        items = items.push(head);
        if app.channels.is_empty() {
            items = items.push(label(app, "No channels yet"));
        }
        for channel in &app.channels {
            let voice = channel.kind == "voice";
            let event = if voice {
                Ui::StartCall(channel.id, channel.name.clone(), false)
            } else {
                Ui::Select(channel.id, channel.name.clone())
            };
            let prefix = if voice {
                if channel.voice_members.is_empty() {
                    "🔈".to_owned()
                } else {
                    "🔊".to_owned()
                }
            } else {
                "#".to_owned()
            };
            let mut label_text = format!("{prefix} {}", channel.name);
            if voice && !channel.voice_members.is_empty() {
                label_text.push_str(&format!(" · {}", channel.voice_members.len()));
            }
            let current = if voice {
                app.call
                    .as_ref()
                    .is_some_and(|call| call.room == channel.id)
            } else {
                app.room() == Some(channel.id)
            };
            let item = chip(app, label_text, event, current).width(Length::Fill);
            let can_delete = server.owner_id == app.mine().unwrap_or_default()
                || server.permissions.manage_server
                || server.permissions.manage_channels;
            if can_delete {
                items = items.push(
                    mouse_area(item)
                        .on_right_press(Ui::Confirm(Action::DeleteChannel(server.id, channel.id))),
                );
            } else {
                items = items.push(item);
            }
        }
        let summary = format!(
            "{} {} / {} · {} {} / {}",
            t.get("Text"),
            app.channels
                .iter()
                .filter(|channel| channel.kind != "voice")
                .count(),
            app.rtc_config.text_channels_limit.unwrap_or(4),
            t.get("Voice"),
            app.channels
                .iter()
                .filter(|channel| channel.kind == "voice")
                .count(),
            app.rtc_config.voice_channels_limit.unwrap_or(2),
        );
        items = items.push(text(summary).size(11).color(c.muted));
    } else {
        items = items
            .push(
                row![
                    label_action(
                        app,
                        format!("+ {}", t.get("Group")),
                        Ui::OpenDialog(Dialog::Prompt(PromptState {
                            action: PromptAction::CreateRoom,
                            value: String::new(),
                        })),
                        ButtonKind::Plain,
                    ),
                    label_action(
                        app,
                        format!("+ {}", t.get("DM")),
                        Ui::OpenDialog(Dialog::Prompt(PromptState {
                            action: PromptAction::Dm,
                            value: String::new(),
                        })),
                        ButtonKind::Plain,
                    ),
                ]
                .spacing(7)
                .wrap(),
            )
            .push(
                button(container(text(t.get("All Belka servers")).size(13)).center_x(Length::Fill))
                    .padding([9, 12])
                    .width(Length::Fill)
                    .on_press(Ui::OpenDialog(Dialog::PublicServers))
                    .style(button_style(c, ButtonKind::Plain)),
            )
            .push(section_title(app, "Groups"));
        if app.conversations.is_empty() {
            items = items.push(label(app, "No conversations yet"));
        }
        for conversation in &app.conversations {
            let name = conversation.name.clone().unwrap_or_default();
            let selected = app.room() == Some(conversation.id);
            let icon = if conversation.kind == "group" {
                "#"
            } else {
                "@"
            };
            let mut content = row![
                text(icon).size(13).color(c.muted),
                text(name.clone()).size(14)
            ]
            .spacing(6)
            .align_y(Alignment::Center);
            content = content.push(horizontal_space());
            if conversation.unread > 0 {
                content = content.push(unread_pill(app, conversation.unread));
            }
            let open = button(content)
                .padding([8, 10])
                .width(Length::Fill)
                .on_press(Ui::Select(conversation.id, name))
                .style(button_style(
                    c,
                    if selected {
                        ButtonKind::Selected
                    } else {
                        ButtonKind::Plain
                    },
                ));
            // Website uses right-click to delete a conversation; there is no
            // permanent × button in the row.
            items = items.push(
                mouse_area(open)
                    .on_right_press(Ui::Confirm(Action::DeleteConversation(conversation.id))),
            );
        }
        items = items.push(section_title(app, "Friends"));
        if app.lists.friends.is_empty() {
            items = items.push(label(app, "No friends yet"));
        }
        for friend in &app.lists.friends {
            let presence = presence_status(app, friend.id, friend.online, &friend.presence_status);
            let avatar_button = button(
                container(text(avatar(&friend.avatar_emoji)).size(16))
                    .width(30)
                    .height(30)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            )
            .width(30)
            .height(30)
            .padding(0)
            .style(button_style(c, ButtonKind::Plain))
            .on_press(Ui::Profile(friend.id, ProfileAnchor::Sidebar));
            let name_button = button(text(friend.display_name.clone()).size(13))
                .padding([5, 5])
                .style(button_style(c, ButtonKind::Plain))
                .on_press(Ui::Profile(friend.id, ProfileAnchor::Sidebar));
            items = items.push(
                row![
                    avatar_button,
                    dot(app, presence),
                    name_button,
                    horizontal_space(),
                    icon_button(
                        app,
                        svg_bytes!("chat"),
                        "Direct message",
                        Some(Ui::Run(Action::Dm(friend.username.clone()))),
                        30,
                        ButtonKind::Plain,
                    ),
                    glyph_button(
                        app,
                        "×",
                        "Remove friend",
                        Some(Ui::Run(Action::RemoveFriend(friend.id))),
                        27,
                        ButtonKind::Plain,
                    ),
                ]
                .spacing(3)
                .align_y(Alignment::Center),
            );
        }
        items = items.push(section_title(app, "Friend requests"));
        if app.lists.requests.is_empty() {
            items = items.push(label(app, "No incoming requests"));
        }
        for request in &app.lists.requests {
            items = items
                .push(text(request.display_name.clone()).size(13))
                .push(
                    row![
                        action(
                            app,
                            "Accept",
                            Ui::Run(Action::FriendReply(request.id, true)),
                            ButtonKind::Primary
                        ),
                        action(
                            app,
                            "Decline",
                            Ui::Run(Action::FriendReply(request.id, false)),
                            ButtonKind::Plain
                        ),
                    ]
                    .spacing(7)
                    .wrap(),
                );
        }
        items = items.push(section_title(app, "Group invitations"));
        if app.lists.rooms.is_empty() {
            items = items.push(label(app, "No group invitations"));
        }
        for request in &app.lists.rooms {
            items = items
                .push(text(format!("{} {}", request.display_name, request.inviter_name)).size(13))
                .push(
                    row![
                        action(
                            app,
                            "Accept",
                            Ui::Run(Action::RoomReply(request.id, true)),
                            ButtonKind::Primary
                        ),
                        action(
                            app,
                            "Decline",
                            Ui::Run(Action::RoomReply(request.id, false)),
                            ButtonKind::Plain
                        ),
                    ]
                    .spacing(7)
                    .wrap(),
                );
        }
        items = items
            .push(section_title(app, "Find friends"))
            .push(input(app, "Search by name…", &app.search, Field::Search).on_submit(Ui::Search))
            .push(action(app, "Search", Ui::Search, ButtonKind::Plain));
        for profile in &app.found {
            items = items
                .push(chip(
                    app,
                    profile.display_name.clone(),
                    Ui::Profile(profile.id, ProfileAnchor::Sidebar),
                    false,
                ))
                .push(
                    row![
                        action(
                            app,
                            "Direct message",
                            Ui::Run(Action::Dm(profile.username.clone())),
                            ButtonKind::Plain
                        ),
                        action(
                            app,
                            "Add friend",
                            Ui::Run(Action::AddFriend(profile.username.clone())),
                            ButtonKind::Plain
                        ),
                    ]
                    .spacing(7)
                    .wrap(),
                );
        }
    }

    // Bottom account area mirrors the website: identity + connection/presence
    // dot, quick mic/deafen/sound/settings, 2FA, What's new, admin badge
    // requests and logout. Donation and Workshop live in the left rail.
    let own_raw = app.own_raw_status();
    let own_status = if !app.connected {
        "connecting"
    } else {
        own_raw
    };
    let profile = app.lists.profile.as_ref();
    let identity_label = profile.map_or_else(
        || t.get("Profile").to_owned(),
        |profile| {
            format!(
                "{} {}",
                identity_avatar(&profile.avatar_emoji),
                if profile.display_name.is_empty() {
                    profile.username.clone()
                } else {
                    profile.display_name.clone()
                }
            )
        },
    );
    let identity_event = profile.map_or(Ui::Noop, |profile| {
        Ui::Profile(profile.id, ProfileAnchor::Sidebar)
    });
    let mic_muted = app.controls.muted.load(Ordering::Relaxed)
        || app.controls.deafened.load(Ordering::Relaxed)
        || app.controls.admin_muted.load(Ordering::Relaxed);
    let deafened = app.controls.deafened.load(Ordering::Relaxed);
    let mut account_links = row![].spacing(4);
    account_links = account_links
        .push(label_action(
            app,
            "2FA".to_owned(),
            Ui::TotpSettings,
            ButtonKind::Plain,
        ))
        .push(label_action(
            app,
            t.get("What's new").to_owned(),
            Ui::OpenDialog(Dialog::PatchNotes),
            ButtonKind::Plain,
        ));
    if profile.is_some_and(|profile| profile.is_admin) {
        account_links = account_links.push(label_action(
            app,
            t.get("Badge requests").to_owned(),
            Ui::OpenDialog(Dialog::BadgeRequests),
            ButtonKind::Plain,
        ));
    }
    account_links = account_links.push(label_action(
        app,
        t.get("Log out").to_owned(),
        Ui::Logout,
        ButtonKind::Plain,
    ));
    let bottom = container(
        column![
            row![
                button(text(identity_label).size(13))
                    .padding([6, 7])
                    .on_press(identity_event)
                    .style(button_style(c, ButtonKind::Plain)),
                horizontal_space(),
                dot(app, own_status),
                text(t.get(if own_status == "connecting" {
                    "Reconnecting…"
                } else {
                    "Connected"
                }))
                .size(10)
                .color(c.muted),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
            row![
                icon_button(
                    app,
                    svg_bytes!("mic"),
                    "Microphone",
                    Some(Ui::Mic),
                    36,
                    if mic_muted {
                        ButtonKind::Danger
                    } else {
                        ButtonKind::Plain
                    },
                ),
                icon_button(
                    app,
                    svg_bytes!("headphones"),
                    "Deafen",
                    Some(Ui::Deafen),
                    36,
                    if deafened {
                        ButtonKind::Danger
                    } else {
                        ButtonKind::Plain
                    },
                ),
                icon_button(
                    app,
                    svg_bytes!("bell"),
                    "Notification sound",
                    Some(Ui::NotificationSound(!app.settings.notification_sound)),
                    36,
                    if app.settings.notification_sound {
                        ButtonKind::Selected
                    } else {
                        ButtonKind::Plain
                    },
                ),
                icon_button(
                    app,
                    svg_bytes!("settings"),
                    "Settings",
                    Some(Ui::Panel(Panel::Settings)),
                    36,
                    if app.panel == Panel::Settings {
                        ButtonKind::Selected
                    } else {
                        ButtonKind::Plain
                    },
                ),
            ]
            .spacing(5)
            .wrap(),
            account_links.wrap(),
        ]
        .spacing(7),
    )
    .padding(9)
    .width(Length::Fill)
    .style(surface(c, c.bg, true));
    container(column![clean_scrollable(items).height(Length::Fill), bottom].spacing(10))
        .width(260)
        .height(Length::Fill)
        .padding(12)
        .style(surface(c, c.surface, false))
        .into()
}

fn conversation_kind<'a>(app: &'a App, id: i64) -> &'a str {
    app.conversations
        .iter()
        .find(|conversation| conversation.id == id)
        .map_or("channel", |conversation| conversation.kind.as_str())
}

fn call_status_text(app: &App) -> String {
    let t = app.language;
    if let Some((text, at)) = &app.call_notice {
        if at.elapsed() < std::time::Duration::from_secs(3) {
            return text.clone();
        }
    }
    let Some(call) = &app.call else {
        if let Some((id, _)) = &app.active {
            if app.available_calls.contains_key(id) {
                return t.get("Group call in progress").to_owned();
            }
        }
        return String::new();
    };
    match call.phase {
        CallPhase::Incoming if call.invite.is_some() => {
            t.get("Voice channel invitation").to_owned()
        }
        CallPhase::Incoming => format!("{}…", t.get("Incoming call")),
        CallPhase::Outgoing => format!("{}…", t.get("Calling")),
        CallPhase::Active => {
            if !app.connected {
                t.get("Reconnecting to voice…").to_owned()
            } else if call.rtc_enabled {
                if call.rtc_bridge {
                    t.get("WebRTC audio + WebSocket relay").to_owned()
                } else {
                    t.get("WebRTC audio").to_owned()
                }
            } else {
                t.get("WebSocket relay").to_owned()
            }
        }
    }
}

fn voice_status_text(app: &App) -> String {
    let t = app.language;
    let Some(call) = &app.call else {
        return t.get("Voice is off").to_owned();
    };
    if call.phase != CallPhase::Active {
        return t.get("Voice is off").to_owned();
    }
    if !app.connected {
        return t.get("Reconnecting to voice…").to_owned();
    }
    if !call.ready {
        return if call.attempts > 0 {
            t.get("Media isn't connecting. Retrying…").to_owned()
        } else {
            t.get("Connecting audio and video…").to_owned()
        };
    }
    let count = call.roster.len().max(1);
    if call.rtc_enabled {
        format!(
            "{} · {} · {count}",
            t.get("WebRTC audio"),
            t.get("In voice")
        )
    } else {
        format!("{} · {count}", t.get("In voice"))
    }
}

fn header_call_button<'a>(app: &'a App, id: i64, title: String, kind: &str) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let (label, event, calling) = if let Some(call) = &app.call {
        match call.phase {
            CallPhase::Outgoing => ("Cancel call", Some(Ui::Hangup), true),
            CallPhase::Active => (
                if call.direct {
                    "End call"
                } else {
                    "Leave voice"
                },
                Some(Ui::Hangup),
                true,
            ),
            CallPhase::Incoming => ("Incoming call", None, true),
        }
    } else if let Some(group) = app.available_calls.get(&id).copied() {
        (
            if group && kind == "group" {
                "Join call"
            } else {
                "Return to call"
            },
            app.connected
                .then_some(Ui::JoinAvailableCall(id, title, true)),
            false,
        )
    } else {
        (
            "Call",
            app.connected.then_some(Ui::StartCall(id, title, true)),
            false,
        )
    };
    let (text_color, border_color, bg_color) = if calling {
        (
            rgb(0xff9aa7),
            Color::from_rgba(255.0 / 255.0, 101.0 / 255.0, 122.0 / 255.0, 0.30),
            Color::from_rgba(255.0 / 255.0, 101.0 / 255.0, 122.0 / 255.0, 0.12),
        )
    } else {
        (
            rgb(0x8be5ba),
            Color::from_rgba(66.0 / 255.0, 211.0 / 255.0, 146.0 / 255.0, 0.22),
            Color::from_rgba(66.0 / 255.0, 211.0 / 255.0, 146.0 / 255.0, 0.10),
        )
    };
    button(
        row![
            icon(
                svg_bytes!("phone"),
                18,
                if event.is_some() { text_color } else { c.muted }
            ),
            text(t.get(label))
                .size(11)
                .font(ui_font(Weight::Bold))
                .line_height(1.2)
                .color(if event.is_some() { text_color } else { c.muted })
        ]
        .spacing(7)
        .align_y(Alignment::Center),
    )
    .height(36)
    .padding([7, 11])
    .on_press_maybe(event)
    .style(move |_, status| {
        let fill = match status {
            button::Status::Hovered => mix(bg_color, text_color, 0.14),
            button::Status::Pressed => mix(bg_color, c.bg, 0.15),
            button::Status::Disabled => mix(bg_color, c.bg, 0.55),
            _ => bg_color,
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: if status == button::Status::Disabled {
                c.muted
            } else {
                text_color
            },
            border: Border {
                color: border_color,
                width: 1.0,
                radius: c.radius.into(),
            },
            shadow: Shadow::default(),
        }
    })
    .into()
}

fn chat(app: &App) -> Element<'_, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let active = app.active.as_ref();
    let active_kind = active.map_or("", |(id, _)| conversation_kind(app, *id));
    let voice_room = active.is_some_and(|(id, _)| {
        app.call
            .as_ref()
            .is_some_and(|call| call.phase == CallPhase::Active && !call.direct && call.room == *id)
            && active_kind == "channel"
    });
    let title = active.map_or_else(
        || t.get("Choose a conversation").to_owned(),
        |(_, title)| title.clone(),
    );
    let subtitle = if active.is_none() {
        t.get("Choose a server, group or direct message").to_owned()
    } else if voice_room {
        t.get("Voice channel").to_owned()
    } else if active_kind == "group" && !app.members.is_empty() {
        format!(
            "{}: {}",
            t.get("Members"),
            app.members
                .iter()
                .map(|member| format!(
                    "{} {}",
                    avatar(&member.avatar_emoji),
                    if member.display_name.is_empty() {
                        member.username.clone()
                    } else {
                        member.display_name.clone()
                    }
                ))
                .collect::<Vec<_>>()
                .join(" · ")
        )
    } else {
        t.get("End-to-end encryption").to_owned()
    };

    let mut tools = row![].spacing(8).align_y(Alignment::Center);
    if let Some((id, _)) = active {
        let is_dm = active_kind == "dm";
        let is_group = active_kind == "group";
        if is_dm {
            if let Some(peer) = app
                .members
                .iter()
                .find(|member| Some(member.user_id) != app.mine())
                .map(|member| member.user_id)
            {
                tools = tools.push(tool_action(
                    app,
                    t.get("Block").to_owned(),
                    Some(Ui::BlockDm(peer)),
                    ButtonKind::Plain,
                ));
            }
        }
        if app.server.is_some() && active_kind == "channel" {
            tools = tools.push(tool_action(
                app,
                t.get("Members").to_owned(),
                Some(Ui::Roster),
                if app.show_roster {
                    ButtonKind::Selected
                } else {
                    ButtonKind::Plain
                },
            ));
        }
        let call_status = call_status_text(app);
        if !call_status.is_empty() {
            tools = tools.push(text(call_status).size(11).color(rgb(0xb7b2d8)));
        }
        if is_dm || is_group || app.call.is_some() {
            tools = tools.push(header_call_button(app, *id, title.clone(), active_kind));
        }
        if is_group {
            tools = tools.push(tool_action(
                app,
                format!("+ {}", t.get("Member")),
                Some(Ui::GroupInvite(*id)),
                ButtonKind::Plain,
            ));
        }
        tools = tools
            .push(tool_action(
                app,
                t.get("Keys E2E").to_owned(),
                Some(Ui::Keys),
                ButtonKind::Plain,
            ))
            .push(text(voice_status_text(app)).size(11).color(
                if app.call.is_some() && app.connected {
                    rgb(0x77e2b2)
                } else {
                    rgb(0x86868c)
                },
            ));
        if app
            .call
            .as_ref()
            .is_some_and(|call| call.phase == CallPhase::Active && !call.direct && call.room == *id)
        {
            tools = tools.push(tool_action(
                app,
                t.get("Leave voice").to_owned(),
                Some(Ui::Hangup),
                ButtonKind::Plain,
            ));
        }
    }
    let header = container(
        row![
            column![
                eyebrow(t.get("Messages")).color(c.muted),
                heading(title.clone()).size(17).color(rgb(0xf3f2fa)),
                text(subtitle)
                    .size(11)
                    .color(rgb(0x86868c))
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            ]
            .spacing(2)
            .width(Length::Fill),
            container(tools.wrap())
                .align_x(Alignment::End)
                .max_width(640),
        ]
        .spacing(14)
        .align_y(Alignment::Center),
    )
    .padding([13, 26])
    .width(Length::Fill)
    .style(surface(c, c.surface, false));

    let Some((id, _)) = active else {
        return column![
            header,
            container(label(app, "Choose a conversation"))
                .center_x(Length::Fill)
                .center_y(Length::Fill)
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
    };

    let gap = if app.settings.square { 12.0 } else { 10.0 };
    let mut messages = column![].spacing(gap);
    if app.loading && app.messages.is_empty() {
        messages = messages.push(
            container(label(app, "Please wait, the conversation is loading"))
                .center_x(Length::Fill)
                .padding(20),
        );
    } else if !app.messages.is_empty() {
        messages = messages.push(container(action(
            app,
            "Older messages",
            Ui::More,
            ButtonKind::Plain,
        )));
    } else {
        messages = messages.push(
            container(label(app, "No messages yet — say hi first!"))
                .center_x(Length::Fill)
                .padding(20),
        );
    }
    let mut previous: Option<&ChatMessage> = None;
    for item in &app.messages {
        let stacked = previous.is_some_and(|p| {
            p.wire.id > 0
                && item.wire.id > 0
                && p.wire.sender.user_id > 0
                && item.wire.sender.user_id > 0
                && p.wire.sender.user_id == item.wire.sender.user_id
                && item.reply.is_none()
                && p.wire.created_at > 0
                && item.wire.created_at > 0
                && p.wire.created_at.div_euclid(60) == item.wire.created_at.div_euclid(60)
        });
        messages = messages.push(bubble(app, item, stacked, gap));
        previous = Some(item);
    }

    let count = app.draft.chars().count();
    let muted = app.muted_by_server();
    let allowed = !muted && count > 0 && count <= app.message_limit;
    let mut pre_composer = column![].spacing(0).width(Length::Fill);
    if let Some(started) = app.recording_since {
        pre_composer = pre_composer.push(
            container(
                row![
                    container(Space::new(Length::Fixed(10.0), Length::Fixed(10.0))).style(|_| {
                        container::Style {
                            background: Some(rgb(DANGER_TEXT).into()),
                            border: Border::default().rounded(10),
                            ..Default::default()
                        }
                    }),
                    text(format!(
                        "{} / 0:30",
                        format_duration(started.elapsed().as_secs().min(30))
                    ))
                    .size(13),
                    action(app, "Cancel", Ui::FinishRecording(false), ButtonKind::Plain),
                    action(app, "Send", Ui::FinishRecording(true), ButtonKind::Primary),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding([10, 26])
            .width(Length::Fill)
            .style(surface(c, c.surface, false)),
        );
    }
    if let Some(reply) = &app.reply {
        pre_composer = pre_composer.push(
            container(
                row![
                    text(t.reply_label(&reply.author, &reply.text))
                        .size(12)
                        .width(Length::Fill),
                    reply_cancel(app, Ui::Unreply),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([7, 20])
            .width(Length::Fill)
            .style(surface(c, c.bg_dark, false)),
        );
    }
    let mut composer = column![].spacing(0).width(Length::Fill);
    if muted {
        composer = composer.push(
            container(
                row![
                    container(
                        text(t.get("You are temporarily muted"))
                            .size(13)
                            .color(c.muted)
                    )
                    .width(Length::Fill),
                    icon_button(
                        app,
                        svg_bytes!("paperclip"),
                        "Attach",
                        None,
                        48,
                        ButtonKind::Plain
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([12, 20])
            .width(Length::Fill),
        );
    } else {
        let mut row_input = row![
            input(app, "Write a message…", &app.draft, Field::Draft)
                .on_submit_maybe(allowed.then_some(Ui::Send)),
            container(
                text(format!("{count} / {}", app.message_limit))
                    .size(11)
                    .line_height(1.0)
                    .color(if count > app.message_limit {
                        rgb(DANGER_TEXT)
                    } else {
                        c.muted
                    })
            )
            .padding(iced::Padding::default().left(6)),
            icon_button(
                app,
                svg_bytes!("paperclip"),
                "Attach",
                Some(Ui::Attach),
                48,
                ButtonKind::Plain
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        if active_kind == "dm" {
            row_input = row_input.push(icon_button(
                app,
                svg_bytes!("mic"),
                "Record voice message",
                app.can_record_voice().then_some(Ui::RecordVoice),
                48,
                ButtonKind::Plain,
            ));
        }
        row_input = row_input.push(icon_button(
            app,
            svg_bytes!("send"),
            "Send",
            allowed.then_some(Ui::Send),
            48,
            ButtonKind::Primary,
        ));
        composer = composer.push(container(row_input).padding([12, 20]).width(Length::Fill));
    }
    let bottom_bar: Element<'_, Ui> = column![pre_composer, composer].width(Length::Fill).into();

    let mut main = column![header];
    // The call panel belongs to the active call conversation (or to a live
    // group-call preview), never to unrelated text chats.
    if app
        .call
        .as_ref()
        .is_some_and(|call| call.phase == CallPhase::Active && call.room == *id)
    {
        main = main.push(call(app));
    } else if app.call.is_none() && active_kind == "group" && app.available_calls.contains_key(id) {
        main = main.push(group_call_preview(app, *id, title.clone()));
    }
    main = main.push(
        clean_scrollable(container(messages).padding([24, 40]).width(Length::Fill))
            .id(scrollable::Id::new("messages"))
            .height(Length::Fill),
    );
    if !voice_room {
        main = main.push(
            container(bottom_bar)
                .width(Length::Fill)
                .style(surface(c, c.surface, false)),
        );
    }
    main.width(Length::Fill).height(Length::Fill).into()
}

fn group_call_preview<'a>(app: &'a App, id: i64, title: String) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    container(
        row![
            icon(svg_bytes!("phone"), 20, c.accent),
            column![
                text(t.get("Group call in progress")).size(15),
                text(t.get("Join the group call to hear the participants."))
                    .size(12)
                    .color(c.muted),
            ]
            .spacing(2),
            horizontal_space(),
            label_action(
                app,
                t.get("Join call").to_owned(),
                Ui::JoinAvailableCall(id, title, true),
                ButtonKind::Primary,
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([12, 22])
    .width(Length::Fill)
    .style(surface(c, c.surface, false))
    .into()
}

fn can_moderate(app: &App) -> bool {
    app.lists
        .profile
        .as_ref()
        .is_some_and(|profile| profile.is_admin)
        || app
            .server
            .and_then(|id| app.lists.servers.iter().find(|server| server.id == id))
            .is_some_and(|server| server.permissions.manage_server)
}

fn voice_waveform<'a>(app: &App, voice_id: i64, active: bool) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let mut bars = row![].spacing(3).align_y(Alignment::End).height(22);
    for index in 0..14i64 {
        let height = 6 + ((voice_id.wrapping_mul(index + 7).wrapping_mul(13)).rem_euclid(16));
        let color = if active { c.accent } else { c.muted };
        bars = bars.push(
            container(Space::new(Length::Fixed(3.0), Length::Fixed(height as f32))).style(
                move |_| container::Style {
                    background: Some(color.into()),
                    border: Border::default().rounded(1),
                    ..Default::default()
                },
            ),
        );
    }
    bars.into()
}

fn reaction_chip<'a>(app: &App, label: String, event: Ui, mine: bool) -> button::Button<'a, Ui> {
    let c = Colors::from(app);
    button(text(label).size(12))
        .padding([5, 9])
        .on_press(event)
        .style(move |_, status| {
            let base = if mine { c.soft } else { c.surface };
            let fill = match status {
                button::Status::Hovered => c.bg_hover,
                button::Status::Pressed => mix(base, c.bg, 0.15),
                button::Status::Disabled => mix(base, c.bg, 0.55),
                _ => base,
            };
            button::Style {
                background: Some(Background::Color(fill)),
                text_color: if mine { c.accent } else { c.text },
                border: Border {
                    color: if mine {
                        mix(c.border, c.accent, 0.5)
                    } else {
                        c.border
                    },
                    width: 1.0,
                    radius: c.radius.into(),
                },
                shadow: Shadow::default(),
            }
        })
}

fn bubble<'a>(app: &'a App, item: &'a ChatMessage, stacked: bool, gap: f32) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let mine = app.mine() == Some(item.wire.sender.user_id);
    let background = if app.highlight == Some(item.wire.id) {
        c.soft
    } else if mine {
        c.raised
    } else {
        c.surface
    };

    let mut body = column![].spacing(4);
    if !stacked {
        let name_color = item
            .wire
            .role_color
            .as_deref()
            .and_then(hex_color)
            .unwrap_or(c.muted);
        let author_name = if item.wire.display_name.is_empty() {
            item.wire.sender.username.clone()
        } else {
            item.wire.display_name.clone()
        };
        let author_button = button(
            text(author_name)
                .size(11)
                .font(ui_font(Weight::Normal))
                .line_height(1.4)
                .color(name_color),
        )
        .padding(0)
        .style(move |_, status| button::Style {
            background: None,
            text_color: if status == button::Status::Hovered {
                mix(name_color, Color::WHITE, 0.25)
            } else {
                name_color
            },
            border: Border::default(),
            shadow: Shadow::default(),
            ..button::Style::default()
        })
        .on_press(Ui::Profile(item.wire.sender.user_id, ProfileAnchor::Chat));
        body = body.push(author_button);
    }

    if let Some(reply) = &item.reply {
        body = body.push(
            button(
                text(format!("↪ {}: {}", reply.author, reply.text))
                    .size(11)
                    .color(c.muted),
            )
            .padding([1, 3])
            .style(move |_, _| button::Style {
                background: None,
                text_color: c.muted,
                border: Border::default(),
                shadow: Shadow::default(),
                ..button::Style::default()
            })
            .on_press(Ui::Jump(reply.id)),
        );
    }

    let mut bubble_content = column![].spacing(7);
    if let Some(file) = &item.file {
        let mut file_card = column![].spacing(6);
        file_card = file_card
            .push(
                text(format!(
                    "📎 {}{}",
                    file.name,
                    if file.size.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", file.size)
                    }
                ))
                .size(13)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            )
            .push(
                text(t.get("⚠ Don't open files from strangers: the link leads to a public third-party file host. The file is not protected by Belka end-to-end encryption. File sharing depends on external websites."))
                    .size(11)
                    .color(c.muted)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            );
        let mut file_actions = row![].spacing(6).align_y(Alignment::Center);
        if file.previewable {
            file_actions = file_actions.push(action(
                app,
                "Open",
                Ui::Link(file.url.clone()),
                ButtonKind::Plain,
            ));
        }
        file_actions = file_actions.push(action(
            app,
            "Download",
            Ui::Link(file.url.clone()),
            ButtonKind::Plain,
        ));
        file_card = file_card.push(file_actions);
        bubble_content = bubble_content.push(
            container(file_card)
                .padding(10)
                .style(plain_container(c, c.surface)),
        );
    } else if let Some(voice) = &item.voice {
        let played = app.voice_played.contains(&voice.id);
        let error = app.voice_errors.get(&voice.id);
        let playing = app.playing == Some(voice.id);
        let mut card = row![].spacing(10).align_y(Alignment::Center);
        if !mine && played && error.is_none() {
            card = card.push(
                container(icon(svg_bytes!("check"), 18, c.accent))
                    .width(38)
                    .height(38)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .style(plain_container(c, c.surface)),
            );
        } else {
            card = card.push(icon_button(
                app,
                if playing {
                    svg_bytes!("pause")
                } else {
                    svg_bytes!("play")
                },
                "Play voice message",
                Some(Ui::PlayVoice(voice.id)),
                38,
                ButtonKind::Plain,
            ));
        }
        card = card
            .push(voice_waveform(app, voice.id, playing || played))
            .push(text(format_duration(voice.dur)).size(12).color(c.muted));
        if let Some(error) = error {
            card = card.push(
                text(error.clone())
                    .size(11)
                    .color(rgb(DANGER_TEXT))
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            );
            card = card.push(action(
                app,
                "Retry",
                Ui::PlayVoice(voice.id),
                ButtonKind::Plain,
            ));
        } else if played {
            card = card.push(
                text(t.get("Listened"))
                    .size(12)
                    .color(mix(c.muted, c.surface, 0.35)),
            );
        } else if playing {
            card = card.push(text(t.get("Playing…")).size(12).color(c.muted));
        }
        bubble_content = bubble_content.push(
            container(card)
                .padding([10, 13])
                .width(Length::Fill)
                .style(plain_container(c, c.surface)),
        );
    } else if item.error {
        bubble_content = bubble_content.push(
            text(t.get("Could not decrypt message"))
                .color(rgb(DANGER_TEXT))
                .size(13),
        );
    } else if !(item.invite_only && !item.invite_codes.is_empty()) {
        bubble_content = bubble_content.push(
            text(&item.body)
                .size(13)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
        );
    }
    if !item.invite_codes.is_empty() {
        for code in &item.invite_codes {
            let mut card = column![].spacing(6);
            if let Some(preview) = app.invite_previews.get(code) {
                card = card.push(
                    text(format!(
                        "{} · {} {}",
                        preview.server_name,
                        preview.member_count,
                        t.get("participants")
                    ))
                    .size(13),
                );
            } else {
                card = card.push(text(t.get("Invitation")).size(13));
            }
            card = card.push(action(
                app,
                "Join",
                Ui::Run(Action::JoinCode(code.clone())),
                ButtonKind::Primary,
            ));
            bubble_content = bubble_content.push(
                container(card)
                    .padding(10)
                    .width(Length::Fill)
                    .style(plain_container(c, c.surface)),
            );
        }
    }
    if item.wire.created_at > 0 {
        let timestamp = format_stamp(item.wire.created_at);
        if !timestamp.is_empty() {
            bubble_content =
                bubble_content.push(text(timestamp).size(10).color(Color { a: 0.75, ..c.muted }));
        }
    }
    let bubble_card = container(bubble_content)
        .padding([11, 14])
        .max_width(620)
        .style(move |_| container::Style {
            background: Some(background.into()),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.055),
                width: 1.0,
                radius: c.radius(14.0).into(),
            },
            ..Default::default()
        });
    body = body.push(bubble_card);

    if !item.wire.reactions.is_empty() {
        let mut reactions = row![].spacing(5).align_y(Alignment::Center);
        for reaction in &item.wire.reactions {
            reactions = reactions.push(reaction_chip(
                app,
                format!("{} {}", reaction.emoji, reaction.count),
                Ui::Run(Action::Reaction(item.wire.id, reaction.emoji.clone())),
                reaction.selected,
            ));
        }
        body = body.push(reactions.wrap());
    }

    let msg_body = container(body)
        .width(Length::Fill)
        .max_width(720)
        .align_x(if mine {
            Alignment::End
        } else {
            Alignment::Start
        });
    let avatar_emoji = avatar(&item.wire.avatar_emoji);
    let avatar_node: Element<'_, Ui> = if stacked {
        Space::new(32, 32).into()
    } else {
        button(
            container(text(avatar_emoji).size(13).line_height(1.0))
                .width(32)
                .height(32)
                .center_x(Length::Fill)
                .center_y(Length::Fill),
        )
        .width(32)
        .height(32)
        .padding(0)
        .style(move |_, status| {
            let fill = if status == button::Status::Hovered {
                c.bg_hover
            } else {
                c.surface
            };
            button::Style {
                background: Some(Background::Color(fill)),
                text_color: c.text,
                border: Border {
                    color: c.border,
                    width: 1.0,
                    radius: c.radius(11.0).into(),
                },
                shadow: Shadow::default(),
            }
        })
        .on_press(Ui::Profile(item.wire.sender.user_id, ProfileAnchor::Chat))
        .into()
    };
    let row = if mine {
        row![horizontal_space(), msg_body, avatar_node]
    } else {
        row![avatar_node, msg_body, horizontal_space()]
    }
    .spacing(gap)
    .align_y(Alignment::Start)
    .width(Length::Fill);
    mouse_area(row)
        .on_right_press(Ui::OpenDialog(Dialog::MessageActions(item.wire.id)))
        .into()
}

fn roster(app: &App) -> Element<'_, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let online_count = app
        .members
        .iter()
        .filter(|member| {
            presence_online(app, member.user_id, member.online, &member.presence_status)
        })
        .count();
    let mut sorted: Vec<&belka_protocol::Member> = app.members.iter().collect();
    sorted.sort_by(|a, b| {
        let online_a = presence_online(app, a.user_id, a.online, &a.presence_status);
        let online_b = presence_online(app, b.user_id, b.online, &b.presence_status);
        online_b.cmp(&online_a).then_with(|| b.rank.cmp(&a.rank))
    });
    let mut members = column![
        text(format!(
            "{} · {} {}",
            t.get("Members"),
            online_count,
            t.get("online")
        ))
        .size(12)
        .color(c.muted),
    ]
    .spacing(9);
    for member in sorted {
        let online = presence_online(app, member.user_id, member.online, &member.presence_status);
        let status = if online {
            presence_status(app, member.user_id, member.online, &member.presence_status)
        } else {
            "offline"
        };
        let name_color = member
            .role_color
            .as_deref()
            .and_then(hex_color)
            .unwrap_or(c.text);
        let name = if member.display_name.is_empty() {
            member.username.clone()
        } else {
            member.display_name.clone()
        };
        let member_button = button(
            row![
                text(avatar(&member.avatar_emoji)).size(14),
                text(name).size(13).color(name_color)
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([5, 7])
        .on_press(Ui::Profile(member.user_id, ProfileAnchor::Roster))
        .style(button_style(c, ButtonKind::Plain));
        let server = app
            .server
            .and_then(|id| app.lists.servers.iter().find(|server| server.id == id));
        let mut member_row = column![
            row![dot(app, status), member_button]
                .spacing(6)
                .align_y(Alignment::Center)
        ]
        .spacing(4);
        if let Some(server) = server {
            if app.mine() != Some(member.user_id) {
                let banned = member.role == "banned";
                let show_controls = if banned {
                    server.permissions.ban
                } else {
                    server.permissions.manage_roles
                        || server.permissions.kick
                        || server.permissions.ban
                };
                let mut controls = row![].spacing(4);
                if !show_controls {
                    // Nothing this role may do to that member.
                } else if banned {
                    if server.permissions.ban {
                        controls = controls.push(label_action(
                            app,
                            t.get("Unban").to_owned(),
                            Ui::Confirm(Action::KickMember(server.id, member.user_id, "unban")),
                            ButtonKind::Plain,
                        ));
                    }
                } else {
                    if server.permissions.manage_roles {
                        controls = controls.push(chip(
                            app,
                            t.get("No role").to_owned(),
                            Ui::Run(Action::AssignRole(server.id, member.user_id, None)),
                            member.role_id.is_none(),
                        ));
                        for role in &app.roles {
                            controls = controls.push(chip(
                                app,
                                role.name.clone(),
                                Ui::Run(Action::AssignRole(
                                    server.id,
                                    member.user_id,
                                    Some(role.id),
                                )),
                                member.role_id == Some(role.id),
                            ));
                        }
                        controls = controls.push(label_action(
                            app,
                            t.get("Promote").to_owned(),
                            Ui::Run(Action::KickMember(server.id, member.user_id, "promote")),
                            ButtonKind::Plain,
                        ));
                        controls = controls.push(label_action(
                            app,
                            t.get("Demote").to_owned(),
                            Ui::Run(Action::KickMember(server.id, member.user_id, "demote")),
                            ButtonKind::Plain,
                        ));
                    }
                    if server.permissions.kick {
                        controls = controls.push(label_action(
                            app,
                            t.get("Kick").to_owned(),
                            Ui::Confirm(Action::KickMember(server.id, member.user_id, "kick")),
                            ButtonKind::Plain,
                        ));
                    }
                    if server.permissions.ban {
                        controls = controls.push(label_action(
                            app,
                            t.get("Ban").to_owned(),
                            Ui::Confirm(Action::KickMember(server.id, member.user_id, "ban")),
                            ButtonKind::Plain,
                        ));
                    }
                }
                if show_controls {
                    member_row = member_row.push(controls.wrap());
                }
            }
        }
        members = members.push(member_row);
    }
    container(clean_scrollable(members))
        .width(225)
        .height(Length::Fill)
        .padding(13)
        .style(surface(c, c.surface, false))
        .into()
}

fn call_tile<'a>(
    app: &'a App,
    call: &'a Call,
    user_id: i64,
    video_kind: u8,
    handle: Option<&image::Handle>,
    label_text: String,
    avatar_emoji: String,
    speaking: bool,
    admin_muted: bool,
    self_muted: bool,
    deafened: bool,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let key = (user_id, video_kind);
    let zoomed = call.zoom.contains(&key);
    let hovered = call.hover_tile == Some(key);
    let width = if zoomed { 440.0 } else { 215.0 };
    let border_color = if speaking { c.accent } else { c.border };
    let border_width = if speaking { 3.0 } else { 1.0 };
    let name_color = if handle.is_some() {
        Color::WHITE
    } else {
        c.text
    };
    let name_button = button(text(label_text).size(12).color(name_color))
        .padding([1, 3])
        .style(move |_, _| button::Style {
            background: None,
            text_color: name_color,
            border: Border::default(),
            shadow: Shadow::default(),
            ..button::Style::default()
        })
        .on_press(Ui::Profile(user_id, ProfileAnchor::Voice));
    let mut name_row = row![name_button].spacing(4).align_y(Alignment::Center);
    if admin_muted || deafened || self_muted {
        let (icon_bytes, tint) = if deafened {
            (svg_bytes!("headphones_off"), rgb(0xff9aa7))
        } else {
            (svg_bytes!("mic_off"), rgb(0xff9aa7))
        };
        name_row = name_row.push(icon(icon_bytes, 15, tint));
    }
    let base: Element<'a, Ui> = if let Some(handle) = handle {
        stack![
            image(handle.clone())
                .width(width)
                .height(160)
                .content_fit(ContentFit::Cover),
            container(name_row)
                .padding([4, 7])
                .width(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.55).into()),
                    ..Default::default()
                })
                .align_bottom(Length::Fill),
        ]
        .into()
    } else {
        let mut info = column![text(avatar_emoji).size(36), name_row,]
            .spacing(8)
            .align_x(Alignment::Center);
        if admin_muted {
            info = info.push(
                text(t.get("Muted by a moderator"))
                    .size(10)
                    .color(rgb(DANGER_TEXT)),
            );
        }
        container(info)
            .width(width)
            .height(160)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(plain_container(c, if speaking { c.soft } else { c.raised }))
            .into()
    };
    let content: Element<'a, Ui> = if hovered {
        let zoom_text = if zoomed {
            t.get("Zoom out")
        } else {
            t.get("Zoom in")
        };
        stack![
            base,
            container(text(zoom_text).size(12).color(Color::WHITE))
                .width(width)
                .height(160)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.35).into()),
                    ..Default::default()
                }),
        ]
        .into()
    } else {
        base
    };
    let tile = container(content)
        .width(width)
        .height(160)
        .clip(true)
        .style(move |_| container::Style {
            background: Some(c.raised.into()),
            border: Border {
                color: border_color,
                width: border_width,
                radius: c.radius.into(),
            },
            ..Default::default()
        });
    let mut area = mouse_area(tile)
        .on_press(Ui::Zoom(key))
        .on_enter(Ui::Hover(Some(key)))
        .on_exit(Ui::Hover(None));
    if user_id == app.mine().unwrap_or(0) {
        if video_kind == 1 {
            area = area.on_right_press(Ui::SwitchCamera);
        }
    } else {
        area = area.on_right_press(Ui::OpenDialog(Dialog::ParticipantMenu(user_id)));
    }
    area.into()
}

fn call<'a>(app: &'a App) -> Element<'a, Ui> {
    let Some(call) = &app.call else {
        return Space::new(0, 0).into();
    };
    if call.phase != CallPhase::Active {
        return Space::new(0, 0).into();
    }
    let c = Colors::from(app);
    let t = app.language;
    let own = app.mine().unwrap_or(0);
    let heading = if call.group && call.direct {
        "Group call"
    } else if !call.direct {
        "Join voice"
    } else {
        "Voice call"
    };
    let mut controls = column![].spacing(10);
    controls = controls.push(
        row![
            column![
                text(t.get(heading)).size(18),
                text(&call.label).size(14).color(c.muted),
            ]
            .spacing(2),
            horizontal_space(),
            text(call_status_text(app)).size(12).color(c.muted),
        ]
        .align_y(Alignment::Center),
    );
    controls = controls.push(text(voice_status_text(app)).size(12).color(c.muted));

    // Participant tiles with real camera/screen frames, speaking border,
    // per-camera zoom and moderator/self mute indicators.
    let mut tiles = row![].spacing(10);
    let mut rendered_any = false;
    for user in &call.roster {
        let display = if user.display_name.is_empty() {
            user.username.clone()
        } else {
            user.display_name.clone()
        };
        let speaking = user.speaking || call.speaking.contains(&user.user_id);
        let mut video_keys: Vec<(i64, u8)> = call
            .video
            .keys()
            .filter(|(peer, kind)| *peer == user.user_id && (*kind == 1 || *kind == 2))
            .copied()
            .collect();
        video_keys.sort();
        if video_keys.is_empty() {
            rendered_any = true;
            tiles = tiles.push(call_tile(
                app,
                call,
                user.user_id,
                0,
                None,
                display,
                avatar(&user.avatar_emoji),
                speaking,
                user.admin_muted,
                user.self_muted,
                user.deafened,
            ));
        } else {
            for key in video_keys {
                if let Some((_, handle)) = call.video.get(&key) {
                    rendered_any = true;
                    tiles = tiles.push(call_tile(
                        app,
                        call,
                        user.user_id,
                        key.1,
                        Some(handle),
                        if key.1 == 2 {
                            format!("{} · {}", display, t.get("Screen sharing"))
                        } else {
                            display.clone()
                        },
                        avatar(&user.avatar_emoji),
                        speaking,
                        user.admin_muted,
                        user.self_muted,
                        user.deafened,
                    ));
                }
            }
        }
    }
    if !rendered_any && own != 0 {
        let self_user = call.roster.iter().find(|user| user.user_id == own);
        tiles = tiles.push(call_tile(
            app,
            call,
            own,
            0,
            None,
            t.get("You").to_owned(),
            "🙂".into(),
            call.speaking.contains(&own),
            self_user.is_some_and(|user| user.admin_muted),
            self_user.is_some_and(|user| user.self_muted),
            self_user.is_some_and(|user| user.deafened),
        ));
    }
    if !call.roster.is_empty() || rendered_any {
        controls = controls.push(tiles.wrap());
    }

    let camera_on = call.captures.contains_key(&Source::Camera);
    let screen_on = call.captures.contains_key(&Source::Screen);
    let ptt_held = app.controls.ptt_held.load(Ordering::Relaxed);
    let blocked = app.controls.microphone_blocked();
    let has_stage = call.video.keys().any(|(_, kind)| *kind == 1 || *kind == 2);

    // Stage reaction buttons (heart / laugh), matching the website payload and
    // colour cycling; only when there is a camera/screen stage.
    if has_stage {
        let mut reactions = row![].spacing(6).align_y(Alignment::Center);
        reactions = reactions.push(tooltip(
            button(
                container(icon(svg_bytes!("heart"), 22, c.text))
                    .width(46)
                    .height(46)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            )
            .padding(0)
            .on_press(Ui::CallReaction("❤️", "heart"))
            .style(circle_button_style(c, ButtonKind::Plain)),
            text(t.get("Heart")).size(12),
            tooltip::Position::Top,
        ));
        reactions = reactions.push(tooltip(
            button(
                container(icon(svg_bytes!("laugh"), 22, c.text))
                    .width(46)
                    .height(46)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            )
            .padding(0)
            .on_press(Ui::CallReaction("😂", "laugh"))
            .style(circle_button_style(c, ButtonKind::Plain)),
            text(t.get("Laugh")).size(12),
            tooltip::Position::Top,
        ));
        controls = controls.push(reactions);
    }

    // Toolbar order: mic, deafen, push-to-talk (when enabled), camera, screen,
    // device settings, hangup, add friend/invite.
    let mut buttons = row![].spacing(4).align_y(Alignment::Center);
    buttons = buttons.push(call_control(
        app,
        svg_bytes!("mic"),
        "Microphone",
        (!call.admin_muted).then_some(Ui::Mic),
        if blocked {
            ButtonKind::Danger
        } else {
            ButtonKind::Plain
        },
    ));
    buttons = buttons.push(call_control(
        app,
        svg_bytes!("headphones"),
        "Deafen",
        Some(Ui::Deafen),
        if app.controls.deafened.load(Ordering::Relaxed) {
            ButtonKind::Danger
        } else {
            ButtonKind::Plain
        },
    ));
    if app.settings.push_to_talk {
        buttons = buttons.push(call_control(
            app,
            svg_bytes!("mic"),
            "Hold to talk",
            Some(Ui::Ptt(!ptt_held)),
            if ptt_held {
                ButtonKind::Selected
            } else {
                ButtonKind::Plain
            },
        ));
    }
    buttons = buttons.push(call_control(
        app,
        svg_bytes!("video"),
        "Camera",
        call.ready.then_some(Ui::Capture(Source::Camera)),
        if camera_on {
            ButtonKind::Selected
        } else {
            ButtonKind::Plain
        },
    ));
    buttons = buttons.push(call_control(
        app,
        svg_bytes!("screen"),
        "Share screen",
        call.ready.then_some(Ui::Capture(Source::Screen)),
        if screen_on {
            ButtonKind::Selected
        } else {
            ButtonKind::Plain
        },
    ));
    buttons = buttons.push(call_control(
        app,
        svg_bytes!("settings"),
        "Sound and video",
        Some(Ui::OpenDialog(Dialog::MediaSettings)),
        ButtonKind::Plain,
    ));
    buttons = buttons.push(call_control(
        app,
        svg_bytes!("hangup"),
        if call.group && call.direct {
            "Leave group call"
        } else {
            "Hang up"
        },
        Some(Ui::Hangup),
        ButtonKind::Danger,
    ));
    buttons = buttons.push(call_control(
        app,
        svg_bytes!("add_friend"),
        "Add friend to call",
        Some(Ui::OpenDialog(Dialog::Prompt(PromptState {
            action: if call.direct {
                PromptAction::CallAdd
            } else {
                PromptAction::InviteToVoice
            },
            value: String::new(),
        }))),
        ButtonKind::Plain,
    ));
    if camera_on {
        buttons = buttons.push(call_control(
            app,
            svg_bytes!("next"),
            "Switch camera",
            Some(Ui::SwitchCamera),
            ButtonKind::Plain,
        ));
    }
    controls = controls.push(buttons.wrap());
    container(controls)
        .width(Length::Fill)
        .padding([12, 22])
        .style(surface(c, c.surface, false))
        .into()
}

fn settings_heading<'a>(app: &App, key: &'static str) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let label = app.language.get(key).to_uppercase();
    column![
        container(Space::new(Length::Fill, Length::Fixed(1.0)))
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(c.border.into()),
                ..Default::default()
            }),
        container(
            text(label)
                .size(11)
                .font(ui_font(Weight::Bold))
                .color(c.muted)
                .line_height(1.3)
        )
        .padding(iced::Padding::default().top(16).bottom(2)),
    ]
    .spacing(0)
    .width(Length::Fill)
    .into()
}

fn settings(app: &App) -> Element<'_, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let profile = app.lists.profile.as_ref();
    let admin = profile.is_some_and(|profile| profile.is_admin);
    let other = match app.settings.network {
        Network::Clear => Network::Ygg,
        Network::Ygg => Network::Clear,
    };
    let instance = app
        .instance_name(app.settings.network, &app.settings.endpoint)
        .map(|name| instance_label(app, app.settings.network, name, &app.settings.endpoint));
    let explanation = if app.settings.network == Network::Ygg {
        "You're on Yggdrasil — a network on top of the internet: it works even under censorship and allow-lists. The Clearnet account is separate; you'll need to log in or register again."
    } else {
        "You're on Clearnet — the regular internet. Yggdrasil is for when the regular internet is unavailable; the account there is separate."
    };

    let mut body = column![
        row![
            text(t.get("Settings")).size(16).font(ui_font(Weight::Bold)),
            horizontal_space(),
            glyph_button(
                app,
                "×",
                "Close",
                Some(Ui::Panel(Panel::Chat)),
                34,
                ButtonKind::Plain
            )
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(14)
    .width(Length::Fill);

    // ── Profile ─────────────────────────────────────────────
    body = body.push(settings_heading(app, "Profile"));
    if let Some(profile) = profile {
        body = body.push(
            row![
                button(
                    row![
                        text(avatar(&profile.avatar_emoji)).size(18),
                        text(if profile.display_name.is_empty() {
                            profile.username.clone()
                        } else {
                            profile.display_name.clone()
                        })
                        .size(15),
                        text(format!("#{}", profile.account_no))
                            .size(12)
                            .color(c.muted),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .padding([5, 7])
                .on_press(Ui::Profile(profile.id, ProfileAnchor::Settings))
                .style(button_style(c, ButtonKind::Plain)),
            ]
            .spacing(8),
        );
    }
    let bio_count = app.bio.chars().count();
    body = body
        .push(
            row![
                label(app, "About me"),
                horizontal_space(),
                text(format!("{bio_count} / 100"))
                    .size(11)
                    .color(if bio_count > 100 {
                        rgb(DANGER_TEXT)
                    } else {
                        c.muted
                    }),
            ]
            .width(Length::Fill),
        )
        .push(input(
            app,
            "A few words about yourself. Links are prohibited.",
            &app.bio,
            Field::Bio,
        ));
    if let Some(profile) = profile {
        if profile.badge_url.starts_with("https://") || profile.badge_url.starts_with("http://") {
            body = body
                .push(label(app, "Artist link"))
                .push(text(profile.badge_url.clone()).size(11).color(c.muted));
        }
    }
    body = body
        .push(action(
            app,
            "Save",
            Ui::Run(Action::UpdateBio(app.bio.trim().to_owned())),
            ButtonKind::Primary,
        ))
        .push(settings_heading(app, "Privacy"))
        .push(label(app, "Presence status"));
    let own = app.own_raw_status();
    let presence_options = vec![
        Choice::new(t.get("Online"), "online"),
        Choice::new(t.get("Do not disturb"), "dnd"),
        Choice::new(t.get("Invisible"), "invisible"),
    ];
    let presence_selected = presence_options
        .iter()
        .find(|choice| choice.value == own)
        .cloned();
    body = body
        .push(
            select_choice(app, presence_options.clone(), presence_selected, |choice| {
                Ui::Run(Action::SetPresence(match choice.value.as_str() {
                    "dnd" => "dnd",
                    "invisible" => "invisible",
                    _ => "online",
                }))
            })
            .width(Length::Fill),
        )
        .push(
            text(t.get("Invisible — others see you offline"))
                .size(11)
                .color(c.muted),
        )
        .push(label(app, "Who can message me"));
    let dm_options = vec![
        Choice::new(t.get("Everyone"), "all"),
        Choice::new(t.get("Friends only"), "friends"),
    ];
    let dm_selected = dm_options
        .iter()
        .find(|choice| {
            choice.value
                == if app.dm_policy == "friends" {
                    "friends"
                } else {
                    "all"
                }
        })
        .cloned();
    body = body.push(
        select_choice(app, dm_options, dm_selected, |choice| {
            Ui::Run(Action::UpdateDmPolicy(if choice.value == "friends" {
                "friends".into()
            } else {
                "all".into()
            }))
        })
        .width(Length::Fill),
    );

    // ── Notifications ───────────────────────────────────────
    body = body
        .push(settings_heading(app, "Notifications"))
        .push(action(
            app,
            "Allow notifications",
            Ui::Mute(false),
            ButtonKind::Plain,
        ));

    // ── Voice messages ──────────────────────────────────────
    body = body
        .push(settings_heading(app, "Voice messages"))
        .push(check(
            app,
            "Autoplay the next voice message",
            app.settings.autoplay,
            Ui::Autoplay,
        ));

    // ── Theme ───────────────────────────────────────────────
    body = body.push(settings_heading(app, "Interface theme"));
    let mut choices = row![].spacing(10).align_y(Alignment::Center);
    for (index, title, color) in [
        (0u8, "OLED", 0xd6d6d6u32),
        (1, "Steam 2004", 0x6fae88),
        (2, "Ice", 0x8fb9db),
    ] {
        let selected = app.settings.theme == index;
        let swatch = stack![
            container(Space::new(Length::Fixed(34.0), Length::Fixed(34.0))).style(move |_| {
                container::Style {
                    background: Some(rgb(color).into()),
                    border: Border {
                        color: if selected {
                            rgb(0xd6d6d6)
                        } else {
                            Color::TRANSPARENT
                        },
                        width: if selected { 2.0 } else { 0.0 },
                        radius: if c.radius == 0.0 {
                            0.0.into()
                        } else {
                            10.0.into()
                        },
                    },
                    ..Default::default()
                }
            },),
            if selected {
                container(icon(svg_bytes!("check"), 16, rgb(0x171414)))
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
            } else {
                container(Space::new(0, 0))
            },
        ];
        let swatch_button =
            button(swatch)
                .padding(0)
                .on_press(Ui::Theme(index))
                .style(move |_, _| button::Style {
                    background: Some(Background::Color(Color::TRANSPARENT)),
                    text_color: c.text,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: c.radius.into(),
                    },
                    shadow: Shadow::default(),
                });
        choices = choices.push(tooltip(
            swatch_button,
            text(t.get(title)).size(12),
            tooltip::Position::Top,
        ));
    }
    body = body
        .push(choices)
        .push(
            text(
                t.get("Background and accent change together — there is no separate color picker."),
            )
            .size(9)
            .color(c.muted),
        )
        .push(check(
            app,
            "Square buttons",
            app.settings.square,
            Ui::Square,
        ));

    // ── Nickname ────────────────────────────────────────────
    body = body
        .push(settings_heading(app, "Nickname"))
        .push(
            text(t.get("Login stays the same — only the display name changes. Once per hour."))
                .size(10)
                .color(c.muted),
        )
        .push(label(app, "Display name"))
        .push(
            row![
                input(app, "2–32 characters", &app.nickname, Field::Nickname)
                    .on_submit(Ui::Run(Action::Nickname)),
                action(
                    app,
                    "Save nickname",
                    Ui::Run(Action::Nickname),
                    ButtonKind::Plain
                )
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );

    // ── Badge ───────────────────────────────────────────────
    body = body.push(settings_heading(app, "Badge"));
    if let Some(profile) = profile {
        let badge_state = if profile
            .badge
            .as_deref()
            .is_some_and(|badge| badge.split('+').any(|kind| kind == "sponsor"))
        {
            "Belka sponsor"
        } else if profile
            .badge
            .as_deref()
            .is_some_and(|badge| badge.split('+').any(|kind| kind == "artist"))
        {
            "Artist badge issued"
        } else {
            "No badge"
        };
        body = body.push(text(t.get(badge_state)).size(12).color(c.muted));
    }
    body = body.push(action(
        app,
        "Request a badge",
        Ui::OpenDialog(Dialog::Prompt(PromptState {
            action: PromptAction::BadgeArtistUrl,
            value: String::new(),
        })),
        ButtonKind::Plain,
    ));

    // ── Language ────────────────────────────────────────────
    body = body.push(settings_heading(app, "Interface language"));
    let language_options = vec![
        Choice::new(t.get("System"), ""),
        Choice::new("English", "en"),
        Choice::new("Русский", "ru"),
        Choice::new("中文", "zh"),
        Choice::new("हिन्दी", "hi"),
    ];
    let language_selected = language_options
        .iter()
        .find(|choice| choice.value == app.settings.language)
        .cloned()
        .or_else(|| language_options.first().cloned());
    body = body
        .push(label(app, "Interface language"))
        .push(
            select_choice(app, language_options, language_selected, |choice| {
                let code: &'static str = match choice.value.as_str() {
                    "en" => "en",
                    "ru" => "ru",
                    "zh" => "zh",
                    "hi" => "hi",
                    _ => "",
                };
                Ui::Language(code)
            })
            .width(Length::Fill),
        )
        .push(
            text(t.get("Applied immediately, without reloading."))
                .size(11)
                .color(c.muted),
        );

    // ── Administration (admins only) ────────────────────────
    if admin && app.admin_loaded {
        body = body
            .push(settings_heading(app, "Administration"))
            .push(input(
                app,
                "Message character limit",
                &app.adm_message_limit,
                Field::AdmMessageLimit,
            ))
            .push(input(
                app,
                "Messages in chat before cleanup (0 = off)",
                &app.adm_history_limit,
                Field::AdmHistoryLimit,
            ))
            .push(input(
                app,
                "Text channels per server",
                &app.adm_text_channels,
                Field::AdmTextChannels,
            ))
            .push(input(
                app,
                "Voice channels per server",
                &app.adm_voice_channels,
                Field::AdmVoiceChannels,
            ))
            .push(input(
                app,
                "People in a voice channel",
                &app.adm_voice_limit,
                Field::AdmVoiceLimit,
            ))
            .push(input(
                app,
                "People in a group call",
                &app.adm_group_limit,
                Field::AdmGroupLimit,
            ))
            .push(input(
                app,
                "Voice messages per dialog (0 = off)",
                &app.adm_voice_msg_limit,
                Field::AdmVoiceMsgLimit,
            ))
            .push(check(
                app,
                "Auto-cleanup every week",
                app.adm_weekly,
                Ui::AdminWeekly,
            ))
            .push(check(
                app,
                "Auto-update server from GitHub",
                app.adm_auto_update,
                Ui::AdminAutoUpdate,
            ))
            .push(check(
                app,
                "WebRTC for calls (experimental)",
                app.adm_webrtc,
                Ui::AdminWebrtc,
            ))
            .push(
                text(t.get("Clients without WebRTC automatically stay on the websocket relay. Android currently always uses the websocket relay."))
                    .size(10)
                    .color(c.muted)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            )
            .push(
                row![
                    action(app, "Save limits", Ui::SaveAdmin, ButtonKind::Primary),
                    action(
                        app,
                        "Clear all messages now",
                        Ui::Confirm(Action::AdminCleanup),
                        ButtonKind::Danger
                    ),
                ]
                .spacing(8)
                .wrap(),
            )
            .push(
                row![
                    action(
                        app,
                        "Check GitHub updates now",
                        Ui::CheckUpdate,
                        ButtonKind::Plain
                    ),
                    action(
                        app,
                        "Install GitHub updates",
                        Ui::Confirm(Action::InstallUpdate),
                        ButtonKind::Primary
                    ),
                ]
                .spacing(8)
                .wrap(),
            );
        if !app.admin_status.is_empty() {
            body = body.push(text(app.admin_status.clone()).size(12).color(c.accent));
        }
        if let Some(check) = &app.check {
            for (name, installed, latest, update) in [
                (
                    "Server version",
                    Some(check.server_local.clone()),
                    check.server_latest.clone(),
                    check.server_update,
                ),
                (
                    "Android version",
                    check
                        .apk_local
                        .as_ref()
                        .map(|v| format!("{} ({})", v.version_name, v.version_code)),
                    check
                        .apk_latest
                        .as_ref()
                        .map(|v| format!("{} ({})", v.version_name, v.version_code)),
                    check.apk_update,
                ),
            ] {
                body = body.push(
                    text(format!(
                        "{} · {}: {} · {}: {} · {}",
                        t.get(name),
                        t.get("Installed"),
                        installed.as_deref().unwrap_or("—"),
                        t.get("Latest"),
                        latest.as_deref().unwrap_or("—"),
                        t.get(if update {
                            "Update available"
                        } else {
                            "No update available"
                        })
                    ))
                    .size(12),
                );
            }
            body = body.push(label(
                app,
                if check.github_token_configured {
                    "GitHub token configured"
                } else {
                    "GitHub token not configured"
                },
            ));
        }
    }
    if admin && !app.admin_loaded {
        body = body
            .push(settings_heading(app, "Administration"))
            .push(label(app, "Loading…"));
    }

    // ── Sound and video ─────────────────────────────────────
    body = body
        .push(settings_heading(app, "Sound and video"))
        .push(action(
            app,
            "Devices, noise suppression, push-to-talk",
            Ui::OpenDialog(Dialog::MediaSettings),
            ButtonKind::Plain,
        ));

    // ── Connection (native convenience, compact drawer section) ──
    body = body
        .push(settings_heading(app, "Connection"))
        .push(
            text(app.language.current_connection(
                t.get(network_name(app.settings.network)),
                instance.as_deref(),
            ))
            .size(14),
        )
        .push(
            text(t.get(explanation))
                .size(11)
                .color(c.muted)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
        )
        .push(
            row![
                label_action(
                    app,
                    app.language.switch_to(t.get(network_name(other))),
                    Ui::SwitchNetwork,
                    ButtonKind::Plain
                ),
                action(app, "Switch instance", Ui::Panel(Panel::Instances), ButtonKind::Plain),
            ]
            .spacing(8)
            .wrap(),
        )
        .push(
            text(t.get("You can switch servers anytime with this button. An active call will end on switch."))
                .size(10)
                .color(c.muted),
        );

    container(clean_scrollable(container(body).padding(18)).height(Length::Fill))
        .width(400)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(c.bg_dark.into()),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn confirm_labels(event: &Action) -> (&'static str, &'static str) {
    match event {
        Action::InstallUpdate => ("Install the server update?", "Install GitHub update"),
        Action::DeleteChannel(_, _) => ("Delete this channel?", "Delete"),
        Action::DeleteMessage(_) => (
            "Delete message? It will be deleted for all participants on the server.",
            "Delete",
        ),
        Action::DeleteVoice(_) => ("Delete this voice message for everyone?", "Delete"),
        Action::BlockUser(_, true) => (
            "Block this user? Friendship will be removed; direct messages and new group invitations will become unavailable.",
            "Block",
        ),
        Action::ResetPin(_) => (
            "Replace the pinned key for this user? Verify the fingerprint first.",
            "Reset pinned key",
        ),
        Action::DeleteConversation(_) => (
            "Delete this conversation? Messages and all information will be deleted from the server for all participants.",
            "Delete",
        ),
        Action::OpenLink(_) => ("Open this link in your browser?", "Open"),
        Action::AdminDeleteUser(_) => ("Delete this account?", "Delete account"),
        Action::RemoveBadge(_, _) => ("Remove this badge from the user?", "Remove"),
        Action::DeleteRole(_, _) => (
            "Delete this role? Members with this role will stay on the server without it.",
            "Delete",
        ),
        Action::DeleteServer(_) => (
            "Delete this server and all its data? Messages and all information will be deleted for all participants.",
            "Delete server",
        ),
        Action::AdminCleanup => (
            "Clear all messages in all chats and channels?",
            "Clear all messages now",
        ),
        Action::KickMember(_, _, "kick") => ("Kick this member from the server?", "Kick"),
        Action::KickMember(_, _, "ban") => ("Ban this member from the server?", "Ban"),
        Action::KickMember(_, _, "unban") => ("Unban this member?", "Unban"),
        _ => ("Are you sure?", "Confirm"),
    }
}

fn modal<'a>(app: &'a App, page: Element<'a, Ui>, dialog: &'a Dialog) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let mine = app.mine();
    let profile = app.lists.profile.as_ref();
    let is_admin = profile.is_some_and(|profile| profile.is_admin);
    let inner: Element<'a, Ui> = match dialog {
        Dialog::Attach => column![
            text(app.language.get("Attachments are not end-to-end encrypted. The file will be uploaded to GoFile.")).size(16),
            row![
                action(app, "Choose file and upload", Ui::Upload, ButtonKind::Primary),
                action(app, "Cancel", Ui::Close, ButtonKind::Plain)
            ].spacing(10).wrap(),
        ].spacing(14).into(),
        Dialog::RecordVoice => column![
            text(app.language.get("Voice recordings are not end-to-end encrypted. Recording sends automatically after 30 seconds.")).size(16),
            row![action(app, "Start recording", Ui::StartRecording, ButtonKind::Primary),
                action(app, "Cancel", Ui::Close, ButtonKind::Plain)].spacing(10).wrap(),
        ].spacing(14).into(),
        Dialog::InviteGroup(room) => column![
            text(app.language.get("Invite to group")).size(19),
            input(app, "Username", &app.group_user, Field::GroupUser),
            row![action(app, "Invite", Ui::Run(Action::InviteToGroup(*room)), ButtonKind::Primary),
                action(app, "Cancel", Ui::Close, ButtonKind::Plain)].spacing(10),
        ].spacing(14).into(),
        Dialog::Totp { enabled, secret } => {
            let mut fields = column![
                text(app.language.get("Two-factor authentication")).size(20),
                input(app, "Password", &app.password, Field::Password).secure(true),
            ].spacing(12);
            if let Some(secret) = secret {
                fields = fields.push(label(app, "Enter this setup key in your authenticator app.")).push(text(secret.as_str()).size(18));
            }
            if *enabled || secret.is_some() {
                fields = fields.push(input(app, "Two-factor code", &app.totp, Field::Totp).secure(true));
            }
            let (label, action_type) = if *enabled {
                ("Disable two-factor authentication", TotpAction::Disable)
            } else if secret.is_some() {
                ("Enable two-factor authentication", TotpAction::Enable)
            } else {
                ("Show setup key", TotpAction::Prepare)
            };
            let submit = button(text(app.language.get(label)).size(13)).padding([9, 12])
                .on_press_maybe((!app.totp_busy && !app.password.is_empty()).then_some(Ui::ConfigureTotp(action_type)))
                .style(button_style(c, if *enabled { ButtonKind::Danger } else { ButtonKind::Primary }));
            fields.push(row![submit, action(app, "Close", Ui::Close, ButtonKind::Plain)].spacing(8).wrap())
                .into()
        }
        Dialog::DeleteAccount => {
            let totp_enabled = profile.is_some_and(|p| p.totp_enabled);
            let mut fields = column![
                text(t.get("Delete my account")).size(20),
                text(t.get("Delete account and all data on the server permanently?"))
                    .size(14)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                input(app, "Account password", &app.delete_password, Field::DeletePassword).secure(true),
            ]
            .spacing(12);
            if totp_enabled {
                fields = fields.push(
                    input(app, "Two-factor code", &app.delete_totp, Field::DeleteTotp).secure(true),
                );
            }
            fields = fields.push(
                row![
                    action(app, "Delete account", Ui::DeleteAccount, ButtonKind::Danger),
                    action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                ]
                .spacing(8)
                .wrap(),
            );
            fields.into()
        }
        Dialog::PatchNotes => {
            let mut notes = column![text(t.get("What's new")).size(20)].spacing(10);
            if app.patch_notes.is_empty() {
                notes = notes.push(text(t.get("No patch notes yet")).size(13).color(c.muted));
            }
            for note in &app.patch_notes {
                let heading = if note.title.is_empty() {
                    note.version.clone()
                } else if note.version.is_empty() {
                    note.title.clone()
                } else {
                    format!("{} — {}", note.version, note.title)
                };
                notes = notes
                    .push(text(heading).size(15))
                    .push(
                        text(note.body.clone())
                            .size(12)
                            .color(c.muted)
                            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                    );
            }
            let mut body = column![clean_scrollable(notes).height(Length::Shrink)].spacing(12);
            if is_admin {
                body = body
                    .push(label(app, "Add patch note"))
                    .push(input(app, "Version (for example 2.56)", &app.patch_version, Field::PatchVersion))
                    .push(input(app, "Title", &app.patch_title, Field::PatchTitle))
                    .push(input(app, "Text", &app.patch_body, Field::PatchBody))
                    .push(
                        button(text(t.get("Add patch note")).size(13))
                            .padding([9, 12])
                            .on_press(Ui::Run(Action::PatchNoteCreate(
                                app.patch_version.trim().to_owned(),
                                app.patch_title.trim().to_owned(),
                                app.patch_body.trim().to_owned(),
                            )))
                            .style(button_style(c, ButtonKind::Primary)),
                    );
            }
            body = body.push(action(app, "Close", Ui::Close, ButtonKind::Plain));
            body.into()
        }
        Dialog::PublicServers => {
            let mut list = column![text(t.get("Belka public servers")).size(20)].spacing(8);
            if app.public_servers.is_empty() {
                list = list.push(text(t.get("No servers yet. Create the first one!")).size(13).color(c.muted));
            }
            for server in &app.public_servers {
                let can_delete = is_admin || server.owner_id == mine.unwrap_or_default();
                let mut card = column![
                    text(server.name.clone()).size(15),
                    text(format!(
                        "{} · {} {}",
                        server.owner_name,
                        server.member_count,
                        t.get("participants")
                    ))
                    .size(11)
                    .color(c.muted),
                ]
                .spacing(3);
                let event = if server.joined {
                    Ui::Run(Action::OpenServer(server.id))
                } else {
                    Ui::Run(Action::JoinPublicServer(server.id))
                };
                let mut actions = row![label_action(
                    app,
                    t.get(if server.joined { "Open" } else { "Join" }).to_owned(),
                    event,
                    if server.joined {
                        ButtonKind::Plain
                    } else {
                        ButtonKind::Primary
                    },
                )]
                .spacing(7);
                if can_delete {
                    actions = actions.push(label_action(
                        app,
                        t.get("Delete").to_owned(),
                        Ui::Confirm(Action::DeleteServer(server.id)),
                        ButtonKind::Danger,
                    ));
                }
                card = card.push(actions);
                let card_el: Element<'a, Ui> = container(card)
                    .padding(10)
                    .width(Length::Fill)
                    .style(plain_container(c, c.bg))
                    .into();
                if can_delete {
                    list = list.push(
                        mouse_area(card_el)
                            .on_right_press(Ui::Confirm(Action::DeleteServer(server.id))),
                    );
                } else {
                    list = list.push(card_el);
                }
            }
            column![
                clean_scrollable(list).height(Length::Shrink),
                row![
                    action(app, "Refresh", Ui::PublicServers, ButtonKind::Plain),
                    action(app, "Close", Ui::Close, ButtonKind::Plain),
                ]
                .spacing(8),
            ]
            .spacing(12)
            .into()
        }
        Dialog::Donation => {
            let mut content = column![text(t.get("Support Belka")).size(20)].spacing(10);
            content = content.push(
                text(t.get("Help us pay for servers and develop the service. Enter the amount on the payment page."))
                    .size(12)
                    .color(c.muted)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            );
            if let Some(info) = &app.donation {
                let link_of = |key: &str| {
                    info.links
                        .as_ref()
                        .and_then(|links| links.get(key))
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("")
                        .to_owned()
                };
                let (method_label, method_detail, template) = if !info.url.is_empty() {
                    ("Donation", "Payment on the service page", info.url.clone())
                } else if !link_of("sbp").is_empty() {
                    ("SBP", "Payment via the bank app", link_of("sbp"))
                } else if !link_of("card").is_empty() {
                    ("Bank card (RF)", "Payment in rubles", link_of("card"))
                } else if !link_of("eur").is_empty() {
                    ("International card", "Payment in EUR or USD", link_of("eur"))
                } else if !link_of("usd").is_empty() {
                    ("International card", "Payment in EUR or USD", link_of("usd"))
                } else {
                    ("Donation", "Unavailable", String::new())
                };
                let clean = template.replace("{amount}", "");
                let event = (!clean.is_empty() && crate::state::external_link(&clean))
                    .then_some(Ui::Link(clean));
                content = content.push(
                    button(
                        row![
                            icon(svg_bytes!("donation_arrow"), 20, c.accent),
                            column![
                                text(t.get(method_label)).size(14),
                                text(t.get(if template.is_empty() {
                                    "Unavailable"
                                } else {
                                    method_detail
                                }))
                                .size(11)
                                .color(c.muted),
                            ]
                            .spacing(2)
                            .width(Length::Fill),
                            text("›").size(20).color(c.muted),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    )
                    .padding(10)
                    .width(Length::Fill)
                    .on_press_maybe(event)
                    .style(button_style(c, ButtonKind::Plain)),
                );
                content = content.push(
                    text(t.get(if template.is_empty() {
                        "Payment method is not configured yet."
                    } else {
                        "The link opens at the payment service — enter the amount there."
                    }))
                    .size(11)
                    .color(c.muted),
                );
            } else {
                content = content.push(label(app, "Loading…"));
            }
            content = content.push(
                text(t.get("After transferring, press \"Prove donation\" and send the receipt link: after an administrator checks it, a Sponsor badge appears in your profile."))
                    .size(11)
                    .color(c.muted)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            );
            let mut footer = row![
                action(
                    app,
                    "Prove donation",
                    Ui::OpenDialog(Dialog::Prompt(PromptState {
                        action: PromptAction::DonationProofUrl,
                        value: String::new(),
                    })),
                    ButtonKind::Plain,
                ),
            ]
            .spacing(8);
            if is_admin {
                footer = footer.push(action(
                    app,
                    "Configure payment",
                    Ui::OpenDialog(Dialog::ConfigurePayment),
                    ButtonKind::Plain,
                ));
            }
            content = content.push(footer.wrap());
            content = content.push(
                container(
                    column![
                        text(t.get("Support the Belka developers")).size(12).color(c.muted),
                        row![
                            text("BTC").size(11).color(c.accent),
                            text("bc1qtt67fvj2r8g9u60dxnlvp9q7h4r4cctl0ar7vp")
                                .size(10)
                                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                            horizontal_space(),
                            label_action(app, t.get("Copy").to_owned(), Ui::Copy("bc1qtt67fvj2r8g9u60dxnlvp9q7h4r4cctl0ar7vp".into()), ButtonKind::Plain),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                        row![
                            text("ETH").size(11).color(c.accent),
                            text("0x09a404df79d3521e6a317d8a455416e442b0a8a9")
                                .size(10)
                                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                            horizontal_space(),
                            label_action(app, t.get("Copy").to_owned(), Ui::Copy("0x09a404df79d3521e6a317d8a455416e442b0a8a9".into()), ButtonKind::Plain),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                        row![
                            text("USDT").size(11).color(c.accent),
                            text("TBz6d1yGetZfkA9a4C1KphKYtTTjnTS5Zx")
                                .size(10)
                                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                            horizontal_space(),
                            label_action(app, t.get("Copy").to_owned(), Ui::Copy("TBz6d1yGetZfkA9a4C1KphKYtTTjnTS5Zx".into()), ButtonKind::Plain),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    ]
                    .spacing(5),
                )
                .padding(9)
                .width(Length::Fill)
                .style(plain_container(c, c.bg)),
            );
            content = content.push(action(app, "Close", Ui::Close, ButtonKind::Plain));
            content.into()
        }
        Dialog::ConfigurePayment => column![
            text(t.get("Configure payment")).size(20),
            text(t.get("One HTTPS link to the payment page. The user enters the donation amount on the payment page."))
                .size(12)
                .color(c.muted)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            input(app, "Donation link", &app.donation_url, Field::DonationUrl),
            row![
                action(
                    app,
                    "Save",
                    Ui::SaveDonation(app.donation_url.trim().to_owned()),
                    ButtonKind::Primary
                ),
                action(app, "Cancel", Ui::Close, ButtonKind::Plain),
            ]
            .spacing(8),
        ]
        .spacing(12)
        .into(),
        Dialog::BadgeRequest(kind) => {
            let sponsor = *kind == "sponsor";
            let title = if sponsor { "Prove donation" } else { "Request artist badge" };
            let url_label = if sponsor {
                "Where did you send the donation?"
            } else {
                "Link to your work (SoundCloud, DeviantArt, …)"
            };
            let note_label = if sponsor {
                "With what name did you send it?"
            } else {
                "Note for admins (optional)"
            };
            column![
                text(t.get(title)).size(20),
                label(app, url_label),
                input(app, url_label, &app.badge_url, Field::BadgeUrl),
                label(app, note_label),
                input(app, note_label, &app.badge_note, Field::BadgeNote),
                row![
                    action(app, "Submit", Ui::Run(Action::RequestBadge(*kind)), ButtonKind::Primary),
                    action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                ]
                .spacing(8)
                .wrap(),
            ]
            .spacing(10)
            .into()
        }
        Dialog::BadgeRequests => {
            let mut list = column![text(t.get("Badge requests")).size(20)].spacing(8);
            if app.badge_requests.is_empty() {
                list = list.push(text(t.get("No pending requests")).size(13).color(c.muted));
            }
            for item in &app.badge_requests {
                let id = item["id"].as_i64().unwrap_or(0);
                let username = item["username"].as_str().unwrap_or("");
                let display_name = item["display_name"].as_str().unwrap_or(username);
                let avatar_emoji = item["avatar_emoji"].as_str().unwrap_or("");
                let url = item["url"].as_str().unwrap_or("");
                let note = item["note"].as_str().unwrap_or("");
                let status = item["status"].as_str().unwrap_or("pending");
                let kind = item["kind"].as_str().unwrap_or("artist");
                let status_key = match status {
                    "approved" => "Approved",
                    "declined" => "Declined",
                    _ => "Pending",
                };
                let mut card = column![
                    text(format!("{avatar_emoji} {display_name} · {} · {}", t.get(kind_label(kind)), t.get(status_key))).size(14),
                    text(url.to_owned()).size(11).color(c.muted).wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                ]
                .spacing(4);
                if !note.is_empty() {
                    card = card.push(text(note.to_owned()).size(11).color(c.muted));
                }
                if is_admin && status == "pending" {
                    card = card.push(
                        row![
                            action(
                                app,
                                "Approve",
                                Ui::Run(Action::ReviewBadge(id, true)),
                                ButtonKind::Primary,
                            ),
                            action(
                                app,
                                "Decline",
                                Ui::Run(Action::ReviewBadge(id, false)),
                                ButtonKind::Plain,
                            ),
                        ]
                        .spacing(8),
                    );
                }
                list = list.push(
                    container(card)
                        .padding(10)
                        .width(Length::Fill)
                        .style(plain_container(c, c.bg)),
                );
            }
            column![
                clean_scrollable(list).height(Length::Shrink),
                action(app, "Close", Ui::Close, ButtonKind::Plain),
            ]
            .spacing(12)
            .into()
        }
        Dialog::InviteLink(link) => {
            let field = text_input(t.get("Invitation link"), link)
                .size(13)
                .padding([10, 12])
                .on_input(|_| Ui::Noop)
                .style(move |_, _| text_input::Style {
                    background: c.bg.into(),
                    border: Border {
                        color: c.border,
                        width: 1.0,
                        radius: c.radius.into(),
                    },
                    icon: c.muted,
                    placeholder: c.muted,
                    value: c.text,
                    selection: c.soft,
                });
            column![
                text(t.get("Invitation link")).size(20),
                text(t.get("Valid for 24 hours, single use.")).size(12).color(c.muted),
                field,
                row![
                    action(app, "Copy link", Ui::Copy(link.clone()), ButtonKind::Primary),
                    action(app, "Close", Ui::Close, ButtonKind::Plain),
                ]
                .spacing(8),
            ]
            .spacing(12)
            .into()
        }
        Dialog::Workshop => {
            let endpoint = app.settings.endpoint.trim_end_matches('/');
            let download = format!("{endpoint}/updates/android/belka.apk");
            let version_line: Element<'a, Ui> = if let Some(info) = &app.android_update {
                text(format!(
                    "{}: {} ({})",
                    t.get("Android version"),
                    info.version_name,
                    info.version_code
                ))
                .size(12)
                .color(c.muted)
                .into()
            } else {
                Space::new(0, 0).into()
            };
            column![
                text(format!("🔨 {}", t.get("Belka Workshop"))).size(20),
                text(t.get("Native Belka apps: everything on the site, but as a native client without extra installs or a browser."))
                    .size(12)
                    .color(c.muted)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                text(format!("• {}", t.get("Two networks in one app: Clearnet every day and Yggdrasil when regular internet is unavailable (censorship, allowlists). Switched in settings; accounts on servers are separate.")))
                    .size(11)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                text(format!("• {}", t.get("Calls with camera and screen sharing with sound, voice messages and file sharing.")))
                    .size(11)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                text(format!("• {}", t.get("Updates install right from the app (Settings → Updates): the server serves the fresh version itself.")))
                    .size(11)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                container(
                    row![
                        icon(svg_bytes!("android"), 34, c.text),
                        column![
                            text(t.get("Download Android client")).size(14),
                            text(t.get("The APK installs like a normal app; updates come from inside the app"))
                                .size(10)
                                .color(c.muted),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        label_action(
                            app,
                            "›".to_owned(),
                            Ui::Link(download),
                            ButtonKind::Primary,
                        ),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .padding(10)
                .width(Length::Fill)
                .style(plain_container(c, c.bg)),
                version_line,
                text(t.get("Other platforms will appear here when their native clients are ready."))
                    .size(11)
                    .color(c.muted),
                action(app, "Close", Ui::Close, ButtonKind::Plain),
            ]
            .spacing(11)
            .into()
        }
        Dialog::SwitchNetwork(target) => {
            let current = t.get(network_name(app.settings.network));
            let next = t.get(network_name(*target));
            column![
                text(app.language.switch_to_question(next)).size(20),
                text(format!(
                    "{}\n• {}\n• {}\n• {}",
                    app.language.switch_network_intro(current, next),
                    t.get("Accounts, friends and chats are different on each server — you'll have to log in again (register there if you don't have an account yet)."),
                    t.get("An active call will end when you switch."),
                    t.get("You can switch back anytime: Settings → Connection → \"Switch to …\"."),
                ))
                .size(13)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                row![
                    label_action(
                        app,
                        app.language.switch_to(next),
                        Ui::ConfirmSwitchNetwork(*target),
                        ButtonKind::Primary
                    ),
                    action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                ]
                .spacing(8)
                .wrap(),
            ]
            .spacing(12)
            .into()
        }
        Dialog::AddServer => column![
            text(t.get("Your server")).size(20),
            input(
                app,
                "Server URL (https://…)",
                &app.server_url,
                Field::ServerUrl,
            ),
            row![
                action(
                    app,
                    "This is Clearnet",
                    Ui::AddServer(Network::Clear),
                    ButtonKind::Primary
                ),
                action(
                    app,
                    "This is Yggdrasil",
                    Ui::AddServer(Network::Ygg),
                    ButtonKind::Plain
                ),
                action(app, "Cancel", Ui::Close, ButtonKind::Plain),
            ]
            .spacing(8)
            .wrap(),
        ]
        .spacing(12)
        .into(),
        Dialog::Confirm(event) => {
            let (prompt, confirm) = confirm_labels(event);
            let mut body = column![text(t.get(prompt))
                .size(17)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph)]
            .spacing(10);
            if let Action::OpenLink(url) = event {
                body = body.push(
                    text(url.clone())
                        .size(12)
                        .color(c.muted)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                );
            }
            body.push(
                row![
                    action(app, confirm, Ui::ConfirmRun(event.clone()), ButtonKind::Danger),
                    action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                ]
                .spacing(10),
            )
            .into()
        }
        Dialog::Keys => {
            let mut items = column![text(t.get("Verify keys")).size(20)].spacing(10);
            items = items.push(
                text(t.get("Compare the fingerprints with the participants through another trusted channel."))
                    .size(12)
                    .color(c.muted),
            );
            for peer in &app.key_peers {
                let key = belka_crypto::fingerprint(&peer.crypto_public_key)
                    .unwrap_or_default();
                items = items
                    .push(text(peer.username.clone()).size(14))
                    .push(text(key).size(12).color(c.muted));
            }
            for peer in &app.key_peers {
                items = items.push(label_action(
                    app,
                    format!("{}: {}", peer.username, t.get("Reset pinned key")),
                    Ui::Confirm(Action::ResetPin(peer.user_id)),
                    ButtonKind::Plain,
                ));
            }
            column![
                clean_scrollable(items).height(Length::Shrink),
                action(app, "Close", Ui::Close, ButtonKind::Plain)
            ]
            .spacing(12)
            .into()
        }
        Dialog::Prompt(prompt) => {
            let (title, field_label, placeholder, hint): (String, String, String, String) =
                match &prompt.action {
                    PromptAction::CreateRoom => (
                        t.get("New group").into(),
                        t.get("Group name").into(),
                        String::new(),
                        String::new(),
                    ),
                    PromptAction::CreateServer => (
                        t.get("Create server").into(),
                        t.get("Server name").into(),
                        String::new(),
                        t.get("Server name: 2–48 characters").into(),
                    ),
                    PromptAction::Dm => (
                        t.get("Message someone").into(),
                        t.get("Username").into(),
                        String::new(),
                        String::new(),
                    ),
                    PromptAction::JoinInvite => (
                        t.get("Join a server").into(),
                        t.get("Invitation code or URL").into(),
                        "https://…/?invite=…".into(),
                        String::new(),
                    ),
                    PromptAction::RenameServer(_) => (
                        t.get("Rename server").into(),
                        t.get("Server name").into(),
                        String::new(),
                        t.get("Server name: 2–48 characters").into(),
                    ),
                    PromptAction::MakeAdmin { username, .. } => (
                        t.get("Make administrator").into(),
                        app.language.make_admin_label(username),
                        String::new(),
                        String::new(),
                    ),
                    PromptAction::DeleteUser { username, .. } => (
                        t.get("Delete account").into(),
                        app.language.delete_user_label(username),
                        String::new(),
                        String::new(),
                    ),
                    PromptAction::NewChannel { .. } => (
                        t.get("New channel").into(),
                        t.get("Name (a voice channel can be added in server settings)").into(),
                        String::new(),
                        String::new(),
                    ),
                    PromptAction::CallAdd | PromptAction::InviteToVoice => (
                        t.get("Add friend to call").into(),
                        t.get("Friend's nickname").into(),
                        String::new(),
                        String::new(),
                    ),
                    PromptAction::DonationProofUrl => (
                        t.get("Prove donation").into(),
                        t.get("Where did you send the donation?").into(),
                        String::new(),
                        String::new(),
                    ),
                    PromptAction::DonationProofName(_) => (
                        t.get("Prove donation").into(),
                        t.get("With what name did you send it?").into(),
                        String::new(),
                        String::new(),
                    ),
                    PromptAction::BadgeArtistUrl => (
                        t.get("Request artist badge").into(),
                        t.get("Link to your work (SoundCloud, DeviantArt, …)").into(),
                        "https://".into(),
                        String::new(),
                    ),
                    PromptAction::BadgeArtistNote(_) => (
                        t.get("Request artist badge").into(),
                        t.get("Note for admins (optional)").into(),
                        String::new(),
                        String::new(),
                    ),
                };
            let field = text_input(&placeholder, &prompt.value)
                .size(15)
                .padding([11, 12])
                .on_input(Ui::PromptInput)
                .on_submit(Ui::PromptSubmit)
                .style(move |_, status| text_input::Style {
                    background: c.bg.into(),
                    border: Border {
                        color: if matches!(status, text_input::Status::Focused) {
                            c.accent
                        } else {
                            c.border
                        },
                        width: 1.0,
                        radius: c.radius.into(),
                    },
                    icon: c.muted,
                    placeholder: c.muted,
                    value: c.text,
                    selection: c.soft,
                });
            let max_length = match prompt.action {
                PromptAction::CreateRoom => 100,
                PromptAction::CreateServer | PromptAction::RenameServer(_) => 48,
                PromptAction::Dm
                | PromptAction::CallAdd
                | PromptAction::InviteToVoice
                | PromptAction::DeleteUser { .. }
                | PromptAction::NewChannel { .. } => 32,
                PromptAction::JoinInvite => 200,
                PromptAction::MakeAdmin { .. }
                | PromptAction::DonationProofUrl
                | PromptAction::DonationProofName(_)
                | PromptAction::BadgeArtistUrl
                | PromptAction::BadgeArtistNote(_) => 64,
            };
            let current_len = prompt.value.chars().count();
            let mut body = column![text(title).size(16).font(ui_font(Weight::Bold))].spacing(10);
            let mut label_row = row![container(
                text(field_label)
                    .size(12)
                    .color(c.muted)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
            )
            .width(Length::Fill)]
            .width(Length::Fill);
            label_row = label_row.push(
                text(format!("{current_len} / {max_length}"))
                    .size(11)
                    .color(if current_len > max_length { rgb(DANGER_TEXT) } else { c.muted }),
            );
            body = body.push(label_row);
            body = body.push(field);
            if current_len > max_length {
                body = body.push(
                    text(format!("{current_len} / {max_length}"))
                        .size(11)
                        .color(rgb(DANGER_TEXT)),
                );
            }
            if !hint.is_empty() {
                body = body.push(text(hint).size(11).color(c.muted));
            }
            body = body.push(
                row![
                    action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                    action(
                        app,
                        "Done",
                        Ui::PromptSubmit,
                        if matches!(prompt.action, PromptAction::DeleteUser { .. } | PromptAction::MakeAdmin { .. }) {
                            ButtonKind::Danger
                        } else {
                            ButtonKind::Primary
                        }
                    ),
                ]
                .spacing(8),
            );
            body.into()
        }
        Dialog::MessageActions(id) => {
            if let Some(item) = app.messages.iter().find(|item| item.wire.id == *id) {
                let own = mine == Some(item.wire.sender.user_id);
                let can_delete = own || can_moderate(app);
                let mut buttons = row![].spacing(14).align_y(Alignment::Center);
                buttons = buttons
                    .push(action(
                        app,
                        "Reply",
                        Ui::ReplyFromMessage(*id),
                        ButtonKind::Plain,
                    ))
                    .push(action(
                        app,
                        "Copy message",
                        Ui::CopyMessage(*id),
                        ButtonKind::Plain,
                    ))
                    .push(action(
                        app,
                        "Add reaction",
                        Ui::OpenDialog(Dialog::ReactionPicker(*id)),
                        ButtonKind::Plain,
                    ));
                if can_delete {
                    buttons = buttons.push(action(
                        app,
                        "Delete",
                        Ui::Confirm(Action::DeleteMessage(*id)),
                        ButtonKind::Danger,
                    ));
                }
                if own {
                    if let Some(voice) = &item.voice {
                        buttons = buttons.push(action(
                            app,
                            "Revoke voice message",
                            Ui::Confirm(Action::DeleteVoice(voice.id)),
                            ButtonKind::Danger,
                        ));
                    }
                }
                column![
                    text(t.get("Message")).size(16).font(ui_font(Weight::Bold)),
                    text(item.body.clone())
                        .size(13)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                    container(buttons.wrap())
                        .padding(iced::Padding::default().top(22))
                        .width(Length::Fill)
                        .align_x(Alignment::End),
                ]
                .spacing(10)
                .into()
            } else {
                column![
                    text(t.get("Message is not loaded — load older messages")).size(13),
                    action(app, "Close", Ui::Close, ButtonKind::Primary),
                ]
                .spacing(12)
                .into()
            }
        }
        Dialog::ReactionPicker(id) => {
            let preview = app
                .messages
                .iter()
                .find(|item| item.wire.id == *id)
                .map(|item| item.body.clone())
                .unwrap_or_default();
            let mut picker = column![
                text(t.get("Choose a reaction")).size(16).font(ui_font(Weight::Bold)),
                container(
                    text(preview)
                        .size(12)
                        .color(c.muted)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                )
                .padding([9, 11])
                .max_height(64)
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(c.surface.into()),
                    border: Border {
                        color: c.border,
                        width: 1.0,
                        radius: c.radius(11.0).into(),
                    },
                    ..Default::default()
                })
            ]
            .spacing(12);
            let emojis = ["👍", "👎", "❤️", "😂", "😮", "😢", "🙏", "🔥", "👏", "🤔"];
            for chunk in emojis.chunks(4) {
                let mut row = row![].spacing(12);
                for emoji in chunk {
                    row = row.push(
                        button(
                            container(text(*emoji).size(27).line_height(1.0))
                                .width(64)
                                .height(56)
                                .center_x(Length::Fill)
                                .center_y(Length::Fill),
                        )
                        .padding(0)
                        .on_press(Ui::Run(Action::Reaction(*id, (*emoji).to_owned())))
                        .style(button_style(c, ButtonKind::Plain)),
                    );
                }
                picker = picker.push(row);
            }
            picker.into()
        }
        Dialog::ParticipantMenu(user_id) => {
            let call = app.call.as_ref();
            let member = call.and_then(|call| {
                call.roster
                    .iter()
                    .find(|user| user.user_id == *user_id)
            });
            let display = member.map_or_else(
                || t.get("Participant").to_owned(),
                |user| {
                    if user.display_name.is_empty() {
                        user.username.clone()
                    } else {
                        user.display_name.clone()
                    }
                },
            );
            let muted = call.is_some_and(|call| call.playback.is_muted(*user_id));
            let volume = call.map_or(1.0, |call| call.playback.volume(*user_id));
            let mut body = column![text(display).size(19)].spacing(10);
            body = body.push(
                row![
                    text(format!("{}: {}%", t.get("Volume for you"), (volume * 100.0).round() as i32)).size(12),
                ]
                .width(Length::Fill),
            );
            body = body.push(slider(0.0..=100.0, volume * 100.0, move |value| {
                Ui::MixVolumeAbs(*user_id, value / 100.0)
            }));
            body = body.push(
                label_action(
                    app,
                    t.get(if muted { "Unmute for me" } else { "Mute for me" }).to_owned(),
                    Ui::MixMute(*user_id),
                    if muted { ButtonKind::Selected } else { ButtonKind::Plain },
                ),
            );
            let can_admin_mute = call.is_some_and(|call| !call.direct)
                && app
                    .server
                    .and_then(|id| app.lists.servers.iter().find(|server| server.id == id))
                    .is_some_and(|server| server.permissions.kick);
            if can_admin_mute {
                if let (Some(call), Some(user)) = (call, member) {
                    body = body.push(label_action(
                        app,
                        t.get(if user.admin_muted {
                            "Unmute microphone"
                        } else {
                            "Mute microphone"
                        })
                        .to_owned(),
                        Ui::Run(Action::VoiceMute(call.room, *user_id, !user.admin_muted)),
                        ButtonKind::Plain,
                    ));
                }
            }
            body = body.push(action(app, "Close", Ui::Close, ButtonKind::Plain));
            body.into()
        }
        Dialog::MediaSettings => {
            let mut body = column![text(t.get("Sound and video")).size(16).font(ui_font(Weight::Bold))]
                .spacing(12)
                .width(Length::Fill);
            let mut mic_options = vec![Choice::new(t.get("Default"), "")];
            mic_options.extend(
                app.audio_inputs
                    .iter()
                    .map(|device| Choice::new(device.clone(), device.clone())),
            );
            let mic_selected = mic_options
                .iter()
                .find(|choice| choice.value == app.settings.microphone)
                .cloned()
                .or_else(|| mic_options.first().cloned());
            body = body
                .push(label(app, "Microphone"))
                .push(
                    select_choice(app, mic_options, mic_selected, |choice| {
                        Ui::Field(Field::Microphone, choice.value)
                    })
                    .width(Length::Fill),
                );

            let mut camera_options = vec![Choice::new(t.get("Default"), "")];
            for (value, title) in [
                ("0", "Camera 1"),
                ("1", "Camera 2"),
                ("2", "Camera 3"),
                ("3", "Camera 4"),
            ] {
                camera_options.push(Choice::new(t.get(title), value));
            }
            let camera_selected = camera_options
                .iter()
                .find(|choice| choice.value == app.settings.camera)
                .cloned()
                .or_else(|| camera_options.first().cloned());
            body = body
                .push(label(app, "Camera"))
                .push(
                    select_choice(app, camera_options, camera_selected, |choice| {
                        Ui::Field(Field::Camera, choice.value)
                    })
                    .width(Length::Fill),
                );

            let mut output_options = vec![Choice::new(t.get("System default"), "")];
            output_options.extend(
                app.audio_outputs
                    .iter()
                    .map(|device| Choice::new(device.clone(), device.clone())),
            );
            let output_selected = output_options
                .iter()
                .find(|choice| choice.value == app.settings.output_device)
                .cloned()
                .or_else(|| output_options.first().cloned());
            body = body
                .push(label(app, "Audio output"))
                .push(
                    select_choice(app, output_options, output_selected, |choice| {
                        Ui::Field(Field::AudioOutput, choice.value)
                    })
                    .width(Length::Fill),
                );

            let mut screen_options = vec![Choice::new(t.get("From the screen picker"), "")];
            screen_options.extend(
                app.audio_inputs
                    .iter()
                    .map(|device| Choice::new(device.clone(), device.clone())),
            );
            let screen_selected = screen_options
                .iter()
                .find(|choice| choice.value == app.settings.screen_audio)
                .cloned()
                .or_else(|| screen_options.first().cloned());
            body = body
                .push(label(app, "Screen audio"))
                .push(
                    select_choice(app, screen_options, screen_selected, |choice| {
                        Ui::Field(Field::ScreenAudio, choice.value)
                    })
                    .width(Length::Fill),
                )
                .push(
                    text(t.get("Choose a system monitor or virtual input if the browser does not capture screen audio. Do not choose a microphone for system sound."))
                        .size(11)
                        .color(c.muted)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                )
                .push(check(
                    app,
                    "Noise suppression",
                    app.settings.noise_suppression,
                    Ui::NoiseSuppression,
                ))
                .push(check(
                    app,
                    "Push to talk (Space outside a text field or the toolbar button)",
                    app.settings.push_to_talk,
                    Ui::PushToTalk,
                ))
                .push(
                    text(t.get("Changes apply immediately; an active call reconnects its audio."))
                        .size(11)
                        .color(c.muted),
                )
                .push(action(app, "Close", Ui::Close, ButtonKind::Plain));
            body.into()
        }
        Dialog::ServerConsole(tab) => {
            let Some(server) = app
                .server
                .and_then(|id| app.lists.servers.iter().find(|server| server.id == id))
            else {
                let missing: Element<'a, Ui> = column![
                    text(t.get("Server not found")).size(15),
                    action(app, "Close", Ui::Close, ButtonKind::Plain),
                ]
                .spacing(12)
                .into();
                return modal_content(app, page, missing);
            };
            let mut pane = column![];
            let mut tabs = row![].spacing(6);
            let mut allowed: Vec<ConsoleTab> = Vec::new();
            if server.permissions.manage_server {
                allowed.push(ConsoleTab::Overview);
            }
            allowed.extend([ConsoleTab::Members, ConsoleTab::Roles, ConsoleTab::Channels]);
            let current = if allowed.contains(tab) {
                *tab
            } else {
                ConsoleTab::Roles
            };
            for item in &allowed {
                let label_key = match item {
                    ConsoleTab::Overview => "Overview",
                    ConsoleTab::Members => "Members",
                    ConsoleTab::Roles => "Roles",
                    ConsoleTab::Channels => "Channels",
                };
                tabs = tabs.push(label_action(
                    app,
                    t.get(label_key).to_owned(),
                    Ui::ConsoleTab(*item),
                    if *item == current { ButtonKind::Selected } else { ButtonKind::Plain },
                ));
            }
            let i_am_owner = server.owner_id == mine.unwrap_or_default();
            let my_rank = app
                .console_members
                .iter()
                .find(|member| Some(member.user_id) == mine)
                .map_or(0, |member| member.rank);
            let my_perms = server.permissions;
            match current {
                ConsoleTab::Overview => {
                    if !server.permissions.manage_server {
                        pane = pane.push(text(t.get("You do not have permission to manage this server.")).size(13));
                    } else {
                        pane = pane
                            .push(label(app, "Server name"))
                            .push(input(app, "Server name", &app.name, Field::Name))
                            .push(label_action(
                                app,
                                t.get("Save name").to_owned(),
                                Ui::Run(Action::RenameServer(server.id, app.name.trim().to_owned())),
                                ButtonKind::Primary,
                            ));
                        if i_am_owner {
                            pane = pane
                                .push(label(app, "Danger zone"))
                                .push(label_action(
                                    app,
                                    t.get("Delete server").to_owned(),
                                    Ui::Confirm(Action::DeleteServer(server.id)),
                                    ButtonKind::Danger,
                                ));
                        }
                    }
                }
                ConsoleTab::Members => {
                    if app.console_members.is_empty() {
                        pane = pane.push(label(app, "Loading…"));
                    }
                    for member in &app.console_members {
                        let self_member = Some(member.user_id) == mine;
                        let name = if member.display_name.is_empty() {
                            member.username.clone()
                        } else {
                            member.display_name.clone()
                        };
                        let banned = member.role == "banned";
                        let name_color = member
                            .role_color
                            .as_deref()
                            .and_then(hex_color)
                            .unwrap_or(c.text);
                        let name_btn = button(
                            text(format!("{} {}", avatar(&member.avatar_emoji), name)).size(13).color(name_color),
                        )
                        .padding([4, 5])
                        .on_press(Ui::Profile(member.user_id, ProfileAnchor::Chat))
                        .style(button_style(c, ButtonKind::Plain));
                        let mut header = row![name_btn].spacing(6).align_y(Alignment::Center);
                        if banned {
                            header = header.push(pill(app, t.get("Banned").to_owned()));
                        }
                        let mut actions = row![].spacing(4);
                        let locked = member.role == "owner"
                            || (!i_am_owner && member.rank >= my_rank)
                            || self_member;
                        if my_perms.manage_roles && !locked && !banned {
                            actions = actions.push(chip(
                                app,
                                t.get("No role").to_owned(),
                                Ui::Run(Action::AssignRole(server.id, member.user_id, None)),
                                member.role_id.is_none(),
                            ));
                            for role in &app.roles {
                                if role.rank >= my_rank
                                    || !my_perms.can_grant(&role.permissions)
                                {
                                    continue;
                                }
                                actions = actions.push(chip(
                                    app,
                                    role.name.clone(),
                                    Ui::Run(Action::AssignRole(server.id, member.user_id, Some(role.id))),
                                    member.role_id == Some(role.id),
                                ));
                            }
                        } else if let Some(role_name) = &member.role_name {
                            actions = actions.push(pill(app, role_name.clone()));
                        }
                        let can_touch = !self_member && (i_am_owner || member.rank < my_rank);
                        if banned {
                            if my_perms.ban && can_touch {
                                actions = actions.push(label_action(
                                    app,
                                    t.get("Unban").to_owned(),
                                    Ui::Confirm(Action::KickMember(server.id, member.user_id, "unban")),
                                    ButtonKind::Plain,
                                ));
                            }
                        } else if member.role != "owner" && can_touch {
                            if my_perms.kick {
                                actions = actions.push(label_action(
                                    app,
                                    t.get("Kick").to_owned(),
                                    Ui::Confirm(Action::KickMember(server.id, member.user_id, "kick")),
                                    ButtonKind::Plain,
                                ));
                            }
                            if my_perms.ban {
                                actions = actions.push(label_action(
                                    app,
                                    t.get("Ban").to_owned(),
                                    Ui::Confirm(Action::KickMember(server.id, member.user_id, "ban")),
                                    ButtonKind::Plain,
                                ));
                            }
                        }
                        pane = pane.push(
                            container(column![header, actions.wrap()].spacing(4))
                                .padding(7)
                                .width(Length::Fill)
                                .style(plain_container(c, c.bg)),
                        );
                    }
                }
                ConsoleTab::Roles => {
                    let can_edit = my_perms.manage_roles && my_rank > 0;
                    if app.roles.is_empty() {
                        pane = pane.push(label(app, "Loading…"));
                    }
                    for role in &app.roles {
                        let owner = role.rank >= 1000;
                        let role_color = role
                            .color
                            .as_deref()
                            .and_then(hex_color)
                            .unwrap_or(c.muted);
                        let granted = permission_keys()
                            .into_iter()
                            .filter(|(key, _, _)| has_permission(&role.permissions, key))
                            .map(|(_, title, _)| t.get(title))
                            .collect::<Vec<_>>();
                        let summary = if granted.is_empty() {
                            t.get("without permissions").to_owned()
                        } else {
                            granted.join(" · ")
                        };
                        let mut head = row![
                            container(Space::new(10.0, 10.0)).style(move |_| container::Style {
                                background: Some(role_color.into()),
                                border: Border::default().rounded(5),
                                ..Default::default()
                            }),
                            text(role.name.clone()).size(14),
                        ]
                        .spacing(7)
                        .align_y(Alignment::Center);
                        if owner {
                            head = head.push(pill(app, t.get("Owner").to_owned()));
                        }
                        let mut actions = row![].spacing(5);
                        if can_edit && !owner && role.rank < my_rank {
                            actions = actions.push(label_action(
                                app,
                                t.get("Edit").to_owned(),
                                Ui::OpenRoleEditor(Some(role.id)),
                                ButtonKind::Plain,
                            ));
                            actions = actions.push(label_action(
                                app,
                                t.get("Delete").to_owned(),
                                Ui::Confirm(Action::DeleteRole(server.id, role.id)),
                                ButtonKind::Danger,
                            ));
                        }
                        pane = pane.push(
                            container(
                                column![
                                    head,
                                    text(summary).size(10).color(c.muted),
                                    actions.wrap(),
                                ]
                                .spacing(3),
                            )
                            .padding(7)
                            .width(Length::Fill)
                            .style(plain_container(c, c.bg)),
                        );
                    }
                    if can_edit {
                        pane = pane.push(label_action(
                            app,
                            format!("+ {}", t.get("New role")),
                            Ui::OpenRoleEditor(None),
                            ButtonKind::Primary,
                        ));
                    } else {
                        pane = pane.push(
                            text(t.get("Only someone with \"Manage roles\" can change role permissions."))
                                .size(11)
                                .color(c.muted),
                        );
                    }
                }
                ConsoleTab::Channels => {
                    let can_edit = my_perms.manage_channels;
                    if app.channels.is_empty() {
                        pane = pane.push(label(app, "No channels yet"));
                    }
                    for channel in &app.channels {
                        let voice = channel.kind == "voice";
                        let mut row = row![
                            text(if voice { "🔈" } else { "#" }).size(14).color(c.muted),
                            text(channel.name.clone()).size(14),
                            pill(app, t.get(if voice { "Voice" } else { "Text" }).to_owned()),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center);
                        if can_edit {
                            row = row.push(horizontal_space()).push(label_action(
                                app,
                                t.get("Delete").to_owned(),
                                Ui::Confirm(Action::DeleteChannel(server.id, channel.id)),
                                ButtonKind::Danger,
                            ));
                        }
                        pane = pane.push(
                            container(row)
                                .padding(7)
                                .width(Length::Fill)
                                .style(plain_container(c, c.bg)),
                        );
                    }
                    let text_count = app.channels.iter().filter(|channel| channel.kind != "voice").count();
                    let voice_count = app.channels.iter().filter(|channel| channel.kind == "voice").count();
                    pane = pane.push(
                        text(format!(
                            "{} {text_count} / {}, {} {voice_count} / {}.",
                            t.get("Text"),
                            app.rtc_config.text_channels_limit.unwrap_or(4),
                            t.get("Voice"),
                            app.rtc_config.voice_channels_limit.unwrap_or(2),
                        ))
                        .size(11)
                        .color(c.muted),
                    );
                    if can_edit {
                        pane = pane
                            .push(label(app, "New channel"))
                            .push(input(app, "Channel name", &app.channel_name, Field::ChannelName))
                            .push(
                                row![
                                    chip(
                                        app,
                                        t.get("Text").to_owned(),
                                        Ui::ChannelKind("text"),
                                        app.channel_kind != "voice",
                                    ),
                                    chip(
                                        app,
                                        t.get("Voice").to_owned(),
                                        Ui::ChannelKind("voice"),
                                        app.channel_kind == "voice",
                                    ),
                                    label_action(
                                        app,
                                        t.get("Create").to_owned(),
                                        Ui::Run(Action::CreateChannel(
                                            server.id,
                                            if app.channel_kind == "voice" { "voice" } else { "text" },
                                        )),
                                        ButtonKind::Primary,
                                    ),
                                ]
                                .spacing(6)
                                .align_y(Alignment::Center)
                                .wrap(),
                            );
                    }
                }
            }
            column![
                text(format!("{}: {}", t.get("Server"), server.name)).size(19),
                tabs.wrap(),
                clean_scrollable(container(pane).padding(iced::Padding::default().top(4))).height(Length::Shrink),
                action(app, "Close", Ui::Close, ButtonKind::Plain),
            ]
            .spacing(10)
            .into()
        }
        Dialog::RoleEditor(_role_id) => {
            let editing = app.role_edit_id.is_some();
            let title = if editing {
                format!("{}: {}", t.get("Role"), app.role_name)
            } else {
                t.get("New role").to_owned()
            };
            let mut body = column![text(title).size(19)].spacing(9);
            body = body
                .push(label(app, "Name"))
                .push(input(app, "For example, \"Moderator\"", &app.role_name, Field::RoleName))
                .push(label(app, "Color"))
                .push(input(app, "#99aab5 or empty", &app.role_color, Field::RoleColor))
                .push(label(app, "Rank (higher means a higher role)"))
                .push(input(app, "0–99", &app.role_rank, Field::RoleRank))
                .push(label(app, "Permissions"));
            let my_perms = app
                .server
                .and_then(|id| app.lists.servers.iter().find(|server| server.id == id))
                .map(|server| server.permissions)
                .unwrap_or_default();
            for (key, title_key, hint_key) in permission_keys() {
                let allowed = has_permission(&my_perms, key);
                body = body.push(check_with(
                    app,
                    format!("{} — {}", t.get(title_key), t.get(hint_key)),
                    has_permission(&app.role_permissions, key),
                    allowed.then_some(Ui::RolePerm(key)),
                ));
            }
            body = body.push(
                row![
                    action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                    action(app, "Save", Ui::SaveRole, ButtonKind::Primary),
                ]
                .spacing(8),
            );
            body.into()
        }
    };
    let width = match dialog {
        Dialog::ReactionPicker(_) => 340.0,
        Dialog::Donation | Dialog::ConfigurePayment => 520.0,
        Dialog::ServerConsole(_) => 720.0,
        Dialog::Keys | Dialog::Totp { .. } | Dialog::MediaSettings => 620.0,
        Dialog::PatchNotes => 440.0,
        _ => 460.0,
    };
    modal_frame(app, page, inner, width)
}

fn modal_content<'a>(
    app: &'a App,
    page: Element<'a, Ui>,
    inner: Element<'a, Ui>,
) -> Element<'a, Ui> {
    modal_frame(app, page, inner, 720.0)
}

fn modal_frame<'a>(
    app: &'a App,
    page: Element<'a, Ui>,
    inner: Element<'a, Ui>,
    width: f32,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let dialog = container(clean_scrollable(inner))
        .width(width)
        .max_height(660)
        .padding(20)
        .style(move |_| container::Style {
            background: Some(c.bg_dark.into()),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: c.radius(18.0).into(),
            },
            ..Default::default()
        });
    let outer = container(dialog)
        .padding(20)
        .center_x(Length::Fill)
        .center_y(Length::Fill);
    let shade = mouse_area(
        container(Space::new(Length::Fill, Length::Fill)).style(|_| container::Style {
            background: Some(Color::from_rgba(8.0 / 255.0, 6.0 / 255.0, 6.0 / 255.0, 0.78).into()),
            ..Default::default()
        }),
    )
    .on_press(Ui::Close);
    stack![page, shade, outer]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn permission_keys() -> [(&'static str, &'static str, &'static str); 8] {
    [
        ("manage_server", "Manage server", "Change server settings"),
        (
            "manage_roles",
            "Manage roles",
            "Create roles and assign them",
        ),
        (
            "manage_channels",
            "Manage channels",
            "Create and delete channels",
        ),
        ("invite", "Invite", "Create invitation links"),
        ("kick", "Kick", "Remove people from the server"),
        ("ban", "Ban", "Block access and lift bans"),
        (
            "send_messages",
            "Send messages",
            "Send messages to channels",
        ),
        (
            "join_voice",
            "Join voice",
            "Listen and speak in voice channels",
        ),
    ]
}

fn has_permission(permissions: &belka_protocol::ServerPermissions, key: &str) -> bool {
    match key {
        "manage_server" => permissions.manage_server,
        "manage_roles" => permissions.manage_roles,
        "manage_channels" => permissions.manage_channels,
        "invite" => permissions.invite,
        "kick" => permissions.kick,
        "ban" => permissions.ban,
        "send_messages" => permissions.send_messages,
        "join_voice" => permissions.join_voice,
        _ => false,
    }
}

fn kind_label(kind: &str) -> &'static str {
    match kind {
        "sponsor" => "Sponsor",
        "tester" => "Tester",
        _ => "Artist",
    }
}
