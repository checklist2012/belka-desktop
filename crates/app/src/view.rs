use std::sync::atomic::Ordering;

use chrono::{DateTime, Local};
use iced::{
    application,
    font::Weight,
    widget::{
        button, checkbox, column, container, horizontal_space, image, mouse_area, pick_list, row,
        scrollable, slider, stack, svg, text_input, Space,
    },
    Alignment, Background, Border, Color, ContentFit, Element, Length, Shadow, Theme,
};

use crate::{
    connection::{default_endpoint, network_name},
    hint::{hint, Position as HintPosition},
    state::{
        effective_presence, Action, App, Call, CallPhase, ChatMessage, ConsoleTab, Dialog, Field,
        Panel, ProfileAnchor, PromptAction, PromptState, Startup, TotpAction, Ui,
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
    text(value).font(ui_font(Weight::Medium))
}

fn emoji_font() -> iced::Font {
    #[cfg(target_os = "macos")]
    {
        iced::Font::with_name("Apple Color Emoji")
    }
    #[cfg(target_os = "windows")]
    {
        iced::Font::with_name("Segoe UI Emoji")
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        iced::Font::with_name("Noto Color Emoji")
    }
}

fn emoji_text<'a>(value: impl iced::widget::text::IntoFragment<'a>) -> iced::widget::Text<'a> {
    iced::widget::text(value)
        .font(emoji_font())
        .line_height(1.25)
}

fn eyebrow<'a>(value: impl iced::widget::text::IntoFragment<'a>) -> iced::widget::Text<'a> {
    text(value)
        .size(9)
        .font(ui_font(Weight::ExtraBold))
        .line_height(1.35)
}

fn clean_scrollable<'a>(content: impl Into<Element<'a, Ui>>) -> scrollable::Scrollable<'a, Ui> {
    scrollable(content).direction(scrollable::Direction::Vertical(
        scrollable::Scrollbar::new().width(0.0).scroller_width(0.0),
    ))
}

fn chat_scrollable<'a>(content: impl Into<Element<'a, Ui>>) -> scrollable::Scrollable<'a, Ui> {
    scrollable(content).direction(scrollable::Direction::Vertical(
        scrollable::Scrollbar::new().width(6.0).scroller_width(4.0),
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
    accent_hover: Color,
    button: Color,
    ink: Color,
    soft: Color,
    hint: Color,
    /// Website runtime `--bg-dark` equals the theme background.
    bg_dark: Color,
    /// Website runtime `--bg-darker` equals the theme surface.
    bg_darker: Color,
    bg_hover: Color,
    green: Color,
    danger: Color,
    danger_surface: Color,
    radius: f32,
    square: bool,
}

impl Colors {
    fn radius(self, value: f32) -> f32 {
        if self.square {
            0.0
        } else {
            value
        }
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
        let accent_hover = mix(accent, Color::WHITE, 0.07);
        let ink = if luminance(accent) >= 0.179 {
            rgb(0x0b0d0e)
        } else {
            rgb(0xf7f4f0)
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
            accent_hover,
            button: accent,
            ink,
            soft: mix(surface, accent, 0.16),
            hint: rgb(0xa3a3a9),
            bg_dark: bg,
            bg_darker: surface,
            bg_hover: raised,
            green: rgb(0x4ade80),
            danger: rgb(0xffa6b0),
            danger_surface: rgb(0x48232e),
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

fn flat(_c: Colors, color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color.into()),
        ..Default::default()
    }
}

fn bordered_box(
    c: Colors,
    color: Color,
    border: Color,
    radius: f32,
) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color.into()),
        border: Border {
            color: border,
            width: 1.0,
            radius: c.radius(radius).into(),
        },
        ..Default::default()
    }
}

/// Optional full outline; call sites that need only one edge draw that edge
/// explicitly instead of outlining a whole region.
fn surface(c: Colors, color: Color, rounded: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color.into()),
        border: Border {
            color: c.border,
            width: 0.0,
            radius: if rounded { c.radius.into() } else { 0.0.into() },
        },
        ..Default::default()
    }
}

/// 1 px rounded outline built from two filled rounded shapes instead of a
/// stroked border: iced's 1 px border stroke along small circular corners
/// rasterizes as a visible staircase ("лесенки"), while filled rounds antialias
/// cleanly on both wgpu/MSAA and tiny-skia.
fn ring_box<'a>(
    c: Colors,
    size: f32,
    radius: f32,
    ring: Color,
    fill: Color,
    content: impl Into<Element<'a, Ui>>,
) -> Element<'a, Ui> {
    let r = c.radius(radius);
    container(
        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(move |_| container::Style {
                background: Some(fill.into()),
                border: Border {
                    radius: (r - 1.0).max(0.0).into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
    )
    .width(size)
    .height(size)
    .padding(1)
    .style(move |_| container::Style {
        background: Some(ring.into()),
        border: Border {
            radius: r.into(),
            ..Default::default()
        },
        ..Default::default()
    })
    .into()
}

fn plain_container(c: Colors, color: Color) -> impl Fn(&Theme) -> container::Style {
    flat(c, color)
}

fn border_px<'a>(c: Colors, vertical: bool) -> Element<'a, Ui> {
    if vertical {
        container(Space::new(Length::Fixed(1.0), Length::Fill))
            .width(1)
            .height(Length::Fill)
            .style(flat(c, c.border))
            .into()
    } else {
        container(Space::new(Length::Fill, Length::Fixed(1.0)))
            .width(Length::Fill)
            .height(1)
            .style(flat(c, c.border))
            .into()
    }
}

#[derive(Clone, Copy)]
enum ButtonKind {
    /// Website `button.secondary` / neutral `.ui-button`.
    Plain,
    /// Website `button.primary` (mixed accent) or `.ui-button.primary` depending on helper.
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
            ButtonKind::Danger => (c.danger_surface, c.danger, c.danger),
        };
        let (fill, border) = match status {
            button::Status::Hovered => match kind {
                ButtonKind::Primary => (c.accent, c.accent),
                ButtonKind::Danger => (mix(c.danger_surface, c.danger, 0.12), c.danger),
                _ => (
                    mix(c.bg_hover, c.accent, 0.14),
                    mix(c.border, c.accent, 0.45),
                ),
            },
            button::Status::Pressed => (mix(base, c.bg, 0.16), border_color),
            button::Status::Disabled => (mix(base, c.bg, 0.55), mix(border_color, c.bg, 0.55)),
            _ => (base, border_color),
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: if status == button::Status::Disabled {
                mix(text_color, c.bg, 0.55)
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

/// Website `.ui-button` used by modal/dialog action rows: padding 9x15,
/// inherited body font, `--bg-hover` neutral background, and solid accent
/// primary / danger-surface variants.
fn ui_button_style(
    c: Colors,
    kind: ButtonKind,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (base, text_color, border_color) = match kind {
            ButtonKind::Primary => (c.accent, c.ink, c.accent),
            ButtonKind::Danger => (c.danger_surface, c.danger, c.danger),
            ButtonKind::Selected => (c.bg_hover, c.text, mix(c.border, c.accent, 0.45)),
            ButtonKind::Plain => (c.bg_hover, c.text, c.border),
        };
        let (fill, border) = match status {
            button::Status::Hovered => match kind {
                ButtonKind::Primary => (c.accent_hover, c.accent_hover),
                ButtonKind::Danger => (mix(c.danger_surface, c.danger, 0.14), c.danger),
                _ => (
                    mix(c.bg_hover, c.accent, 0.14),
                    mix(c.border, c.accent, 0.30),
                ),
            },
            button::Status::Pressed => (mix(base, c.bg, 0.15), border_color),
            button::Status::Disabled => (mix(base, c.bg, 0.45), mix(border_color, c.bg, 0.45)),
            _ => (base, border_color),
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: if status == button::Status::Disabled {
                mix(text_color, c.bg, 0.45)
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

fn centered<'a>(content: impl Into<Element<'a, Ui>>) -> Element<'a, Ui> {
    container(content)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
}

fn centered_label<'a>(label: impl Into<String>, size: u16) -> Element<'a, Ui> {
    centered(text(label.into()).size(size))
}

fn action<'a>(
    app: &App,
    label: &'static str,
    event: Ui,
    kind: ButtonKind,
) -> button::Button<'a, Ui> {
    button(centered_label(app.language.get(label), 15))
        .height(40)
        .padding([9, 15])
        .on_press(event)
        .style(ui_button_style(app.into(), kind))
}

fn label_action<'a>(
    app: &App,
    label: String,
    event: Ui,
    kind: ButtonKind,
) -> button::Button<'a, Ui> {
    button(centered_label(label, 15))
        .height(40)
        .padding([9, 15])
        .on_press(event)
        .style(ui_button_style(app.into(), kind))
}

/// `button.primary` / `button.secondary` controls used on the main surfaces
/// (not inside `.ui-actions`).
fn base_button<'a>(
    app: &App,
    label: String,
    event: Option<Ui>,
    primary: bool,
) -> button::Button<'a, Ui> {
    button(
        container(text(label).size(13).font(ui_font(Weight::Medium)))
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .height(40)
    .padding([8, 12])
    .on_press_maybe(event)
    .style(button_style(
        app.into(),
        if primary {
            ButtonKind::Primary
        } else {
            ButtonKind::Plain
        },
    ))
}

fn mini_button<'a>(
    app: &App,
    label: String,
    event: Option<Ui>,
    danger: bool,
) -> button::Button<'a, Ui> {
    let c = Colors::from(app);
    button(
        container(text(label).size(12).line_height(1.4))
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .height(28)
    .padding([4, 9])
    .on_press_maybe(event)
    .style(move |_, status| {
        let base_text = if danger { c.danger } else { c.muted };
        let (fill, border, ink) = match status {
            button::Status::Hovered => (
                if danger {
                    Color::from_rgba(1.0, 0.36, 0.36, 0.12)
                } else {
                    c.bg_hover
                },
                if danger {
                    Color::from_rgba(1.0, 0.36, 0.36, 0.28)
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.2)
                },
                if danger { c.danger } else { c.text },
            ),
            button::Status::Pressed => (mix(c.bg, c.text, 0.08), c.border, base_text),
            button::Status::Disabled => (Color::TRANSPARENT, c.border, mix(base_text, c.bg, 0.45)),
            _ => (
                Color::TRANSPARENT,
                if danger {
                    Color::from_rgba(1.0, 0.36, 0.36, 0.28)
                } else {
                    c.border
                },
                base_text,
            ),
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: ink,
            border: Border {
                color: border,
                width: 1.0,
                radius: c.radius(12.0).into(),
            },
            shadow: Shadow::default(),
        }
    })
}

fn tool_action<'a>(
    app: &App,
    label: String,
    event: Option<Ui>,
    kind: ButtonKind,
) -> button::Button<'a, Ui> {
    let c = Colors::from(app);
    button(
        container(text(label).size(11).font(ui_font(Weight::Medium)))
            .height(Length::Fill)
            .align_y(Alignment::Center),
    )
    .height(36)
    .padding([7, 10])
    .on_press_maybe(event)
    .style(move |_, status| {
        let (fill, text_color, border) = match kind {
            ButtonKind::Primary => (mix(c.surface, c.accent, 0.74), c.ink, c.accent),
            ButtonKind::Selected => (c.bg_hover, c.text, mix(c.border, c.accent, 0.45)),
            ButtonKind::Danger => (c.danger_surface, c.danger, c.danger),
            ButtonKind::Plain => (
                c.surface,
                c.text,
                if status == button::Status::Hovered {
                    c.accent
                } else {
                    c.border
                },
            ),
        };
        let fill = match status {
            button::Status::Hovered => match kind {
                ButtonKind::Primary => c.accent,
                _ => mix(c.bg_hover, c.accent, 0.14),
            },
            button::Status::Pressed => mix(fill, c.bg, 0.15),
            button::Status::Disabled => mix(fill, c.bg, 0.55),
            _ => fill,
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: if status == button::Status::Disabled {
                mix(text_color, c.bg, 0.45)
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
    })
}

fn reply_cancel<'a>(app: &App, event: Ui) -> button::Button<'a, Ui> {
    let c = Colors::from(app);
    button(centered(text("×").size(14).line_height(1.0).color(c.muted)))
        .height(28)
        .padding([4, 9])
        .on_press(event)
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
                    color: if status == button::Status::Hovered {
                        c.accent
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

fn chip<'a>(app: &App, label: String, event: Ui, selected: bool) -> button::Button<'a, Ui> {
    button(
        container(text(label).size(13))
            .height(Length::Fill)
            .align_y(Alignment::Center),
    )
    .height(36)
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
    let ink = if event.is_none() {
        mix(
            if matches!(kind, ButtonKind::Primary) {
                c.ink
            } else {
                c.text
            },
            c.bg,
            0.45,
        )
    } else if matches!(kind, ButtonKind::Primary) {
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
    hint(
        button,
        app.language.get(label),
        HintPosition::Top,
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
    let ink = if event.is_none() {
        mix(
            if matches!(kind, ButtonKind::Primary) {
                c.ink
            } else {
                c.text
            },
            c.bg,
            0.45,
        )
    } else if matches!(kind, ButtonKind::Primary) {
        c.ink
    } else {
        c.text
    };
    let button = button(centered(text(glyph).size(19).line_height(1.0).color(ink)))
        .width(size)
        .height(size)
        .padding(0)
        .on_press_maybe(event)
        .style(button_style(c, kind));
    hint(
        button,
        app.language.get(label),
        HintPosition::Top,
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
    hint(
        button,
        app.language.get(label),
        HintPosition::Top,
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
        .padding([10, 12])
        .on_input(move |value| Ui::Field(field.clone(), value))
        .style(move |_, status| {
            let focused = matches!(status, text_input::Status::Focused);
            text_input::Style {
                background: c.bg.into(),
                border: Border {
                    color: if focused { c.accent } else { c.border },
                    width: if focused { 2.0 } else { 1.0 },
                    radius: c.radius.into(),
                },
                icon: c.muted,
                placeholder: c.muted,
                value: c.text,
                selection: c.soft,
            }
        })
}

fn login_input<'a>(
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
        .style(move |_, status| {
            let focused = matches!(status, text_input::Status::Focused);
            text_input::Style {
                background: c.bg.into(),
                border: Border {
                    color: if focused { c.accent } else { c.border },
                    width: if focused { 2.0 } else { 1.0 },
                    radius: c.radius.into(),
                },
                icon: c.muted,
                placeholder: rgb(0x707386),
                value: c.text,
                selection: c.soft,
            }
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
        .padding([6, 8])
        .text_size(12)
        .font(ui_font(Weight::Normal))
        .text_shaping(iced::widget::text::Shaping::Advanced)
        .style(move |_, status| pick_list::Style {
            text_color: c.text,
            placeholder_color: c.muted,
            handle_color: c.muted,
            background: c.bg.into(),
            border: Border {
                color: if matches!(
                    status,
                    pick_list::Status::Hovered | pick_list::Status::Opened
                ) {
                    c.accent
                } else {
                    c.border
                },
                width: if matches!(status, pick_list::Status::Opened) {
                    2.0
                } else {
                    1.0
                },
                radius: c.radius.into(),
            },
        })
        .menu_style(move |_| iced::overlay::menu::Style {
            background: c.surface.into(),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: c.radius.into(),
            },
            text_color: c.text,
            selected_text_color: c.text,
            selected_background: c.bg_hover.into(),
        })
}

/// Keep the native picker and its keyboard/mouse handling, but avoid the
/// rounded stroke in both the role field and its popup.
fn role_select_choice<'a>(
    app: &App,
    options: Vec<Choice>,
    selected: Option<Choice>,
    on_select: impl Fn(Choice) -> Ui + 'a,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let radius = c.radius;
    let picker = select_choice(app, options, selected, on_select)
        .width(Length::Fill)
        .style(move |_, status| pick_list::Style {
            text_color: c.text,
            placeholder_color: c.muted,
            handle_color: c.muted,
            background: if matches!(
                status,
                pick_list::Status::Hovered | pick_list::Status::Opened
            ) {
                mix(c.bg, c.accent, 0.12).into()
            } else {
                c.bg.into()
            },
            border: Border::default().rounded((radius - 1.0).max(0.0)),
        })
        .menu_style(move |_| iced::overlay::menu::Style {
            background: c.raised.into(),
            border: Border::default().rounded(radius),
            text_color: c.text,
            selected_text_color: c.text,
            selected_background: c.bg_hover.into(),
        });
    container(picker)
        .width(190)
        .padding(1)
        .style(move |_| container::Style {
            background: Some(c.border.into()),
            border: Border::default().rounded(radius),
            ..Default::default()
        })
        .into()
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
    crate::state::format_stamp(timestamp)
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
        value.to_owned()
    }
}

/// Browser avatar spans render the server string as-is (empty stays empty).
/// Borrow the stored emoji instead of allocating a new String on every frame.
fn avatar<'a>(value: &'a str) -> &'a str {
    value
}

fn identity_avatar(value: &str) -> String {
    value.to_owned()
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
    let mark: Element<'a, Ui> = match presence {
        "dnd" => {
            let white = container(Space::new(Length::Fixed(3.0), Length::Fixed(3.0))).style(|_| {
                container::Style {
                    background: Some(Color::WHITE.into()),
                    border: Border::default().rounded(3),
                    ..Default::default()
                }
            });
            stack![
                container(Space::new(Length::Fixed(9.0), Length::Fixed(9.0))).style(|_| {
                    container::Style {
                        background: Some(rgb(0xe34b4b).into()),
                        border: Border::default().rounded(9),
                        ..Default::default()
                    }
                }),
                container(white)
                    .width(Length::Fixed(9.0))
                    .height(Length::Fixed(9.0))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center),
            ]
            .into()
        }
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
    };
    let key = match presence {
        "dnd" => "Do not disturb",
        "online" => "Online",
        _ => "Offline",
    };
    hint(
        mark,
        app.language.get(key),
        HintPosition::Right,
    )
    .into()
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
    let width = if label.chars().count() <= 2 {
        20.0
    } else {
        30.0
    };
    container(
        text(label)
            .size(11)
            .font(ui_font(Weight::Bold))
            .color(c.ink)
            .line_height(1.0),
    )
    .padding([0, 6])
    .height(20)
    .width(Length::Fixed(width))
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .style(move |_| container::Style {
        background: Some(c.accent.into()),
        border: Border {
            color: c.accent,
            width: 0.0,
            radius: if c.square { 0.0.into() } else { 10.0.into() },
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

fn profile_badge_pills<'a>(
    app: &'a App,
    badge: Option<&str>,
    is_admin: bool,
) -> Option<Element<'a, Ui>> {
    let c = Colors::from(app);
    let mut kinds: Vec<&'static str> = Vec::new();
    if is_admin {
        kinds.push("Administrator");
    }
    kinds.extend(badge_names(badge));
    if kinds.is_empty() {
        return None;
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
        let background = mix(c.surface, c.accent, 0.14);
        let label = app.language.get(kind).to_uppercase();
        let pill = container(
            row![
                emoji_text(icon).size(11),
                text(label)
                    .size(10)
                    .font(ui_font(Weight::Medium))
                    .color(color)
                    .line_height(1.0),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .padding([7, 10])
        .style(move |_| container::Style {
            background: Some(background.into()),
            border: Border {
                color,
                width: 1.0,
                radius: c.radius(12.0).into(),
            },
            ..Default::default()
        });
        row = row.push(pill);
    }
    Some(row.wrap().into())
}

const WINDOW_MINIMIZE_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M5 12h14"/></svg>"##;
const WINDOW_MAXIMIZE_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round"><rect x="5.5" y="5.5" width="13" height="13" rx="2"/></svg>"##;
const WINDOW_RESTORE_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round" stroke-linecap="round"><rect x="4.5" y="8.5" width="11" height="11" rx="1.8"/><path d="M8.5 8.5V6.3A1.8 1.8 0 0 1 10.3 4.5h7.2a1.8 1.8 0 0 1 1.8 1.8v7.2a1.8 1.8 0 0 1-1.8 1.8h-2.2"/></svg>"##;
const WINDOW_CLOSE_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>"##;

fn window_control_button<'a>(
    app: &'a App,
    bytes: &'static [u8],
    event: Ui,
    close: bool,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let ink = if close {
        Color { a: 0.88, ..c.text }
    } else {
        Color { a: 0.82, ..c.text }
    };
    button(
        container(icon(bytes, 14, ink))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(36)
    .height(24)
    .padding(0)
    .on_press(event)
    .style(move |_, status| {
        let hovered = status == button::Status::Hovered;
        let pressed = status == button::Status::Pressed;
        button::Style {
            background: Some(Background::Color(if close && hovered {
                rgb(0xe5484d)
            } else if close && pressed {
                rgb(0xc93d42)
            } else if hovered {
                c.bg_hover
            } else if pressed {
                mix(c.bg_hover, c.bg, 0.2)
            } else {
                Color::TRANSPARENT
            })),
            text_color: if close && hovered {
                Color::WHITE
            } else {
                c.text
            },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: c.radius(7.0).into(),
            },
            shadow: Shadow::default(),
        }
    })
    .into()
}

fn titlebar_layer(app: &App) -> Element<'_, Ui> {
    let c = Colors::from(app);
    let drag = mouse_area(
        container(Space::new(Length::Fill, Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .on_press(Ui::WindowDrag);
    let maximize_icon = if app.window_maximized {
        WINDOW_RESTORE_SVG
    } else {
        WINDOW_MAXIMIZE_SVG
    };
    let controls = row![
        window_control_button(app, WINDOW_MINIMIZE_SVG, Ui::WindowMinimize, false),
        window_control_button(app, maximize_icon, Ui::WindowMaximize, false),
        window_control_button(app, WINDOW_CLOSE_SVG, Ui::WindowClose, true),
    ]
    .spacing(2)
    .align_y(Alignment::Center);
    let bar = row![
        container(drag).width(Length::Fill).height(Length::Fill),
        controls,
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .height(Length::Fill);
    container(bar)
        .width(Length::Fill)
        .height(28)
        .padding([0, 6])
        .style(flat(c, c.bg))
        .into()
}

pub fn view(app: &App) -> Element<'_, Ui> {
    let workspace: Element<'_, Ui> = if let Some(picker) = &app.picker {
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
    let workspace: Element<'_, Ui> = container(workspace)
        .padding(iced::Padding {
            top: 28.0,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
    let mut layers: Vec<Element<'_, Ui>> = vec![workspace];

    if app.online.is_some() {
        if let Some(layer) = return_to_call_layer(app) {
            layers.push(layer);
        }
        layers.extend(call_overlay_layers(app));
        if app.show_profile.is_some() || app.profile_requested.is_some() {
            let close_area: Element<'_, Ui> = mouse_area(Space::new(Length::Fill, Length::Fill))
                .on_press(Ui::Close)
                .into();
            layers.push(close_area);
            if let Some(profile) = &app.show_profile {
                layers.push(profile_popover(app, profile));
            } else {
                layers.push(profile_loading_popover(app));
            }
        }
        if let Some(user) = zoom_target(app) {
            layers.push(zoomed_camera_overlay(app, user));
        }
        if let Some(layer) = history_notice_layer(app) {
            layers.push(layer);
        }
        layers.extend(settings_layers(app));
    }

    if let Some(dialog) = app.dialogs.last() {
        let (inner, width) = modal(app, dialog);
        layers.extend(modal_layers(app, inner, width));
    }

    if app.online.is_some() && app.picker.is_none() {
        let c = Colors::from(app);
        let mut items: Vec<(String, f32, bool)> = app
            .toasts
            .iter()
            .map(|(text, at, error)| {
                let elapsed = at.elapsed().as_secs_f32();
                let remaining = (3.010 - elapsed).max(0.0);
                let alpha = (remaining / 0.4).clamp(0.0, 1.0);
                (text.clone(), alpha, *error)
            })
            .collect();
        if !app.status.is_empty()
            && app
                .toasts
                .last()
                .is_none_or(|(last, _, _)| last != &app.status)
        {
            items.push((app.status.clone(), 1.0, app.status_error));
        }
        if !items.is_empty() {
            let mut list = column![].spacing(8).align_x(Alignment::End);
            for (message, alpha, error) in items {
                let border = if error {
                    Color {
                        a: alpha,
                        ..c.danger
                    }
                } else {
                    Color {
                        a: alpha,
                        ..c.border
                    }
                };
                let toast = container(
                    text(message)
                        .size(13)
                        .color(Color { a: alpha, ..c.text })
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                )
                .padding([10, 14])
                .max_width((app.window_width - 36.0).clamp(200.0, 380.0))
                .style(move |_| container::Style {
                    background: Some(
                        Color {
                            a: alpha,
                            ..c.bg_darker
                        }
                        .into(),
                    ),
                    border: Border {
                        color: border,
                        width: 1.0,
                        radius: c.radius(12.0).into(),
                    },
                    ..Default::default()
                });
                list = list.push(toast);
            }
            layers.push(
                container(list)
                    .padding(18)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(Alignment::End)
                    .align_y(Alignment::End)
                    .into(),
            );
        }
    }

    if let Some((lines, at)) = &app.admin_update_notice {
        if at.elapsed() < std::time::Duration::from_secs(10) {
            let c = Colors::from(app);
            let width = (app.window_width * 0.92).min(520.0).max(240.0);
            let mut column = column![].spacing(2).align_x(Alignment::Center);
            for line in lines {
                column = column.push(
                    text(line.clone())
                        .size(14)
                        .line_height(1.45)
                        .color(c.text)
                        .align_x(Alignment::Center),
                );
            }
            let banner = container(column)
                .width(width)
                .padding([12, 16])
                .style(move |_| container::Style {
                    background: Some(c.raised.into()),
                    border: Border {
                        color: c.accent,
                        width: 1.0,
                        radius: c.radius(14.0).into(),
                    },
                    ..Default::default()
                });
            layers.push(
                container(mouse_area(banner).on_press(Ui::DismissAdminUpdate))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Start)
                    .padding(iced::Padding {
                        top: 14.0,
                        right: 0.0,
                        bottom: 0.0,
                        left: 0.0,
                    })
                    .into(),
            );
        }
    }

    layers.push(titlebar_layer(app));
    let mut root = iced::widget::Stack::new()
        .width(Length::Fill)
        .height(Length::Fill);
    for layer in layers {
        root = root.push(layer);
    }
    crate::shortcuts::wrap(root.into())
}

fn call_action_button<'a>(
    app: &App,
    label: &'static str,
    event: Ui,
    accept: bool,
) -> button::Button<'a, Ui> {
    let c = Colors::from(app);
    let label_text = app.language.get(label);
    button(
        container(text(label_text).size(13).font(ui_font(Weight::Medium)))
            .width(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(128)
    .height(42)
    .padding(0)
    .on_press(event)
    .style(move |_, status| {
        let (fill, border, ink) = if accept {
            let base = rgb(0x4ade80);
            let fill = if status == button::Status::Hovered {
                mix(base, Color::WHITE, 0.12)
            } else {
                base
            };
            (fill, base, c.bg)
        } else {
            let base = Color::from_rgba(255.0 / 255.0, 101.0 / 255.0, 122.0 / 255.0, 0.12);
            let fill = if status == button::Status::Hovered {
                Color::from_rgba(255.0 / 255.0, 101.0 / 255.0, 122.0 / 255.0, 0.20)
            } else {
                base
            };
            (
                fill,
                Color::from_rgba(255.0 / 255.0, 101.0 / 255.0, 122.0 / 255.0, 0.22),
                rgb(0xff9aa7),
            )
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: if status == button::Status::Disabled {
                mix(ink, c.bg, 0.45)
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
    })
}

fn call_overlay_layers<'a>(app: &'a App) -> Vec<Element<'a, Ui>> {
    let Some(call) = &app.call else {
        return Vec::new();
    };
    if call.phase == CallPhase::Active {
        return Vec::new();
    }
    let c = Colors::from(app);
    let t = app.language;
    let incoming = call.phase == CallPhase::Incoming;
    let eyebrow_text = t
        .get(if incoming {
            "Incoming call"
        } else {
            "Outgoing call"
        })
        .to_uppercase();
    let title = if call.label.is_empty() {
        if incoming {
            t.get("Incoming call").to_owned()
        } else {
            t.get("Belka").to_owned()
        }
    } else {
        call.label.clone()
    };
    let subtitle = if incoming {
        let caller = call.label.split(" · ").next().unwrap_or("").trim();
        if call.invite.is_some() || call.group {
            format!("{} {}", caller, t.get("invites you to a group call"))
        } else {
            t.get("calling you").to_owned()
        }
    } else {
        t.get("Waiting for answer…").to_owned()
    };
    let pulse =
        ((call.started.elapsed().as_secs_f32() * std::f32::consts::TAU / 1.8).sin() + 1.0) * 0.5;
    let ring_alpha = 0.15 + 0.25 * pulse;
    let avatar = container(text("☎").size(30).color(Color::WHITE))
        .width(76)
        .height(76)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_| container::Style {
            background: Some(c.bg_hover.into()),
            border: Border {
                color: mix(c.bg_hover, Color::WHITE, ring_alpha),
                width: 1.0,
                radius: c.radius(18.0).into(),
            },
            ..Default::default()
        });
    let mut card = column![
        container(avatar)
            .center_x(Length::Fill)
            .padding(iced::Padding::default().bottom(18)),
        container(
            text(eyebrow_text)
                .size(9)
                .font(ui_font(Weight::Medium))
                .color(c.muted)
        )
        .center_x(Length::Fill)
        .padding(iced::Padding::default().bottom(8)),
        container(heading(title).size(23).color(c.text)).center_x(Length::Fill),
        container(text(subtitle).size(13).color(rgb(0x999bad)))
            .center_x(Length::Fill)
            .padding(iced::Padding::default().top(7)),
    ]
    .spacing(0)
    .align_x(Alignment::Center)
    .width(Length::Fill);
    let actions: Element<'a, Ui> = if incoming {
        row![
            call_action_button(app, "Decline", Ui::Answer(false), false),
            call_action_button(app, "Accept", Ui::Answer(true), true),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
    } else {
        row![call_action_button(app, "Cancel call", Ui::Hangup, false)]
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
    let dialog: Element<'a, Ui> = container(
        container(card)
            .width((app.window_width - 40.0).clamp(240.0, 360.0))
            .padding(iced::Padding {
                top: 30.0,
                right: 26.0,
                bottom: 24.0,
                left: 26.0,
            })
            .style(bordered_box(c, c.surface, c.border, 18.0)),
    )
    .padding(20)
    .width(Length::Fill)
    .height(Length::Fill)
    .center_x(Length::Fill)
    .center_y(Length::Fill)
    .into();
    let shade: Element<'a, Ui> = container(Space::new(Length::Fill, Length::Fill))
        .style(move |_| container::Style {
            background: Some(c.bg.into()),
            ..Default::default()
        })
        .into();
    vec![shade, dialog]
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
    let mut body = column![row![
        icon(svg_bytes!("icon-belka"), 55, c.text),
        text("Belka").size(30)
    ]
    .spacing(14)
    .align_y(Alignment::Center)]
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
            .width((app.window_width - 32.0).clamp(300.0, 460.0))
            .padding(24)
            .style(bordered_box(c, c.surface, c.border, 18.0)),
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
    let password = login_input(app, "Password", &app.password, Field::Password)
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
        container(login_input(app, "Username", &app.username, Field::Username))
            .width(Length::Fill)
            .padding(iced::Padding::default().bottom(13)),
        container(password)
            .width(Length::Fill)
            .padding(iced::Padding::default().bottom(13)),
    ]
    .spacing(0);
    if app.settings.endpoint.trim_end_matches('/')
        != default_endpoint(app.settings.network).trim_end_matches('/')
    {
        if let Some(name) = app.instance_name(app.settings.network, &app.settings.endpoint) {
            fields = fields.push(
                container(
                    text(instance_label(
                        app,
                        app.settings.network,
                        name,
                        &app.settings.endpoint,
                    ))
                    .size(11)
                    .color(c.muted),
                )
                .width(Length::Fill)
                .padding(iced::Padding::default().bottom(13)),
            );
        }
    }
    if app.needs_totp {
        fields = fields.push(
            container(
                login_input(app, "Code 2FA", &app.totp, Field::Totp)
                    .id(text_input::Id::new("login-totp"))
                    .on_submit_maybe(submit.clone()),
            )
            .width(Length::Fill)
            .padding(iced::Padding::default().bottom(13)),
        );
    }
    if app.needs_bootstrap {
        fields = fields.push(
            container(
                login_input(app, "First admin code", &app.bootstrap_code, Field::Bootstrap)
                    .secure(true)
                    .id(text_input::Id::new("login-bootstrap"))
                    .on_submit_maybe((!app.busy).then_some(Ui::Authenticate(true))),
            )
            .width(Length::Fill)
            .padding(iced::Padding::default().bottom(13)),
        );
    }
    let login = button(
        container(
            text(t.get(if app.busy { "Connecting…" } else { "Log in" }))
                .size(15)
                .font(ui_font(Weight::Medium)),
        )
        .center_x(Length::Fill)
        .center_y(Length::Fill),
    )
    .on_press_maybe(submit)
    .height(40)
    .padding([8, 12])
    .width(Length::Fill)
    .style(button_style(c, ButtonKind::Primary));
    let register = button(
        container(
            text(t.get("Register"))
                .size(15)
                .font(ui_font(Weight::Medium)),
        )
        .center_x(Length::Fill)
        .center_y(Length::Fill),
    )
    .on_press_maybe((!app.busy).then_some(Ui::Authenticate(true)))
    .height(40)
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
        .push(
            container(row![login, register].spacing(10))
                .width(Length::Fill)
                .padding(iced::Padding::default().top(5)),
        )
        .push(
            container(
                text(t.get("Only a nickname and password are needed."))
                    .size(12)
                    .color(c.hint)
                    .line_height(1.75)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            )
            .width(Length::Fill)
            .padding(iced::Padding::default().top(15)),
        )
        .push(
            container(error_line)
                .width(Length::Fill)
                .padding(iced::Padding::default().top(6)),
        )
        .push(
            container(stats_line)
                .width(Length::Fill)
                .padding(iced::Padding::default().top(10)),
        );
    let card_width = (app.window_width - 48.0).clamp(280.0, 420.0);
    let box_card = container(
        container(box_)
            .width(card_width)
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
    );
    let back = button(centered(
        text(t.get("Go back to instances")).size(12).color(c.muted),
    ))
    .height(32)
    .padding([4, 8])
    .on_press(Ui::Panel(Panel::Instances))
    .style(move |_, status| button::Style {
        background: if status == button::Status::Hovered {
            Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.04)))
        } else {
            None
        },
        text_color: if status == button::Status::Hovered {
            c.text
        } else {
            c.muted
        },
        border: Border {
            color: Color::TRANSPARENT,
            width: 1.0,
            radius: c.radius.into(),
        },
        shadow: Shadow::default(),
    });
    container(
        column![box_card, container(back).center_x(Length::Fill)]
            .spacing(14)
            .align_x(Alignment::Center),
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
    let back_event = if app.online.is_some() {
        Ui::Close
    } else {
        Ui::CancelConnection
    };
    let header = row![
        column![
            text(t.get("Server selection"))
                .size(18)
                .font(ui_font(Weight::Medium)),
            text(app.language.server_selection_status(
                t.get(network_name(target.network)),
                app.connection_ready(),
            ))
            .size(13)
            .color(c.muted),
        ]
        .spacing(4)
        .width(Length::Fill),
        secondary_natural(app, t.get("Back").to_owned(), back_event),
    ]
    .align_y(Alignment::Center)
    .width(Length::Fill);
    let mut list = column![].spacing(14).width(Length::Fill);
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
        let mut section = column![text(t.get(network_name(network)).to_uppercase())
            .size(11)
            .font(ui_font(Weight::Medium))
            .color(c.muted)]
        .spacing(8)
        .width(Length::Fill);
        for (_, instance) in entries {
            let name = instance_label(app, network, &instance.name, &instance.url);
            let connected_now =
                transport_url.as_deref() == Some(instance.url.trim_end_matches('/'));
            let title = if connected_now {
                format!("{name}{}", t.get("· connected now"))
            } else {
                name
            };
            let button = button(
                column![
                    text(title)
                        .size(15)
                        .font(ui_font(Weight::Medium))
                        .color(if connected_now { c.ink } else { c.text }),
                    text(&instance.url)
                        .size(11)
                        .color(if connected_now {
                            mix(c.ink, mix(c.surface, c.accent, 0.74), 0.35)
                        } else {
                            c.muted
                        })
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                ]
                .spacing(3)
                .width(Length::Fill),
            )
            .width(Length::Fill)
            .padding([10, 12])
            .on_press(Ui::Instance(network, instance.url.clone()))
            .style(move |_, status| {
                let (fill, border, ink) = if connected_now {
                    (mix(c.surface, c.accent, 0.74), c.accent, c.ink)
                } else if status == button::Status::Hovered {
                    (c.bg_hover, c.accent, c.text)
                } else {
                    (c.bg, c.border, c.text)
                };
                button::Style {
                    background: Some(Background::Color(fill)),
                    text_color: ink,
                    border: Border {
                        color: border,
                        width: 1.0,
                        radius: c.radius(12.0).into(),
                    },
                    shadow: Shadow::default(),
                }
            });
            section = section.push(button);
        }
        list = list.push(section);
    }
    let add = button(
        container(
            text(t.get("Add your server"))
                .size(13)
                .font(ui_font(Weight::Medium)),
        )
        .width(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill),
    )
    .on_press(Ui::OpenDialog(Dialog::AddServer))
    .height(40)
    .padding([8, 12])
    .width(Length::Fill)
    .style(button_style(c, ButtonKind::Plain));
    let card_width = (app.window_width - 32.0).clamp(320.0, 560.0);
    container(
        container(
            column![header, clean_scrollable(list).height(Length::Shrink), add,]
                .spacing(14)
                .width(Length::Fill),
        )
        .width(card_width)
        .max_height((app.window_height - 32.0).clamp(300.0, 720.0))
        .padding(20)
        .style(bordered_box(c, c.surface, c.border, 18.0)),
    )
    .padding(16)
    .center_x(Length::Fill)
    .center_y(Length::Fill)
    .into()
}

fn desktop(app: &App) -> Element<'_, Ui> {
    let mut page = row![rail(app), sidebar(app), chat(app)]
        .width(Length::Fill)
        .height(Length::Fill);
    let roster_visible = app.show_roster
        && app.panel == Panel::Chat
        && app.server.is_some()
        && app
            .active
            .as_ref()
            .is_some_and(|(id, _)| conversation_kind(app, *id) == "channel")
        && !app.call.as_ref().is_some_and(|call| {
            call.phase == CallPhase::Active && !call.direct && call.room == app.room().unwrap_or(-1)
        });
    if roster_visible {
        page = page.push(roster(app));
    }
    page.into()
}

fn return_to_call_layer(app: &App) -> Option<Element<'_, Ui>> {
    let call = app.call.as_ref()?;
    if call.phase != CallPhase::Active {
        return None;
    }
    let call_visible = app.room() == Some(call.room);
    if call_visible && app.dialogs.is_empty() {
        return None;
    }
    let c = Colors::from(app);
    let button = button(
        container(icon(svg_bytes!("phone"), 22, c.ink))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(52)
    .height(52)
    .padding(0)
    .on_press(Ui::ReturnToCall)
    .style(move |_, status| button::Style {
        background: Some(Background::Color(if status == button::Status::Hovered {
            c.accent_hover
        } else {
            mix(c.surface, c.accent, 0.74)
        })),
        text_color: c.ink,
        border: Border {
            color: c.border,
            width: 1.0,
            radius: c.radius(12.0).into(),
        },
        shadow: Shadow::default(),
    });
    Some(
        container(hint(
            button,
            app.language.get("Return to call"),
            HintPosition::Left,
        ))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::End)
        .align_y(Alignment::End)
        .padding(iced::Padding {
            top: 0.0,
            right: 16.0,
            bottom: 76.0,
            left: 0.0,
        })
        .into(),
    )
}

fn history_notice_layer(app: &App) -> Option<Element<'_, Ui>> {
    let started = app.history_reset_at?;
    if started.elapsed() >= std::time::Duration::from_secs(3) {
        return None;
    }
    let c = Colors::from(app);
    let t = app.language;
    let width = (app.window_width - 24.0).clamp(240.0, 460.0);
    let notice = container(
        column![
            text(t.get("History cleared"))
                .size(15)
                .font(ui_font(Weight::Medium)),
            text(t.get("Messages older than the retention period were removed from the server."))
                .size(12)
                .color(c.text)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
        ]
        .spacing(4)
        .width(Length::Fill),
    )
    .width(width)
    .padding([13, 15])
    .style(move |_| container::Style {
        background: Some(c.surface.into()),
        border: Border {
            color: c.accent,
            width: 1.0,
            radius: c.radius(7.0).into(),
        },
        ..Default::default()
    });
    Some(
        container(notice)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::End)
            .padding(iced::Padding {
                top: 0.0,
                right: 0.0,
                bottom: 86.0,
                left: 0.0,
            })
            .into(),
    )
}

fn settings_layers(app: &App) -> Vec<Element<'_, Ui>> {
    if app.panel != Panel::Settings {
        return Vec::new();
    }
    let shade: Element<'_, Ui> = mouse_area(
        container(Space::new(Length::Fill, Length::Fill)).style(|_| container::Style {
            background: Some(Color::from_rgba(6.0 / 255.0, 5.0 / 255.0, 5.0 / 255.0, 0.60).into()),
            ..Default::default()
        }),
    )
    .on_press(Ui::Panel(Panel::Chat))
    .into();
    let drawer: Element<'_, Ui> = container(settings(app))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::End)
        .into();
    vec![shade, drawer]
}

fn profile_field_title<'a>(app: &App, key: &'static str) -> iced::widget::Text<'a> {
    let c = Colors::from(app);
    text(app.language.get(key).to_uppercase())
        .size(10)
        .font(ui_font(Weight::Medium))
        .color(c.muted)
        .line_height(1.5)
}

fn profile_field_block<'a>(
    app: &App,
    key: &'static str,
    value: Element<'a, Ui>,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    column![
        container(profile_field_title(app, key))
            .padding(iced::Padding::default().top(6).bottom(4))
            .width(Length::Fill),
        container(value).style(move |_| container::Style {
            text_color: Some(c.text),
            ..Default::default()
        }),
    ]
    .spacing(2)
    .width(Length::Fill)
    .into()
}

fn profile_popover<'a>(app: &'a App, profile: &'a belka_protocol::Profile) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let mine = app.mine() == Some(profile.id);
    let has_artist_link =
        profile.badge_url.starts_with("https://") || profile.badge_url.starts_with("http://");

    let avatar_box = ring_box(
        c,
        48.0,
        12.0,
        c.border,
        c.bg_hover,
        emoji_text(avatar_for(&profile.avatar_emoji, "👤")).size(24),
    );
    let display = if profile.display_name.is_empty() {
        profile.username.clone()
    } else {
        profile.display_name.clone()
    };
    let header = row![
        avatar_box,
        column![
            container(
                heading(display)
                    .size(17)
                    .wrapping(iced::widget::text::Wrapping::None)
            )
            .width(Length::Fill)
            .clip(true),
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
    if let Some(badges) = profile_badge_pills(app, profile.badge.as_deref(), profile.is_admin) {
        content = content.push(badges);
    }
    content = content.push(profile_field_block(
        app,
        "About me",
        text(if profile.bio.trim().is_empty() {
            t.get("Nothing yet")
        } else {
            profile.bio.as_str()
        })
        .size(13)
        .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
        .into(),
    ));
    if let Some(role) = &profile.role {
        let role_text = text(role.name.as_str()).size(13);
        let role_text = match role.color.as_deref().and_then(hex_color) {
            Some(color) => role_text.color(color),
            None => role_text,
        };
        content = content.push(profile_field_block(
            app,
            "Role on the server",
            role_text.into(),
        ));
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
    content = content.push(profile_field_block(
        app,
        "Shared servers",
        text(shared)
            .size(13)
            .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
            .into(),
    ));
    let registered = format_date(profile.created_at);
    if !registered.is_empty() {
        content = content.push(profile_field_block(
            app,
            "Registration date",
            text(registered.clone()).size(13).into(),
        ));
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
            text(t.get("Administration"))
                .size(15)
                .font(ui_font(Weight::Bold)),
        );
        let pending = app.profile_action_pending;
        for (kind, remove_key) in [
            ("artist", "Remove artist badge"),
            ("sponsor", "Remove sponsor badge"),
            ("tester", "Remove tester badge"),
        ] {
            if kinds.contains(&kind) {
                admin = admin.push(
                    button(centered_label(t.get(remove_key), 15))
                        .height(40)
                        .padding([9, 15])
                        .on_press_maybe((!pending).then(|| {
                            Ui::Confirm(Action::RemoveBadge(
                                profile.id,
                                kind.into(),
                                profile.username.clone(),
                            ))
                        }))
                        .style(ui_button_style(c, ButtonKind::Danger))
                        .width(Length::Fill),
                );
            }
        }
        if !kinds.contains(&"tester") {
            admin = admin.push(
                button(centered_label(t.get("Grant tester badge"), 15))
                    .height(40)
                    .padding([9, 15])
                    .on_press_maybe(
                        (!pending)
                            .then(|| Ui::Run(Action::GrantBadge(profile.id, "tester".into()))),
                    )
                    .style(ui_button_style(c, ButtonKind::Plain))
                    .width(Length::Fill),
            );
        }
        if !profile.is_admin && !mine {
            admin = admin.push(
                button(centered_label(t.get("Make administrator"), 15))
                    .height(40)
                    .padding([9, 15])
                    .on_press_maybe((!pending).then(|| {
                        Ui::OpenDialog(Dialog::Prompt(PromptState {
                            action: PromptAction::MakeAdmin {
                                user_id: profile.id,
                                username: profile.username.clone(),
                            },
                            value: String::new(),
                        }))
                    }))
                    .style(ui_button_style(c, ButtonKind::Danger))
                    .width(Length::Fill),
            );
            admin = admin.push(
                button(centered_label(t.get("Delete account"), 15))
                    .height(40)
                    .padding([9, 15])
                    .on_press_maybe((!pending).then(|| {
                        Ui::OpenDialog(Dialog::Prompt(PromptState {
                            action: PromptAction::DeleteUser {
                                user_id: profile.id,
                                username: profile.username.clone(),
                            },
                            value: String::new(),
                        }))
                    }))
                    .style(ui_button_style(c, ButtonKind::Danger))
                    .width(Length::Fill),
            );
        }
        content = content.push(
            column![
                border_px(c, false),
                container(admin).padding(iced::Padding::default().top(12)),
            ]
            .spacing(0)
            .width(Length::Fill),
        );
    }
    if mine {
        content = content.push(
            button(centered_label(t.get("Delete my account"), 15))
                .height(40)
                .padding([9, 15])
                .on_press(Ui::OpenDialog(Dialog::Prompt(PromptState {
                    action: PromptAction::SelfDeletePassword,
                    value: String::new(),
                })))
                .style(ui_button_style(c, ButtonKind::Danger))
                .width(Length::Fill),
        );
    }

    let max_height = (app.window_height - 24.0).max(180.0).min(900.0);
    let card_width = (app.window_width - 24.0).clamp(220.0, 340.0);
    let mut estimated_height: f32 = 68.0;
    if profile_badge_pills(app, profile.badge.as_deref(), profile.is_admin).is_some() {
        estimated_height += 40.0;
    }
    estimated_height += 148.0; // bio field
    if profile.role.is_some() {
        estimated_height += 50.0;
    }
    estimated_height += 50.0; // shared
    if !registered.is_empty() {
        estimated_height += 50.0;
    }
    if has_artist_link {
        estimated_height += 46.0;
    }
    if !mine {
        estimated_height += 46.0;
    }
    if profile.viewer_is_admin {
        estimated_height += 60.0 + 47.0 * 2.0;
    }
    if mine {
        estimated_height += 46.0;
    }
    let estimated_height = estimated_height.clamp(120.0, max_height);
    let card = container(clean_scrollable(content))
        .width(card_width)
        .max_height(max_height)
        .padding(16)
        .style(move |_| container::Style {
            background: Some(c.bg_darker.into()),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: c.radius(18.0).into(),
            },
            ..Default::default()
        });
    profile_layer(app, card.into(), estimated_height)
}

fn profile_layer<'a>(
    app: &'a App,
    card: Element<'a, Ui>,
    estimated_height: f32,
) -> Element<'a, Ui> {
    let width = (app.window_width - 24.0).clamp(220.0, 340.0);
    let max_height = (app.window_height - 24.0).max(180.0);
    let estimated_height = estimated_height.min(max_height);
    let (anchor_x, anchor_y) = app.profile_anchor_pos;
    let left = (anchor_x - 16.0).clamp(12.0, (app.window_width - width - 12.0).max(12.0));
    let mut top = anchor_y + 8.0;
    if top + estimated_height > app.window_height - 12.0 {
        top = (anchor_y - estimated_height - 8.0).max(12.0);
    }
    top = top.clamp(
        34.0,
        (app.window_height - estimated_height - 12.0).max(34.0),
    );
    container(card)
        .padding(iced::Padding {
            top,
            right: 0.0,
            bottom: 0.0,
            left,
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Start)
        .align_y(Alignment::Start)
        .into()
}

fn profile_loading_popover<'a>(app: &'a App) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let width = (app.window_width - 24.0).clamp(220.0, 340.0);
    let card = container(text(app.language.get("Loading…")).size(13).color(c.muted))
        .width(width)
        .padding(16)
        .style(move |_| container::Style {
            background: Some(c.bg_darker.into()),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: c.radius(18.0).into(),
            },
            ..Default::default()
        });
    profile_layer(app, card.into(), 52.0)
}

fn rail_icon<'a>(
    app: &'a App,
    bytes: &'static [u8],
    _label: &'static str,
    event: Ui,
    selected: bool,
    glyph: u16,
    home_accent: bool,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let ink = if selected {
        c.ink
    } else if home_accent {
        c.accent
    } else {
        c.text
    };
    let fill = if selected {
        mix(c.surface, c.accent, 0.74)
    } else {
        c.surface
    };
    let button = button(
        container(
            container(icon(bytes, glyph, ink))
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(fill.into()),
            border: Border {
                radius: c.radius(11.0).into(),
                ..Default::default()
            },
            ..Default::default()
        }),
    )
    .width(42)
    .height(42)
    .padding(1)
    .on_press(event)
    .style(server_icon_style(c, selected));
    button.into()
}

fn rail_text<'a>(
    app: &'a App,
    glyph: &'static str,
    _label: &'static str,
    event: Ui,
    selected: bool,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let fill = if selected {
        mix(c.surface, c.accent, 0.74)
    } else {
        c.surface
    };
    let button = button(
        container(
            container(
                text(glyph)
                    .size(19)
                    .color(if selected { c.ink } else { c.text }),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(fill.into()),
            border: Border {
                radius: c.radius(11.0).into(),
                ..Default::default()
            },
            ..Default::default()
        }),
    )
    .width(42)
    .height(42)
    .padding(1)
    .on_press(event)
    .style(server_icon_style(c, selected));
    button.into()
}

fn server_icon_style(
    c: Colors,
    selected: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let base = if selected {
            mix(c.surface, c.accent, 0.74)
        } else {
            c.surface
        };
        let ring = if status == button::Status::Hovered && !selected {
            c.accent
        } else {
            c.border
        };
        button::Style {
            background: Some(Background::Color(ring)),
            text_color: if selected { c.ink } else { c.text },
            border: Border {
                width: 0.0,
                radius: c.radius(12.0).into(),
                ..Default::default()
            },
            shadow: Shadow::default(),
        }
    }
}

fn account_hover_bg(c: Colors) -> Color {
    mix(c.bg_hover, c.accent, 0.14)
}

fn account_hover_border(c: Colors) -> Color {
    mix(c.border, c.accent, 0.30)
}

fn link_button<'a>(app: &'a App, label: String, event: Ui) -> button::Button<'a, Ui> {
    let c = Colors::from(app);
    button(
        container(text(label).size(12))
            .height(Length::Fill)
            .align_y(Alignment::Center),
    )
    .height(26)
    .padding([2, 5])
    .on_press(event)
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: hovered.then(|| Background::Color(account_hover_bg(c))),
                text_color: if hovered { c.text } else { c.muted },
                border: Border {
                    color: if hovered {
                        account_hover_border(c)
                    } else {
                        Color::TRANSPARENT
                    },
                    width: 1.0,
                    radius: c.radius.into(),
                },
                shadow: Shadow::default(),
            }
        })
}

fn account_icon_button<'a>(
    app: &'a App,
    bytes: &'static [u8],
    label: &'static str,
    event: Ui,
    danger_state: bool,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let ink = if danger_state { c.danger } else { c.muted };
    let button = button(
        container(icon(bytes, 18, ink))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(30)
    .height(30)
    .padding(0)
    .on_press(event)
    .style(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (fill, border_color) = if hovered {
            (
                Some(Background::Color(account_hover_bg(c))),
                account_hover_border(c),
            )
        } else if danger_state {
            (Some(Background::Color(c.bg_hover)), Color::TRANSPARENT)
        } else {
            (None, Color::TRANSPARENT)
        };
        button::Style {
            background: fill,
            text_color: if danger_state { c.danger } else { c.muted },
            border: Border {
                color: border_color,
                width: 1.0,
                radius: c.radius.into(),
            },
            shadow: Shadow::default(),
        }
    });
    hint(
        button,
        app.language.get(label),
        HintPosition::Bottom,
    )
    .into()
}

fn rail(app: &App) -> Element<'_, Ui> {
    let c = Colors::from(app);
    let mut rail = column![rail_icon(
        app,
        svg_bytes!("icon-belka"),
        "Groups and friends",
        Ui::Home,
        app.server.is_none(),
        28,
        true,
    )]
    .spacing(8)
    .align_x(Alignment::Center)
    .width(Length::Fill);
    if !app.lists.servers.is_empty() {
        let mut servers = column![border_px(c, false)].spacing(8);
        for server in &app.lists.servers {
            let letter: String = server
                .name
                .chars()
                .take(2)
                .flat_map(char::to_uppercase)
                .collect();
            let selected = app.server == Some(server.id);
            let button = button(
                container(
                    text(letter)
                        .size(15)
                        .font(ui_font(Weight::Medium))
                        .color(if selected { c.ink } else { c.text }),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill),
            )
            .width(42)
            .height(42)
            .padding(0)
            .on_press(Ui::Server(server.id))
            .style(server_icon_style(c, selected));
            servers = servers.push(mouse_area(button).on_right_press(Ui::OpenDialog(
                Dialog::LeaveServer {
                    server: server.id,
                    name: server.name.clone(),
                },
            )));
        }
        servers = servers.push(border_px(c, false));
        rail = rail.push(
            container(servers.align_x(Alignment::Center).width(Length::Fill))
                .padding(iced::Padding {
                    top: 8.0,
                    right: 0.0,
                    bottom: 8.0,
                    left: 0.0,
                })
                .width(Length::Fill),
        );
    }
    rail = rail
        .push(rail_text(
            app,
            "+",
            "Create server",
            Ui::OpenDialog(Dialog::Prompt(PromptState {
                action: PromptAction::CreateServer,
                value: String::new(),
            })),
            false,
        ))
        .push(rail_icon(
            app,
            svg_bytes!("donate_hand"),
            "Support Belka",
            Ui::OpenDialog(Dialog::Donation),
            false,
            23,
            false,
        ))
        .push(rail_icon(
            app,
            svg_bytes!("hammer"),
            "Belka Workshop",
            Ui::OpenDialog(Dialog::Workshop),
            false,
            23,
            false,
        ))
        .push(rail_text(
            app,
            "↪",
            "Join by invitation",
            Ui::OpenDialog(Dialog::Prompt(PromptState {
                action: PromptAction::JoinInvite,
                value: String::new(),
            })),
            false,
        ));
    container(
        row![
            container(clean_scrollable(rail).width(Length::Fill))
                .width(62)
                .height(Length::Fill)
                .padding(iced::Padding {
                    top: 12.0,
                    right: 6.0,
                    bottom: 12.0,
                    left: 6.0,
                })
                .style(flat(c, c.bg)),
            border_px(c, true),
        ]
        .height(Length::Fill),
    )
    .height(Length::Fill)
    .into()
}

fn list_item_style(c: Colors, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered) && !active;
        button::Style {
            background: Some(Background::Color(if active || hovered {
                c.bg_hover
            } else {
                Color::TRANSPARENT
            })),
            text_color: if active || hovered { c.text } else { c.muted },
            border: Border {
                color: if active {
                    mix(c.border, c.accent, 0.45)
                } else if hovered {
                    c.border
                } else {
                    Color::TRANSPARENT
                },
                width: 1.0,
                radius: c.radius(14.0).into(),
            },
            shadow: Shadow::default(),
        }
    }
}

fn list_avatar<'a>(app: &App, value: &'a str) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let label: Element<'a, Ui> = if value == "#" || value == "@" {
        text(value).size(12).color(c.text).into()
    } else {
        emoji_text(value).size(14).into()
    };
    ring_box(c, 30.0, 12.0, c.border, c.bg, label)
}

fn action_square<'a>(
    app: &App,
    glyph: &'static str,
    label: &'static str,
    event: Ui,
    accept: bool,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let (base_bg, ink) = if accept {
        (mix(c.surface, c.accent, 0.74), c.ink)
    } else {
        (c.surface, c.text)
    };
    let ring_color = mix(base_bg, Color::WHITE, 0.07);
    let glyph: Element<'a, Ui> = container(text(glyph).size(15).line_height(1.0).color(ink))
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .padding(iced::Padding {
            top: 0.0,
            right: 0.0,
            bottom: 2.0,
            left: 0.0,
        })
        .into();
    let inner = ring_box(c, 25.0, 12.5, Color::TRANSPARENT, base_bg, glyph);
    let button = button(inner)
        .width(27)
        .height(27)
        .padding(1)
        .on_press(event)
        .style(move |_, status| button::Style {
            background: Some(Background::Color(match status {
                button::Status::Hovered if accept => c.accent,
                button::Status::Hovered => c.bg_hover,
                _ => ring_color,
            })),
            text_color: ink,
            border: Border {
                width: 0.0,
                radius: c.radius(13.5).into(),
                ..Default::default()
            },
            shadow: Shadow::default(),
        });
    hint(
        button,
        app.language.get(label),
        HintPosition::Right,
    )
    .into()
}

fn sidebar_action_secondary<'a>(
    app: &'a App,
    label: String,
    event: Option<Ui>,
    compact: bool,
) -> button::Button<'a, Ui> {
    let c = Colors::from(app);
    button(
        container(
            text(label)
                .size(if compact { 12 } else { 15 })
                .font(ui_font(Weight::Medium)),
        )
        .center_x(Length::Fill)
        .center_y(Length::Fill),
    )
    .height(if compact { 37 } else { 40 })
    .padding(if compact { [8, 8] } else { [8, 12] })
    .on_press_maybe(event)
    .style(button_style(c, ButtonKind::Plain))
}

fn section_block<'a>(app: &App, key: &'static str) -> Element<'a, Ui> {
    container(section_title(app, key))
        .padding(iced::Padding {
            top: 17.0,
            right: 9.0,
            bottom: 7.0,
            left: 9.0,
        })
        .width(Length::Fill)
        .into()
}

fn sidebar(app: &App) -> Element<'_, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let active_server = app
        .lists
        .servers
        .iter()
        .find(|server| app.server == Some(server.id));
    let brand_text = active_server.map_or_else(|| "Belka".to_owned(), |server| server.name.clone());
    let mut content = column![container(
        text(brand_text)
            .size(18)
            .font(ui_font(Weight::Medium))
            .color(rgb(0xf4f3ff))
    )
    .padding(iced::Padding {
        top: 5.0,
        right: 8.0,
        bottom: 17.0,
        left: 8.0,
    })
    .width(Length::Fill),]
    .spacing(0)
    .width(Length::Fill);

    if let Some(server) = active_server {
        let current_voice = app
            .call
            .as_ref()
            .filter(|call| call.phase == CallPhase::Active && !call.direct)
            .map(|call| call.room);
        let mut head = row![section_title(app, "Channels")].align_y(Alignment::Center);
        if server.permissions.manage_channels {
            let plus = mini_button(
                app,
                "+".to_owned(),
                Some(Ui::OpenDialog(Dialog::Prompt(PromptState {
                    action: PromptAction::NewChannel { server: server.id },
                    value: String::new(),
                }))),
                false,
            );
            head = head.push(horizontal_space()).push(hint(
                plus,
                t.get("Create text channel"),
                HintPosition::Top,
            ));
        }
        content = content.push(
            container(head)
                .padding(iced::Padding {
                    top: 17.0,
                    right: 9.0,
                    bottom: 7.0,
                    left: 9.0,
                })
                .width(Length::Fill),
        );
        let mut channel_list = column![].spacing(2).width(Length::Fill);
        if app.channels.is_empty() {
            channel_list = channel_list.push(
                container(text(t.get("No channels yet")).size(12).color(c.muted))
                    .padding([8, 9])
                    .width(Length::Fill),
            );
        }
        let can_delete = server.owner_id == app.mine().unwrap_or_default()
            || server.permissions.manage_server
            || server.permissions.manage_channels;
        let capacity = app.rtc_config.voice_capacity.unwrap_or(8);
        for channel in &app.channels {
            let voice = channel.kind == "voice";
            let current = if voice {
                current_voice == Some(channel.id)
            } else {
                app.room() == Some(channel.id)
            };
            let icon_glyph = if voice {
                if current {
                    "🔊"
                } else {
                    "🔈"
                }
            } else {
                "#"
            };
            let event = if voice {
                Ui::StartCall(channel.id, channel.name.clone(), false)
            } else {
                Ui::Select(channel.id, format!("# {}", channel.name))
            };
            let mut row = row![
                container(
                    text(icon_glyph)
                        .size(13)
                        .color(if current { c.text } else { c.muted })
                )
                .width(18)
                .align_x(Alignment::Center),
                container(
                    text(channel.name.as_str())
                        .size(14)
                        .color(if current { c.text } else { c.muted })
                        .wrapping(iced::widget::text::Wrapping::None),
                )
                .width(Length::Fill)
                .clip(true),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill);
            if voice {
                row = row.push(
                    text(format!("{}/{}", channel.voice_members.len(), capacity))
                        .size(11)
                        .color(c.muted),
                );
            }
            // Website `.channel.active`: rounded 12px pill, 7% white blended
            // over the sidebar background, with the regular border token.
            let sidebar_bg = mix(c.bg, c.surface, 0.88);
            let active_bg = mix(sidebar_bg, Color::WHITE, 0.07);
            let channel_button = button(row)
                .padding([7, 10])
                .width(Length::Fill)
                .on_press(event)
                .style(move |_, status| {
                    let (fill, border, ink) = if current {
                        (active_bg, c.border, c.text)
                    } else if status == button::Status::Hovered {
                        (c.bg_hover, Color::TRANSPARENT, c.text)
                    } else {
                        (Color::TRANSPARENT, Color::TRANSPARENT, c.muted)
                    };
                    button::Style {
                        background: Some(Background::Color(fill)),
                        text_color: ink,
                        border: Border {
                            color: border,
                            width: 1.0,
                            radius: c.radius(12.0).into(),
                        },
                        shadow: Shadow::default(),
                    }
                });
            let mut entry =
                column![
                    mouse_area(channel_button).on_right_press(Ui::ChannelContext {
                        server: server.id,
                        channel: channel.id,
                        name: channel.name.clone(),
                        voice,
                        can_delete,
                    })
                ]
                .spacing(0)
                .width(Length::Fill);
            if voice {
                for member in &channel.voice_members {
                    let speaking = member.speaking;
                    let avatar_box =
                        container(emoji_text(avatar_for(&member.avatar_emoji, "👤")).size(12))
                            .width(24)
                            .height(24)
                            .align_x(Alignment::Center)
                            .align_y(Alignment::Center)
                            .style(move |_| container::Style {
                                background: Some(c.bg_hover.into()),
                                border: Border {
                                    color: if speaking {
                                        c.accent
                                    } else {
                                        Color::TRANSPARENT
                                    },
                                    width: 2.0,
                                    radius: c.radius(12.0).into(),
                                },
                                ..Default::default()
                            });
                    let name = if member.display_name.is_empty() {
                        member.username.clone()
                    } else {
                        member.display_name.clone()
                    };
                    let profile = button(
                        text(name)
                            .size(12)
                            .color(c.text)
                            .wrapping(iced::widget::text::Wrapping::None),
                    )
                    .padding(0)
                    .style(move |_, status| button::Style {
                        background: None,
                        text_color: if status == button::Status::Hovered {
                            c.accent
                        } else {
                            c.text
                        },
                        border: Border::default(),
                        shadow: Shadow::default(),
                        ..button::Style::default()
                    })
                    .on_press(Ui::Profile(member.user_id, ProfileAnchor::Sidebar));
                    let local_muted = app
                        .call
                        .as_ref()
                        .filter(|call| call.room == channel.id)
                        .is_some_and(|call| call.playback.is_muted(member.user_id));
                    let mut person = row![
                        avatar_box,
                        container(profile).width(Length::Fill).clip(true)
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .width(Length::Fill);
                    if member.deafened || member.self_muted || member.admin_muted || local_muted {
                        let (bytes, tint) = if member.deafened {
                            (svg_bytes!("headphones_off"), rgb(0xff9aa7))
                        } else {
                            (
                                svg_bytes!("mic_off"),
                                if member.admin_muted {
                                    c.danger
                                } else {
                                    rgb(0xff9aa7)
                                },
                            )
                        };
                        person = person.push(icon(bytes, 15, tint));
                    }
                    if member.user_id != app.mine().unwrap_or(0) && server.permissions.kick {
                        person = person.push(mini_button(
                            app,
                            t.get(if member.admin_muted { "Unmute" } else { "Mute" })
                                .to_owned(),
                            Some(Ui::Run(Action::VoiceMute(
                                channel.id,
                                member.user_id,
                                !member.admin_muted,
                            ))),
                            false,
                        ));
                    }
                    let person: Element<'_, Ui> = container(person)
                        .padding(iced::Padding {
                            top: 3.0,
                            right: 4.0,
                            bottom: 3.0,
                            left: 20.0,
                        })
                        .width(Length::Fill)
                        .into();
                    if current_voice == Some(channel.id)
                        && member.user_id != app.mine().unwrap_or(0)
                    {
                        entry = entry.push(mouse_area(person).on_right_press(Ui::OpenDialog(
                            Dialog::ParticipantMenu(member.user_id),
                        )));
                    } else {
                        entry = entry.push(person);
                    }
                }
            }
            channel_list = channel_list.push(entry);
        }
        content = content.push(
            container(channel_list)
                .padding(iced::Padding {
                    top: 6.0,
                    right: 2.0,
                    bottom: 10.0,
                    left: 2.0,
                })
                .width(Length::Fill),
        );
        let summary = container(
            text(
                format!(
                    "{} · {} / 64",
                    t.role_label(&server.role),
                    server.member_count.max(0)
                )
                .to_uppercase(),
            )
            .size(10)
            .font(ui_font(Weight::ExtraBold))
            .color(c.muted),
        )
        .padding(iced::Padding {
            top: 10.0,
            right: 9.0,
            bottom: 7.0,
            left: 9.0,
        })
        .width(Length::Fill);
        content = content.push(summary);
        let mut actions = column![].spacing(0).width(Length::Fill);
        actions = actions.push(
            container(sidebar_action_secondary(
                app,
                t.get("Members").to_owned(),
                Some(Ui::OpenDialog(Dialog::ServerConsole(ConsoleTab::Members))),
                false,
            ))
            .width(Length::Fill)
            .padding(iced::Padding::default().bottom(6)),
        );
        let can_manage = server.owner_id == app.mine().unwrap_or_default()
            || server.permissions.manage_server
            || server.permissions.manage_roles
            || server.permissions.manage_channels
            || server.permissions.kick
            || server.permissions.ban;
        if can_manage {
            actions = actions.push(
                container(sidebar_action_secondary(
                    app,
                    t.get("Server settings").to_owned(),
                    Some(Ui::OpenDialog(Dialog::ServerConsole(
                        if server.permissions.manage_server {
                            ConsoleTab::Overview
                        } else {
                            ConsoleTab::Roles
                        },
                    ))),
                    false,
                ))
                .width(Length::Fill)
                .padding(iced::Padding::default().bottom(6)),
            );
        }
        if server.permissions.invite {
            actions = actions.push(
                container(sidebar_action_secondary(
                    app,
                    t.get("Create invite").to_owned(),
                    Some(Ui::Run(Action::CreateInvite(server.id))),
                    false,
                ))
                .width(Length::Fill)
                .padding(iced::Padding::default().bottom(6)),
            );
            actions = actions.push(
                container(sidebar_action_secondary(
                    app,
                    t.get("Invite friend").to_owned(),
                    Some(Ui::OpenDialog(Dialog::InviteFriend { server: server.id })),
                    false,
                ))
                .width(Length::Fill)
                .padding(iced::Padding::default().bottom(6)),
            );
        }
        content = content.push(actions);
    } else {
        // Home actions row (.sidebar-actions)
        let new_group = sidebar_action_secondary(
            app,
            format!("+ {}", t.get("Group")),
            Some(Ui::OpenDialog(Dialog::Prompt(PromptState {
                action: PromptAction::CreateRoom,
                value: String::new(),
            }))),
            true,
        );
        let new_dm = sidebar_action_secondary(
            app,
            format!("+ {}", t.get("DM")),
            Some(Ui::OpenDialog(Dialog::Prompt(PromptState {
                action: PromptAction::Dm,
                value: String::new(),
            }))),
            true,
        );
        content = content.push(
            container(row![new_group, new_dm].spacing(8).width(Length::Fill))
                .padding(iced::Padding {
                    top: 2.0,
                    right: 0.0,
                    bottom: 13.0,
                    left: 0.0,
                })
                .width(Length::Fill),
        );
        content = content.push(
            container(
                button(
                    container(
                        text(t.get("All Belka servers"))
                            .size(13)
                            .font(ui_font(Weight::Medium)),
                    )
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
                )
                .height(40)
                .padding([8, 12])
                .width(Length::Fill)
                .on_press(Ui::OpenDialog(Dialog::PublicServers))
                .style(button_style(c, ButtonKind::Plain)),
            )
            .padding(iced::Padding {
                top: 0.0,
                right: 0.0,
                bottom: 12.0,
                left: 0.0,
            })
            .width(Length::Fill),
        );
        // Groups / conversations
        content = content.push(section_block(app, "Groups"));
        let mut groups = column![].spacing(0).width(Length::Fill);
        if app.conversations.is_empty() {
            groups = groups.push(
                container(
                    text(t.get("No conversations yet"))
                        .size(12)
                        .color(rgb(0x7d8091)),
                )
                .padding(12)
                .width(Length::Fill),
            );
        }
        for conversation in &app.conversations {
            let raw_name = conversation.name.clone().unwrap_or_default();
            let name = if raw_name.is_empty() {
                t.get("Untitled").to_owned()
            } else {
                raw_name
            };
            let selected = app.room() == Some(conversation.id);
            let icon = if conversation.kind == "group" {
                "#"
            } else {
                "@"
            };
            let mut row_content = row![
                list_avatar(app, icon),
                container(
                    text(name.clone())
                        .size(13)
                        .color(if selected { c.text } else { c.muted })
                        .wrapping(iced::widget::text::Wrapping::None),
                )
                .width(Length::Fill)
                .clip(true),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill);
            if conversation.unread > 0 {
                row_content = row_content.push(unread_pill(app, conversation.unread));
            }
            let open = button(row_content)
                .height(43)
                .padding([6, 9])
                .width(Length::Fill)
                .on_press(Ui::Select(conversation.id, name.clone()))
                .style(list_item_style(c, selected));
            groups = groups.push(
                container(mouse_area(open).on_right_press(Ui::OpenDialog(
                    Dialog::DeleteConversationConfirm {
                        conversation: conversation.id,
                        label: name,
                        group: conversation.kind == "group",
                    },
                )))
                .padding(iced::Padding {
                    top: 2.0,
                    right: 2.0,
                    bottom: 2.0,
                    left: 2.0,
                })
                .width(Length::Fill),
            );
        }
        content = content.push(groups);
        // Friends
        content = content.push(section_block(app, "Friends"));
        let mut friends = column![].spacing(0).width(Length::Fill);
        if app.lists.friends.is_empty() {
            friends = friends.push(
                container(text(t.get("No friends yet")).size(12).color(rgb(0x7d8091)))
                    .padding(8)
                    .width(Length::Fill),
            );
        }
        for friend in &app.lists.friends {
            let presence = presence_status(app, friend.id, friend.online, &friend.presence_status);
            let friend_name = if friend.display_name.is_empty() {
                friend.username.clone()
            } else {
                friend.display_name.clone()
            };
            let label_button = button(
                text(friend_name)
                    .size(13)
                    .color(c.muted)
                    .wrapping(iced::widget::text::Wrapping::None),
            )
            .padding(0)
            .style(move |_, status| button::Style {
                background: None,
                text_color: if status == button::Status::Hovered {
                    c.text
                } else {
                    c.muted
                },
                border: Border::default(),
                shadow: Shadow::default(),
                ..button::Style::default()
            })
            .on_press(Ui::Profile(friend.id, ProfileAnchor::Sidebar));
            let row_content = row![
                list_avatar(app, avatar(&friend.avatar_emoji)),
                container(label_button)
                    .width(Length::Fill)
                    .clip(true)
                    .align_x(Alignment::Start),
                dot(app, presence),
                action_square(
                    app,
                    "×",
                    "Remove friend",
                    Ui::Run(Action::RemoveFriend(friend.id)),
                    false,
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill);
            let row_area = mouse_area(
                container(row_content)
                    .height(43)
                    .padding([6, 9])
                    .width(Length::Fill)
                    .style(bordered_box(
                        c,
                        Color::TRANSPARENT,
                        Color::TRANSPARENT,
                        14.0,
                    )),
            )
            .on_press(Ui::Run(Action::Dm(friend.username.clone())));
            friends = friends.push(
                container(row_area)
                    .padding(iced::Padding {
                        top: 2.0,
                        right: 2.0,
                        bottom: 2.0,
                        left: 2.0,
                    })
                    .width(Length::Fill),
            );
        }
        content = content.push(friends);
        // Friend requests
        content = content.push(section_block(app, "Friend requests"));
        let mut requests = column![].spacing(0).width(Length::Fill);
        if app.lists.requests.is_empty() {
            requests = requests.push(
                container(
                    text(t.get("No incoming requests"))
                        .size(12)
                        .color(rgb(0x7d8091)),
                )
                .padding(8)
                .width(Length::Fill),
            );
        }
        for request in &app.lists.requests {
            let display = if request.display_name.is_empty() {
                request.username.clone()
            } else {
                request.display_name.clone()
            };
            let row_content = row![
                list_avatar(app, avatar(&request.avatar_emoji)),
                container(
                    button(
                        text(display)
                            .size(13)
                            .color(c.muted)
                            .wrapping(iced::widget::text::Wrapping::None),
                    )
                    .padding(0)
                    .on_press(Ui::Profile(request.from_user, ProfileAnchor::Sidebar))
                    .style(move |_, status| button::Style {
                        background: None,
                        text_color: if status == button::Status::Hovered {
                            c.text
                        } else {
                            c.muted
                        },
                        border: Border::default(),
                        shadow: Shadow::default(),
                        ..button::Style::default()
                    })
                )
                .width(Length::Fill)
                .clip(true),
                action_square(
                    app,
                    "✓",
                    "Accept",
                    Ui::Run(Action::FriendReply(request.id, true)),
                    true,
                ),
                action_square(
                    app,
                    "✗",
                    "Decline",
                    Ui::Run(Action::FriendReply(request.id, false)),
                    false,
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill);
            requests = requests.push(
                container(
                    container(row_content)
                        .height(43)
                        .padding([6, 9])
                        .width(Length::Fill),
                )
                .padding(iced::Padding {
                    top: 2.0,
                    right: 2.0,
                    bottom: 2.0,
                    left: 2.0,
                })
                .width(Length::Fill),
            );
        }
        content = content.push(requests);
        // Group invitations
        content = content.push(section_block(app, "Group invitations"));
        let mut rooms = column![].spacing(0).width(Length::Fill);
        for request in &app.lists.rooms {
            let row_content = row![
                container(
                    text(
                        app.language
                            .room_invite_label(&request.inviter_name, &request.display_name)
                    )
                    .size(13)
                    .color(c.muted)
                )
                .width(Length::Fill)
                .clip(true),
                action_square(
                    app,
                    "✓",
                    "Accept",
                    Ui::Run(Action::RoomReply(request.id, true)),
                    true,
                ),
                action_square(
                    app,
                    "✗",
                    "Decline",
                    Ui::Run(Action::RoomReply(request.id, false)),
                    false,
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill);
            rooms = rooms.push(
                container(
                    container(row_content)
                        .height(43)
                        .padding([6, 9])
                        .width(Length::Fill),
                )
                .padding(iced::Padding {
                    top: 2.0,
                    right: 2.0,
                    bottom: 2.0,
                    left: 2.0,
                })
                .width(Length::Fill),
            );
        }
        content = content.push(rooms);
        // Find friends
        content = content.push(section_block(app, "Find friends"));
        let search_field = text_input(t.get("Search by name…"), &app.search)
            .size(12)
            .padding([9, 11])
            .on_input(|value| Ui::Field(Field::Search, value))
            .on_submit(Ui::Search)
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
                placeholder: rgb(0x707386),
                value: c.text,
                selection: c.soft,
            });
        content = content.push(
            container(search_field)
                .padding(iced::Padding {
                    top: 4.0,
                    right: 2.0,
                    bottom: 7.0,
                    left: 2.0,
                })
                .width(Length::Fill),
        );
        let mut results = column![].spacing(0).width(Length::Fill);
        if !app.search.trim().is_empty()
            && !app.found_query.is_empty()
            && app.found_query == app.search.trim()
            && app.found.is_empty()
            && !app.search_loading
        {
            results = results.push(
                container(text(t.get("No one found")).size(12).color(rgb(0x7d8091)))
                    .padding(8)
                    .width(Length::Fill),
            );
        }
        for profile in &app.found {
            let base = if profile.display_name.is_empty() {
                profile.username.as_str()
            } else {
                profile.display_name.as_str()
            };
            let name = if profile.account_no > 0 {
                format!("{base} · #{}", profile.account_no)
            } else {
                base.to_owned()
            };
            let row_content = row![
                list_avatar(app, avatar(&profile.avatar_emoji)),
                container(
                    button(text(name).size(13).color(c.muted))
                        .padding(0)
                        .on_press(Ui::Profile(profile.id, ProfileAnchor::Sidebar))
                        .style(move |_, status| button::Style {
                            background: None,
                            text_color: if status == button::Status::Hovered {
                                c.text
                            } else {
                                c.muted
                            },
                            border: Border::default(),
                            shadow: Shadow::default(),
                            ..button::Style::default()
                        })
                )
                .width(Length::Fill)
                .clip(true),
                action_square(
                    app,
                    "+",
                    "Add friend",
                    Ui::Run(Action::AddFriend(profile.username.clone())),
                    true,
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill);
            results = results.push(
                container(
                    container(row_content)
                        .height(43)
                        .padding([6, 9])
                        .width(Length::Fill),
                )
                .padding(iced::Padding {
                    top: 2.0,
                    right: 2.0,
                    bottom: 2.0,
                    left: 2.0,
                })
                .width(Length::Fill),
            );
        }
        content = content.push(results);
    }

    // Bottom account area (.sidebar-header.account-controls)
    let own_raw = app.own_raw_status();
    let own_status = if !app.connected {
        "connecting"
    } else {
        own_raw
    };
    let profile = app.lists.profile.as_ref();
    let identity_name = profile.map_or_else(
        || t.get("Profile").to_owned(),
        |profile| {
            if profile.display_name.is_empty() {
                profile.username.clone()
            } else {
                profile.display_name.clone()
            }
        },
    );
    let identity_emoji = profile
        .map(|profile| identity_avatar(&profile.avatar_emoji))
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "👤".to_owned());
    let identity_event = profile.map_or(Ui::Noop, |profile| {
        Ui::Profile(profile.id, ProfileAnchor::Sidebar)
    });
    let mic_muted = app.controls.muted.load(Ordering::Relaxed)
        || app.controls.deafened.load(Ordering::Relaxed)
        || app.controls.admin_muted.load(Ordering::Relaxed);
    let deafened = app.controls.deafened.load(Ordering::Relaxed);
    let identity_button = button(
        row![
            emoji_text(identity_emoji).size(13),
            container(
                text(identity_name)
                    .size(13)
                    .font(ui_font(Weight::Bold))
                    .wrapping(iced::widget::text::Wrapping::None),
            )
            .width(Length::Fill)
            .clip(true),
        ]
        .spacing(4)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .padding(0)
    .width(Length::Fill)
    .on_press(identity_event)
    .style(move |_, _| button::Style {
        background: None,
        text_color: c.text,
        border: Border::default(),
        shadow: Shadow::default(),
        ..button::Style::default()
    });
    let identity_tip = profile
        .map(|profile| {
            if profile.bio.is_empty() {
                t.get("Open profile").to_owned()
            } else {
                profile.bio.clone()
            }
        })
        .unwrap_or_else(|| t.get("Open profile").to_owned());
    let current_user = hint(
        identity_button,
        identity_tip,
        HintPosition::Right,
    );
    let identity_row = container(
        row![
            container(current_user).width(Length::Fill).clip(true),
            dot(app, own_status)
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .clip(true);
    let mut controls = row![
        account_icon_button(app, svg_bytes!("mic"), "Microphone", Ui::Mic, mic_muted),
        account_icon_button(
            app,
            svg_bytes!("headphones"),
            "Deafen",
            Ui::Deafen,
            deafened
        ),
        account_icon_button(
            app,
            svg_bytes!("bell"),
            "Notification sound",
            Ui::NotificationSound(!app.settings.notification_sound),
            false,
        ),
        account_icon_button(
            app,
            svg_bytes!("settings"),
            "Settings",
            Ui::Panel(Panel::Settings),
            app.panel == Panel::Settings,
        ),
        link_button(app, "2FA".to_owned(), Ui::TotpSettings),
        link_button(
            app,
            t.get("What's new").to_owned(),
            Ui::OpenDialog(Dialog::PatchNotes)
        ),
    ]
    .spacing(4)
    .align_y(Alignment::Center);
    if profile.is_some_and(|profile| profile.is_admin) {
        controls = controls.push(link_button(
            app,
            t.get("Badge requests").to_owned(),
            Ui::OpenDialog(Dialog::BadgeRequests),
        ));
    }
    controls = controls.push(link_button(app, t.get("Log out").to_owned(), Ui::Logout));
    let bottom = container(
        container(
            column![identity_row, controls.wrap()]
                .spacing(4)
                .width(Length::Fill),
        )
        .padding([10, 11])
        .width(Length::Fill)
        .style(bordered_box(c, c.bg, c.border, 18.0)),
    )
    .padding(iced::Padding {
        top: 0.0,
        right: 6.0,
        bottom: 10.0,
        left: 6.0,
    })
    .width(Length::Fill);
    row![
        container(
            column![
                container(clean_scrollable(content).height(Length::Fill))
                    .padding([14, 12])
                    .width(Length::Fill)
                    .height(Length::Fill),
                bottom,
            ]
            .spacing(0)
            .width(260)
            .height(Length::Fill),
        )
        .width(260)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(mix(c.bg, c.surface, 0.88).into()),
            ..Default::default()
        }),
        border_px(c, true),
    ]
    .height(Length::Fill)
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
        return String::new();
    };
    match call.phase {
        CallPhase::Incoming => format!("{}…", t.get("Incoming call")),
        CallPhase::Outgoing => format!("{}…", t.get("Calling")),
        CallPhase::Active => String::new(),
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
        if call.media_failed {
            return t.get("Media connection failed").to_owned();
        }
        return if call.attempts > 0 {
            t.get("Media isn't connecting. Retrying…").to_owned()
        } else {
            t.get("Connecting audio and video…").to_owned()
        };
    }
    if call.direct {
        String::new()
    } else {
        format!("{} · {}", t.get("In voice"), call.roster.len().max(1))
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
                15,
                if event.is_some() {
                    text_color
                } else {
                    mix(text_color, c.bg, 0.45)
                }
            ),
            text(t.get(label))
                .size(11)
                .font(ui_font(Weight::Medium))
                .line_height(1.0)
                .color(if event.is_some() {
                    text_color
                } else {
                    mix(text_color, c.bg, 0.45)
                })
        ]
        .spacing(7)
        .align_y(Alignment::Center),
    )
    .height(36)
    .padding([7, 11])
    .on_press_maybe(event)
    .style(move |_, status| {
        let fill = match status {
            button::Status::Hovered => {
                if calling {
                    Color::from_rgba(255.0 / 255.0, 101.0 / 255.0, 122.0 / 255.0, 0.20)
                } else {
                    Color::from_rgba(66.0 / 255.0, 211.0 / 255.0, 146.0 / 255.0, 0.18)
                }
            }
            button::Status::Pressed => mix(bg_color, c.bg, 0.15),
            button::Status::Disabled => mix(bg_color, c.bg, 0.55),
            _ => bg_color,
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: if status == button::Status::Disabled {
                mix(text_color, c.bg, 0.45)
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

fn invite_bubble_button<'a>(
    app: &'a App,
    label: &'static str,
    event: Option<Ui>,
    primary: bool,
) -> button::Button<'a, Ui> {
    let c = Colors::from(app);
    button(centered(
        text(app.language.get(label))
            .size(11)
            .font(ui_font(Weight::Medium)),
    ))
    .height(36)
    .padding([7, 10])
    .on_press_maybe(event)
    .style(move |_, status| {
        let (base_bg, ink, border) = if primary {
            (
                mix(c.surface, c.accent, 0.74),
                c.ink,
                mix(c.border, c.accent, 0.62),
            )
        } else {
            (c.surface, c.text, c.border)
        };
        let (fill, border) = match status {
            button::Status::Hovered => {
                if primary {
                    (c.accent, c.accent)
                } else {
                    (c.bg_hover, c.accent)
                }
            }
            button::Status::Disabled => (mix(base_bg, c.bg, 0.55), c.border),
            _ => (base_bg, border),
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: if status == button::Status::Disabled {
                mix(ink, c.bg, 0.45)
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
    })
}

fn composer_icon<'a>(
    app: &'a App,
    bytes: &'static [u8],
    label: &'static str,
    event: Option<Ui>,
    primary: bool,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let ink = if primary { c.ink } else { c.text };
    let ink = if event.is_some() {
        ink
    } else {
        mix(ink, c.bg, 0.45)
    };
    let button = button(
        container(icon(bytes, 21, ink))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(48)
    .height(48)
    .padding(0)
    .on_press_maybe(event)
    .style(button_style(
        c,
        if primary {
            ButtonKind::Primary
        } else {
            ButtonKind::Plain
        },
    ));
    hint(
        container(button).padding(iced::Padding::default().left(6)),
        app.language.get(label),
        HintPosition::Top,
    )
    .into()
}

/// Keep the same scrollable widget (and its state) when refreshing an
/// already populated conversation. Its contents must never request Fill height.
fn message_history<'a>(
    app: &'a App,
    gap: f32,
    hpad: f32,
    max_message: f32,
) -> scrollable::Scrollable<'a, Ui> {
    let mut previous: Option<&ChatMessage> = None;
    let mut messages = column![].spacing(0).width(Length::Fill);
    let mut first = true;
    for item in &app.messages {
        let stacked = previous.is_some_and(|p| {
            p.wire.id > 0
                && item.wire.id > 0
                && p.wire.sender.user_id > 0
                && item.wire.sender.user_id > 0
                && p.wire.sender.user_id == item.wire.sender.user_id
                && item.reply.is_none()
        });
        if !first {
            let spacer = if stacked { (gap - 6.0).max(0.0) } else { gap };
            messages = messages.push(Space::new(0.0, spacer));
        }
        first = false;
        messages = messages.push(bubble(app, item, stacked, max_message));
        previous = Some(item);
    }
    chat_scrollable(
        container(messages)
            .padding(iced::Padding {
                top: 24.0,
                right: hpad,
                bottom: 24.0,
                left: hpad,
            })
            .width(Length::Fill),
    )
    .on_scroll(|viewport| Ui::MessagesScrolled(viewport.relative_offset().y))
    .id(scrollable::Id::new("messages"))
    .height(Length::Fill)
    .width(Length::Fill)
}

fn chat<'a>(app: &'a App) -> Element<'a, Ui> {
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
        |(_, title)| {
            if voice_room {
                format!("🔊 {title}")
            } else {
                title.clone()
            }
        },
    );
    let mut subtitle = if active.is_none() {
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
    if app.loading && active.is_some() {
        if app.messages.is_empty() {
            subtitle.clear();
        } else {
            // Keep the existing history interactive while a page is fetched.
            subtitle.push_str(" · ");
            subtitle.push_str(t.get("Loading…"));
        }
    }

    let mut tools = row![].spacing(12).align_y(Alignment::Center);
    if let Some((id, _)) = active {
        let is_dm = active_kind == "dm";
        let is_group = active_kind == "group";
        if is_dm && !voice_room {
            if let Some(peer) = app
                .members
                .iter()
                .find(|member| Some(member.user_id) != app.mine())
                .map(|member| member.user_id)
            {
                tools = tools.push(tool_action(
                    app,
                    t.get(if app.peer_blocked(peer) {
                        "Unblock"
                    } else {
                        "Block"
                    })
                    .to_owned(),
                    Some(Ui::BlockDm(peer)),
                    ButtonKind::Plain,
                ));
            }
        }
        if app.server.is_some() && active_kind == "channel" && !voice_room {
            tools = tools.push(tool_action(
                app,
                t.get("Members").to_owned(),
                Some(Ui::Roster),
                ButtonKind::Plain,
            ));
        }
        let call_status = call_status_text(app);
        if !call_status.is_empty() {
            tools = tools.push(
                container(text(call_status).size(11).color(rgb(0xb7b2d8)))
                    .padding(0)
                    .clip(true),
            );
        }
        let in_other_voice = app.call.as_ref().is_some_and(|call| {
            call.phase == CallPhase::Active && !call.direct && call.room != *id
        });
        if !voice_room && !in_other_voice && (is_dm || is_group || app.call.is_some()) {
            tools = tools.push(header_call_button(app, *id, title.clone(), active_kind));
        }
        if is_group && !voice_room {
            tools = tools.push(tool_action(
                app,
                format!("+ {}", t.get("Member")),
                Some(Ui::GroupInvite(*id)),
                ButtonKind::Plain,
            ));
        }
        if !voice_room {
            tools = tools.push(tool_action(
                app,
                t.get("Keys E2E").to_owned(),
                Some(Ui::Keys),
                ButtonKind::Plain,
            ));
        }
        let voice_status = voice_status_text(app);
        if !voice_status.is_empty() {
            tools = tools.push(text(voice_status).size(11).color(
                if app.call.as_ref().is_some_and(|call| {
                    call.phase == CallPhase::Active && !call.direct && call.ready
                }) && app.connected
                {
                    rgb(0x77e2b2)
                } else {
                    rgb(0x86868c)
                },
            ));
        }
        // Website quick-leave lives in the header only when viewing another
        // conversation while still connected to a voice channel.
        if app.call.as_ref().is_some_and(|call| {
            call.phase == CallPhase::Active && !call.direct && call.room != *id && app.connected
        }) {
            tools = tools.push(tool_action(
                app,
                t.get("Leave voice").to_owned(),
                Some(Ui::Hangup),
                ButtonKind::Plain,
            ));
        }
    } else {
        let call_status = call_status_text(app);
        if !call_status.is_empty() {
            tools = tools.push(
                container(text(call_status).size(11).color(rgb(0xb7b2d8)))
                    .padding(0)
                    .clip(true),
            );
        }
        let voice_status = voice_status_text(app);
        if !voice_status.is_empty() && (app.call.is_some() || app.connected) {
            tools = tools.push(text(voice_status).size(11).color(rgb(0x86868c)));
        }
        tools = tools.push(tool_action(
            app,
            t.get("Keys E2E").to_owned(),
            Some(Ui::Keys),
            ButtonKind::Plain,
        ));
    }
    let header_row = row![
        column![
            container(eyebrow(t.get("Messages").to_uppercase()).color(c.muted))
                .padding(iced::Padding::default().bottom(3)),
            container(
                heading(title.clone())
                    .size(17)
                    .color(rgb(0xf3f2fa))
                    .wrapping(iced::widget::text::Wrapping::None)
            )
            .width(Length::Fill)
            .clip(true),
            container(
                text(subtitle)
                    .size(11)
                    .color(rgb(0x86868c))
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
            )
            .padding(iced::Padding::default().top(3)),
        ]
        .spacing(0)
        .width(Length::Fill),
        container(tools.wrap())
            .align_x(Alignment::End)
            .max_width((app.window_width * 0.75).max(240.0)),
    ]
    .spacing(14)
    .align_y(Alignment::Center)
    .width(Length::Fill);
    let header = column![
        container(header_row)
            .padding([13, 26])
            .width(Length::Fill)
            .style(flat(c, c.surface)),
        border_px(c, false),
    ]
    .spacing(0)
    .width(Length::Fill);

    let Some((id, _)) = active else {
        return column![
            header,
            container(
                text(t.get("Choose a conversation on the left or find a friend to start chatting"))
                    .size(14)
                    .line_height(1.7)
                    .color(rgb(0x777a8d))
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .padding([24, 26])
            .align_x(Alignment::Start)
            .align_y(Alignment::Start),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
    };

    let roster_width = if app.show_roster
        && app.panel == Panel::Chat
        && app.server.is_some()
        && active_kind == "channel"
    {
        225.0
    } else {
        0.0
    };
    let chat_width = (app.window_width - 323.0 - roster_width).max(280.0);
    let hpad = (app.window_width * 0.04).clamp(16.0, 56.0);
    let gap: f32 = if app.settings.square { 12.0 } else { 10.0 };
    let max_message = (chat_width * 0.76).min(720.0).max(220.0);

    let mut main = column![header].width(Length::Fill).height(Length::Fill);
    if app
        .call
        .as_ref()
        .is_some_and(|call| call.phase == CallPhase::Active && call.room == *id)
    {
        main = main.push(call(app));
    } else if app.call.is_none() && active_kind == "group" && app.available_calls.contains_key(id) {
        main = main.push(group_call_preview(app, *id, title.clone()));
    }
    if voice_room {
        return main.into();
    }

    let messages_area: Element<'a, Ui> = if app.loading && app.messages.is_empty() {
        let dots = |phase: f32| -> Element<'a, Ui> {
            let alpha = 0.35 + 0.65 * ((app.anim * 0.9 + phase).sin() + 1.0) / 2.0;
            container(Space::new(9.0, 9.0))
                .style(move |_| container::Style {
                    background: Some(
                        Color {
                            a: alpha,
                            ..c.accent
                        }
                        .into(),
                    ),
                    border: Border::default().rounded(c.radius(9.0)),
                    ..Default::default()
                })
                .into()
        };
        container(
            column![
                row![dots(0.0), dots(1.1), dots(2.2)]
                    .spacing(7)
                    .align_y(Alignment::Center),
                text(t.get("Please wait, the conversation is loading"))
                    .size(13)
                    .color(c.muted),
            ]
            .spacing(12)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(flat(c, c.bg))
        .into()
    } else if app.messages.is_empty() {
        container(
            text(t.get("No messages yet — say hi first!"))
                .size(12)
                .color(rgb(0x7d8091)),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(flat(c, c.bg))
        .into()
    } else {
        message_history(app, gap, hpad, max_message).into()
    };
    main = main.push(messages_area);

    if !app.message_status.is_empty() {
        let status_text = if app.uploading {
            format!(
                "{} {}%",
                app.message_status,
                (app.upload_progress * 100.0).round() as u32
            )
        } else {
            app.message_status.clone()
        };
        main = main.push(
            container(
                text(status_text)
                    .size(12)
                    .color(c.text)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            )
            .padding(iced::Padding {
                top: 0.0,
                right: 16.0,
                bottom: 7.0,
                left: 16.0,
            })
            .width(Length::Fill),
        );
    }

    let count = app.draft.chars().count();
    let muted = app.muted_by_server();
    let recording = app.recording_since.is_some();
    let allowed = !muted
        && !recording
        && !app.uploading
        && !app.is_sending()
        && count > 0
        && count <= app.message_limit;
    let mut composer_block = column![].spacing(0).width(Length::Fill);

    if let Some(started) = app.recording_since {
        let elapsed = started.elapsed();
        let phase = (elapsed.as_millis() % 1000) as f32 / 1000.0;
        let pulse = if phase < 0.5 {
            0.4 + phase * 1.2
        } else {
            1.0 - (phase - 0.5) * 1.2
        };
        composer_block = composer_block.push(border_px(c, false));
        composer_block = composer_block.push(
            column![container(
                row![
                    container(Space::new(10.0, 10.0)).style(move |_| container::Style {
                        background: Some(
                            Color {
                                a: pulse,
                                ..c.danger
                            }
                            .into()
                        ),
                        border: Border::default().rounded(c.radius(10.0)),
                        ..Default::default()
                    }),
                    text(format!(
                        "{} / 0:30",
                        format_duration(elapsed.as_secs().min(30))
                    ))
                    .size(13),
                    invite_bubble_button(app, "Cancel", Some(Ui::FinishRecording(false)), false,),
                    button(
                        container(text(t.get("Send")).size(13).font(ui_font(Weight::Medium)))
                            .center_x(Length::Fill)
                            .center_y(Length::Fill),
                    )
                    .height(40)
                    .padding([8, 12])
                    .on_press(Ui::FinishRecording(true))
                    .style(button_style(c, ButtonKind::Primary)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding([10, 26])
            .width(Length::Fill)
            .style(flat(c, c.surface)),]
            .spacing(0)
            .width(Length::Fill),
        );
    }
    if let Some(reply) = &app.reply {
        let bar = row![
            container(Space::new(3.003, Length::Fill)).style(flat(c, c.accent)),
            container(
                text(t.reply_label(&reply.author, &reply.text))
                    .size(13)
                    .color(c.muted)
                    .wrapping(iced::widget::text::Wrapping::None)
            )
            .width(Length::Fill)
            .clip(true),
            reply_cancel(app, Ui::Unreply),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill);
        composer_block = composer_block.push(
            container(
                container(bar)
                    .padding([8, 12])
                    .width(Length::Fill)
                    .style(bordered_box(c, c.surface, c.surface, 8.0)),
            )
            .padding(iced::Padding {
                top: 0.0,
                right: 16.0,
                bottom: 6.0,
                left: 16.0,
            })
            .width(Length::Fill),
        );
    }

    let composer_row: Element<'a, Ui> = if muted {
        row![
            container(
                text(t.get("You are muted for flood/spam"))
                    .size(15)
                    .color(c.danger),
            )
            .padding(8)
            .width(Length::Fill),
            composer_icon(app, svg_bytes!("paperclip"), "Attach", None, false),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
    } else {
        let message_input = text_input(t.get("Write a message…"), &app.draft)
            .size(13)
            .padding([14, 15])
            .on_input(|value| Ui::Field(Field::Draft, value))
            .on_submit_maybe(allowed.then_some(Ui::Send))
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
                placeholder: rgb(0x707386),
                value: c.text,
                selection: c.soft,
            });
        let mut row_input = row![
            message_input,
            text(format!("{count} / {}", app.message_limit))
                .size(12)
                .wrapping(iced::widget::text::Wrapping::None)
                .color(if count > app.message_limit {
                    rgb(0xff8291)
                } else {
                    c.muted
                }),
            composer_icon(
                app,
                svg_bytes!("paperclip"),
                "Attach",
                (!app.uploading && !app.is_sending()).then_some(Ui::Attach),
                false,
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        if active_kind == "dm" {
            row_input = row_input.push(composer_icon(
                app,
                svg_bytes!("mic"),
                "Record voice message",
                (app.can_record_voice() && !recording && !app.uploading && !app.is_sending())
                    .then_some(Ui::RecordVoice),
                false,
            ));
        }
        row_input = row_input.push(composer_icon(
            app,
            svg_bytes!("send"),
            "Send",
            allowed.then_some(Ui::Send),
            true,
        ));
        row_input.width(Length::Fill).into()
    };
    let composer = container(composer_row)
        .padding(iced::Padding {
            top: 15.0,
            right: hpad,
            bottom: 20.0,
            left: hpad,
        })
        .width(Length::Fill)
        .style(flat(c, c.surface));
    composer_block = composer_block.push(border_px(c, false)).push(composer);
    main = main.push(composer_block);

    main.into()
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

fn group_call_preview<'a>(app: &'a App, id: i64, title: String) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let height = (app.window_height * 0.43).clamp(115.0, 6000.0);
    let tile_width = (app.window_width * 0.18).clamp(82.0, 160.0);
    let members: Vec<belka_protocol::VoiceUser> = app
        .available_call_members
        .get(&id)
        .cloned()
        .unwrap_or_else(|| {
            app.members
                .iter()
                .filter(|member| member.role != "banned")
                .map(|member| belka_protocol::VoiceUser {
                    user_id: member.user_id,
                    username: member.username.clone(),
                    display_name: member.display_name.clone(),
                    avatar_emoji: member.avatar_emoji.clone(),
                    speaking: false,
                    admin_muted: false,
                    self_muted: false,
                    deafened: false,
                    reconnecting: false,
                    ..Default::default()
                })
                .collect()
        });
    let mut tiles = row![].spacing(12);
    for member in &members {
        let speaking = member.speaking;
        let avatar_box = container(emoji_text(avatar_for(&member.avatar_emoji, "👤")).size(24))
            .width(48)
            .height(48)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(move |_| container::Style {
                background: Some(c.bg_hover.into()),
                border: Border {
                    color: if speaking {
                        c.accent
                    } else {
                        Color::TRANSPARENT
                    },
                    width: 2.0,
                    radius: c.radius(12.0).into(),
                },
                ..Default::default()
            });
        let name = if member.display_name.is_empty() {
            member.username.clone()
        } else {
            member.display_name.clone()
        };
        let name_button = button(
            text(name)
                .size(11)
                .color(Color::WHITE)
                .wrapping(iced::widget::text::Wrapping::None),
        )
        .padding([2, 6])
        .on_press(Ui::Profile(member.user_id, ProfileAnchor::Voice))
        .style(move |_, _| button::Style {
            background: Some(Background::Color(Color { a: 0.82, ..c.bg }.into())),
            text_color: Color::WHITE,
            border: Border::default(),
            shadow: Shadow::default(),
            ..button::Style::default()
        });
        let mut name_row = row![name_button].spacing(4).align_y(Alignment::Center);
        if member.admin_muted || member.self_muted || member.deafened {
            let tint = if member.admin_muted {
                c.danger
            } else {
                rgb(0xff9aa7)
            };
            name_row = name_row.push(icon(svg_bytes!("mic_off"), 14, tint));
        }
        let tile = stack![
            container(avatar_box)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill),
            container(container(name_row).padding(iced::Padding {
                top: 0.0,
                right: 0.0,
                bottom: 7.0,
                left: 7.0,
            }),)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Start)
            .align_y(Alignment::End),
        ]
        .width(tile_width)
        .height(tile_width);
        tiles = tiles.push(tile);
    }
    let tiles: Element<'a, Ui> = if members.is_empty() {
        container(Space::new(Length::Fill, Length::Fill)).into()
    } else {
        container(tiles.wrap())
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into()
    };
    let tile_layer = container(tiles)
        .padding(iced::Padding {
            top: 14.0,
            right: 14.0,
            bottom: 56.0,
            left: 14.0,
        })
        .width(Length::Fill)
        .height(Length::Fill);
    let join = button(
        container(
            text(t.get("Connect"))
                .size(15)
                .font(ui_font(Weight::Medium)),
        )
        .center_x(Length::Fill)
        .center_y(Length::Fill),
    )
    .height(40)
    .padding([8, 14])
    .on_press_maybe(
        app.connected
            .then_some(Ui::JoinAvailableCall(id, title.clone(), true)),
    )
    .style(button_style(c, ButtonKind::Primary));
    let join_layer = container(join)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::End)
        .padding(iced::Padding {
            top: 0.0,
            right: 0.0,
            bottom: 8.0,
            left: 0.0,
        });
    let panel = stack![tile_layer, join_layer]
        .width(Length::Fill)
        .height(Length::Fill);
    column![
        container(panel)
            .width(Length::Fill)
            .height(Length::Fixed(height))
            .style(flat(c, c.bg)),
        border_px(c, false),
    ]
    .spacing(0)
    .width(Length::Fill)
    .into()
}

fn file_link_button<'a>(app: &'a App, label: &'static str, event: Ui) -> button::Button<'a, Ui> {
    let c = Colors::from(app);
    button(centered(
        text(app.language.get(label)).size(12).color(c.text),
    ))
    .height(30)
    .padding([5, 12])
    .on_press(event)
    .style(move |_, status| button::Style {
        background: None,
        text_color: c.text,
        border: Border {
            color: if status == button::Status::Hovered {
                c.accent
            } else {
                c.border
            },
            width: 1.0,
            radius: c.radius(8.0).into(),
        },
        shadow: Shadow::default(),
    })
}

fn voice_waveform<'a>(app: &App, voice_id: i64) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let mut bars = row![].spacing(3).align_y(Alignment::End).height(22);
    for index in 0..14i64 {
        let height = 6 + ((voice_id.wrapping_mul(index + 7).wrapping_mul(13)).rem_euclid(16));
        bars = bars.push(
            container(Space::new(Length::Fixed(3.0), Length::Fixed(height as f32))).style(
                move |_| container::Style {
                    background: Some(c.muted.into()),
                    border: Border::default().rounded(2),
                    ..Default::default()
                },
            ),
        );
    }
    bars.into()
}

fn reaction_chip<'a>(
    app: &App,
    emoji: String,
    count: u64,
    event: Option<Ui>,
    mine: bool,
) -> button::Button<'a, Ui> {
    let c = Colors::from(app);
    let base = if mine {
        mix(c.surface, c.accent, 0.22)
    } else {
        mix(c.surface, c.accent, 0.12)
    };
    let border_base = if mine {
        mix(c.border, c.accent, 0.70)
    } else {
        c.border
    };
    button(
        row![
            emoji_text(emoji).size(13),
            text(count)
                .size(12)
                .font(ui_font(Weight::Medium))
                .color(c.text),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .height(30)
    .padding([4, 10])
    .on_press_maybe(event)
    .style(move |_, status| button::Style {
        background: Some(Background::Color(match status {
            button::Status::Pressed => mix(base, c.bg, 0.15),
            button::Status::Disabled => mix(base, c.bg, 0.55),
            _ => base,
        })),
        text_color: c.text,
        border: Border {
            color: if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                c.accent
            } else {
                border_base
            },
            width: 1.0,
            radius: if c.square { 0.0.into() } else { 999.0.into() },
        },
        shadow: Shadow::default(),
    })
}

fn reply_quote<'a>(app: &'a App, reply: &'a belka_protocol::Reply) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let label = text(format!("↪ {}: {}", reply.author, reply.text))
        .size(13)
        .color(c.muted)
        .wrapping(iced::widget::text::Wrapping::None);
    let inner = row![
        container(Space::new(Length::Fixed(2.0), Length::Fixed(20.0))).style(flat(c, c.accent)),
        container(label).padding([4, 8]).clip(true),
    ]
    .spacing(0)
    .align_y(Alignment::Center);
    let button = button(inner)
        .padding(0)
        .on_press(Ui::Jump(reply.id))
        .style(move |_, status| button::Style {
            background: if status == button::Status::Hovered {
                Some(Background::Color(c.bg_hover))
            } else {
                None
            },
            text_color: if status == button::Status::Hovered {
                c.text
            } else {
                c.muted
            },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: c.radius(0.0).into(),
            },
            shadow: Shadow::default(),
        });
    container(button)
        .padding(iced::Padding::default().bottom(5))
        .into()
}

fn voice_card<'a>(
    app: &'a App,
    item: &'a ChatMessage,
    voice: &'a belka_protocol::VoiceMessage,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let mine = app.mine() == Some(item.wire.sender.user_id);
    let played = app.voice_played.contains(&voice.id);
    let error = app.voice_errors.get(&voice.id);
    let playing = app.playing == Some(voice.id);
    let loading = app.voice_loading == Some(voice.id);
    let done = !mine && played && error.is_none();
    let glyph = if done {
        "✓"
    } else if loading {
        "…"
    } else if playing {
        "⏸"
    } else {
        "▶"
    };
    let ink = if done {
        mix(c.text, c.bg, 0.45)
    } else {
        c.text
    };
    let play = button(
        container(text(glyph).size(14).line_height(1.0).color(ink))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(38)
    .height(38)
    .padding(0)
    .on_press_maybe((!done && !loading).then_some(Ui::PlayVoice(voice.id)))
    .style(move |_, _| button::Style {
        background: Some(Background::Color(c.bg_hover.into())),
        text_color: ink,
        border: Border {
            color: c.border,
            width: 1.0,
            radius: if c.square { 0.0.into() } else { 19.0.into() },
        },
        shadow: Shadow::default(),
    });
    let mut card = row![play, voice_waveform(app, voice.id)]
        .spacing(10)
        .align_y(Alignment::Center);
    card = card.push(text(format_duration(voice.dur)).size(12).color(c.muted));
    if error.is_some() {
        card = card.push(
            text(t.get("Could not play voice message"))
                .size(12)
                .color(c.muted)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
        );
    } else if loading {
        card = card.push(text(t.get("Loading…")).size(12).color(c.muted));
    } else if played {
        card = card.push(text(t.get("Listened")).size(12).color(c.muted));
    } else if playing {
        card = card.push(text(t.get("Playing…")).size(12).color(c.muted));
    }
    let background = if done && error.is_none() {
        mix(c.surface, c.bg, 0.35)
    } else {
        c.surface
    };
    container(card)
        .padding([10, 13])
        .style(move |_| container::Style {
            background: Some(background.into()),
            border: Border {
                color: mix(background, Color::WHITE, 0.055),
                width: 1.0,
                radius: c.radius(14.0).into(),
            },
            ..Default::default()
        })
        .into()
}

fn format_call_duration(total: i64) -> String {
    let secs = total.max(0);
    let hours = secs / 3600;
    let minutes = (secs % 3600) / 60;
    let seconds = secs % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

fn call_embed_card<'a>(
    app: &'a App,
    item: &'a ChatMessage,
    system: &'a belka_protocol::SystemMessage,
    max_message: f32,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let missed = system.status == "missed";
    let mine = app
        .mine()
        .is_some_and(|id| system.caller_id == id);
    let title = t.get(if missed {
        if system.group {
            "Missed group call"
        } else if mine {
            "No answer"
        } else {
            "Missed call"
        }
    } else if system.group {
        "Group call ended"
    } else {
        "Call ended"
    });
    let subtitle = if missed {
        if !mine {
            system.caller_name.clone()
        } else {
            String::new()
        }
    } else {
        format_call_duration(system.duration)
    };
    let tint = if missed { c.danger } else { c.accent };
    let fill = if missed {
        mix(c.surface, c.danger_surface, 0.40)
    } else {
        mix(c.surface, c.accent, 0.07)
    };
    let border = if missed {
        mix(c.border, c.danger, 0.38)
    } else {
        mix(c.border, c.accent, 0.32)
    };
    // center_y(Fill) replaces the fixed height, then Row/Column propagate
    // Fill into the unbounded history scrollable. Keep call cards intrinsic.
    let icon_box = container(icon(svg_bytes!("phone"), 20, tint))
        .width(38)
        .height(38)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_| container::Style {
            background: Some(mix(c.surface, tint, 0.14).into()),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: c.radius(12.0).into(),
            },
            ..Default::default()
        });
    let mut copy = column![text(title)
        .size(13)
        .font(ui_font(Weight::Bold))
        .color(c.text)
        .wrapping(iced::widget::text::Wrapping::WordOrGlyph)]
    .spacing(2)
    .width(Length::Fill);
    if !subtitle.is_empty() {
        copy = copy.push(
            text(subtitle)
                .size(11)
                .color(c.muted)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
        );
    }
    let stamp = item.stamp.as_str();
    let mut row = row![icon_box, copy]
        .spacing(12)
        .align_y(Alignment::Center)
        .width(Length::Fill);
    if !stamp.is_empty() {
        row = row.push(
            container(text(stamp).size(10).color(c.muted))
                .align_y(Alignment::Start)
                .padding(iced::Padding::default().top(1)),
        );
    }
    let width = (max_message - 42.320).clamp(180.0, 520.0);
    let card = container(row)
        .padding([11, 14])
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(fill.into()),
            border: Border {
                color: border,
                width: 1.0,
                radius: c.radius(14.0).into(),
            },
            ..Default::default()
        });
    container(card)
        .width(Length::Fill)
        .max_width(width)
        .align_x(Alignment::Start)
        .into()
}

fn bubble<'a>(
    app: &'a App,
    item: &'a ChatMessage,
    stacked: bool,
    max_message: f32,
) -> Element<'a, Ui> {
    if let Some(system) = &item.system {
        return call_embed_card(app, item, system, max_message);
    }
    let c = Colors::from(app);
    let t = app.language;
    let mine = app.mine() == Some(item.wire.sender.user_id);
    let highlighted = app.highlight == Some(item.wire.id);
    let bubble_bg = if highlighted {
        if mine {
            mix(c.surface, c.accent, 0.16)
        } else {
            mix(c.surface, c.accent, 0.08)
        }
    } else if mine {
        mix(c.surface, c.accent, 0.12)
    } else {
        c.surface
    };
    let bubble_border = if highlighted {
        c.accent
    } else if mine {
        mix(c.border, c.accent, 0.45)
    } else {
        // Website uses rgba(255,255,255,.055) over the surface; pre-blend it
        // to an opaque colour so iced's linear-space alpha blending does not
        // turn this subtle outline into a bright hard ring.
        mix(c.surface, Color::WHITE, 0.055)
    };

    let show_invite_bubble = !item.invite_only
        || item.invite_codes.is_empty()
        || !item
            .invite_codes
            .iter()
            .all(|code| app.invite_previews.contains_key(code));

    // msg-body column: author, bubble, cards, reactions.
    let mut body = column![].spacing(0);
    if !stacked {
        let name_color = item
            .wire
            .role_color
            .as_deref()
            .and_then(hex_color)
            .unwrap_or(c.muted);
        let author_name: &str = if item.wire.display_name.is_empty() {
            item.wire.sender.username.as_str()
        } else {
            item.wire.display_name.as_str()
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
                mix(name_color, Color::WHITE, 0.2)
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

    if item.voice.is_none() && show_invite_bubble {
        let mut bubble_content = column![].spacing(7);
        if item.error {
            bubble_content = bubble_content.push(
                text(t.get("Could not decrypt message"))
                    .color(c.danger)
                    .size(13),
            );
        } else {
            bubble_content = bubble_content.push(
                text(&item.body)
                    .size(13)
                    .line_height(1.55)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            );
        }
        if !item.stamp.is_empty() {
            bubble_content = bubble_content.push(
                container(
                    text(item.stamp.as_str())
                        .size(10)
                        .color(Color { a: 0.75, ..c.muted }),
                )
                .align_x(Alignment::End)
                .padding(iced::Padding::default().top(1)),
            );
        }
        let bubble_card =
            container(bubble_content)
                .padding([11, 14])
                .style(move |_| container::Style {
                    background: Some(bubble_bg.into()),
                    border: Border {
                        color: bubble_border,
                        width: 1.0,
                        radius: c.radius(14.0).into(),
                    },
                    shadow: if c.square {
                        Shadow::default()
                    } else {
                        Shadow {
                            color: Color {
                                a: 0.30,
                                ..bubble_bg
                            },
                            offset: iced::Vector::new(0.0, 0.0),
                            blur_radius: 2.5,
                        }
                    },
                    ..Default::default()
                });
        body = body.push(bubble_card);
    }

    if let Some(file) = &item.file {
        let mut card = column![].spacing(6);
        card = card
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
                .size(15)
                .font(ui_font(Weight::Medium))
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            )
            .push(
                text(t.get("⚠ Don't open files from strangers: the link leads to a public third-party file host. The file is not protected by Belka end-to-end encryption. File sharing depends on external websites."))
                    .size(11)
                    .line_height(1.35)
                    .color(c.danger)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            );
        let mut actions = row![].spacing(8).align_y(Alignment::Center);
        if file.previewable {
            actions = actions.push(file_link_button(app, "Open", Ui::Link(file.url.clone())));
        }
        actions = actions.push(file_link_button(
            app,
            "Download",
            Ui::Link(file.url.clone()),
        ));
        card = card.push(actions);
        body = body.push(Space::new(0.0, 6.0));
        body = body.push(
            container(card)
                .width(Length::Fill)
                .padding([10, 12])
                .style(bordered_box(c, c.bg_dark, c.border, 12.0)),
        );
    }

    if let Some(voice) = &item.voice {
        body = body.push(voice_card(app, item, voice));
    }

    if !item.invite_codes.is_empty() {
        for code in &item.invite_codes {
            let Some(preview) = app.invite_previews.get(code) else {
                continue;
            };
            let pending = app.pending_join_server;
            let join_button: Element<'_, Ui> = if pending {
                action(app, "Join", Ui::Noop, ButtonKind::Primary).into()
            } else {
                action(
                    app,
                    "Join",
                    Ui::Run(Action::JoinCode(code.clone())),
                    ButtonKind::Primary,
                )
                .into()
            };
            let content = row![
                text(format!(
                    "{} · {} {}",
                    preview.server_name,
                    preview.member_count,
                    t.get("participants")
                ))
                .size(15)
                .font(ui_font(Weight::Medium)),
                join_button,
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .wrap();
            body = body.push(Space::new(0.0, 5.0));
            body = body.push(container(content).width(Length::Fill).padding(12).style(
                bordered_box(c, c.bg_dark, mix(c.border, c.accent, 0.24), 14.0),
            ));
        }
    }

    if !item.wire.reactions.is_empty() {
        let mut reactions = row![].spacing(8).align_y(Alignment::Center);
        for reaction in &item.wire.reactions {
            let pending = app.reaction_pending_id() == Some(item.wire.id);
            reactions = reactions.push(reaction_chip(
                app,
                reaction.emoji.clone(),
                reaction.count,
                (!pending).then_some(Ui::Run(Action::Reaction(
                    item.wire.id,
                    reaction.emoji.clone(),
                ))),
                reaction.selected,
            ));
        }
        body = body.push(Space::new(0.0, 10.0));
        body = body.push(reactions.wrap());
    }

    let body = container(body).max_width((max_message - 42.320).max(160.0));
    let msg_body = container(body).width(Length::Fill).align_x(if mine {
        Alignment::End
    } else {
        Alignment::Start
    });

    let avatar_emoji = avatar(&item.wire.avatar_emoji);
    let avatar_node: Element<'_, Ui> = if stacked {
        Space::new(32.0, 32.0).into()
    } else {
        ring_box(c, 32.0, 11.0, c.border, c.surface, emoji_text(avatar_emoji).size(13))
    };
    let row = if mine {
        row![msg_body, avatar_node]
    } else {
        row![avatar_node, msg_body]
    }
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let mut inner = column![].spacing(0).width(Length::Fill);
    if let Some(reply) = &item.reply {
        inner = inner.push(reply_quote(app, reply));
    }
    inner = inner.push(row);
    let inner = container(inner).width(Length::Fill).max_width(max_message);
    container(
        mouse_area(inner).on_right_press(Ui::OpenDialog(Dialog::MessageActions(item.wire.id))),
    )
    .width(Length::Fill)
    .align_x(if mine {
        Alignment::End
    } else {
        Alignment::Start
    })
    .into()
}

fn roster(app: &App) -> Element<'_, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let mut sorted: Vec<&belka_protocol::Member> = app
        .members
        .iter()
        .filter(|member| member.role != "banned")
        .collect();
    sorted.sort_by(|a, b| {
        let online_a = presence_online(app, a.user_id, a.online, &a.presence_status);
        let online_b = presence_online(app, b.user_id, b.online, &b.presence_status);
        online_b.cmp(&online_a).then_with(|| b.rank.cmp(&a.rank))
    });
    let online_count = sorted
        .iter()
        .filter(|member| {
            presence_online(app, member.user_id, member.online, &member.presence_status)
        })
        .count();
    let header = row![
        text(format!(
            "{} · {} {}",
            t.get("Members"),
            online_count,
            t.get("online")
        ))
        .size(13)
        .font(ui_font(Weight::Bold))
        .color(c.text),
        horizontal_space(),
        link_button(app, "×".to_owned(), Ui::Roster),
    ]
    .align_y(Alignment::Center)
    .width(Length::Fill);
    let mut members = column![header].spacing(0).width(Length::Fill);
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
        let name: &str = if member.display_name.is_empty() {
            member.username.as_str()
        } else {
            member.display_name.as_str()
        };
        let member_link = button(
            row![
                emoji_text(avatar(&member.avatar_emoji)).size(13),
                text(name)
                    .size(13)
                    .color(name_color)
                    .wrapping(iced::widget::text::Wrapping::None),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .padding(0)
        .on_press(Ui::Profile(member.user_id, ProfileAnchor::Roster))
        .style(move |_, status| button::Style {
            background: None,
            text_color: if status == button::Status::Hovered {
                c.accent
            } else {
                name_color
            },
            border: Border::default(),
            shadow: Shadow::default(),
            ..button::Style::default()
        });
        members = members.push(
            container(
                row![
                    dot(app, status),
                    container(member_link).width(Length::Fill).clip(true)
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            )
            .padding(iced::Padding {
                top: 6.0,
                right: 0.0,
                bottom: 6.0,
                left: 0.0,
            })
            .width(Length::Fill),
        );
    }
    container(clean_scrollable(members))
        .width(225)
        .height(Length::Fill)
        .padding(12)
        .style(move |_| container::Style {
            background: Some(c.surface.into()),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn toolbar_style(c: Colors, pressed: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (base_bg, ink, border) = if pressed {
            (
                c.danger_surface,
                rgb(0xff9aa7),
                Color::from_rgba(255.0 / 255.0, 101.0 / 255.0, 122.0 / 255.0, 0.25),
            )
        } else {
            (
                Color::from_rgba(66.0 / 255.0, 211.0 / 255.0, 146.0 / 255.0, 0.10),
                rgb(0x8be5ba),
                Color::from_rgba(66.0 / 255.0, 211.0 / 255.0, 146.0 / 255.0, 0.22),
            )
        };
        let (fill, border) = match status {
            button::Status::Hovered => {
                if pressed {
                    (mix(base_bg, Color::WHITE, 0.05), border)
                } else {
                    (
                        Color::from_rgba(66.0 / 255.0, 211.0 / 255.0, 146.0 / 255.0, 0.17),
                        Color::from_rgba(66.0 / 255.0, 211.0 / 255.0, 146.0 / 255.0, 0.42),
                    )
                }
            }
            button::Status::Pressed => (mix(base_bg, c.bg, 0.15), border),
            button::Status::Disabled => (mix(base_bg, c.bg, 0.45), border),
            _ => (base_bg, border),
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: if status == button::Status::Disabled {
                mix(ink, c.bg, 0.45)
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

fn toolbar_button<'a>(
    app: &'a App,
    bytes: &'static [u8],
    label: &'static str,
    event: Option<Ui>,
    pressed: bool,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let ink = if pressed {
        rgb(0xff9aa7)
    } else {
        rgb(0x8be5ba)
    };
    let ink = if event.is_some() {
        ink
    } else {
        mix(ink, c.bg, 0.45)
    };
    let button = button(
        container(icon(bytes, 19, ink))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(33)
    .height(38)
    .padding(0)
    .on_press_maybe(event)
    .style(toolbar_style(c, pressed));
    hint(
        button,
        app.language.get(label),
        HintPosition::Top,
    )
    .into()
}

fn voice_tile<'a>(
    app: &'a App,
    call: &'a Call,
    user_id: i64,
    video_kind: u8,
    handle: Option<&'a image::Handle>,
    display: String,
    avatar_emoji: String,
    speaking: bool,
    admin_muted: bool,
    self_muted: bool,
    deafened: bool,
    local_muted: bool,
    reconnecting: bool,
    width: f32,
    height: f32,
    is_screen: bool,
    compact: bool,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let own = app.mine().unwrap_or(0);

    let avatar_size = if compact && width < 110.0 {
        width * 0.52
    } else {
        (width * 0.36).clamp(34.0, 54.0)
    };
    let speaking_border = if speaking {
        c.accent
    } else {
        Color::TRANSPARENT
    };
    let avatar_glyph_size = (avatar_size * 0.62).clamp(16.0, 27.0);
    let avatar_content: Element<'a, Ui> = if is_screen {
        text("▣")
            .size(avatar_glyph_size)
            .color(if reconnecting {
                Color { a: 0.35, ..c.text }
            } else {
                c.text
            })
            .into()
    } else {
        let emoji = emoji_text(avatar_emoji.clone()).size(avatar_glyph_size);
        container(emoji)
            .style(move |_| container::Style {
                text_color: Some(if reconnecting {
                    Color { a: 0.35, ..c.text }
                } else {
                    c.text
                }),
                ..Default::default()
            })
            .into()
    };
    let avatar_fill = if reconnecting {
        Color {
            a: 0.35,
            ..c.bg_hover
        }
    } else {
        c.bg_hover
    };
    let avatar_box = ring_box(c, avatar_size, 12.0, speaking_border, avatar_fill, avatar_content);

    let media_layer: Element<'a, Ui> = if let Some(handle) = handle {
        if is_screen {
            container(
                image(handle.clone())
                    .width(width)
                    .height(height)
                    .content_fit(ContentFit::Contain),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(move |_| container::Style {
                background: Some(rgb(0x000000).into()),
                ..Default::default()
            })
            .into()
        } else {
            container(
                image(handle.clone())
                    .width(width)
                    .height(height)
                    .content_fit(ContentFit::Cover),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into()
        }
    } else {
        container(avatar_box)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into()
    };

    // name pill bottom-left
    let label_text = if is_screen {
        display.clone()
    } else {
        display.clone()
    };
    let nick: Element<'a, Ui> = if is_screen {
        text(label_text)
            .size(11)
            .color(Color::WHITE)
            .wrapping(iced::widget::text::Wrapping::None)
            .into()
    } else {
        button(
            text(label_text)
                .size(11)
                .color(Color::WHITE)
                .wrapping(iced::widget::text::Wrapping::None),
        )
        .padding([2, 6])
        .on_press(Ui::Profile(user_id, ProfileAnchor::Voice))
        .style(move |_, _| button::Style {
            background: Some(Background::Color(Color { a: 0.82, ..c.bg }.into())),
            text_color: Color::WHITE,
            border: Border::default(),
            shadow: Shadow::default(),
            ..button::Style::default()
        })
        .into()
    };
    let has_icon = !is_screen && (admin_muted || deafened || self_muted || local_muted);
    let mut name_row = row![container(nick)
        .max_width((width - if has_icon { 57.0 } else { 14.0 }).max(30.0))
        .clip(true)]
    .spacing(5)
    .align_y(Alignment::Center);
    if has_icon {
        let (bytes, title_key, tint) = if deafened {
            (
                svg_bytes!("headphones_off"),
                "Turned off sound and mic",
                rgb(0xff9aa7),
            )
        } else if admin_muted {
            (
                svg_bytes!("mic_off"),
                "Microphone muted by moderator",
                c.danger,
            )
        } else if self_muted {
            (svg_bytes!("mic_off"), "Microphone off", rgb(0xff9aa7))
        } else {
            (svg_bytes!("mic_off"), "Muted for you", rgb(0xff9aa7))
        };
        name_row = name_row.push(hint(
            icon(bytes, 15, tint),
            t.get(title_key),
            HintPosition::Bottom,
        ));
    }
    let name_pill =
        container(
            container(name_row)
                .padding([2, 6])
                .style(move |_| container::Style {
                    background: Some(c.bg_darker.into()),
                    border: Border::default().rounded(c.radius(12.0)),
                    ..Default::default()
                }),
        )
        .padding(iced::Padding {
            top: 0.0,
            right: 0.0,
            bottom: 7.0,
            left: 7.0,
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Start)
        .align_y(Alignment::End);

    let mut layers: Vec<Element<'a, Ui>> = vec![media_layer];
    if call.hover_tile == Some((user_id, video_kind)) && video_kind == 1 && handle.is_some() {
        layers.push(
            container(
                container(
                    container(text("⤢").size(14).line_height(1.0).color(Color::WHITE))
                        .width(30)
                        .height(30)
                        .center_x(Length::Fill)
                        .center_y(Length::Fill)
                        .style(move |_| container::Style {
                            background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.55).into()),
                            border: Border {
                                color: Color::from_rgba(1.0, 1.0, 1.0, 0.22),
                                width: 1.0,
                                radius: c.radius(10.0).into(),
                            },
                            ..Default::default()
                        }),
                )
                .padding(10)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::End)
                .align_y(Alignment::Start),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
        );
    }
    if reconnecting && !is_screen {
        let dot = |phase: f32| -> Element<'a, Ui> {
            let alpha = 0.25 + 0.75 * ((app.anim * 1.3 + phase).sin() + 1.0) / 2.0;
            container(Space::new(6.0, 6.0))
                .style(move |_| container::Style {
                    background: Some(
                        Color {
                            a: alpha,
                            ..Color::WHITE
                        }
                        .into(),
                    ),
                    border: Border::default().rounded(3),
                    ..Default::default()
                })
                .into()
        };
        layers.push(
            container(
                row![dot(0.0), dot(0.7), dot(1.4)]
                    .spacing(5)
                    .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into(),
        );
    }
    layers.push(name_pill.into());
    let stack = stack![].width(Length::Fill).height(Length::Fill);
    let mut stack = stack;
    for layer in layers {
        stack = stack.push(layer);
    }
    let tile = container(stack)
        .width(width)
        .height(if compact && !matches!(video_kind, 1 | 2) {
            width
        } else {
            height
        })
        .clip(true)
        .style(move |_| container::Style {
            background: Some(if is_screen { rgb(0x000000) } else { c.surface }.into()),
            border: Border {
                color: if speaking { c.accent } else { c.border },
                width: 1.0,
                radius: c.radius(16.0).into(),
            },
            ..Default::default()
        });
    let mut area = mouse_area(tile)
        .on_enter(Ui::Hover(Some((user_id, video_kind))))
        .on_exit(Ui::Hover(None));
    if is_screen {
        area = area.on_press(Ui::ScreenFocus(Some(user_id)));
    } else if video_kind == 1 && handle.is_some() {
        area = area.on_press(Ui::ZoomCamera(user_id));
    }
    if !is_screen && user_id != own && user_id != 0 {
        area = area.on_right_press(Ui::OpenDialog(Dialog::ParticipantMenu(user_id)));
    }
    area.into()
}

fn call_participants(call: &Call, own: i64, app: &App) -> Vec<belka_protocol::VoiceUser> {
    let mut own_member = call
        .roster
        .iter()
        .find(|member| member.user_id == own && own != 0)
        .cloned()
        .unwrap_or_else(|| {
            let username = app
                .session_username()
                .unwrap_or_else(|| app.language.get("You").to_owned());
            belka_protocol::VoiceUser {
                user_id: own,
                username,
                display_name: String::new(),
                avatar_emoji: String::new(),
                speaking: call.speaking.contains(&own),
                admin_muted: app.controls.admin_muted.load(Ordering::Relaxed),
                self_muted: app.controls.muted.load(Ordering::Relaxed),
                deafened: app.controls.deafened.load(Ordering::Relaxed),
                ..Default::default()
            }
        });
    own_member.speaking = own_member.speaking || call.speaking.contains(&own);
    let mut current = vec![own_member];
    for member in &call.roster {
        if member.user_id != own && member.user_id != 0 {
            current.push(member.clone());
        }
    }
    current
}

fn video_aspect(handle: &image::Handle) -> f32 {
    match handle {
        image::Handle::Rgba { width, height, .. } if *height > 0 => *width as f32 / *height as f32,
        _ => 16.0 / 9.0,
    }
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
    let compact = call.direct;
    let panel_height = if compact {
        (app.window_height * 0.43).clamp(115.0, 6000.0)
    } else {
        (app.window_height - 132.0).max(160.0)
    };
    let current = call_participants(call, own, app);
    let has_roster = |id: i64, kind: u8| -> bool {
        if id == own && id != 0 {
            match kind {
                1 => call.captures.contains_key(&Source::Camera),
                2 => call.captures.contains_key(&Source::Screen),
                _ => false,
            }
        } else {
            call.video.contains_key(&(id, kind))
        }
    };
    let camera_on = |id: i64| -> bool {
        has_roster(id, 1)
            || call.video.contains_key(&(id, 1))
            || call
                .remote_media
                .get(&id)
                .is_some_and(|(camera, _)| *camera)
    };
    let screen_on = |id: i64| -> bool {
        has_roster(id, 2)
            || call.video.contains_key(&(id, 2))
            || call
                .remote_media
                .get(&id)
                .is_some_and(|(_, screen)| *screen)
    };
    let focus_screen = call.screen_focus.filter(|id| screen_on(*id));
    let cameras: Vec<i64> = current
        .iter()
        .map(|member| member.user_id)
        .filter(|id| camera_on(*id))
        .collect();
    let show_camera_grid = call.show_camera_grid && !cameras.is_empty();
    let automatic_camera = if call.direct && !show_camera_grid {
        cameras
            .iter()
            .copied()
            .find(|id| *id != own)
            .or_else(|| cameras.first().copied())
    } else {
        None
    };
    let camera_focus = call
        .camera_focus
        .filter(|id| camera_on(*id))
        .or(automatic_camera);
    let stage_screen = focus_screen.is_some();
    let stage = focus_screen.is_some() || camera_focus.is_some();
    let stage_target = focus_screen.or(camera_focus);

    // Ordered participant list: when a stage is open the stage owner moves to the bottom of the strip.
    let mut ordered = current.clone();
    if stage && ordered.len() > 1 {
        ordered.rotate_left(1);
    }

    let strip_width = ((app.window_width - 323.05) * 57.0 / 228.0)
        .clamp(90.3, 165.0)
        .min(165.0);
    let base_width = if compact {
        (app.window_width * 18.0 / 100.0).clamp(82.0, 160.0)
    } else {
        (app.window_width * 24.0 / 100.0).clamp(110.0, 270.0)
    };
    let focus_tile_width = strip_width.max(80.0);
    let tile_width = if stage { focus_tile_width } else { base_width };
    let mut tile_elements: Vec<Element<'a, Ui>> = Vec::new();
    for member in &ordered {
        let id = member.user_id;
        let display_name = if member.display_name.is_empty() {
            member.username.clone()
        } else {
            member.display_name.clone()
        };
        let display_name = if id == own && display_name.is_empty() {
            t.get("You").to_owned()
        } else {
            display_name
        };
        let cam = camera_on(id);
        let scr = screen_on(id);
        let speaking = (member.speaking || call.speaking.contains(&id)) && !scr;
        let local_muted = call.playback.is_muted(id);
        let reconnecting = member.reconnecting || (id == own && !app.connected);
        if cam {
            let handle = call.video.get(&(id, 1)).map(|(_, handle)| handle);
            let layout_kind = if handle.is_some() { 1 } else { 0 };
            let width = if stage { tile_width } else { base_width };
            let height = if layout_kind == 0 && compact && !stage {
                width
            } else if stage {
                tile_width * 9.0 / 16.0
            } else {
                base_width * 9.0 / 16.0
            };
            tile_elements.push(voice_tile(
                app,
                call,
                id,
                layout_kind,
                handle,
                display_name.clone(),
                avatar_for(&member.avatar_emoji, "👤"),
                speaking,
                member.admin_muted,
                member.self_muted,
                member.deafened,
                local_muted,
                reconnecting,
                width,
                height,
                false,
                compact && !stage,
            ));
        }
        if scr && focus_screen != Some(id) {
            let handle = call.video.get(&(id, 2)).map(|(_, handle)| handle);
            let aspect = handle.map_or(16.0 / 9.0, video_aspect);
            let screen_width = if stage { tile_width } else { base_width };
            let screen_height = (screen_width / aspect.max(0.2)).clamp(90.0, 360.0);
            tile_elements.push(voice_tile(
                app,
                call,
                id,
                2,
                handle,
                format!("{} · {}", t.get("Watch screen"), display_name),
                "▣".into(),
                false,
                member.admin_muted,
                member.self_muted,
                member.deafened,
                local_muted,
                false,
                screen_width,
                screen_height,
                true,
                compact && !stage,
            ));
        }
        if !cam && !scr {
            let width = if stage { tile_width } else { base_width };
            let height = if compact && !stage {
                width
            } else if stage {
                tile_width * 9.0 / 16.0
            } else {
                base_width * 9.0 / 16.0
            };
            tile_elements.push(voice_tile(
                app,
                call,
                id,
                0,
                None,
                display_name.clone(),
                avatar_for(&member.avatar_emoji, "👤"),
                speaking,
                member.admin_muted,
                member.self_muted,
                member.deafened,
                local_muted,
                reconnecting,
                width,
                height,
                false,
                compact && !stage,
            ));
        }
    }

    let tiles_layer: Element<'a, Ui> = if stage {
        let stage_member = current
            .iter()
            .find(|member| Some(member.user_id) == stage_target)
            .cloned()
            .unwrap_or_default();
        let target = stage_target.unwrap_or(0);
        let display_name = if stage_member.display_name.is_empty() {
            stage_member.username.clone()
        } else {
            stage_member.display_name.clone()
        };
        let stage_media: Element<'a, Ui> = if stage_screen {
            if let Some((_, handle)) = call.video.get(&(target, 2)) {
                container(
                    image(handle.clone())
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .content_fit(ContentFit::Contain),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(rgb(0x000000).into()),
                    ..Default::default()
                })
                .into()
            } else {
                container(text(t.get("Waiting for image…")).size(13).color(c.muted))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .into()
            }
        } else {
            let mid = if target == own { own } else { target };
            let handle = call.video.get(&(mid, 1)).map(|(_, handle)| handle);
            if let Some(handle) = handle {
                container(
                    image(handle.clone())
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .content_fit(ContentFit::Cover),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
            } else {
                let speaking = stage_member.speaking || call.speaking.contains(&target);
                let avatar =
                    container(emoji_text(avatar_for(&stage_member.avatar_emoji, "👤")).size(27))
                        .width(54)
                        .height(54)
                        .align_x(Alignment::Center)
                        .align_y(Alignment::Center)
                        .style(move |_| container::Style {
                            background: Some(c.bg_hover.into()),
                            border: Border {
                                color: if speaking {
                                    c.accent
                                } else {
                                    Color::TRANSPARENT
                                },
                                width: 2.0,
                                radius: c.radius(12.0).into(),
                            },
                            ..Default::default()
                        });
                stack![
                    container(avatar)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .center_x(Length::Fill)
                        .center_y(Length::Fill),
                    container(
                        container(text(t.get("Waiting for image…")).size(13).color(c.muted))
                            .padding([6, 10])
                            .style(move |_| container::Style {
                                background: Some(c.surface.into()),
                                border: Border::default().rounded(c.radius(12.0)),
                                ..Default::default()
                            }),
                    )
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::End)
                    .padding(iced::Padding {
                        top: 0.0,
                        right: 0.0,
                        bottom: 16.0,
                        left: 0.0,
                    }),
                ]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
            }
        };
        let stage_box = container(
            container(stage_media)
                .width(Length::Fill)
                .height(Length::Fill)
                .clip(true)
                .style(move |_| container::Style {
                    background: Some(mix(c.bg, rgb(0x000000), 0.08).into()),
                    border: Border {
                        color: c.border,
                        width: 0.0,
                        radius: c.radius(16.0).into(),
                    },
                    ..Default::default()
                }),
        )
        .width(Length::Fill)
        .height(Length::Fill);
        let mut strip = column![].spacing(12).width(Length::Fill);
        for tile in tile_elements {
            strip = strip.push(tile);
        }
        let tiles_strip = container(
            clean_scrollable(container(strip).width(Length::Fill))
                .height(Length::Fill)
                .width(Length::Fill),
        )
        .width(strip_width)
        .height(Length::Fill);
        let row = row![stage_box, tiles_strip]
            .spacing(12)
            .width(Length::Fill)
            .height(Length::Fill);
        container(row)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(iced::Padding {
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            })
            .into()
    } else {
        let tile_count = tile_elements.len();
        let panel_width = (app.window_width - 324.0).max(240.0);
        let columns = (((panel_width - 28.0 + 12.0) / (base_width + 12.0)).floor() as usize).max(1);
        let rows = tile_count.div_ceil(columns).max(1);
        let tile_height_est = if compact {
            base_width
        } else {
            base_width * 9.0 / 16.0
        };
        let grid_height = rows as f32 * tile_height_est + rows.saturating_sub(1) as f32 * 12.0;
        let top_pad = ((panel_height - grid_height - 28.0) / 2.0).max(14.0);
        let mut iter = tile_elements.into_iter();
        let mut grid = column![]
            .spacing(12)
            .width(Length::Fill)
            .align_x(Alignment::Center);
        loop {
            let mut line = row![].spacing(12).align_y(Alignment::Center);
            let mut count = 0usize;
            for _ in 0..columns {
                if let Some(tile) = iter.next() {
                    line = line.push(tile);
                    count += 1;
                } else {
                    break;
                }
            }
            if count == 0 {
                break;
            }
            grid = grid.push(
                container(line)
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            );
            if count < columns {
                break;
            }
        }
        let content = container(grid).width(Length::Fill).padding(iced::Padding {
            top: top_pad,
            right: 14.0,
            bottom: 14.0,
            left: 14.0,
        });
        container(
            clean_scrollable(content)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    };

    // The stage focus/spotlight is rendered above tiles through a dedicated box.
    let stage_overlay: Option<Element<'a, Ui>> = None;
    let _ = stage_overlay;

    // Call/screen-share emoji reactions were removed in 1.0.

    // Toolbar bottom-centered, hidden until panel hover/focus.
    let toolbar_visible = call.panel_hovered || call.panel_focus;
    let toolbar_layer: Element<'a, Ui> = if toolbar_visible {
        let camera_on = call.captures.contains_key(&Source::Camera) || own == 0 && false;
        let screen_on = call.captures.contains_key(&Source::Screen);
        let muted = app.controls.muted.load(Ordering::Relaxed);
        let deafened = app.controls.deafened.load(Ordering::Relaxed);
        let admin_muted = call.admin_muted || app.controls.admin_muted.load(Ordering::Relaxed);
        let mic_pressed = muted || deafened || admin_muted;
        let mic_event = (!deafened && !admin_muted).then_some(Ui::Mic);
        let ptt_held = app.controls.ptt_held.load(Ordering::Relaxed);
        let mut buttons = row![].spacing(5).align_y(Alignment::Center);
        buttons = buttons.push(toolbar_button(
            app,
            svg_bytes!("mic"),
            "Microphone",
            mic_event,
            mic_pressed,
        ));
        buttons = buttons.push(toolbar_button(
            app,
            svg_bytes!("headphones"),
            "Deafen",
            Some(Ui::Deafen),
            deafened,
        ));
        if app.settings.push_to_talk {
            let c_ink = if ptt_held {
                rgb(0xff9aa7)
            } else {
                rgb(0x8be5ba)
            };
            let ptt_bg = if ptt_held {
                c.danger_surface
            } else {
                Color::from_rgba(66.0 / 255.0, 211.0 / 255.0, 146.0 / 255.0, 0.10)
            };
            let ptt_border = if ptt_held {
                Color::from_rgba(255.0 / 255.0, 101.0 / 255.0, 122.0 / 255.0, 0.25)
            } else {
                Color::from_rgba(66.0 / 255.0, 211.0 / 255.0, 146.0 / 255.0, 0.22)
            };
            let ptt = mouse_area(
                container(icon(svg_bytes!("mic"), 19, c_ink))
                    .width(33)
                    .height(38)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(move |_| container::Style {
                        background: Some(ptt_bg.into()),
                        border: Border {
                            color: ptt_border,
                            width: 1.0,
                            radius: c.radius.into(),
                        },
                        ..Default::default()
                    }),
            )
            .on_press(Ui::Ptt(true))
            .on_release(Ui::Ptt(false))
            .on_exit(Ui::Ptt(false));
            buttons = buttons.push(hint(
                ptt,
                t.get("Hold to talk"),
                HintPosition::Top,
            ));
        }
        let can_capture = call.video_ready();
        buttons = buttons.push(toolbar_button(
            app,
            svg_bytes!("video"),
            "Camera",
            can_capture.then_some(Ui::Capture(Source::Camera)),
            camera_on,
        ));
        let screen_event = if !can_capture {
            None
        } else if screen_on {
            Some(Ui::Capture(Source::Screen))
        } else {
            Some(Ui::OpenDialog(Dialog::ScreenPicker))
        };
        buttons = buttons.push(toolbar_button(
            app,
            svg_bytes!("screen"),
            "Share screen",
            screen_event,
            screen_on,
        ));
        buttons = buttons.push(toolbar_button(
            app,
            svg_bytes!("settings"),
            "Sound and video",
            Some(Ui::OpenDialog(Dialog::MediaSettings)),
            false,
        ));
        let leave_label = if call.group && call.direct {
            "Leave group call"
        } else if call.direct {
            "End call"
        } else {
            "Leave voice channel"
        };
        buttons = buttons.push(toolbar_button(
            app,
            svg_bytes!("hangup"),
            leave_label,
            Some(Ui::Hangup),
            true,
        ));
        buttons = buttons.push(toolbar_button(
            app,
            svg_bytes!("add_friend"),
            "Add friend to call",
            Some(Ui::OpenDialog(Dialog::CallInvitePicker)),
            false,
        ));
        let pill = container(buttons)
            .padding(5)
            .style(move |_| container::Style {
                background: Some(c.surface.into()),
                border: Border::default().rounded(c.radius(14.0)),
                ..Default::default()
            });
        container(pill)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::End)
            .padding(iced::Padding {
                top: 0.0,
                right: 0.0,
                bottom: 12.0,
                left: 0.0,
            })
            .into()
    } else {
        container(Space::new(Length::Fill, Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    };

    // Focus close button, visible on hover/focus like the toolbar.
    let close_layer: Option<Element<'a, Ui>> = if stage && toolbar_visible && stage_target.is_some()
    {
        let (label_key, event) = if stage_screen {
            ("Collapse screen", Ui::StageCloseScreen)
        } else {
            ("All participants", Ui::StageCloseCamera)
        };
        Some(
            container(
                container(hint(
                    button(
                        container(icon(svg_bytes!("grid"), 18, rgb(0x8be5ba)))
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .center_x(Length::Fill)
                            .center_y(Length::Fill),
                    )
                    .width(36)
                    .height(36)
                    .padding(0)
                    .on_press(event)
                    .style(move |_, status| {
                        let (fill, border, ink) = match status {
                            button::Status::Hovered => (
                                Color::from_rgba(66.0 / 255.0, 211.0 / 255.0, 146.0 / 255.0, 0.18),
                                Color::from_rgba(66.0 / 255.0, 211.0 / 255.0, 146.0 / 255.0, 0.46),
                                rgb(0x9cf0c6),
                            ),
                            button::Status::Pressed => (
                                Color::from_rgba(66.0 / 255.0, 211.0 / 255.0, 146.0 / 255.0, 0.24),
                                Color::from_rgba(66.0 / 255.0, 211.0 / 255.0, 146.0 / 255.0, 0.46),
                                rgb(0x8be5ba),
                            ),
                            _ => (
                                Color::from_rgba(66.0 / 255.0, 211.0 / 255.0, 146.0 / 255.0, 0.12),
                                Color::from_rgba(66.0 / 255.0, 211.0 / 255.0, 146.0 / 255.0, 0.28),
                                rgb(0x8be5ba),
                            ),
                        };
                        button::Style {
                            background: Some(Background::Color(fill)),
                            text_color: ink,
                            border: Border {
                                color: border,
                                width: 1.0,
                                radius: if c.square { 0.0.into() } else { 12.0.into() },
                            },
                            shadow: Shadow {
                                color: Color::from_rgba(0.0, 0.0, 0.0, 0.25),
                                offset: iced::Vector::new(0.0, 2.0),
                                blur_radius: 6.0,
                            },
                        }
                    }),
                    t.get(label_key),
                    HintPosition::Bottom,
                ))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::End)
                .align_y(Alignment::Start)
                .padding(iced::Padding {
                    top: 8.0 + 14.0,
                    right: strip_width + 12.0 + 8.0 + 14.0,
                    bottom: 0.0,
                    left: 0.0,
                }),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
        )
    } else {
        None
    };

    let screen_status_layer: Option<Element<'a, Ui>> = if call.screen_status.is_empty() {
        None
    } else {
        Some(
            container(
                container(
                    text(call.screen_status.clone())
                        .size(12)
                        .color(c.text)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                )
                .padding([6, 10])
                .style(move |_| container::Style {
                    background: Some(c.surface.into()),
                    border: Border::default().rounded(c.radius(12.0)),
                    ..Default::default()
                }),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Start)
            .padding(iced::Padding {
                top: 8.0,
                right: 12.0,
                bottom: 0.0,
                left: 12.0,
            })
            .into(),
        )
    };
    let voice_status = voice_status_text(app);
    let call_status_layer: Option<Element<'a, Ui>> = if voice_status.is_empty() {
        None
    } else {
        Some(
            container(
                container(
                    text(voice_status)
                        .size(11)
                        .font(ui_font(Weight::Medium))
                        .color(c.text),
                )
                .padding([5, 9])
                .style(move |_| container::Style {
                    background: Some(c.surface.into()),
                    border: Border::default().rounded(c.radius(12.0)),
                    ..Default::default()
                }),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Start)
            .align_y(Alignment::Start)
            .padding(iced::Padding {
                top: 8.0,
                right: 12.0,
                bottom: 0.0,
                left: 12.0,
            })
            .into(),
        )
    };
    let retry_layer: Option<Element<'a, Ui>> = if call.media_failed {
        Some(
            container(
                column![
                    text(t.get("Media connection failed"))
                        .size(15)
                        .font(ui_font(Weight::Medium))
                        .color(c.text),
                    action(app, "Retry connection", Ui::RetryMedia, ButtonKind::Primary,),
                ]
                .spacing(12)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into(),
        )
    } else {
        None
    };
    let mut layers = stack![container(tiles_layer)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(14)];
    if let Some(signal) = call_status_layer {
        layers = layers.push(signal);
    }
    if let Some(retry) = retry_layer {
        layers = layers.push(retry);
    }
    layers = layers.push(toolbar_layer);
    if let Some(close) = close_layer {
        layers = layers.push(close);
    }
    if let Some(status) = screen_status_layer {
        layers = layers.push(status);
    }
    let stack = layers.width(Length::Fill).height(Length::Fill);
    let panel = container(
        mouse_area(stack)
            .on_enter(Ui::CallPanelHover(true))
            .on_exit(Ui::CallPanelHover(false)),
    )
    .width(Length::Fill)
    .style(flat(c, c.bg));
    if compact {
        let height = (app.window_height * 0.43).clamp(115.0, 6000.0);
        column![
            container(panel).height(Length::Fixed(height)),
            border_px(c, false),
        ]
        .spacing(0)
        .width(Length::Fill)
        .into()
    } else {
        container(panel)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

fn zoom_target(app: &App) -> Option<i64> {
    let call = app.call.as_ref()?;
    if call.phase != CallPhase::Active {
        return None;
    }
    let own = app.mine().unwrap_or(0);
    call.zoom.iter().find_map(|(user, kind)| {
        if *kind != 1 {
            return None;
        }
        let active = if *user == own {
            call.captures.contains_key(&Source::Camera) || call.video.contains_key(&(*user, 1))
        } else {
            call.video.contains_key(&(*user, 1))
        };
        active.then_some(*user)
    })
}

fn zoomed_camera_overlay<'a>(app: &'a App, user: i64) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let Some(call) = &app.call else {
        return Space::new(0, 0).into();
    };
    let member = call_participants(call, app.mine().unwrap_or(0), app)
        .into_iter()
        .find(|member| member.user_id == user);
    let display = member.as_ref().map_or_else(
        || app.language.get("You").to_owned(),
        |member| {
            if member.display_name.is_empty() {
                member.username.clone()
            } else {
                member.display_name.clone()
            }
        },
    );
    let media: Element<'a, Ui> = if let Some((_, handle)) = call.video.get(&(user, 1)) {
        container(
            image(handle.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Cover),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    } else {
        let speaking = member
            .as_ref()
            .is_some_and(|member| member.speaking || call.speaking.contains(&user));
        let avatar = container(
            text(member.as_ref().map_or_else(
                || "👤".to_owned(),
                |member| avatar_for(&member.avatar_emoji, "👤"),
            ))
            .size(54)
            .color(c.text),
        )
        .width(108)
        .height(108)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_| container::Style {
            background: Some(c.bg_hover.into()),
            border: Border {
                color: if speaking {
                    c.accent
                } else {
                    Color::TRANSPARENT
                },
                width: 2.0,
                radius: c.radius(24.0).into(),
            },
            ..Default::default()
        });
        container(avatar)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into()
    };
    let name_pill = container(
        container(
            text(display)
                .size(11)
                .color(Color::WHITE)
                .wrapping(iced::widget::text::Wrapping::None),
        )
        .padding([2, 6])
        .style(move |_| container::Style {
            background: Some(c.bg_darker.into()),
            border: Border::default().rounded(c.radius(12.0)),
            ..Default::default()
        }),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .align_x(Alignment::Start)
    .align_y(Alignment::End)
    .padding(iced::Padding {
        top: 0.0,
        right: 0.0,
        bottom: 16.0,
        left: 16.0,
    });
    let tile = container(
        stack![
            container(media)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(flat(c, rgb(0x000000))),
            name_pill,
        ]
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .clip(true)
    .style(bordered_box(c, rgb(0x000000), c.border, 16.0));
    let tile = mouse_area(tile).on_press(Ui::ZoomCamera(user));
    container(
        container(tile)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(iced::Padding {
                top: (app.window_height * 0.03).max(8.0),
                right: (app.window_width * 0.03).max(8.0),
                bottom: (app.window_height * 0.03).max(8.0),
                left: (app.window_width * 0.03).max(8.0),
            }),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(flat(c, rgb(0x000000)))
    .into()
}

fn web_checkbox<'a>(app: &App, checked: bool, event: Option<Ui>) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let fill = if checked {
        mix(c.surface, c.accent, 0.78)
    } else {
        c.surface
    };
    let border = if checked { c.accent } else { c.border };
    let mark: Element<'a, Ui> = if checked {
        icon(svg_bytes!("check"), 12, c.ink).into()
    } else {
        Space::new(0, 0).into()
    };
    let boxed = container(mark)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill);
    let button = button(boxed)
        .width(18)
        .height(18)
        .padding(0)
        .on_press_maybe(event)
        .style(move |_, status| button::Style {
            background: Some(Background::Color(match status {
                button::Status::Hovered => mix(fill, c.accent, 0.12),
                button::Status::Disabled => mix(fill, c.bg, 0.45),
                _ => fill,
            })),
            text_color: c.ink,
            border: Border {
                color: border,
                width: 1.0,
                radius: if c.square { 0.0.into() } else { 5.0.into() },
            },
            shadow: Shadow::default(),
        });
    button.into()
}

fn settings_check_row<'a>(
    app: &'a App,
    label: &'static str,
    checked: bool,
    event: Option<Ui>,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let row = row![
        web_checkbox(app, checked, None),
        text(app.language.get(label))
            .size(12)
            .color(c.muted)
            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill);
    match event {
        Some(event) => mouse_area(row).on_press(event).into(),
        None => container(row).width(Length::Fill).into(),
    }
}

fn settings_section<'a>(
    app: &'a App,
    title_key: &'static str,
    children: Vec<Element<'a, Ui>>,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let mut items = column![text(app.language.get(title_key).to_uppercase())
        .size(11)
        .font(ui_font(Weight::ExtraBold))
        .color(c.muted)
        .line_height(1.5)]
    .spacing(8)
    .width(Length::Fill);
    for child in children {
        items = items.push(child);
    }
    column![
        border_px(c, false),
        container(items).padding(iced::Padding {
            top: 16.0,
            right: 0.0,
            bottom: 16.0,
            left: 0.0,
        }),
    ]
    .spacing(0)
    .width(Length::Fill)
    .into()
}

fn settings_button<'a>(
    app: &'a App,
    label: &'static str,
    event: Ui,
    primary: bool,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    button(
        container(
            text(app.language.get(label))
                .size(15)
                .font(ui_font(Weight::Medium)),
        )
        .width(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill),
    )
    .height(40)
    .padding([8, 12])
    .width(Length::Fill)
    .on_press(event)
    .style(button_style(
        c,
        if primary {
            ButtonKind::Primary
        } else {
            ButtonKind::Plain
        },
    ))
    .into()
}

/// Website `.secondary.adm-danger` button used in the settings drawer.
fn settings_danger_button<'a>(app: &'a App, label: &'static str, event: Ui) -> Element<'a, Ui> {
    let c = Colors::from(app);
    button(
        container(
            text(app.language.get(label))
                .size(15)
                .font(ui_font(Weight::Medium)),
        )
        .width(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill),
    )
    .height(40)
    .padding([8, 12])
    .width(Length::Fill)
    .on_press(event)
    .style(move |_, status| {
        let (fill, border) = match status {
            button::Status::Hovered => (c.danger_surface, c.danger),
            button::Status::Pressed => (mix(c.surface, c.bg, 0.16), c.danger),
            button::Status::Disabled => (mix(c.surface, c.bg, 0.55), mix(c.danger, c.bg, 0.55)),
            _ => (c.surface, c.danger),
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: if status == button::Status::Disabled {
                mix(c.danger, c.bg, 0.45)
            } else {
                c.danger
            },
            border: Border {
                color: border,
                width: 1.0,
                radius: c.radius.into(),
            },
            shadow: Shadow::default(),
        }
    })
    .into()
}

fn settings_input<'a>(
    app: &'a App,
    label: &'static str,
    value: &str,
    field: Field,
) -> text_input::TextInput<'a, Ui> {
    let c = Colors::from(app);
    text_input(app.language.get(label), value)
        .size(15)
        .padding([10, 12])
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

fn settings_textarea<'a>(
    app: &'a App,
    placeholder_key: &'static str,
    content: &'a iced::widget::text_editor::Content,
    event: fn(iced::widget::text_editor::Action) -> Ui,
    height: f32,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    iced::widget::text_editor(content)
        .placeholder(app.language.get(placeholder_key))
        .size(15)
        .padding([9, 11])
        .height(Length::Fixed(height))
        .on_action(event)
        .style(move |_, status| iced::widget::text_editor::Style {
            background: c.bg.into(),
            border: Border {
                color: if matches!(status, iced::widget::text_editor::Status::Focused) {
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
        .into()
}

fn settings_select<'a>(
    app: &App,
    options: Vec<Choice>,
    selected: Option<Choice>,
    on_select: impl Fn(Choice) -> Ui + 'a,
) -> pick_list::PickList<'a, Choice, Vec<Choice>, Choice, Ui> {
    let c = Colors::from(app);
    pick_list(options, selected, on_select)
        .padding([9, 11])
        .text_size(15)
        .font(ui_font(Weight::Normal))
        .text_shaping(iced::widget::text::Shaping::Advanced)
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
        .menu_style(move |_| iced::overlay::menu::Style {
            background: c.surface.into(),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: c.radius.into(),
            },
            text_color: c.text,
            selected_text_color: c.text,
            selected_background: c.bg_hover.into(),
        })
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
    let drawer_width = (app.window_width * 0.92).min(400.0).max(300.0);

    let close = hint(
        button(
            container(text("×").size(22).line_height(1.0).color(c.text))
                .width(38)
                .height(38)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .width(38)
        .height(38)
        .padding(0)
        .on_press(Ui::Panel(Panel::Chat))
        .style(move |_, status| button::Style {
            background: Some(Background::Color(if status == button::Status::Hovered {
                c.bg_hover
            } else {
                c.surface
            })),
            text_color: c.text,
            border: Border {
                color: if status == button::Status::Hovered {
                    c.accent
                } else {
                    c.border
                },
                width: 1.0,
                radius: c.radius(12.0).into(),
            },
            shadow: Shadow::default(),
        }),
        t.get("Close"),
        HintPosition::Bottom,
    );
    let header = container(
        row![
            text(t.get("Settings"))
                .size(16)
                .font(ui_font(Weight::Medium)),
            horizontal_space(),
            close,
        ]
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .padding(iced::Padding::default().bottom(14))
    .width(Length::Fill);

    let mut sections = column![header].spacing(0).width(Length::Fill);

    // ── Profile ─────────────────────────────────────────────
    let mut profile_children: Vec<Element<'_, Ui>> = Vec::new();
    if let Some(profile) = profile {
        profile_children.push(
            row![
                emoji_text(avatar(&profile.avatar_emoji)).size(15),
                text(if profile.display_name.is_empty() {
                    profile.username.clone()
                } else {
                    profile.display_name.clone()
                })
                .size(15)
                .font(ui_font(Weight::Medium))
                .color(c.text),
                text(if profile.account_no > 0 {
                    format!("#{}", profile.account_no)
                } else {
                    format!("#{}", profile.id)
                })
                .size(12)
                .color(c.muted),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .into(),
        );
    }
    let bio_count = app.bio.chars().count();
    profile_children.push(
        row![
            text(t.get("About me")).size(12).color(c.muted),
            horizontal_space(),
            text(format!("{bio_count} / 100"))
                .size(12)
                .color(if bio_count > 100 { c.danger } else { c.muted }),
        ]
        .width(Length::Fill)
        .into(),
    );
    profile_children.push(settings_textarea(
        app,
        "A few words about yourself. Links are prohibited.",
        &app.bio_editor,
        Ui::BioEditorAction,
        82.0,
    ));
    if let Some(profile) = profile {
        if !profile.badge_url.is_empty() {
            let link_btn = button(
                container(
                    text(profile.badge_url.as_str())
                        .size(13)
                        .color(c.accent)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                )
                .width(Length::Fill),
            )
            .padding(0)
            .width(Length::Fill)
            .on_press_maybe(
                crate::state::external_link(&profile.badge_url)
                    .then(|| Ui::Link(profile.badge_url.clone())),
            )
            .style(move |_, _| button::Style {
                background: None,
                text_color: c.accent,
                border: Border::default(),
                shadow: Shadow::default(),
                ..button::Style::default()
            });
            profile_children.push(
                column![text(t.get("Artist link")).size(12).color(c.muted), link_btn,]
                    .spacing(4)
                    .width(Length::Fill)
                    .into(),
            );
        }
    }
    profile_children.push(settings_button(
        app,
        "Save",
        Ui::Run(Action::UpdateBio(app.bio.trim().to_owned())),
        true,
    ));
    profile_children.push(
        container(
            text(app.settings_status.as_str())
                .size(12)
                .color(c.muted)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
        )
        .width(Length::Fill)
        .height(Length::Fixed(16.0))
        .into(),
    );
    sections = sections.push(settings_section(app, "Profile", profile_children));

    // ── Privacy ─────────────────────────────────────────────
    let own = app.own_raw_status();
    let presence_options = vec![
        Choice::new(t.get("Online"), "online"),
        Choice::new(t.get("Do not disturb"), "dnd"),
        Choice::new(t.get("Invisible"), "invisible"),
    ];
    let presence_selected = presence_options
        .iter()
        .find(|choice| choice.value == own)
        .cloned()
        .or_else(|| presence_options.first().cloned());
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
        .cloned()
        .or_else(|| dm_options.first().cloned());
    sections = sections.push(settings_section(
        app,
        "Privacy",
        vec![
            text(t.get("Presence status"))
                .size(12)
                .color(c.muted)
                .into(),
            settings_select(app, presence_options, presence_selected, |choice| {
                Ui::Run(Action::SetPresence(match choice.value.as_str() {
                    "dnd" => "dnd",
                    "invisible" => "invisible",
                    _ => "online",
                }))
            })
            .width(Length::Fill)
            .into(),
            text(t.get("Who can message me"))
                .size(12)
                .color(c.muted)
                .into(),
            settings_select(app, dm_options, dm_selected, |choice| {
                Ui::DmPolicyChoice(choice.value)
            })
            .width(Length::Fill)
            .into(),
        ],
    ));

    // ── Notifications ───────────────────────────────────────
    sections = sections.push(settings_section(
        app,
        "Notifications",
        vec![settings_button(
            app,
            "Allow notifications",
            Ui::AllowNotifications,
            false,
        )],
    ));

    // ── Voice messages ──────────────────────────────────────
    sections = sections.push(settings_section(
        app,
        "Voice messages",
        vec![settings_check_row(
            app,
            "Autoplay the next voice message",
            app.settings.autoplay,
            Some(Ui::Autoplay(!app.settings.autoplay)),
        )],
    ));

    // ── Interface theme ─────────────────────────────────────
    let mut swatches = row![].spacing(10).align_y(Alignment::Center);
    for (index, title, color) in [
        (0u8, "OLED", 0xd6d6d6u32),
        (1, "Steam 2004", 0x6fae88),
        (2, "Ice", 0x8fb9db),
    ] {
        let selected = app.settings.theme == index;
        let swatch = button(Space::new(Length::Fill, Length::Fill))
            .width(34)
            .height(34)
            .padding(0)
            .on_press(Ui::Theme(index))
            .style(move |_, status| button::Style {
                background: Some(Background::Color(match status {
                    button::Status::Hovered => mix(rgb(color), Color::WHITE, 0.08),
                    _ => rgb(color),
                })),
                text_color: c.text,
                border: Border {
                    color: if selected {
                        rgb(0xd6d6d6)
                    } else {
                        Color::TRANSPARENT
                    },
                    width: 2.0,
                    radius: if c.square { 0.0.into() } else { 10.0.into() },
                },
                shadow: Shadow::default(),
            });
        swatches = swatches.push(hint(
            swatch,
            t.get(title),
            HintPosition::Top,
        ));
    }
    sections = sections.push(settings_section(
        app,
        "Interface theme",
        vec![
            container(swatches)
                .padding(iced::Padding::default().top(10))
                .into(),
            text(
                t.get("Background and accent change together — there is no separate color picker."),
            )
            .size(12)
            .line_height(1.5)
            .color(c.muted)
            .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
            .into(),
            settings_check_row(
                app,
                "Square buttons",
                app.settings.square,
                Some(Ui::Square(!app.settings.square)),
            ),
        ],
    ));

    // ── Nickname ────────────────────────────────────────────
    sections = sections.push(settings_section(
        app,
        "Nickname",
        vec![
            text(t.get("Login stays the same — only the display name changes. Once per hour."))
                .size(12)
                .line_height(1.5)
                .color(c.muted)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                .into(),
            text(t.get("Display name")).size(12).color(c.muted).into(),
            settings_input(app, "2–32 characters", &app.nickname, Field::Nickname)
                .on_submit(Ui::Run(Action::Nickname))
                .width(Length::Fill)
                .into(),
            settings_button(app, "Save nick", Ui::Run(Action::Nickname), false),
        ],
    ));

    // ── Badge ───────────────────────────────────────────────
    let mut badge_children: Vec<Element<'_, Ui>> = Vec::new();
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
        badge_children.push(
            text(t.get(badge_state))
                .size(12)
                .line_height(1.5)
                .color(c.muted)
                .into(),
        );
    }
    badge_children.push(settings_button(
        app,
        "Request a badge",
        Ui::OpenDialog(Dialog::Prompt(PromptState {
            action: PromptAction::BadgeArtistUrl,
            value: String::new(),
        })),
        false,
    ));
    sections = sections.push(settings_section(app, "Badge", badge_children));

    // ── Language ────────────────────────────────────────────
    let language_options = vec![
        Choice::new(format!("{} (auto)", t.get("System")), ""),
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
    sections = sections.push(settings_section(
        app,
        "Language",
        vec![
            text(t.get("Interface language"))
                .size(12)
                .color(c.muted)
                .into(),
            settings_select(app, language_options, language_selected, |choice| {
                let code: &'static str = match choice.value.as_str() {
                    "en" => "en",
                    "ru" => "ru",
                    "zh" => "zh",
                    "hi" => "hi",
                    _ => "",
                };
                Ui::Language(code)
            })
            .width(Length::Fill)
            .into(),
            text(t.get("Applied immediately, without reloading."))
                .size(12)
                .line_height(1.5)
                .color(c.muted)
                .into(),
        ],
    ));

    // ── Administration (admins only) ────────────────────────
    if admin && app.admin_loaded {
        let mut admin_children: Vec<Element<'_, Ui>> = Vec::new();
        for (label, value, field, range, step) in [
            (
                "Message character limit",
                &app.adm_message_limit,
                Field::AdmMessageLimit,
                "50–100000",
                "50",
            ),
            (
                "Messages in chat before cleanup (0 = off)",
                &app.adm_history_limit,
                Field::AdmHistoryLimit,
                "0–100000",
                "50",
            ),
            (
                "Text channels per server",
                &app.adm_text_channels,
                Field::AdmTextChannels,
                "1–100",
                "1",
            ),
            (
                "Voice channels per server",
                &app.adm_voice_channels,
                Field::AdmVoiceChannels,
                "1–100",
                "1",
            ),
            (
                "People in a voice channel",
                &app.adm_voice_limit,
                Field::AdmVoiceLimit,
                "2–200",
                "1",
            ),
            (
                "People in a group call",
                &app.adm_group_limit,
                Field::AdmGroupLimit,
                "2–500",
                "1",
            ),
            (
                "Voice messages per dialog (0 = off)",
                &app.adm_voice_msg_limit,
                Field::AdmVoiceMsgLimit,
                "0–100",
                "1",
            ),
        ] {
            let label_text: &'static str = t.get(label);
            let value: &str = value.as_str();
            let input: text_input::TextInput<'_, Ui> = text_input(range, value)
                .size(15)
                .padding([10, 12])
                .on_input(move |value| {
                    let digits: String = value
                        .chars()
                        .filter(|c| c.is_ascii_digit())
                        .take(6)
                        .collect();
                    Ui::Field(field.clone(), digits)
                })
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
            let input_el: Element<'_, Ui> = input.into();
            admin_children.push(form_field(
                app,
                label,
                column![
                    input_el,
                    text(format!("{range} · {} {step}", t.get("Step")))
                        .size(11)
                        .color(c.muted),
                ]
                .spacing(4)
                .width(Length::Fill)
                .into(),
            ));
        }
        admin_children.push(settings_check_row(
            app,
            "Auto-cleanup every week",
            app.adm_weekly,
            Some(Ui::AdminWeekly(!app.adm_weekly)),
        ));
        admin_children.push(settings_check_row(
            app,
            "Auto-update server from GitHub",
            app.adm_auto_update,
            Some(Ui::AdminAutoUpdate(!app.adm_auto_update)),
        ));
        admin_children.push(settings_check_row(
            app,
            "WebRTC for calls (experimental)",
            app.adm_webrtc,
            Some(Ui::AdminWebrtc(!app.adm_webrtc)),
        ));
        admin_children.push(
            text(t.get("Clients without WebRTC automatically stay on the websocket relay. Android currently always uses the websocket relay."))
                .size(12)
                .line_height(1.5)
                .color(c.muted)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                .into(),
        );
        admin_children.push(settings_button(app, "Save limits", Ui::SaveAdmin, true));
        let clear = button(
            container(
                text(t.get("Clear all messages now"))
                    .size(15)
                    .font(ui_font(Weight::Medium)),
            )
            .width(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
        )
        .height(40)
        .padding([8, 12])
        .width(Length::Fill)
        .on_press(Ui::Confirm(Action::AdminCleanup))
        .style(move |_, status| button::Style {
            background: Some(Background::Color(if status == button::Status::Hovered {
                c.danger_surface
            } else {
                c.surface
            })),
            text_color: c.danger,
            border: Border {
                color: c.danger,
                width: 1.0,
                radius: c.radius.into(),
            },
            shadow: Shadow::default(),
        });
        admin_children.push(
            container(clear)
                .padding(iced::Padding::default().top(8))
                .into(),
        );
        admin_children.push(settings_button(
            app,
            "Check GitHub updates now",
            Ui::CheckUpdate,
            false,
        ));
        admin_children.push(settings_button(
            app,
            "Install GitHub updates",
            Ui::Confirm(Action::InstallUpdate),
            true,
        ));
        admin_children.push(
            container(
                text(app.admin_status.as_str())
                    .size(12)
                    .color(c.muted)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            )
            .width(Length::Fill)
            .height(Length::Fixed(16.0))
            .into(),
        );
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
                admin_children.push(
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
                    .size(12)
                    .color(c.muted)
                    .into(),
                );
            }
            admin_children.push(
                text(t.get(if check.github_token_configured {
                    "GitHub token configured"
                } else {
                    "GitHub token not configured"
                }))
                .size(12)
                .color(c.muted)
                .into(),
            );
        }
        sections = sections.push(settings_section(app, "Administration", admin_children));
    }

    // ── Account ─────────────────────────────────────────────
    sections = sections.push(settings_section(
        app,
        "Account",
        vec![
            settings_button(app, "Log out", Ui::Logout, false),
            settings_danger_button(app, "Delete account", Ui::OpenDialog(Dialog::DeleteAccount)),
        ],
    ));

    // ── Sound and video ─────────────────────────────────────
    sections = sections.push(settings_section(
        app,
        "Sound and video",
        vec![settings_button(
            app,
            "Devices, noise reduction, push-to-talk",
            Ui::OpenDialog(Dialog::MediaSettings),
            false,
        )],
    ));

    // Native connection switcher stays available as a compact footer below
    // the website-parity sections (v0.4.2 server picker requirement).
    let connection_footer = container(
        column![
            text(app.language.current_connection(
                t.get(network_name(app.settings.network)),
                instance.as_deref(),
            ))
            .size(11)
            .color(c.muted),
            text(t.get(explanation))
                .size(11)
                .color(c.muted)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            row![
                link_button(
                    app,
                    app.language.switch_to(t.get(network_name(other))),
                    Ui::SwitchNetwork,
                ),
                link_button(
                    app,
                    t.get("Switch instance").to_owned(),
                    Ui::Panel(Panel::Instances)
                ),
            ]
            .spacing(6)
            .wrap(),
        ]
        .spacing(4)
        .width(Length::Fill),
    )
    .padding(iced::Padding {
        top: 12.0,
        right: 0.0,
        bottom: 12.0,
        left: 0.0,
    })
    .width(Length::Fill);
    let drawer = container(
        column![
            container(
                clean_scrollable(container(sections).padding(18).width(Length::Fill))
                    .height(Length::Fill)
                    .width(Length::Fill)
            )
            .height(Length::Fill)
            .width(Length::Fill),
            container(connection_footer)
                .padding(iced::Padding {
                    top: 0.0,
                    right: 18.0,
                    bottom: 8.0,
                    left: 18.0,
                })
                .width(Length::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(drawer_width)
    .height(Length::Fill)
    .style(flat(c, c.bg));
    row![border_px(c, true), drawer].height(Length::Fill).into()
}

fn console_row<'a>(app: &App, content: Element<'a, Ui>) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let radius = c.radius(14.0);
    // The member/role list was still using iced's stroked 1px rounded border.
    // Use two opaque filled quads, like ring_box, but with intrinsic height.
    // Reserve the original total padding (8px vertical, 10px horizontal).
    container(
        container(content)
            .padding([7, 9])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(c.raised.into()),
                border: Border::default().rounded((radius - 1.0).max(0.0)),
                ..Default::default()
            }),
    )
    .padding(1)
    .width(Length::Fill)
    .style(move |_| container::Style {
        background: Some(c.border.into()),
        border: Border::default().rounded(radius),
        ..Default::default()
    })
    .into()
}

fn console_status_line<'a>(app: &'a App, message: &'a str, error: bool) -> Element<'a, Ui> {
    let c = Colors::from(app);
    text(message)
        .size(12)
        .color(if error { c.danger } else { c.muted })
        .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
        .into()
}

fn console_member_tag<'a>(app: &App, label: String) -> Element<'a, Ui> {
    let c = Colors::from(app);
    container(text(label).size(11).color(c.muted))
        .padding([1, 6])
        .style(move |_| container::Style {
            border: Border {
                color: c.border,
                width: 1.0,
                radius: c.radius(0.0).into(),
            },
            ..Default::default()
        })
        .into()
}

fn form_field<'a>(
    app: &'a App,
    label_text: &'static str,
    field: Element<'a, Ui>,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    column![
        text(app.language.get(label_text)).size(12).color(c.muted),
        field,
    ]
    .spacing(6)
    .width(Length::Fill)
    .into()
}

fn secondary_natural<'a>(app: &'a App, label: String, event: Ui) -> button::Button<'a, Ui> {
    let c = Colors::from(app);
    button(centered(text(label).size(15).font(ui_font(Weight::Medium))))
        .height(40)
        .padding([8, 12])
        .on_press(event)
        .style(button_style(c, ButtonKind::Plain))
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
        Action::AdminDeleteUser(_, _) => ("Delete this account?", "Delete account"),
        Action::RemoveBadge(_, _, _) => ("Remove this badge from the user?", "Remove"),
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

fn modal<'a>(app: &'a App, dialog: &'a Dialog) -> (Element<'a, Ui>, f32) {
    let c = Colors::from(app);
    let t = app.language;
    let mine = app.mine();
    let profile = app.lists.profile.as_ref();
    let is_admin = profile.is_some_and(|profile| profile.is_admin);
    let inner: Element<'a, Ui> = match dialog {
        Dialog::Attach => column![
            text(t.get("Public file sharing"))
                .size(16)
                .font(ui_font(Weight::Medium)),
            container(
                text(t.get("File will be uploaded to public external file host. It will not be encrypted with Belka end-to-end encryption and may be accessible to anyone with link. Belka does not store files itself: due to server infrastructure limits there is no own encrypted file storage yet. Do not send confidential files."))
                    .size(15)
                    .line_height(1.5)
                    .color(c.text)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            )
            .padding(iced::Padding::default().top(14)),
            container(
                row![
                    action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                    action(app, "Continue", Ui::Upload, ButtonKind::Primary),
                ]
                .spacing(14),
            )
            .width(Length::Fill)
            .align_x(Alignment::End)
            .padding(iced::Padding::default().top(22)),
        ]
        .spacing(0)
        .width(Length::Fill)
        .into(),
        Dialog::RecordVoice => column![
            text(app.language.get("Voice recordings are not end-to-end encrypted. Recording sends automatically after 30 seconds.")).size(16),
            row![action(app, "Start recording", Ui::StartRecording, ButtonKind::Primary),
                action(app, "Cancel", Ui::Close, ButtonKind::Plain)].spacing(10).wrap(),
        ].spacing(14).into(),
        Dialog::InviteGroup(room) => column![
            text(t.get("Invite to group"))
                .size(16)
                .font(ui_font(Weight::Medium)),
            container(
                column![
                    text(t.get("Username")).size(12).color(c.muted),
                    container(input(app, "Username", &app.group_user, Field::GroupUser))
                        .padding(iced::Padding::default().top(6)),
                ]
                .spacing(0)
                .width(Length::Fill),
            )
            .padding(iced::Padding::default().top(14))
            .width(Length::Fill),
            container(
                row![
                    action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                    action(
                        app,
                        "Invite",
                        Ui::Run(Action::InviteToGroup(*room)),
                        ButtonKind::Primary,
                    ),
                ]
                .spacing(14),
            )
            .width(Length::Fill)
            .align_x(Alignment::End)
            .padding(iced::Padding::default().top(22)),
        ]
        .spacing(0)
        .width(Length::Fill)
        .into(),
        Dialog::Totp { enabled, secret } => {
            let instructions = if *enabled {
                "To disable, enter your password and a new code from the app."
            } else if secret.is_some() {
                "Add the key to your authenticator: TOTP, 6 digits, 30 seconds. Then enter the code."
            } else {
                "An authenticator app will create one-time codes for signing in. Save the key: without it access cannot be restored."
            };
            let password_input: text_input::TextInput<'_, Ui> = text_input("", &*app.password)
                .secure(true)
                .size(15)
                .padding([8, 8])
                .on_input(|value| Ui::Field(Field::Password, value))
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
            let mut fields = column![
                text(t.get("Two-factor authentication"))
                    .size(16)
                    .font(ui_font(Weight::Medium)),
                container(text(t.get(instructions)).size(15).color(c.text))
                    .padding(iced::Padding::default().top(12)),
            ]
            .spacing(0)
            .width(Length::Fill);
            if let Some(secret) = secret {
                fields = fields.push(
                    container(
                        text(secret.as_str())
                            .size(15)
                            .color(c.accent)
                            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                    )
                    .padding(iced::Padding::default().top(12))
                    .width(Length::Fill),
                );
            }
            fields = fields.push(
                container(
                    column![
                        text(t.get("Password")).size(15).color(c.text),
                        container(password_input).padding(iced::Padding::default().top(4)),
                    ]
                    .spacing(0)
                    .width(Length::Fill),
                )
                .padding(iced::Padding::default().top(12))
                .width(Length::Fill),
            );
            if *enabled || secret.is_some() {
                let code_input: text_input::TextInput<'_, Ui> = text_input("", &*app.totp)
                    .size(15)
                    .padding([8, 8])
                    .on_input(|value| Ui::Field(Field::Totp, value))
                    .on_submit(Ui::ConfigureTotp(if *enabled {
                        TotpAction::Disable
                    } else {
                        TotpAction::Enable
                    }))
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
                fields = fields.push(
                    container(
                        column![
                            text(t.get("Code from app")).size(15).color(c.text),
                            container(code_input).padding(iced::Padding::default().top(4)),
                        ]
                        .spacing(0)
                        .width(Length::Fill),
                    )
                    .padding(iced::Padding::default().top(12))
                    .width(Length::Fill),
                );
            }
            fields = fields.push(
                container(
                    text(app.totp_status.as_str())
                        .size(13)
                        .color(rgb(0xff8291))
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                )
                .padding(iced::Padding::default().top(8))
                .width(Length::Fill),
            );
            let (label, action_type) = if *enabled {
                ("Disable two-factor authentication", TotpAction::Disable)
            } else if secret.is_some() {
                ("Enable two-factor authentication", TotpAction::Enable)
            } else {
                ("Show setup key", TotpAction::Prepare)
            };
            let code_ok = !(*enabled || secret.is_some())
                || (app.totp.len() == 6 && app.totp.bytes().all(|b| b.is_ascii_digit()));
            let can_submit = !app.totp_busy && !app.password.is_empty() && code_ok;
            let submit = button(
                container(
                    text(t.get(label))
                        .size(15)
                        .font(ui_font(Weight::Medium)),
                )
                .center_x(Length::Fill)
                .center_y(Length::Fill),
            )
            .height(40)
            .padding([8, 12])
            .on_press_maybe(can_submit.then_some(Ui::ConfigureTotp(action_type)))
            .style(button_style(c, ButtonKind::Primary));
            let close = button(
                container(text(t.get("Close")).size(15).font(ui_font(Weight::Medium)))
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            )
            .height(40)
            .padding([8, 12])
            .on_press(Ui::Close)
            .style(button_style(c, ButtonKind::Plain));
            fields = fields.push(
                container(row![submit, close].spacing(14).wrap())
                    .padding(iced::Padding {
                        top: 14.0,
                        right: 0.0,
                        bottom: 0.0,
                        left: 0.0,
                    })
                    .width(Length::Fill),
            );
            fields.into()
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
            let mut body = column![].spacing(0).width(Length::Fill);
            body = body.push(text(t.get("What's new")).size(19).font(ui_font(Weight::Medium)));
            let patch_list: Element<'a, Ui> = if app.patch_loading && !app.patch_notes_loaded {
                column![
                    container(
                        text(t.get("Loading…")).size(12).color(c.muted)
                    )
                    .padding(iced::Padding::default().top(6))
                ]
                .into()
            } else if !app.patch_error.is_empty() && !app.patch_notes_loaded {
                column![
                    container(
                        text(app.patch_error.as_str())
                            .size(15)
                            .color(c.text)
                            .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                    )
                    .padding(iced::Padding::default().top(6))
                ]
                .into()
            } else if app.patch_notes.is_empty() {
                column![
                    container(
                        text(t.get("No patch notes yet")).size(12).color(c.muted)
                    )
                    .padding(iced::Padding::default().top(6))
                ]
                .into()
            } else {
                let mut notes = column![].spacing(0).width(Length::Fill);
                for note in &app.patch_notes {
                    let heading_text = if note.title.is_empty() && note.version.is_empty() {
                        "Update".to_owned()
                    } else if note.title.is_empty() {
                        note.version.clone()
                    } else if note.version.is_empty() {
                        note.title.clone()
                    } else {
                        format!("{} — {}", note.version, note.title)
                    };
                    let mut article = column![
                        container(
                            text(heading_text)
                                .size(15)
                                .font(ui_font(Weight::Medium))
                                .color(c.text)
                        )
                        .padding(iced::Padding::default().bottom(6)),
                        text(note.body.as_str())
                            .size(13)
                            .line_height(1.45)
                            .color(c.muted)
                            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                    ]
                    .spacing(0)
                    .width(Length::Fill);
                    let editing = app.patch_edit_id == Some(note.id);
                    if editing {
                        article = article
                            .push(
                                container(settings_textarea(
                                    app,
                                    "Text",
                                    &app.patch_edit_editor,
                                    Ui::PatchEditAction,
                                    156.0,
                                ))
                                .padding(iced::Padding::default().top(6))
                                .width(Length::Fill),
                            )
                            .push(
                                container(
                                    action(app, "Save", Ui::PatchEditSave, ButtonKind::Primary),
                                )
                                .padding(iced::Padding::default().top(8))
                                .width(Length::Fill)
                                .align_x(Alignment::Start),
                            );
                    } else if is_admin {
                        article = article.push(
                            container(
                                secondary_natural(
                                    app,
                                    t.get("Edit (admin)").to_owned(),
                                    Ui::PatchEditOpen(note.id),
                                ),
                            )
                            .padding(iced::Padding::default().top(8))
                            .width(Length::Fill)
                            .align_x(Alignment::Start),
                        );
                    }
                    notes = notes.push(
                        container(article)
                            .padding([10, 0])
                            .width(Length::Fill)
                            .style(bordered_box(c, Color::TRANSPARENT, c.border, 0.0)),
                    );
                }
                notes.into()
            };
            body = body.push(patch_list);
            if is_admin {
                let version_input: text_input::TextInput<'_, Ui> = text_input("2.10", &app.patch_version)
                    .size(15)
                    .padding([10, 12])
                    .on_input(|value| Ui::Field(Field::PatchVersion, value))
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
                let title_input: text_input::TextInput<'_, Ui> = text_input("", &app.patch_title)
                    .size(15)
                    .padding([10, 12])
                    .on_input(|value| Ui::Field(Field::PatchTitle, value))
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
                let mut form = column![
                    text(t.get("New entry (admin)"))
                        .size(14)
                        .font(ui_font(Weight::Medium))
                        .color(c.text),
                    container(text(t.get("Version")).size(13).color(c.muted))
                        .padding(iced::Padding::default().top(10)),
                    container(version_input).padding(iced::Padding {
                        top: 4.0,
                        right: 0.0,
                        bottom: 10.0,
                        left: 0.0,
                    }),
                    container(text(t.get("Title")).size(13).color(c.muted)),
                    container(title_input).padding(iced::Padding {
                        top: 4.0,
                        right: 0.0,
                        bottom: 10.0,
                        left: 0.0,
                    }),
                    container(text(t.get("Text")).size(13).color(c.muted)),
                    container(settings_textarea(
                        app,
                        "Text",
                        &app.patch_editor,
                        Ui::PatchBodyAction,
                        132.0,
                    ))
                    .padding(iced::Padding {
                        top: 4.0,
                        right: 0.0,
                        bottom: 10.0,
                        left: 0.0,
                    }),
                ]
                .spacing(0)
                .width(Length::Fill);
                let can_create = !app.patch_body.trim().is_empty();
                let create = button(
                    container(text(t.get("Add patch note")).size(15).font(ui_font(Weight::Medium)))
                        .center_x(Length::Fill)
                        .center_y(Length::Fill),
                )
                .height(40)
                .padding([9, 15])
                .on_press_maybe(can_create.then(|| {
                    Ui::Run(Action::PatchNoteCreate(
                        app.patch_version.trim().to_owned(),
                        app.patch_title.trim().to_owned(),
                        app.patch_body.trim().to_owned(),
                    ))
                }))
                .style(ui_button_style(c, ButtonKind::Primary));
                form = form.push(container(create).width(Length::Fill).align_x(Alignment::Start));
                let admin_status = if !app.patch_error.is_empty() {
                    app.patch_error.clone()
                } else if !can_create && app.patch_body.is_empty() {
                    String::new()
                } else {
                    String::new()
                };
                form = form.push(
                    container(
                        text(admin_status)
                            .size(12)
                            .color(c.muted)
                            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                    )
                    .width(Length::Fill)
                    .padding(iced::Padding::default().top(8)),
                );
                body = body.push(container(form).padding(iced::Padding::default().top(6)));
            }
            body.into()
        }
        Dialog::PublicServers => {
            let mut list = column![].spacing(8).width(Length::Fill);
            let body: Element<'a, Ui> = if app.public_loading {
                column![
                    container(text(t.get("Loading…")).size(12).color(c.muted))
                        .padding(iced::Padding::default().top(6))
                ]
                .into()
            } else if !app.public_error.is_empty() {
                column![
                    text(t.get("Error"))
                        .size(15)
                        .font(ui_font(Weight::Medium))
                        .color(c.text),
                    container(
                        text(app.public_error.as_str())
                            .size(12)
                            .color(c.danger)
                            .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                    )
                    .padding(iced::Padding::default().top(6))
                ]
                .into()
            } else if app.public_servers.is_empty() {
                column![
                    container(
                        text(t.get("No servers yet. Create the first one!"))
                            .size(12)
                            .color(c.muted)
                    )
                    .padding(iced::Padding::default().top(6))
                ]
                .into()
            } else {
                for server in &app.public_servers {
                    let can_delete = is_admin || server.owner_id == mine.unwrap_or_default();
                    let copy = column![
                        text(server.name.as_str())
                            .size(15)
                            .font(ui_font(Weight::Medium))
                            .color(c.text),
                        text(format!(
                            "{} · {} {}",
                            server.owner_name,
                            server.member_count,
                            t.get("participants")
                        ))
                        .size(12)
                        .color(c.muted),
                    ]
                    .spacing(2)
                    .width(Length::Fill)
                    .clip(true);
                    let mut actions = row![].spacing(6).align_y(Alignment::Center);
                    let (label_key, event, kind) = if server.joined {
                        (
                            "Open",
                            Ui::Run(Action::OpenServer(server.id)),
                            ButtonKind::Plain,
                        )
                    } else {
                        (
                            "Join",
                            Ui::Run(Action::JoinPublicServer(server.id)),
                            ButtonKind::Primary,
                        )
                    };
                    if app.pending_join_server {
                        let c = Colors::from(app);
                        actions = actions.push(
                            button(
                                container(
                                    text(t.get(label_key))
                                        .size(15)
                                        .font(ui_font(Weight::Medium)),
                                )
                                .center_x(Length::Fill)
                                .center_y(Length::Fill),
                            )
                            .height(40)
                            .padding([8, 12])
                            .style(button_style(c, kind)),
                        );
                    } else {
                        actions = actions.push(label_action(
                            app,
                            t.get(label_key).to_owned(),
                            event,
                            kind,
                        ));
                    }
                    if can_delete {
                        actions = actions.push(label_action(
                            app,
                            t.get("Delete").to_owned(),
                            Ui::OpenDialog(Dialog::DeleteServerConfirm {
                                server: server.id,
                                name: server.name.clone(),
                                public: true,
                            }),
                            ButtonKind::Danger,
                        ));
                    }
                    let row_content = row![copy, actions]
                        .spacing(10)
                        .align_y(Alignment::Center)
                        .width(Length::Fill);
                    let card: Element<'a, Ui> = container(row_content)
                        .padding([10, 12])
                        .width(Length::Fill)
                        .style(bordered_box(c, c.bg, c.border, 14.0))
                        .into();
                    if can_delete {
                        list = list.push(
                            mouse_area(card).on_right_press(Ui::OpenDialog(
                                Dialog::DeleteServerConfirm {
                                    server: server.id,
                                    name: server.name.clone(),
                                    public: true,
                                },
                            )),
                        );
                    } else {
                        list = list.push(card);
                    }
                }
                container(clean_scrollable(list).height(Length::Shrink))
                    .max_height((app.window_height * 0.54).max(120.0))
                    .width(Length::Fill)
                    .into()
            };
            column![
                text(t.get("Belka public servers"))
                    .size(16)
                    .font(ui_font(Weight::Medium)),
                container(body).padding(iced::Padding::default().top(14)),
                container(action(app, "Close", Ui::Close, ButtonKind::Plain))
                    .width(Length::Fill)
                    .align_x(Alignment::End)
                    .padding(iced::Padding::default().top(22)),
            ]
            .spacing(0)
            .width(Length::Fill)
            .into()
        }
        Dialog::Donation => {
            let info = if app.donation_loading || !app.donation_error.is_empty() {
                None
            } else {
                app.donation.as_ref()
            };
            let link_of = |key: &str| {
                info.and_then(|info| info.links.as_ref())
                    .and_then(|links| links.get(key))
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("")
                    .to_owned()
            };
            let mut body = column![].spacing(12).width(Length::Fill);
            body = body.push(
                text(t.get("Help us pay for servers and develop the service. Enter the amount on the payment page."))
                    .size(12)
                    .line_height(1.4)
                    .color(c.muted)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            );
            let mut methods = column![].spacing(0).width(Length::Fill);
            methods = methods.push(border_px(c, false));
            let (status_text, template_empty): (String, bool) = if let Some(info) = info {
                let (method_label_key, method_detail_key, template) = if !info.url.is_empty() {
                    (
                        "Donation",
                        "Payment on the service page",
                        info.url.clone(),
                    )
                } else if !link_of("sbp").is_empty() {
                    ("SBP", "Payment via the bank app", link_of("sbp"))
                } else if !link_of("card").is_empty() {
                    ("Bank card (RF)", "Payment in rubles", link_of("card"))
                } else if !link_of("eur").is_empty() {
                    (
                        "International card",
                        "Payment in EUR or USD",
                        link_of("eur"),
                    )
                } else if !link_of("usd").is_empty() {
                    (
                        "International card",
                        "Payment in EUR or USD",
                        link_of("usd"),
                    )
                } else {
                    ("Donation", "Unavailable", String::new())
                };
                let clean = template.replace("{amount}", "");
                let event = (!clean.is_empty() && crate::state::external_link(&clean))
                    .then_some(Ui::Link(clean));
                let disabled = event.is_none();
                let title_color = if disabled { mix(c.text, c.bg, 0.45) } else { c.text };
                let detail_color = if disabled { mix(c.muted, c.bg, 0.45) } else { c.muted };
                let icon_box = container(icon(svg_bytes!("donation_arrow"), 18, title_color))
                    .width(35)
                    .height(35)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(bordered_box(c, c.bg, c.bg, 12.0));
                let arrow: Element<'a, Ui> = if template.is_empty() {
                    Space::new(0, 0).into()
                } else {
                    text("›").size(19).color(c.muted).into()
                };
                let method_row = row![
                    icon_box,
                    column![
                        text(t.get(method_label_key))
                            .size(15)
                            .font(ui_font(Weight::Medium))
                            .color(title_color),
                        text(t.get(if template.is_empty() {
                            "Unavailable"
                        } else {
                            method_detail_key
                        }))
                        .size(12)
                        .color(detail_color),
                    ]
                    .spacing(3)
                    .width(Length::Fill),
                    arrow,
                ]
                .spacing(9)
                .align_y(Alignment::Center)
                .width(Length::Fill);
                methods = methods.push(
                    button(method_row)
                        .padding(iced::Padding {
                            top: 5.0,
                            right: 4.0,
                            bottom: 5.0,
                            left: 0.0,
                        })
                        .width(Length::Fill)
                        .on_press_maybe(event)
                        .style(move |_, status| button::Style {
                            background: if status == button::Status::Hovered {
                                Some(Background::Color(c.bg_hover.into()))
                            } else {
                                None
                            },
                            text_color: c.text,
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: c.radius(12.0).into(),
                            },
                            shadow: Shadow::default(),
                        }),
                );
                let status = if template.is_empty() {
                    t.get("Payment method is not configured yet.").to_owned()
                } else {
                    t.get("The link opens at the payment service — enter the amount there.")
                        .to_owned()
                };
                (status, template.is_empty())
            } else if !app.donation_error.is_empty() {
                (app.donation_error.clone(), true)
            } else {
                (t.get("Loading payment link…").to_owned(), true)
            };
            body = body.push(
                container(clean_scrollable(methods).height(Length::Shrink))
                    .padding(iced::Padding {
                        top: 8.0,
                        right: 0.0,
                        bottom: 0.0,
                        left: 0.0,
                    })
                    .width(Length::Fill),
            );
            body = body.push(
                text(status_text)
                    .size(12)
                    .line_height(1.4)
                    .color(c.muted)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            );
            body = body.push(
                text(t.get("After transferring, press \"Prove donation\" and send the receipt link: after an administrator checks it, a Sponsor badge appears in your profile."))
                    .size(12)
                    .line_height(1.4)
                    .color(c.muted)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            );
            let mut footer = row![].spacing(6).align_y(Alignment::Center);
            let footer_button = |label: &'static str, event: Ui| -> Element<'a, Ui> {
                button(centered(
                    text(t.get(label)).size(12).font(ui_font(Weight::Medium)),
                ))
                    .height(32)
                    .padding([5, 10])
                    .on_press(event)
                    .style(button_style(c, ButtonKind::Plain))
                    .into()
            };
            footer = footer.push(footer_button(
                "Prove donation",
                Ui::OpenDialog(Dialog::Prompt(PromptState {
                    action: PromptAction::DonationProofUrl,
                    value: String::new(),
                })),
            ));
            if is_admin {
                footer = footer.push(footer_button(
                    "Configure payment",
                    Ui::OpenDialog(Dialog::ConfigurePayment),
                ));
            }
            body = body.push(footer.wrap());
            let mut dev = column![].spacing(0).width(Length::Fill);
            dev = dev.push(
                container(
                    text(t.get("Support the Belka developers"))
                        .size(12)
                        .color(c.muted),
                )
                .padding(iced::Padding {
                    top: 8.0,
                    right: 0.0,
                    bottom: 4.0,
                    left: 0.0,
                }),
            );
            for (label, address) in [
                ("BTC", "bc1qtt67fvj2r8g9u60dxnlvp9q7h4r4cctl0ar7vp"),
                ("ETH", "0x09a404df79d3521e6a317d8a455416e442b0a8a9"),
                ("USDT", "TBz6d1yGetZfkA9a4C1KphKYtTTjnTS5Zx"),
            ] {
                dev = dev.push(
                    row![
                        container(text(label).size(12).color(c.muted)).width(40),
                        text(address)
                            .size(12)
                            .color(c.text)
                            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
                );
            }
            body = body.push(
                column![
                    border_px(c, false),
                    container(dev).padding(iced::Padding {
                        top: 10.0,
                        right: 0.0,
                        bottom: 0.0,
                        left: 0.0,
                    }),
                ]
                .spacing(0)
                .width(Length::Fill),
            );
            body = body.push(
                container(action(app, "Close", Ui::Close, ButtonKind::Plain))
                    .width(Length::Fill)
                    .align_x(Alignment::End)
                    .padding(iced::Padding::default().top(10)),
            );
            column![
                text(format!("❤️ {}", t.get("Support Belka")))
                    .size(16)
                    .font(ui_font(Weight::Medium)),
                container(body).padding(iced::Padding::default().top(14)),
            ]
            .spacing(0)
            .width(Length::Fill)
            .into()
        }
        Dialog::ConfigurePayment => {
            let input_field: text_input::TextInput<'_, Ui> = text_input("", &app.donation_url)
                .size(15)
                .padding([10, 12])
                .on_input(|value| Ui::Field(Field::DonationUrl, value))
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
            column![
                text(t.get("Configure payment"))
                    .size(16)
                    .font(ui_font(Weight::Medium)),
                container(
                    column![
                        text(t.get("One HTTPS link to the payment page. The user enters the donation amount on the payment page."))
                            .size(12)
                            .line_height(1.4)
                            .color(c.muted)
                            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                        container(
                            column![
                                text(t.get("Donation link")).size(13).color(c.muted),
                                container(input_field).padding(iced::Padding::default().top(4)),
                            ]
                            .spacing(0)
                            .width(Length::Fill)
                        )
                        .padding(iced::Padding::default().top(10))
                        .width(Length::Fill),
                    ]
                    .spacing(0)
                    .width(Length::Fill)
                )
                .padding(iced::Padding::default().top(14)),
                container(
                    row![
                        action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                        action(
                            app,
                            "Save",
                            Ui::SaveDonation(app.donation_url.trim().to_owned()),
                            ButtonKind::Primary
                        ),
                    ]
                    .spacing(14),
                )
                .width(Length::Fill)
                .align_x(Alignment::End)
                .padding(iced::Padding::default().top(22)),
            ]
            .spacing(0)
            .width(Length::Fill)
            .into()
        }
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
            let list: Element<'a, Ui> = if app.badge_loading {
                container(
                    text(t.get("Loading requests…"))
                        .size(12)
                        .color(c.muted),
                )
                .padding(iced::Padding::default().top(6))
                .into()
            } else if !app.badge_error.is_empty() {
                container(
                    text(app.badge_error.clone())
                        .size(12)
                        .color(c.danger)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                )
                .padding(iced::Padding::default().top(6))
                .width(Length::Fill)
                .into()
            } else if app.badge_requests.is_empty() {
                container(
                    text(t.get("No requests."))
                        .size(12)
                        .color(c.muted),
                )
                .padding(iced::Padding::default().top(6))
                .into()
            } else {
                let mut cards = column![].spacing(8).width(Length::Fill);
                for item in &app.badge_requests {
                    let id = item["id"].as_i64().unwrap_or(0);
                    let username = item["username"].as_str().unwrap_or("");
                    let display_name = item["display_name"].as_str().unwrap_or(username);
                    let avatar_emoji = item["avatar_emoji"].as_str().unwrap_or("");
                    let url = item["url"].as_str().unwrap_or("");
                    let note = item["note"].as_str().unwrap_or("");
                    let status = item["status"].as_str().unwrap_or("pending");
                    let kind = item["kind"].as_str().unwrap_or("artist");
                    let status_text = match status {
                        "approved" => t.get("Approved"),
                        "declined" => t.get("Declined"),
                        _ => t.get("Pending"),
                    };
                    let head = row![
                        container(
                            text(format!("{avatar_emoji} {display_name}"))
                                .size(13)
                                .color(c.text)
                        )
                        .width(Length::Fill)
                        .clip(true),
                        text(status_text.to_uppercase())
                            .size(11)
                            .color(c.muted),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .width(Length::Fill);
                    let mut card = column![head].spacing(6).width(Length::Fill);
                    if kind == "sponsor" {
                        card = card.push(
                            text(format!("{} · {}", t.get("Donation"), url))
                                .size(15)
                                .color(c.text)
                                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                        );
                        if !note.is_empty() {
                            card = card.push(
                                text(format!("{}: {note}", t.get("Name")))
                                    .size(12)
                                    .line_height(1.45)
                                    .color(c.muted)
                                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                            );
                        }
                    } else {
                        card = card.push(
                            button(
                                container(
                                    text(url.to_owned())
                                        .size(12)
                                        .color(c.accent)
                                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                                )
                                .width(Length::Fill),
                            )
                            .padding(0)
                            .width(Length::Fill)
                            .on_press_maybe(
                                crate::state::external_link(url).then(|| Ui::Link(url.to_owned())),
                            )
                            .style(move |_, _| button::Style {
                                background: None,
                                text_color: c.accent,
                                border: Border::default(),
                                shadow: Shadow::default(),
                                ..button::Style::default()
                            }),
                        );
                        if !note.is_empty() {
                            card = card.push(
                                text(note.to_owned())
                                    .size(12)
                                    .line_height(1.45)
                                    .color(c.muted)
                                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                            );
                        }
                    }
                    if is_admin && status == "pending" {
                        let pending = app.badge_review_pending.is_some();
                        let actions = row![
                            button(
                                container(text(t.get("Approve")).size(15).font(ui_font(Weight::Medium)))
                                    .align_x(Alignment::Center)
                                    .align_y(Alignment::Center),
                            )
                            .height(40)
                            .padding([9, 15])
                            .on_press_maybe((!pending).then(|| Ui::Run(Action::ReviewBadge(id, true))))
                            .style(ui_button_style(c, ButtonKind::Primary)),
                            button(
                                container(text(t.get("Decline")).size(15).font(ui_font(Weight::Medium)))
                                    .align_x(Alignment::Center)
                                    .align_y(Alignment::Center),
                            )
                            .height(40)
                            .padding([9, 15])
                            .on_press_maybe((!pending).then(|| Ui::Run(Action::ReviewBadge(id, false))))
                            .style(ui_button_style(c, ButtonKind::Danger)),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center);
                        card = card.push(actions);
                    }
                    cards = cards.push(
                        container(card)
                            .padding(10)
                            .width(Length::Fill)
                            .style(bordered_box(c, Color::TRANSPARENT, c.border, 14.0)),
                    );
                }
                container(clean_scrollable(cards).height(Length::Shrink))
                    .max_height((app.window_height * 0.60).max(120.0))
                    .width(Length::Fill)
                    .into()
            };
            let badge_error_el: Element<'a, Ui> =
                if !app.badge_error.is_empty() && !app.badge_requests.is_empty() {
                    container(
                        column![
                            text(t.get("Error"))
                                .size(13)
                                .font(ui_font(Weight::Medium))
                                .color(c.text),
                            text(app.badge_error.clone())
                                .size(12)
                                .color(c.danger)
                                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                    )
                    .padding(iced::Padding::default().top(8))
                    .width(Length::Fill)
                    .into()
                } else {
                    Space::new(0, 0).into()
                };
            column![
                text(t.get("Badge requests")).size(16).font(ui_font(Weight::Medium)),
                container(list).padding(iced::Padding::default().top(14)),
                badge_error_el,
                container(action(app, "Close", Ui::Close, ButtonKind::Plain))
                    .width(Length::Fill)
                    .align_x(Alignment::End)
                    .padding(iced::Padding::default().top(22)),
            ]
            .spacing(0)
            .width(Length::Fill)
            .into()
        }
        Dialog::CallInvitePicker => {
            let own = app.mine().unwrap_or(0);
            let present: std::collections::HashSet<i64> = app
                .call
                .as_ref()
                .map(|call| {
                    call.roster
                        .iter()
                        .map(|member| member.user_id)
                        .chain([own])
                        .collect()
                })
                .unwrap_or_default();
            let friends: Vec<_> = app
                .lists
                .friends
                .iter()
                .filter(|friend| !present.contains(&friend.id))
                .collect();
            let mut body = column![
                text(t.get("Add friend to call"))
                    .size(16)
                    .font(ui_font(Weight::Medium)),
                text(t.get("Friends see the invitation instantly and can join the call with one tap."))
                    .size(13)
                    .color(c.muted)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            ]
            .spacing(6)
            .width(Length::Fill);
            if friends.is_empty() {
                body = body.push(
                    container(
                        text(t.get("All your friends are already in this call."))
                            .size(14)
                            .color(c.muted),
                    )
                    .padding(iced::Padding::default().top(12)),
                );
            } else {
                let mut list = column![].spacing(6).width(Length::Fill);
                for friend in friends {
                    let name: &str = if friend.display_name.is_empty() {
                        friend.username.as_str()
                    } else {
                        friend.display_name.as_str()
                    };
                    let row = button(
                        row![
                            emoji_text(avatar(&friend.avatar_emoji)).size(16),
                            column![
                                text(name).size(14).wrapping(iced::widget::text::Wrapping::None),
                                text(format!("@{}", friend.username))
                                    .size(11)
                                    .color(c.muted),
                            ]
                            .spacing(0)
                            .width(Length::Fill),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center)
                        .width(Length::Fill),
                    )
                    .height(48)
                    .padding([6, 10])
                    .width(Length::Fill)
                    .on_press(Ui::InviteCallFriend(friend.username.clone()))
                    .style(button_style(c, ButtonKind::Plain));
                    list = list.push(row);
                }
                body = body.push(
                    container(clean_scrollable(list).height(Length::Shrink))
                        .padding(iced::Padding::default().top(8))
                        .width(Length::Fill),
                );
            }
            body = body.push(
                container(action(app, "Close", Ui::Close, ButtonKind::Plain))
                    .width(Length::Fill)
                    .align_x(Alignment::End)
                    .padding(iced::Padding::default().top(10)),
            );
            body.into()
        }
        Dialog::InviteLink(link) => {
            let field = text_input("", link)
                .size(15)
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
                text(t.get("Server invitation"))
                    .size(16)
                    .font(ui_font(Weight::Medium)),
                container(
                    column![
                        field,
                        text(t.get("One-time link, valid for 24 hours."))
                            .size(12)
                            .color(c.muted),
                    ]
                    .spacing(6)
                    .width(Length::Fill)
                )
                .padding(iced::Padding::default().top(14)),
                container(
                    row![
                        action(app, "Copy link", Ui::Copy(link.clone()), ButtonKind::Primary),
                        action(app, "Close", Ui::Close, ButtonKind::Plain),
                    ]
                    .spacing(14),
                )
                .width(Length::Fill)
                .align_x(Alignment::End)
                .padding(iced::Padding::default().top(22)),
            ]
            .spacing(0)
            .width(Length::Fill)
            .into()
        }
        Dialog::JoinInvite { code, preview } => {
            column![
                text(t.get("Server invitation"))
                    .size(16)
                    .font(ui_font(Weight::Medium)),
                container(
                    container(
                        text(format!(
                            "{} · {} {}",
                            preview.server_name,
                            preview.member_count,
                            t.get("participants")
                        ))
                        .size(15)
                        .font(ui_font(Weight::Medium))
                        .color(c.text),
                    )
                    .padding(12)
                    .width(Length::Fill)
                    .style(bordered_box(
                        c,
                        c.bg_dark,
                        mix(c.border, c.accent, 0.24),
                        14.0,
                    )),
                )
                .padding(iced::Padding::default().top(14)),
                container(
                    row![
                        action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                        action(
                            app,
                            "Join",
                            Ui::Run(Action::JoinCode(code.clone())),
                            ButtonKind::Primary,
                        ),
                    ]
                    .spacing(14),
                )
                .width(Length::Fill)
                .align_x(Alignment::End)
                .padding(iced::Padding::default().top(22)),
            ]
            .spacing(0)
            .width(Length::Fill)
            .into()
        }
        Dialog::MemberModerationConfirm {
            server,
            user_id,
            username,
            action: action_key,
            label,
        } => column![
            text(t.get("Confirmation"))
                .size(16)
                .font(ui_font(Weight::Medium)),
            container(
                text(format!("{}: {}?", t.get(label), username))
                    .size(15)
                    .color(c.text)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            )
            .padding(iced::Padding::default().top(14)),
            container(
                row![
                    action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                    action(
                        app,
                        "Confirm",
                        Ui::ConfirmRun(Action::KickMember(*server, *user_id, action_key)),
                        ButtonKind::Danger,
                    ),
                ]
                .spacing(14),
            )
            .width(Length::Fill)
            .align_x(Alignment::End)
            .padding(iced::Padding::default().top(22)),
        ]
        .spacing(0)
        .width(Length::Fill)
        .into(),
        Dialog::DeleteChannelConfirm {
            server,
            channel,
            name,
            voice,
            console,
        } => {
            let prompt = if *console {
                format!(
                    "{} \"{}\"? {}",
                    t.get("Delete channel"),
                    name,
                    t.get("Correspondence in it will be deleted along with the channel.")
                )
            } else if *voice {
                format!(
                    "{} \"{}\"? {}",
                    t.get("Delete voice channel"),
                    name,
                    t.get("Messages and all information will be deleted from the server for all participants.")
                )
            } else {
                format!(
                    "{} \"{}\"? {}",
                    t.get("Delete text channel"),
                    name,
                    t.get("Messages and all information will be deleted from the server for all participants.")
                )
            };
            column![
                text(t.get("Confirmation"))
                    .size(16)
                    .font(ui_font(Weight::Medium)),
                container(
                    text(prompt)
                        .size(15)
                        .color(c.text)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                )
                .padding(iced::Padding::default().top(14))
                .width(Length::Fill),
                container(
                    row![
                        action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                        label_action(
                            app,
                            t.get("Delete").to_owned(),
                            Ui::ConfirmRun(Action::DeleteChannel(*server, *channel)),
                            ButtonKind::Danger,
                        ),
                    ]
                    .spacing(14)
                )
                .width(Length::Fill)
                .align_x(Alignment::End)
                .padding(iced::Padding::default().top(22)),
            ]
            .spacing(0)
            .width(Length::Fill)
            .into()
        }
        Dialog::InviteFriend { server } => {
            let server_name = app
                .lists
                .servers
                .iter()
                .find(|item| item.id == *server)
                .map_or_else(|| t.get("Server").to_owned(), |item| item.name.clone());
            let options: Vec<Choice> = app
                .lists
                .friends
                .iter()
                .map(|friend| {
                    let label = format!(
                        "{} {}",
                        avatar(&friend.avatar_emoji),
                        if friend.display_name.is_empty() {
                            friend.username.clone()
                        } else {
                            friend.display_name.clone()
                        }
                    );
                    Choice::new(label, friend.username.clone())
                })
                .collect();
            let selected = options
                .iter()
                .find(|choice| choice.value == app.invite_friend_username)
                .cloned();
            if options.is_empty() {
                column![
                    text(format!("{} \"{}\"", t.get("Invite friend"), server_name))
                        .size(16)
                        .font(ui_font(Weight::Medium)),
                    text(t.get("Add someone as a friend first.")).size(12).color(c.muted),
                    container(action(app, "Close", Ui::Close, ButtonKind::Plain))
                        .width(Length::Fill)
                        .align_x(Alignment::End),
                ]
                .spacing(0)
                .into()
            } else {
                column![
                    text(format!("{} \"{}\"", t.get("Invite friend"), server_name))
                        .size(16)
                        .font(ui_font(Weight::Medium)),
                    container(select_choice(app, options, selected, |choice| Ui::InviteFriendChoice(choice.value)))
                        .padding(iced::Padding::default().top(14)),
                    container(
                        row![
                            action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                            button(centered_label(t.get("Send DM"), 15))
                                .height(40)
                                .padding([9, 15])
                                .on_press_maybe(
                                    (!app.invite_friend_username.is_empty()).then(|| Ui::Run(
                                        Action::InviteFriend(
                                            *server,
                                            app.invite_friend_username.clone(),
                                        )
                                    ))
                                )
                                .style(ui_button_style(c, ButtonKind::Primary)),
                        ]
                        .spacing(14),
                    )
                    .width(Length::Fill)
                    .align_x(Alignment::End)
                    .padding(iced::Padding::default().top(22)),
                ]
                .spacing(0)
                .into()
            }
        }
        Dialog::DeleteServerConfirm {
            server,
            name,
            public,
        } => {
            let prompt = if *public {
                format!(
                    "{} \"{}\"?",
                    t.get("Delete server and all its data"),
                    name
                )
            } else {
                format!(
                    "{} \"{}\"? {}",
                    t.get("Delete server"),
                    name,
                    t.get("And its history")
                )
            };
            column![
                text(t.get("Confirmation"))
                    .size(16)
                    .font(ui_font(Weight::Medium)),
                container(
                    text(prompt)
                        .size(15)
                        .color(c.text)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                )
                .padding(iced::Padding::default().top(14))
                .width(Length::Fill),
                container(
                    row![
                        action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                        label_action(
                            app,
                            t.get("Delete").to_owned(),
                            Ui::ConfirmRun(Action::DeleteServer(*server)),
                            ButtonKind::Danger,
                        ),
                    ]
                    .spacing(14),
                )
                .width(Length::Fill)
                .align_x(Alignment::End)
                .padding(iced::Padding::default().top(22)),
            ]
            .spacing(0)
            .width(Length::Fill)
            .into()
        }
        Dialog::LeaveServer { server, name } => {
            let is_owner = mine.is_some_and(|id| {
                app.lists
                    .servers
                    .iter()
                    .any(|item| item.id == *server && item.owner_id == id)
            });
            let letter: String = name
                .chars()
                .take(2)
                .flat_map(char::to_uppercase)
                .collect();
            let icon = container(
                text(letter)
                    .size(18)
                    .font(ui_font(Weight::Bold))
                    .color(c.text),
            )
            .width(52)
            .height(52)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(move |_| container::Style {
                background: Some(c.surface.into()),
                border: Border {
                    color: c.border,
                    width: 1.0,
                    radius: c.radius(14.0).into(),
                },
                ..Default::default()
            });
            let head = row![
                icon,
                column![
                    text(name.clone())
                        .size(16)
                        .font(ui_font(Weight::Bold))
                        .color(c.text)
                        .wrapping(iced::widget::text::Wrapping::None),
                    text(t.get(if is_owner {
                        "You own this server"
                    } else {
                        "You are a member of this server"
                    }))
                    .size(12)
                    .color(c.muted),
                ]
                .spacing(2)
                .width(Length::Fill),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill);
            let body = text(t.get(if is_owner {
                "The owner cannot leave the server. Delete the server in settings if you no longer need it."
            } else {
                "Do you really want to leave this server? You will no longer see its channels and messages until you are invited again."
            }))
            .size(15)
            .line_height(1.5)
            .color(c.text)
            .wrapping(iced::widget::text::Wrapping::WordOrGlyph);
            let actions: Element<'a, Ui> = if is_owner {
                row![action(app, "Got it", Ui::Close, ButtonKind::Primary)]
                    .spacing(14)
                    .into()
            } else {
                row![
                    action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                    label_action(
                        app,
                        t.get("Leave server").to_owned(),
                        Ui::Run(Action::LeaveServer(*server)),
                        ButtonKind::Danger,
                    ),
                ]
                .spacing(14)
                .into()
            };
            column![
                text(t.get("Leave server"))
                    .size(16)
                    .font(ui_font(Weight::Medium)),
                head,
                body,
                container(actions)
                    .width(Length::Fill)
                    .align_x(Alignment::End),
            ]
            .spacing(14)
            .width(Length::Fill)
            .into()
        }
        Dialog::DeleteRoleConfirm {
            server,
            role,
            name,
        } => column![
            text(t.get("Confirmation"))
                .size(16)
                .font(ui_font(Weight::Medium)),
            container(
                text(format!(
                    "{} \"{}\"? {}",
                    t.get("Delete role"),
                    name,
                    t.get("Members with this role will stay on the server without it.")
                ))
                .size(15)
                .color(c.text)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
            )
            .padding(iced::Padding::default().top(14))
            .width(Length::Fill),
            container(
                row![
                    action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                    label_action(
                        app,
                        t.get("Delete").to_owned(),
                        Ui::ConfirmRun(Action::DeleteRole(*server, *role)),
                        ButtonKind::Danger,
                    ),
                ]
                .spacing(14),
            )
            .width(Length::Fill)
            .align_x(Alignment::End)
            .padding(iced::Padding::default().top(22)),
        ]
        .spacing(0)
        .width(Length::Fill)
        .into(),
        Dialog::ScreenPicker => {
            let mut list = column![].spacing(8).width(Length::Fill);
            if app.screen_monitors.is_empty() {
                list = list.push(text(t.get("No display is available for capture")).size(12).color(c.muted));
            }
            for (id, name) in &app.screen_monitors {
                list = list.push(
                    button(
                        container(text(name.clone()).size(14))
                            .width(Length::Fill)
                            .padding([9, 12]),
                    )
                    .width(Length::Fill)
                    .on_press(Ui::CaptureMonitor(*id))
                    .style(button_style(c, ButtonKind::Plain)),
                );
            }
            column![
                text(t.get("Share screen")).size(16).font(ui_font(Weight::Medium)),
                container(clean_scrollable(list).height(Length::Shrink))
                    .padding(iced::Padding::default().top(14)),
                container(action(app, "Cancel", Ui::Close, ButtonKind::Plain))
                    .width(Length::Fill)
                    .align_x(Alignment::End)
                    .padding(iced::Padding::default().top(22)),
            ]
            .spacing(0)
            .width(Length::Fill)
            .into()
        }
        Dialog::Workshop => {
            let endpoint = app.settings.endpoint.trim_end_matches('/');
            let download = format!("{endpoint}/updates/android/belka.apk");
            let hint = |key: &'static str| -> Element<'a, Ui> {
                text(t.get(key))
                    .size(12)
                    .line_height(1.45)
                    .color(c.muted)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                    .into()
            };
            let feature = |key: &'static str| -> Element<'a, Ui> {
                row![
                    container(text("•").size(13).color(c.muted)).width(10),
                    text(t.get(key))
                        .size(13)
                        .line_height(1.55)
                        .color(c.muted)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                ]
                .spacing(6)
                .align_y(Alignment::Start)
                .width(Length::Fill)
                .into()
            };
            let platform_content = row![
                container(icon(svg_bytes!("android"), 22, c.text))
                    .width(35)
                    .height(35)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(bordered_box(c, c.bg, c.bg, 12.0)),
                column![
                    text(t.get("Download Android client"))
                        .size(15)
                        .font(ui_font(Weight::Medium))
                        .color(c.text),
                    text(t.get("The APK installs like a normal app; updates come from inside the app"))
                        .size(12)
                        .color(c.muted)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                ]
                .spacing(3)
                .width(Length::Fill),
                text("›").size(19).color(c.muted),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill);
            let platform = button(platform_content)
                .padding(iced::Padding {
                    top: 5.0,
                    right: 4.0,
                    bottom: 5.0,
                    left: 0.0,
                })
                .width(Length::Fill)
                .on_press(Ui::Link(download))
                .style(move |_, status| button::Style {
                    background: if status == button::Status::Hovered {
                        Some(Background::Color(c.bg_hover.into()))
                    } else {
                        None
                    },
                    text_color: c.text,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: c.radius(12.0).into(),
                    },
                    shadow: Shadow::default(),
                });
            let version_line: Element<'a, Ui> = if let Some(info) = &app.android_update {
                text(format!(
                    "{} {} ({})",
                    t.get("Android version on server:"),
                    info.version_name,
                    info.version_code
                ))
                .size(12)
                .color(c.muted)
                .into()
            } else {
                Space::new(0, 0).into()
            };
            let mut body = column![].spacing(12).width(Length::Fill);
            body = body.push(hint("Native Belka apps: everything on the site, but as a native client without extra installs or a browser."));
            let mut features = column![].spacing(4).width(Length::Fill);
            features = features
                .push(feature("Two networks in one app: Clearnet every day and Yggdrasil when regular internet is unavailable (censorship, allowlists). Switched in settings; accounts on servers are separate."))
                .push(feature("Calls with camera and screen sharing with sound, voice messages and file sharing."))
                .push(feature("Updates install right from the app (Settings → Updates): the server serves the fresh version itself."));
            body = body.push(features);
            body = body.push(platform);
            let desktop_download = "https://github.com/checklist2012/belka-desktop".to_owned();
            let desktop_content = row![
                container(icon(svg_bytes!("desktop"), 22, c.text))
                    .width(35)
                    .height(35)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(bordered_box(c, c.bg, c.bg, 12.0)),
                column![
                    text(t.get("Download PC client"))
                        .size(15)
                        .font(ui_font(Weight::Medium))
                        .color(c.text),
                    text(t.get("Windows, macOS and Linux — releases and source on GitHub"))
                        .size(12)
                        .color(c.muted)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                ]
                .spacing(3)
                .width(Length::Fill),
                text("›").size(19).color(c.muted),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill);
            let desktop_platform = button(desktop_content)
                .padding(iced::Padding {
                    top: 5.0,
                    right: 4.0,
                    bottom: 5.0,
                    left: 0.0,
                })
                .width(Length::Fill)
                .on_press(Ui::Link(desktop_download))
                .style(move |_, status| button::Style {
                    background: if status == button::Status::Hovered {
                        Some(Background::Color(c.bg_hover.into()))
                    } else {
                        None
                    },
                    text_color: c.text,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: c.radius(12.0).into(),
                    },
                    shadow: Shadow::default(),
                });
            body = body.push(desktop_platform);
            body = body.push(version_line);
            body = body.push(
                container(action(app, "Close", Ui::Close, ButtonKind::Plain))
                    .width(Length::Fill)
                    .align_x(Alignment::End)
                    .padding(iced::Padding::default().top(10)),
            );
            column![
                text(format!("🔨 {}", t.get("Belka Workshop")))
                    .size(16)
                    .font(ui_font(Weight::Medium)),
                container(body).padding(iced::Padding::default().top(14)),
            ]
            .spacing(0)
            .width(Length::Fill)
            .into()
        }
        Dialog::SwitchNetwork(target) => {
            let current = t.get(network_name(app.settings.network));
            let next = t.get(network_name(*target));
            column![
                text(app.language.switch_to_question(next))
                    .size(16)
                    .font(ui_font(Weight::Medium)),
                container(
                    text(format!(
                        "{}\n• {}\n• {}\n• {}",
                        app.language.switch_network_intro(current, next),
                        t.get("Accounts, friends and chats are different on each server — you'll have to log in again (register there if you don't have an account yet)."),
                        t.get("An active call will end when you switch."),
                        t.get("You can switch back anytime: Settings → Connection → \"Switch to …\"."),
                    ))
                    .size(15)
                    .line_height(1.5)
                    .color(c.text)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                )
                .padding(iced::Padding::default().top(14)),
                container(
                    row![
                        action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                        label_action(
                            app,
                            app.language.switch_to(next),
                            Ui::ConfirmSwitchNetwork(*target),
                            ButtonKind::Primary
                        ),
                    ]
                    .spacing(14),
                )
                .width(Length::Fill)
                .align_x(Alignment::End)
                .padding(iced::Padding::default().top(22)),
            ]
            .spacing(0)
            .width(Length::Fill)
            .into()
        }
        Dialog::AddServer => {
            let url_input: text_input::TextInput<'_, Ui> = text_input("https://…", &app.server_url)
                .size(15)
                .padding([10, 12])
                .on_input(|value| Ui::Field(Field::ServerUrl, value))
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
            column![
                text(t.get("Your server")).size(16).font(ui_font(Weight::Medium)),
                container(
                    column![
                        text(t.get("Server URL (https://…)")).size(12).color(c.muted),
                        container(url_input).padding(iced::Padding::default().top(6)),
                    ]
                    .spacing(0)
                    .width(Length::Fill)
                )
                .padding(iced::Padding::default().top(14)),
                container(
                    row![
                        action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                        action(app, "This is Yggdrasil", Ui::AddServer(Network::Ygg), ButtonKind::Plain),
                        action(app, "This is Clearnet", Ui::AddServer(Network::Clear), ButtonKind::Primary),
                    ]
                    .spacing(14)
                    .wrap(),
                )
                .width(Length::Fill)
                .align_x(Alignment::End)
                .padding(iced::Padding::default().top(22)),
            ]
            .spacing(0)
            .width(Length::Fill)
            .into()
        }
        Dialog::DeleteConversationConfirm {
            conversation,
            label,
            group,
        } => {
            let prompt = if *group {
                format!("Delete group “{label}” and all its messages for all participants?")
            } else {
                format!("Delete conversation with {label} and all its messages for both participants?")
            };
            column![
                text(t.get("Confirmation"))
                    .size(16)
                    .font(ui_font(Weight::Medium)),
                container(
                    text(prompt)
                        .size(15)
                        .color(c.text)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                )
                .padding(iced::Padding::default().top(14)),
                container(
                    row![
                        action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                        action(
                            app,
                            "Delete",
                            Ui::ConfirmRun(Action::DeleteConversation(*conversation)),
                            ButtonKind::Danger,
                        ),
                    ]
                    .spacing(14),
                )
                .width(Length::Fill)
                .align_x(Alignment::End)
                .padding(iced::Padding::default().top(22)),
            ]
            .spacing(0)
            .width(Length::Fill)
            .into()
        }
        Dialog::Confirm(event) => {
            let (prompt, confirm) = confirm_labels(event);
            let danger = matches!(
                event,
                Action::DeleteChannel(_, _)
                    | Action::DeleteMessage(_)
                    | Action::DeleteVoice(_)
                    | Action::BlockUser(_, true)
                    | Action::DeleteConversation(_)
                    | Action::AdminDeleteUser(_, _)
                    | Action::RemoveBadge(_, _, _)
                    | Action::DeleteRole(_, _)
                    | Action::DeleteServer(_)
                    | Action::AdminCleanup
                    | Action::KickMember(_, _, _)
            );
            let prompt_text = match event {
                Action::RemoveBadge(_, _, username) => {
                    format!("Remove badge from {username}?")
                }
                Action::AdminDeleteUser(_, username) => {
                    format!("Delete account {username} permanently?")
                }
                _ => t.get(prompt).to_owned(),
            };
            let mut body = column![
                text(t.get("Confirmation"))
                    .size(16)
                    .font(ui_font(Weight::Medium)),
                container(
                    text(prompt_text)
                        .size(15)
                        .color(c.text)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                )
                .padding(iced::Padding::default().top(14)),
            ]
            .spacing(0)
            .width(Length::Fill);
            if let Action::OpenLink(url) = event {
                body = body.push(
                    container(
                        text(url.clone())
                            .size(12)
                            .color(c.muted)
                            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                    )
                    .padding(iced::Padding::default().top(8)),
                );
            }
            body = body.push(
                container(
                    row![
                        action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                        action(
                            app,
                            confirm,
                            Ui::ConfirmRun(event.clone()),
                            if danger {
                                ButtonKind::Danger
                            } else {
                                ButtonKind::Primary
                            },
                        ),
                    ]
                    .spacing(14),
                )
                .width(Length::Fill)
                .align_x(Alignment::End)
                .padding(iced::Padding::default().top(22)),
            );
            body.into()
        }
        Dialog::Keys => {
            let mut items = column![].spacing(0).width(Length::Fill);
            for (name, fingerprint) in &app.key_rows {
                items = items.push(
                    container(
                        text(format!("{name}: {fingerprint}"))
                            .size(15)
                            .color(c.text)
                            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                    )
                    .padding([6, 0])
                    .width(Length::Fill),
                );
            }
            column![
                text(t.get("Verify keys")).size(16).font(ui_font(Weight::Medium)),
                container(
                    text(t.get("Compare the fingerprints with the participants through another trusted channel."))
                        .size(15)
                        .color(c.text)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                )
                .padding(iced::Padding::default().top(14)),
                container(clean_scrollable(items).height(Length::Shrink))
                    .padding(iced::Padding {
                        top: 12.0,
                        right: 0.0,
                        bottom: 12.0,
                        left: 0.0,
                    })
                    .width(Length::Fill),
                container(
                    button(
                        container(text(t.get("Close")).size(15).font(ui_font(Weight::Medium)))
                            .center_x(Length::Fill)
                            .center_y(Length::Fill),
                    )
                    .height(40)
                    .padding([8, 12])
                    .on_press(Ui::Close)
                    .style(button_style(c, ButtonKind::Plain)),
                )
                .padding(iced::Padding {
                    top: 6.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: 6.0,
                }),
            ]
            .spacing(0)
            .width(Length::Fill)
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
                        t.get("Artist badge request").into(),
                        t.get("Link to your work (SoundCloud, DeviantArt, …)").into(),
                        "https://".into(),
                        String::new(),
                    ),
                    PromptAction::BadgeArtistNote(_) => (
                        t.get("Note for admins").into(),
                        t.get("What do you do (optional)").into(),
                        String::new(),
                        String::new(),
                    ),
                    PromptAction::SelfDeletePassword => (
                        t.get("Delete my account").into(),
                        t.get("Account password").into(),
                        String::new(),
                        String::new(),
                    ),
                    PromptAction::SelfDeleteTotp => (
                        "TOTP".into(),
                        t.get("TOTP code").into(),
                        String::new(),
                        String::new(),
                    ),
                };
            let field = text_input(&placeholder, &prompt.value)
                .size(15)
                .padding([10, 12])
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
            let max_length = crate::state::prompt_max_length(&prompt.action);
            let current_len = prompt.value.chars().count();
            let mut body = column![
                text(title).size(16).font(ui_font(Weight::Medium)),
                container(
                    text(field_label)
                        .size(12)
                        .color(c.muted)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                )
                .padding(iced::Padding::default().top(14))
                .width(Length::Fill),
                container(field).padding(iced::Padding::default().top(6)),
                container(
                    text(format!("{current_len} / {max_length}"))
                        .size(11)
                        .color(if current_len > max_length { c.danger } else { c.muted }),
                )
                .width(Length::Fill)
                .align_x(Alignment::End)
                .padding(iced::Padding::default().top(4)),
            ]
            .spacing(0)
            .width(Length::Fill);
            if !hint.is_empty() {
                body = body.push(
                    container(
                        text(hint)
                            .size(12)
                            .line_height(1.5)
                            .color(c.muted)
                            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                    )
                    .padding(iced::Padding::default().top(8)),
                );
            }
            body = body.push(
                container(
                    row![
                        action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                        action(app, "Done", Ui::PromptSubmit, ButtonKind::Primary),
                    ]
                    .spacing(14),
                )
                .width(Length::Fill)
                .align_x(Alignment::End)
                .padding(iced::Padding::default().top(22)),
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
                let body = if item.error {
                    t.get("Could not decrypt message").to_owned()
                } else if item.voice.is_some() {
                    t.get("Voice message").to_owned()
                } else if let Some(file) = &item.file {
                    format!("📎 {}", file.name)
                } else if !item.invite_codes.is_empty() {
                    t.get("Server invitation").to_owned()
                } else {
                    item.body.clone()
                };
                column![
                    text(t.get("Message"))
                        .size(16)
                        .font(ui_font(Weight::Medium)),
                    container(
                        text(body)
                            .size(15)
                            .line_height(1.5)
                            .color(c.text)
                            .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                    )
                    .padding(iced::Padding::default().top(14))
                    .width(Length::Fill),
                    container(buttons.wrap())
                        .padding(iced::Padding::default().top(22))
                        .width(Length::Fill)
                        .align_x(Alignment::End),
                ]
                .spacing(0)
                .width(Length::Fill)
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
                .map(|item| item.display_text(app.language))
                .unwrap_or_default();
            let body = column![
                text(t.get("Choose a reaction")).size(16).font(ui_font(Weight::Medium)),
                container(
                    text(preview)
                        .size(12)
                        .line_height(1.45)
                        .color(c.muted)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                )
                .padding([9, 11])
                .max_height(68)
                .clip(true)
                .width(Length::Fill)
                .style(bordered_box(c, c.surface, c.border, 11.0)),
            ]
            .spacing(0)
            .width(Length::Fill);
            let emojis = ["👍", "👎", "❤️", "😂", "😮", "😢", "🙏", "🔥", "👏", "🤔"];
            let mut grid = column![].spacing(12).width(Length::Fill);
            for chunk in emojis.chunks(4) {
                let mut row = row![].spacing(12).width(Length::Fill);
                for emoji in chunk {
                    row = row.push(
                        button(
                            container(emoji_text(*emoji).size(27))
                                .width(Length::Fill)
                                .height(Length::Fill)
                                .center_x(Length::Fill)
                                .center_y(Length::Fill),
                        )
                        .width(Length::Fill)
                        .height(62)
                        .padding(8)
                        .on_press(Ui::Run(Action::Reaction(*id, (*emoji).to_owned())))
                        .style(move |_, status| button::Style {
                            background: Some(Background::Color(if status == button::Status::Hovered {
                                mix(c.surface, c.accent, 0.20)
                            } else {
                                c.surface
                            })),
                            text_color: c.text,
                            border: Border {
                                color: if status == button::Status::Hovered {
                                    c.accent
                                } else {
                                    c.border
                                },
                                width: 1.0,
                                radius: c.radius(16.0).into(),
                            },
                            shadow: Shadow::default(),
                        }),
                    );
                }
                for _ in chunk.len()..4 {
                    row = row.push(Space::new(Length::Fill, 0.0));
                }
                grid = grid.push(row);
            }
            body.push(container(grid).padding(iced::Padding::default().top(18)))
                .into()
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
            let own = mine.unwrap_or(0);
            let can_admin_mute = member.is_some()
                && *user_id != own
                && call.is_some_and(|call| {
                    !call.direct
                        && app.room() == Some(call.room)
                        && conversation_kind(app, call.room) == "channel"
                })
                && app
                    .server
                    .and_then(|id| app.lists.servers.iter().find(|server| server.id == id))
                    .is_some_and(|server| server.permissions.kick);
            let body = container(
                column![
                    text(t.get("Volume for you")).size(15).color(c.text),
                    slider(0.0..=100.0, volume * 100.0, move |value| {
                        Ui::MixVolumeAbs(*user_id, value / 100.0)
                    })
                    .width(Length::Fill),
                ]
                .spacing(8)
                .width(Length::Fill),
            )
            .width(Length::Fill);
            let mut actions = row![
                action(app, "Close", Ui::Close, ButtonKind::Plain),
                label_action(
                    app,
                    t.get(if muted { "Unmute for me" } else { "Mute for me" }).to_owned(),
                    Ui::MixMute(*user_id),
                    ButtonKind::Plain,
                ),
            ]
            .spacing(14);
            if can_admin_mute {
                if let (Some(call), Some(user)) = (call, member) {
                    actions = actions.push(label_action(
                        app,
                        t.get(if user.admin_muted {
                            "Unmute in channel"
                        } else {
                            "Mute in channel"
                        })
                        .to_owned(),
                        Ui::Run(Action::VoiceMute(call.room, *user_id, !user.admin_muted)),
                        ButtonKind::Plain,
                    ));
                }
            }
            column![
                text(display).size(16).font(ui_font(Weight::Medium)),
                container(body).padding(iced::Padding::default().top(14)),
                container(actions.wrap())
                    .width(Length::Fill)
                    .align_x(Alignment::End)
                    .padding(iced::Padding::default().top(22)),
            ]
            .spacing(0)
            .width(Length::Fill)
            .into()
        }
        Dialog::MediaSettings => {
            let field_block = |label_text: String, control: Element<'a, Ui>, hint: Option<String>| -> Element<'a, Ui> {
                let mut col = column![
                    text(label_text).size(15).color(c.text),
                    container(control).padding(iced::Padding::default().top(4)),
                ]
                .spacing(0)
                .width(Length::Fill);
                if let Some(hint) = hint {
                    col = col.push(
                        text(hint)
                            .size(12)
                            .line_height(1.45)
                            .color(c.muted)
                            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                    );
                }
                container(col)
                    .padding(iced::Padding {
                        top: 12.0,
                        right: 0.0,
                        bottom: 12.0,
                        left: 0.0,
                    })
                    .width(Length::Fill)
                    .into()
            };
            let mut body = column![
                text(t.get("Sound and video")).size(16).font(ui_font(Weight::Medium)),
            ]
            .spacing(0)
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
            body = body.push(field_block(
                t.get("Microphone").to_owned(),
                settings_select(app, mic_options, mic_selected, |choice| {
                    Ui::Field(Field::Microphone, choice.value)
                })
                .width(Length::Fill)
                .into(),
                None,
            ));

            let mut camera_options = vec![Choice::new(t.get("Default"), "")];
            if app.camera_devices.is_empty() {
                // Device enumeration can still be loading; fall back to the
                // default entry instead of inventing Camera 1-4 placeholders.
            } else {
                camera_options.extend(app.camera_devices.iter().map(|(id, label)| {
                    Choice::new(label.clone(), id.clone())
                }));
            }
            let camera_selected = camera_options
                .iter()
                .find(|choice| choice.value == app.settings.camera)
                .cloned()
                .or_else(|| camera_options.first().cloned());
            body = body.push(field_block(
                t.get("Camera").to_owned(),
                settings_select(app, camera_options, camera_selected, |choice| {
                    Ui::Field(Field::Camera, choice.value)
                })
                .width(Length::Fill)
                .into(),
                None,
            ));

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
            body = body.push(field_block(
                t.get("Audio output").to_owned(),
                settings_select(app, output_options, output_selected, |choice| {
                    Ui::Field(Field::AudioOutput, choice.value)
                })
                .width(Length::Fill)
                .into(),
                None,
            ));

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
            let mut screen_col = column![
                text(t.get("Screen audio")).size(15).color(c.text),
                container(
                    settings_select(app, screen_options, screen_selected, |choice| {
                        Ui::Field(Field::ScreenAudio, choice.value)
                    })
                    .width(Length::Fill)
                )
                .padding(iced::Padding::default().top(4)),
                text(t.get("Choose a system monitor or virtual input if the browser does not capture screen audio. Do not choose a microphone for system sound."))
                    .size(12)
                    .line_height(1.45)
                    .color(c.muted)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            ]
            .spacing(4)
            .width(Length::Fill);
            let _ = &screen_col;
            body = body.push(
                container(screen_col)
                    .padding(iced::Padding {
                        top: 12.0,
                        right: 0.0,
                        bottom: 12.0,
                        left: 0.0,
                    })
                    .width(Length::Fill),
            );

            body = body.push(
                container(
                    row![
                        web_checkbox(app, app.settings.noise_suppression, Some(Ui::NoiseSuppression(!app.settings.noise_suppression))),
                        text(t.get("Noise suppression")).size(15).color(c.text),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding(iced::Padding {
                    top: 12.0,
                    right: 0.0,
                    bottom: 12.0,
                    left: 0.0,
                })
                .width(Length::Fill),
            );
            body = body.push(
                container(
                    row![
                        web_checkbox(app, app.settings.push_to_talk, Some(Ui::PushToTalk(!app.settings.push_to_talk))),
                        text(t.get("Push to talk (Space outside a text field or the toolbar button)"))
                            .size(15)
                            .color(c.text)
                            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding(iced::Padding {
                    top: 12.0,
                    right: 0.0,
                    bottom: 12.0,
                    left: 0.0,
                })
                .width(Length::Fill),
            );
            body = body.push(
                container(
                    text(app.media_status.as_str())
                        .size(12)
                        .color(c.danger)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                )
                .width(Length::Fill)
                .padding(iced::Padding {
                    top: 0.0,
                    right: 0.0,
                    bottom: 6.0,
                    left: 0.0,
                }),
            );
            #[cfg(target_os = "macos")]
            {
                let privacy = column![
                    text(t.get("macOS permissions"))
                        .size(15)
                        .font(ui_font(Weight::Medium))
                        .color(c.text),
                    text(t.get("After changing a permission, restart Belka."))
                        .size(12)
                        .line_height(1.45)
                        .color(c.muted)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                    row![
                        action(
                            app,
                            "Open camera settings",
                            Ui::OpenPrivacy("camera"),
                            ButtonKind::Plain,
                        ),
                        action(
                            app,
                            "Open screen recording settings",
                            Ui::OpenPrivacy("screen"),
                            ButtonKind::Plain,
                        ),
                    ]
                    .spacing(8)
                    .wrap(),
                ]
                .spacing(8)
                .width(Length::Fill);
                body = body.push(
                    container(privacy)
                        .padding(iced::Padding {
                            top: 8.0,
                            right: 0.0,
                            bottom: 12.0,
                            left: 0.0,
                        })
                        .width(Length::Fill),
                );
            }
            body = body.push(
                container(
                    button(
                        container(text(t.get("Close")).size(15).font(ui_font(Weight::Medium)))
                            .center_x(Length::Fill)
                            .center_y(Length::Fill),
                    )
                    .height(40)
                    .padding([8, 12])
                    .on_press(Ui::Close)
                    .style(button_style(c, ButtonKind::Plain)),
                )
                .padding(iced::Padding {
                    top: 8.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: 6.0,
                }),
            );
            body.into()
        }
        Dialog::ServerConsole(tab) => {
            let Some(server) = app
                .server
                .and_then(|id| app.lists.servers.iter().find(|server| server.id == id))
            else {
                let missing: Element<'a, Ui> = column![
                    text(t.get("Server not found")).size(15),
                    container(action(app, "Close", Ui::Close, ButtonKind::Primary))
                        .width(Length::Fill)
                        .align_x(Alignment::End),
                ]
                .spacing(14)
                .into();
                return (missing, 720.0);
            };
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
            let mut tabs = row![].spacing(4);
            for item in &allowed {
                let key = match item {
                    ConsoleTab::Overview => "Overview",
                    ConsoleTab::Members => "Members",
                    ConsoleTab::Roles => "Roles",
                    ConsoleTab::Channels => "Channels",
                };
                let active = *item == current;
                tabs = tabs.push(
                    button(centered_label(t.get(key), 13))
                        .height(34)
                        .padding([7, 12])
                        .on_press(Ui::ConsoleTab(*item))
                        .style(move |_, status| {
                            let (fill, border, ink) = if active {
                                (c.accent, Color::TRANSPARENT, c.ink)
                            } else if status == button::Status::Hovered {
                                (c.bg_hover, Color::TRANSPARENT, c.text)
                            } else {
                                (Color::TRANSPARENT, Color::TRANSPARENT, c.muted)
                            };
                            button::Style {
                                background: Some(Background::Color(fill)),
                                text_color: ink,
                                border: Border {
                                    color: border,
                                    width: 1.0,
                                    radius: c.radius.into(),
                                },
                                shadow: Shadow::default(),
                            }
                        }),
                );
            }
            let tabs_block = column![
                container(tabs.wrap()).padding(iced::Padding::default().bottom(8)),
                border_px(c, false),
            ]
            .spacing(0)
            .width(Length::Fill);
            let i_am_owner = server.owner_id == mine.unwrap_or_default();
            let my_rank = app
                .console_members
                .iter()
                .find(|member| Some(member.user_id) == mine)
                .map_or(0, |member| member.rank);
            let my_perms = server.permissions;
            let mut pane = column![].spacing(10).width(Length::Fill);
            if app.console_loading {
                pane = pane.push(console_status_line(app, t.get("Loading…"), false));
            }
            match current {
                    ConsoleTab::Overview => {
                        if !server.permissions.manage_server {
                            pane = pane.push(console_status_line(
                                app,
                                t.get("You do not have permission to manage this server."),
                                true,
                            ));
                        } else {
                            pane = pane
                                .push(form_field(
                                    app,
                                    "Server name",
                                    input(app, "Server name", &app.name, Field::Name).into(),
                                ))
                                .push(
                                    container(
                                        action(
                                            app,
                                            "Save name",
                                            Ui::Run(Action::RenameServer(
                                                server.id,
                                                app.name.trim().to_owned(),
                                            )),
                                            ButtonKind::Primary,
                                        ),
                                    )
                                    .width(Length::Fill),
                                );
                            if i_am_owner {
                                pane = pane.push(
                                    container(
                                        label_action(
                                            app,
                                            t.get("Delete server").to_owned(),
                                            Ui::OpenDialog(Dialog::DeleteServerConfirm {
                                                server: server.id,
                                                name: server.name.clone(),
                                                public: false,
                                            }),
                                            ButtonKind::Danger,
                                        ),
                                    )
                                    .width(Length::Fill),
                                );
                            }
                        }
                    }
                    ConsoleTab::Members => {
                        let mut list = column![].spacing(6).width(Length::Fill);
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
                                row![
                                    emoji_text(avatar(&member.avatar_emoji)).size(14),
                                    text(name.clone())
                                        .size(14)
                                        .color(name_color)
                                        .wrapping(iced::widget::text::Wrapping::None),
                                ]
                                .spacing(4)
                                .align_y(Alignment::Center),
                            )
                            .padding(0)
                            .on_press(Ui::Profile(member.user_id, ProfileAnchor::Chat))
                            .style(move |_, status| button::Style {
                                background: None,
                                text_color: if status == button::Status::Hovered {
                                    mix(name_color, Color::WHITE, 0.2)
                                } else {
                                    name_color
                                },
                                border: Border::default(),
                                shadow: Shadow::default(),
                                ..button::Style::default()
                            });
                            let mut who = row![name_btn].spacing(8).align_y(Alignment::Center);
                            if banned {
                                who = who.push(console_member_tag(app, t.get("Banned").to_owned()));
                            }
                            let who = who.wrap();
                            let mut actions = row![].spacing(6).align_y(Alignment::Center);
                            let locked = member.role == "owner"
                                || (!i_am_owner && member.rank >= my_rank);
                            if my_perms.manage_roles
                                && !locked
                                && !self_member
                                && !banned
                            {
                                let mut options = vec![Choice::new(t.get("No role"), "")];
                                for role in &app.roles {
                                    if role.rank >= my_rank
                                        || !my_perms.can_grant(&role.permissions)
                                    {
                                        continue;
                                    }
                                    options.push(Choice::new(role.name.clone(), role.id.to_string()));
                                }
                                let selected_value = member.role_id.map(|id| id.to_string()).unwrap_or_default();
                                let selected = options
                                    .iter()
                                    .find(|choice| choice.value == selected_value)
                                    .cloned()
                                    .or_else(|| options.first().cloned());
                                if app.member_role_pending() == Some(member.user_id) {
                                    actions = actions.push(
                                        text(t.get("Loading…")).size(12).color(c.muted),
                                    );
                                } else {
                                    actions = actions.push(
                                        role_select_choice(app, options, selected, move |choice| {
                                            let role_id = choice.value.parse::<i64>().ok();
                                            Ui::Run(Action::AssignRole(
                                                server.id,
                                                member.user_id,
                                                role_id,
                                            ))
                                        }),
                                    );
                                }
                            } else if let Some(role_name) = &member.role_name {
                                actions = actions.push(
                                    text(role_name.clone()).size(12).color(c.muted),
                                );
                            }
                            let can_touch = !self_member && (i_am_owner || member.rank < my_rank);
                            if banned {
                                if my_perms.ban && can_touch {
                                    actions = actions.push(mini_button(
                                        app,
                                        t.get("Unban").to_owned(),
                                        (app.moderation_pending() != Some(member.user_id)).then_some(
                                            Ui::OpenDialog(Dialog::MemberModerationConfirm {
                                                server: server.id,
                                                user_id: member.user_id,
                                                username: name.clone(),
                                                action: "unban",
                                                label: "Unban",
                                            }),
                                        ),
                                        false,
                                    ));
                                }
                            } else if member.role != "owner" && can_touch {
                                if my_perms.kick {
                                    actions = actions.push(mini_button(
                                        app,
                                        t.get("Kick").to_owned(),
                                        (app.moderation_pending() != Some(member.user_id)).then_some(
                                            Ui::OpenDialog(Dialog::MemberModerationConfirm {
                                                server: server.id,
                                                user_id: member.user_id,
                                                username: name.clone(),
                                                action: "kick",
                                                label: "Kick",
                                            }),
                                        ),
                                        false,
                                    ));
                                }
                                if my_perms.ban {
                                    actions = actions.push(mini_button(
                                        app,
                                        t.get("Ban").to_owned(),
                                        (app.moderation_pending() != Some(member.user_id)).then_some(
                                            Ui::OpenDialog(Dialog::MemberModerationConfirm {
                                                server: server.id,
                                                user_id: member.user_id,
                                                username: name.clone(),
                                                action: "ban",
                                                label: "Ban",
                                            }),
                                        ),
                                        false,
                                    ));
                                }
                            }
                            let content = row![
                                container(who).width(Length::Fill),
                                container(actions.wrap()),
                            ]
                            .spacing(10)
                            .align_y(Alignment::Center)
                            .width(Length::Fill);
                            list = list.push(console_row(app, content.into()));
                        }
                        pane = pane.push(
                            container(clean_scrollable(list).height(Length::Shrink))
                                .max_height((app.window_height * 0.46).clamp(120.0, 700.0)),
                        );
                    }
                    ConsoleTab::Roles => {
                        let can_edit = my_perms.manage_roles && my_rank > 0;
                        let mut list = column![].spacing(6).width(Length::Fill);
                        for role in &app.roles {
                            let owner = role.rank >= 1000;
                            let role_color = role
                                .color
                                .as_deref()
                                .and_then(hex_color)
                                .unwrap_or(c.muted);
                            let dot = container(Space::new(10.0, 10.0)).style(move |_| {
                                container::Style {
                                    background: Some(role_color.into()),
                                    border: Border {
                                        color: Color::from_rgba(1.0, 1.0, 1.0, 0.18),
                                        width: 1.0,
                                        radius: c.radius(0.0).into(),
                                    },
                                    ..Default::default()
                                }
                            });
                            let granted = permission_keys()
                                .into_iter()
                                .filter(|(key, _, _)| has_permission(&role.permissions, key))
                                .map(|(_, title, _)| t.get(title).to_lowercase())
                                .collect::<Vec<_>>();
                            let summary = if granted.is_empty() {
                                t.get("without permissions").to_lowercase()
                            } else {
                                granted.join(" · ")
                            };
                            let mut head = row![dot, text(role.name.as_str()).size(14).color(c.text)]
                                .spacing(8)
                                .align_y(Alignment::Center);
                            if owner {
                                head = head.push(console_member_tag(app, t.get("Owner").to_owned()));
                            }
                            let left = column![
                                head,
                                container(text(summary).size(11).color(c.muted))
                                    .width(Length::Fill)
                                    .clip(true),
                            ]
                            .spacing(4)
                            .width(Length::Fill);
                            let mut actions = row![].spacing(6).align_y(Alignment::Center);
                            if can_edit && !owner && role.rank < my_rank {
                                actions = actions.push(mini_button(
                                    app,
                                    t.get("Edit").to_owned(),
                                    Some(Ui::OpenRoleEditor(Some(role.id))),
                                    false,
                                ));
                                actions = actions.push(mini_button(
                                    app,
                                    t.get("Delete").to_owned(),
                                    Some(Ui::OpenDialog(Dialog::DeleteRoleConfirm {
                                        server: server.id,
                                        role: role.id,
                                        name: role.name.clone(),
                                    })),
                                    true,
                                ));
                            }
                            let content = row![container(left).width(Length::Fill), actions]
                                .spacing(10)
                                .align_y(Alignment::Center)
                                .width(Length::Fill);
                            list = list.push(console_row(app, content.into()));
                        }
                        pane = pane.push(
                            container(clean_scrollable(list).height(Length::Shrink))
                                .max_height((app.window_height * 0.46).clamp(120.0, 700.0)),
                        );
                        let mut footer = row![].spacing(10).align_y(Alignment::Center);
                        if can_edit {
                            footer = footer.push(secondary_natural(
                                app,
                                format!("+ {}", t.get("New role")),
                                Ui::OpenRoleEditor(None),
                            ));
                        } else {
                            footer = footer.push(
                                text(t.get("Only someone with \"Manage roles\" can change role permissions."))
                                    .size(12)
                                    .color(c.muted)
                                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                            );
                        }
                        pane = pane.push(container(footer.wrap()).width(Length::Fill));
                    }
                    ConsoleTab::Channels => {
                        let can_edit = my_perms.manage_channels;
                        let mut list = column![].spacing(6).width(Length::Fill);
                        for channel in &app.channels {
                            let voice = channel.kind == "voice";
                            let mut line = row![
                                container(
                                    text(if voice { "🔈" } else { "#" })
                                        .size(13)
                                        .color(c.muted)
                                )
                                .width(18)
                                .align_x(Alignment::Center),
                                text(channel.name.as_str()).size(14).color(c.text),
                                console_member_tag(
                                    app,
                                    t.get(if voice {
                                        "Voice channel kind"
                                    } else {
                                        "Text channel kind"
                                    })
                                    .to_owned(),
                                ),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center);
                            if can_edit {
                                line = line.push(horizontal_space()).push(mini_button(
                                    app,
                                    t.get("Delete").to_owned(),
                                    Some(Ui::OpenDialog(Dialog::DeleteChannelConfirm {
                                        server: server.id,
                                        channel: channel.id,
                                        name: channel.name.clone(),
                                        voice,
                                        console: true,
                                    })),
                                    true,
                                ));
                            }
                            list = list.push(console_row(app, line.into()));
                        }
                        pane = pane.push(
                            container(clean_scrollable(list).height(Length::Shrink))
                                .max_height((app.window_height * 0.46).clamp(120.0, 700.0)),
                        );
                        let text_count = app.channels.iter().filter(|c| c.kind != "voice").count();
                        let voice_count = app.channels.iter().filter(|c| c.kind == "voice").count();
                        let hint = text(format!(
                            "{} {text_count} / {}, {} {voice_count} / {}.",
                            t.get("Text"),
                            app.rtc_config.text_channels_limit.unwrap_or(4),
                            t.get("Voice"),
                            app.rtc_config.voice_channels_limit.unwrap_or(2),
                        ))
                        .size(12)
                        .color(c.muted);
                        let mut footer = row![hint].spacing(10).align_y(Alignment::Center);
                        if can_edit {
                            let name_input = input(
                                app,
                                "Channel name",
                                &app.channel_name,
                                Field::ChannelName,
                            )
                            .on_submit(Ui::Run(Action::CreateChannel(
                                server.id,
                                if app.channel_kind == "voice" { "voice" } else { "text" },
                            )));
                            let kind_options = vec![
                                Choice::new(t.get("Text channel kind"), "text"),
                                Choice::new(t.get("Voice channel kind"), "voice"),
                            ];
                            let kind_selected = kind_options
                                .iter()
                                .find(|choice| choice.value == app.channel_kind)
                                .cloned()
                                .or_else(|| kind_options.first().cloned());
                            footer = footer.push(
                                container(name_input)
                                    .width(Length::Fill)
                                    .max_width(260),
                            )
                            .push(
                                select_choice(app, kind_options, kind_selected, |choice| {
                                    Ui::ChannelKind(if choice.value == "voice" {
                                        "voice"
                                    } else {
                                        "text"
                                    })
                                })
                                .width(120),
                            )
                            .push(secondary_natural(
                                app,
                                t.get("Create").to_owned(),
                                Ui::Run(Action::CreateChannel(
                                    server.id,
                                    if app.channel_kind == "voice" { "voice" } else { "text" },
                                )),
                            ));
                        }
                        pane = pane.push(container(footer.wrap()).width(Length::Fill));
                    }
            }
            if !app.console_error.is_empty() && !app.console_loading {
                pane = pane.push(console_status_line(app, &app.console_error, true));
            } else if !app.console_status.is_empty() && !app.console_loading {
                pane = pane.push(console_status_line(app, &app.console_status, false));
            }
            column![
                text(format!("{} \"{}\"", t.get("Server"), server.name))
                    .size(16)
                    .font(ui_font(Weight::Medium)),
                tabs_block,
                container(clean_scrollable(pane).height(Length::Shrink))
                    .width(Length::Fill),
                container(action(app, "Close", Ui::Close, ButtonKind::Primary))
                    .width(Length::Fill)
                    .align_x(Alignment::End)
                    .padding(iced::Padding::default().top(10)),
            ]
            .spacing(12)
            .width(Length::Fill)
            .into()
        }
        Dialog::RoleEditor(_role_id) => {
            let editing = app.role_edit_id.is_some();
            let title = if editing {
                format!("{} \"{}\"", t.get("Role"), app.role_name)
            } else {
                t.get("New role").to_owned()
            };
            let swatch_color = hex_color(if app.role_color.trim().is_empty() {
                "#99aab5"
            } else {
                &app.role_color
            })
            .unwrap_or(rgb(0x99aab5));
            let color_swatch = button(
                container(Space::new(38.0, 30.0)).style(move |_| container::Style {
                    background: Some(swatch_color.into()),
                    border: Border {
                        color: c.border,
                        width: 1.0,
                        radius: c.radius(0.0).into(),
                    },
                    ..Default::default()
                }),
            )
            .padding(0)
            .on_press(Ui::RoleColorPick)
            .style(move |_, _| button::Style {
                background: None,
                text_color: c.text,
                border: Border::default(),
                shadow: Shadow::default(),
                ..button::Style::default()
            });
            let color_input = input(
                app,
                "#99aab5 or empty",
                &app.role_color,
                Field::RoleColor,
            )
            .id(text_input::Id::new("role-color"));
            let mut form = column![
                form_field(
                    app,
                    "Name",
                    input(app, "For example, \"Moderator\"", &app.role_name, Field::RoleName)
                        .into(),
                ),
                form_field(
                    app,
                    "Color",
                    row![color_swatch, container(color_input).width(Length::Fill)]
                        .spacing(8)
                        .align_y(Alignment::Center)
                        .width(Length::Fill)
                        .into(),
                ),
                form_field(
                    app,
                    "Rank (higher means a higher role)",
                    {
                        let rank_input: Element<'a, Ui> =
                            input(app, "0–99", &app.role_rank, Field::RoleRank).into();
                        column![
                            rank_input,
                            text(t.get("Rank must be between 0 and 99"))
                                .size(11)
                                .color(c.muted),
                        ]
                        .spacing(4)
                        .width(Length::Fill)
                        .into()
                    },
                ),
            ]
            .spacing(10)
            .width(Length::Fill);
            let my_perms = app
                .server
                .and_then(|id| app.lists.servers.iter().find(|server| server.id == id))
                .map(|server| server.permissions)
                .unwrap_or_default();
            let make_permission = |key: &'static str,
                                   title_key: &'static str,
                                   hint_key: &'static str|
             -> Element<'a, Ui> {
                let allowed = has_permission(&my_perms, key);
                let event = allowed.then_some(Ui::RolePerm(key));
                row![
                    web_checkbox(app, has_permission(&app.role_permissions, key), event),
                    column![
                        text(t.get(title_key)).size(12).color(c.text),
                        text(t.get(hint_key))
                            .size(11)
                            .color(c.muted)
                            .line_height(1.35),
                    ]
                    .spacing(1)
                    .width(Length::Fill),
                ]
                .spacing(8)
                .align_y(Alignment::Start)
                .into()
            };
            let permissions_list: Element<'a, Ui> = if app.window_width < 640.0 {
                let mut single = column![].spacing(8).width(Length::Fill);
                for (key, title_key, hint_key) in permission_keys() {
                    single = single.push(make_permission(key, title_key, hint_key));
                }
                single.into()
            } else {
                let mut left = column![].spacing(8).width(Length::Fill);
                let mut right = column![].spacing(8).width(Length::Fill);
                for (index, (key, title_key, hint_key)) in permission_keys().into_iter().enumerate()
                {
                    let item = make_permission(key, title_key, hint_key);
                    if index % 2 == 0 {
                        left = left.push(item);
                    } else {
                        right = right.push(item);
                    }
                }
                row![left, right]
                    .spacing(14)
                    .align_y(Alignment::Start)
                    .width(Length::Fill)
                    .into()
            };
            let permissions = container(
                column![
                    text(t.get("Permissions")).size(12).color(c.muted),
                    permissions_list,
                ]
                .spacing(8)
                .width(Length::Fill),
            )
            .padding(12)
            .width(Length::Fill)
            .style(move |_| container::Style {
                border: Border {
                    color: c.border,
                    width: 1.0,
                    radius: c.radius(0.0).into(),
                },
                ..Default::default()
            });
            form = form.push(permissions);
            let form_scroll =
                container(clean_scrollable(form).height(Length::Shrink))
                    .max_height((app.window_height * 0.58).clamp(160.0, 900.0))
                    .width(Length::Fill);
            column![
                text(title).size(16).font(ui_font(Weight::Medium)),
                form_scroll,
                container(
                    row![
                        action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                        action(app, "Save", Ui::SaveRole, ButtonKind::Primary),
                    ]
                    .spacing(14),
                )
                .width(Length::Fill)
                .align_x(Alignment::End)
                .padding(iced::Padding::default().top(6)),
            ]
            .spacing(12)
            .width(Length::Fill)
            .into()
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
    (inner, width)
}

fn modal_layers<'a>(app: &'a App, inner: Element<'a, Ui>, base_width: f32) -> Vec<Element<'a, Ui>> {
    let c = Colors::from(app);
    let width = base_width.min((app.window_width - 40.0).max(200.0));
    let max_height = (app.window_height * 0.86).clamp(200.0, 2000.0);
    let dialog: Element<'a, Ui> = container(clean_scrollable(inner).height(Length::Shrink))
        .width(width)
        .max_height(max_height)
        .padding(20)
        .style(move |_| container::Style {
            background: Some(c.bg_darker.into()),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: c.radius(18.0).into(),
            },
            ..Default::default()
        })
        .into();
    let outer: Element<'a, Ui> = container(dialog)
        .padding(20)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into();
    let shade: Element<'a, Ui> = mouse_area(
        container(Space::new(Length::Fill, Length::Fill)).style(|_| container::Style {
            background: Some(Color::from_rgba(8.0 / 255.0, 6.0 / 255.0, 6.0 / 255.0, 0.78).into()),
            ..Default::default()
        }),
    )
    .on_press(Ui::Close)
    .into();
    vec![shade, outer]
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

#[cfg(test)]
mod history_layout_tests {
    use super::*;
    use belka_protocol::{
        InvitePreview, Message, Payload, Peer, Reaction, Reply, SystemMessage, VoiceMessage,
    };

    fn sample(id: i64) -> ChatMessage {
        ChatMessage {
            wire: Message {
                id,
                conversation_id: 1,
                sender: Peer {
                    user_id: 2,
                    username: "test".into(),
                    crypto_public_key: String::new(),
                    avatar_emoji: "🐼".into(),
                },
                display_name: "Test".into(),
                avatar_emoji: "🐼".into(),
                payload: Payload {
                    version: 0,
                    iv: String::new(),
                    ciphertext: String::new(),
                    envelopes: vec![],
                },
                created_at: 1,
                reactions: vec![],
                role_color: None,
                badge: None,
                system: None,
            },
            body: "A normal chat message".into(),
            reply: None,
            voice: None,
            file: None,
            invite_codes: vec![],
            invite_only: false,
            error: false,
            system: None,
            stamp: "12:00".into(),
        }
    }

    fn call_message(id: i64, status: &str) -> ChatMessage {
        let mut item = sample(id);
        item.body.clear();
        let system = SystemMessage {
            kind: "call".into(),
            status: status.into(),
            duration: 42,
            caller_id: 2,
            caller_name: "Test".into(),
            group: false,
        };
        item.wire.system = Some(system.clone());
        item.system = Some(system);
        item
    }

    #[test]
    fn mixed_history_never_fills_the_unbounded_scroll_axis() {
        let mut app = App::for_view_test();
        app.active = Some((1, "Test".into()));
        let mut reply = sample(3);
        reply.reply = Some(Reply {
            id: 1,
            author: "Test".into(),
            text: "Quoted message".into(),
        });
        reply.wire.reactions.push(Reaction {
            emoji: "👍".into(),
            count: 1,
            selected: true,
        });
        let mut voice = sample(5);
        voice.voice = Some(VoiceMessage {
            id: 5,
            dur: 10,
            key: None,
            mime: None,
        });
        let mut file = sample(6);
        file.file = Some(crate::state::FileCard {
            name: "test.txt".into(),
            size: "1 KB".into(),
            url: "https://example.com/test.txt".into(),
            previewable: true,
        });
        let mut invite = sample(7);
        invite.invite_only = true;
        invite.invite_codes.push("test-code".into());
        app.invite_previews.insert(
            "test-code".into(),
            InvitePreview {
                server_name: "Test server".into(),
                member_count: 2,
                ..Default::default()
            },
        );
        app.messages = vec![
            sample(1),
            call_message(2, "missed"),
            reply,
            call_message(4, "ended"),
            voice,
            file,
            invite,
            sample(8),
        ];

        for square in [false, true] {
            app.settings.square = square;
            for (index, item) in app.messages.iter().enumerate() {
                let element = bubble(&app, item, false, 480.0);
                assert!(
                    !element.as_widget().size_hint().height.is_fill(),
                    "message {index} requested Fill height"
                );
            }
            // Scrollable::new itself asserts this contract in debug builds.
            let _ = message_history(&app, 10.0, 24.0, 480.0);
            // Rendering a populated chat during a refresh uses the same
            // scrollable hierarchy as rendering it after loading completes.
            for loading in [true, false] {
                app.loading = loading;
                let _ = chat(&app);
            }
        }
    }

    #[test]
    fn role_controls_keep_intrinsic_height_in_console_scrollables() {
        let mut app = App::for_view_test();
        for square in [false, true] {
            app.settings.square = square;
            let choice = Choice::new("Member", "1");
            let control =
                role_select_choice(&app, vec![choice.clone()], Some(choice), |_| Ui::Noop);
            let member = console_row(&app, row![text("Test"), control].into());
            assert!(!member.as_widget().size_hint().height.is_fill());
            let _ = clean_scrollable(iced::widget::column![member].width(Length::Fill));
        }
    }
}
