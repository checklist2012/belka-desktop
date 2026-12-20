use std::sync::atomic::Ordering;

use chrono::{DateTime, Local};
use iced::{
    application,
    widget::{
        button, checkbox, column, container, horizontal_space, image, mouse_area, row, scrollable,
        stack, svg, text_input, tooltip, Space,
    },
    Alignment, Background, Border, Color, ContentFit, Element, Length, Shadow, Theme,
};

use crate::{
    connection::{default_endpoint, network_name},
    state::{Action, App, Call, CallPhase, ChatMessage, Dialog, Field, Panel, Startup, TotpAction, Ui},
};
use belka_media::video::Source;
use belka_protocol::Network;

fn text<'a>(value: impl iced::widget::text::IntoFragment<'a>) -> iced::widget::Text<'a> {
    iced::widget::text(value).shaping(iced::widget::text::Shaping::Advanced)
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
    radius: f32,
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
        // Brown keeps the pure white accent as the base for soft surfaces and
        // ink derivation, while buttons use the softer #c3c2c2 value.
        let button = if theme == 0 { rgb(0xc3c2c2) } else { accent };
        let ink = if luminance(accent) >= 0.179 {
            rgb(0x0b0d0e)
        } else {
            Color::WHITE
        };
        Self {
            bg,
            surface,
            raised,
            border,
            text,
            muted,
            accent,
            button,
            ink,
            soft: mix(surface, accent, 0.16),
            radius: if app.settings.square { 0.0 } else { 12.0 },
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
        let (base, ink) = match kind {
            ButtonKind::Plain => (c.surface, c.text),
            ButtonKind::Primary => (c.button, c.ink),
            ButtonKind::Selected => (c.soft, c.text),
            ButtonKind::Danger => (rgb(0x48232e), Color::WHITE),
        };
        let fill = match status {
            button::Status::Hovered => mix(base, Color::WHITE, 0.07),
            button::Status::Pressed => mix(base, c.bg, 0.18),
            button::Status::Disabled => mix(base, c.bg, 0.65),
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
                color: c.border,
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
    button(text(app.language.get(label)).size(13))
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
    button(text(label).size(13))
        .padding([9, 12])
        .on_press(event)
        .style(button_style(app.into(), kind))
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

fn selected_chip<'a>(
    app: &App,
    label: String,
    event: Option<Ui>,
    selected: bool,
) -> button::Button<'a, Ui> {
    button(text(label).size(13))
        .padding([8, 11])
        .on_press_maybe(event)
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
    let button = button(
        container(icon(bytes, if size >= 48 { 24 } else { 19 }, ink))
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

fn call_control<'a>(
    app: &App,
    bytes: &'static [u8],
    label: &'static str,
    event: Option<Ui>,
    kind: ButtonKind,
) -> Element<'a, Ui> {
    container(icon_button(app, bytes, label, event, 52, kind))
        .padding(6)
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

fn avatar(value: &str) -> String {
    if value.is_empty() {
        "🙂".into()
    } else {
        value.chars().take(12).collect()
    }
}

fn presence_online(app: &App, user_id: i64, fallback: bool, fallback_status: &str) -> bool {
    if let Some(presence) = app.presence.get(&user_id) {
        presence.online
    } else {
        fallback && fallback_status != "offline" && fallback_status != "invisible"
    }
}

fn presence_status<'a>(app: &'a App, user_id: i64, fallback: &'a str) -> &'a str {
    app.presence
        .get(&user_id)
        .map_or(fallback, |presence| presence.status.as_str())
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
    for kind in badge.unwrap_or_default().split('+').filter(|kind| !kind.is_empty()) {
        match kind {
            "artist" => kinds.push("Artist"),
            "sponsor" => kinds.push("Sponsor"),
            "tester" => kinds.push("Tester"),
            _ => {}
        }
    }
    kinds
}

fn badge_pills<'a>(app: &'a App, badge: Option<&str>, is_admin: bool, compact: bool) -> Element<'a, Ui> {
    let mut row = row![].spacing(5).align_y(Alignment::Center);
    let mut count = 0;
    if is_admin {
        let label = if compact {
            "🛡️".to_owned()
        } else {
            format!("🛡️ {}", app.language.get("Administrator"))
        };
        row = row.push(pill(app, label));
        count += 1;
    }
    for kind in badge_names(badge) {
        let emoji = match kind {
            "Artist" => "🎵",
            "Sponsor" => "💱",
            _ => "🧪",
        };
        let label = if compact {
            emoji.to_owned()
        } else {
            format!("{emoji} {}", app.language.get(kind))
        };
        row = row.push(pill(app, label));
        count += 1;
    }
    if count == 0 {
        Space::new(0, 0).into()
    } else {
        row.into()
    }
}

pub fn view(app: &App) -> Element<'_, Ui> {
    let page = if let Some(picker) = &app.picker {
        instances(app, picker)
    } else if app.online.is_none() {
        if matches!(app.startup, Startup::Ready) { login(app) } else { startup(app) }
    } else {
        desktop(app)
    };
    let page: Element<'_, Ui> = if let Some(dialog) = &app.dialog {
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
        .padding([9, 14])
        .max_width(620)
        .style(plain_container(c, c.raised));
        stack![
            page,
            container(toast)
                .padding(20)
                .center_x(Length::Fill)
                .align_bottom(Length::Fill)
        ]
        .into()
    }
}

fn network_badge(app: &App, network: Network) -> Element<'_, Ui> {
    let c = Colors::from(app);
    container(text(app.language.get(network_name(network))).size(12).color(c.accent))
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
    ].spacing(14).align_y(Alignment::Center)].spacing(14);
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
            body = body
                .push(text(t.get(message)).size(20))
                .push(action(app, "Cancel", Ui::CancelConnection, ButtonKind::Plain));
        }
        Startup::Restoring => {
            body = body
                .push(text(t.get("Restoring saved session…")).size(20))
                .push(action(app, "Cancel", Ui::CancelConnection, ButtonKind::Plain));
        }
        Startup::Failed(error) => {
            let ygg = app.target.as_ref().is_some_and(|target| target.network == Network::Ygg)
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
    container(container(body).width(460).padding(30).style(surface(c, c.surface, true)))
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
                icon(svg_bytes!("icon-belka"), 65, c.text),
                text("Belka").size(30)
            ]
            .spacing(16)
            .align_y(Alignment::Center)
        )
        .center_x(Length::Fill)
        .padding(iced::Padding::default().bottom(17)),
        text(app.language.login_heading(t.get(network_name(app.settings.network))))
            .size(15),
        input(app, "Username", &app.username, Field::Username),
        password,
    ]
    .spacing(13);
    if app.settings.endpoint.trim_end_matches('/')
        != default_endpoint(app.settings.network).trim_end_matches('/')
    {
        if let Some(name) = app.instance_name(app.settings.network, &app.settings.endpoint) {
            fields = fields.push(
                text(instance_label(app, app.settings.network, name, &app.settings.endpoint))
                    .size(12)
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
        container(text(t.get(if app.busy {
            "Connecting…"
        } else {
            "Log in"
        })))
        .center_x(Length::Fill),
    )
    .on_press_maybe(submit)
    .padding(10)
    .width(Length::Fill)
    .style(button_style(c, ButtonKind::Primary));
    let register = button(container(text(t.get("Register"))).center_x(Length::Fill))
        .on_press_maybe((!app.busy && !app.needs_totp).then_some(Ui::Authenticate(true)))
        .padding(10)
        .width(Length::Fill)
        .style(button_style(c, ButtonKind::Plain));
    let back = button(container(text(t.get("Go back to instances"))).center_x(Length::Fill))
        .on_press(Ui::Panel(Panel::Instances))
        .padding(10)
        .width(Length::Fill)
        .style(button_style(c, ButtonKind::Plain));
    let box_ = fields
        .push(row![login, register].spacing(10))
        .push(back);
    container(
        container(box_)
            .width(420)
            .padding(39)
            .style(surface(c, c.surface, true)),
    )
    .center_x(Length::Fill)
    .center_y(Length::Fill)
    .padding(12)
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
        let mut section = column![text(t.get(network_name(network))).size(13).color(c.accent)]
            .spacing(8);
        for (_, instance) in entries {
            let name = instance_label(app, network, &instance.name, &instance.url);
            let connected_now = transport_url.as_deref()
                == Some(instance.url.trim_end_matches('/'));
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
        container(
            column![header, scrollable(list).height(Length::Shrink), add].spacing(14),
        )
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
    let main = if app.panel == Panel::Settings {
        settings(app)
    } else {
        chat(app)
    };
    let mut page = row![rail(app), sidebar(app), main].height(Length::Fill);
    if app.show_roster && app.panel == Panel::Chat {
        page = page.push(roster(app));
    }
    if let Some(profile) = &app.show_profile {
        let overlay = profile_popover(app, profile);
        let base: Element<'_, Ui> = page.into();
        return stack![base, overlay].into();
    }
    page.into()
}

fn profile_popover<'a>(app: &'a App, profile: &'a belka_protocol::Profile) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let mine = app.mine() == Some(profile.id);
    let mut view = column![].spacing(9);
    view = view.push(
        row![
            container(text(avatar(&profile.avatar_emoji)).size(25))
                .width(42)
                .height(42)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .style(plain_container(c, c.surface)),
            column![
                text(profile.display_name.clone()).size(20),
                text(format!(
                    "@{} · #{}",
                    profile.username, profile.account_no
                ))
                .size(12)
                .color(c.muted)
            ]
            .spacing(2)
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    );
    view = view.push(badge_pills(app, profile.badge.as_deref(), profile.is_admin, false));
    view = view
        .push(label(app, "About me"))
        .push(
            text(if profile.bio.trim().is_empty() {
                t.get("Nothing yet")
            } else {
                profile.bio.as_str()
            })
            .size(14)
            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
        );
    if let Some(role) = &profile.role {
        let role_text = text(role.name.clone()).size(14);
        let role_text = match role.color.as_deref().and_then(hex_color) {
            Some(color) => role_text.color(color),
            None => role_text,
        };
        view = view
            .push(label(app, "Role on the server"))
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
    view = view
        .push(label(app, "Shared servers"))
        .push(text(shared).size(14).wrapping(iced::widget::text::Wrapping::WordOrGlyph));
    let registered = format_date(profile.created_at);
    if !registered.is_empty() {
        view = view
            .push(label(app, "Registration date"))
            .push(text(registered).size(14));
    }
    if profile.badge.as_deref().is_some_and(|badge| {
        badge.split('+').any(|kind| kind == "artist")
    }) && (profile.badge_url.starts_with("https://") || profile.badge_url.starts_with("http://"))
    {
        view = view.push(action(
            app,
            "Artist link",
            Ui::Link(profile.badge_url.clone()),
            ButtonKind::Plain,
        ));
    }
    if !mine {
        let block_label = if profile.blocked_by_me { "Unblock" } else { "Block" };
        let block_event = if profile.blocked_by_me {
            Ui::Run(Action::BlockUser(profile.id, false))
        } else {
            Ui::Confirm(Action::BlockUser(profile.id, true))
        };
        let mut buttons = row![
            label_action(
                app,
                t.get("Message").to_owned(),
                Ui::Run(Action::Dm(profile.username.clone())),
                ButtonKind::Primary,
            ),
            label_action(
                app,
                t.get(block_label).to_owned(),
                block_event,
                ButtonKind::Plain,
            ),
        ]
        .spacing(8);
        if let Some(public_key) = &profile.crypto_public_key {
            buttons = buttons.push(label_action(
                app,
                t.get("Reset pinned key").to_owned(),
                Ui::Confirm(Action::ResetPin(profile.id)),
                ButtonKind::Plain,
            ));
            if let Ok(fingerprint) = belka_crypto::fingerprint(public_key) {
                view = view.push(
                    text(fingerprint)
                        .size(10)
                        .color(c.muted)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                );
            }
        }
        view = view.push(buttons.wrap());
    } else {
        view = view.push(label_action(
            app,
            t.get("Delete my account").to_owned(),
            Ui::OpenDialog(Dialog::DeleteAccount),
            ButtonKind::Danger,
        ));
    }
    if profile.viewer_is_admin {
        view = view.push(label(app, "Administration"));
        let kinds = profile.badge.as_deref().unwrap_or_default().split('+').collect::<Vec<_>>();
        let mut admin = row![].spacing(7);
        if kinds.contains(&"artist") {
            admin = admin.push(label_action(
                app,
                t.get("Remove artist badge").to_owned(),
                Ui::Run(Action::RemoveBadge(profile.id, "artist".into())),
                ButtonKind::Plain,
            ));
        }
        if kinds.contains(&"sponsor") {
            admin = admin.push(label_action(
                app,
                t.get("Remove sponsor badge").to_owned(),
                Ui::Run(Action::RemoveBadge(profile.id, "sponsor".into())),
                ButtonKind::Plain,
            ));
        }
        if kinds.contains(&"tester") {
            admin = admin.push(label_action(
                app,
                t.get("Remove tester badge").to_owned(),
                Ui::Run(Action::RemoveBadge(profile.id, "tester".into())),
                ButtonKind::Plain,
            ));
        } else {
            admin = admin.push(label_action(
                app,
                t.get("Grant tester badge").to_owned(),
                Ui::Run(Action::GrantBadge(profile.id, "tester".into())),
                ButtonKind::Plain,
            ));
        }
        admin = admin.push(label_action(
            app,
            t.get("Delete this account?").to_owned(),
            Ui::Confirm(Action::AdminDeleteUser(profile.id)),
            ButtonKind::Danger,
        ));
        view = view.push(admin.wrap());
    }
    view = view.push(action(app, "Close", Ui::Close, ButtonKind::Plain));
    let card = container(scrollable(view))
        .width(330)
        .max_height(600)
        .padding(16)
        .style(surface(c, c.raised, true));
    // Non-dimming popover: outside clicks close it, the rest of the UI stays usable.
    stack![
        mouse_area(Space::new(Length::Fill, Length::Fill)).on_press(Ui::Close),
        container(card)
            .padding(14)
            .align_right(Length::Fill)
            .align_bottom(Length::Fill)
    ]
    .into()
}

fn rail(app: &App) -> Element<'_, Ui> {
    let c = Colors::from(app);
    let mut rail = column![icon_button(
        app,
        svg_bytes!("icon-belka"),
        "Home",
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
    container(scrollable(rail).width(Length::Fill))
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
        row![text("Belka").size(22), network_badge(app, app.settings.network)]
            .spacing(8).align_y(Alignment::Center).wrap()
    ].spacing(12);
    if let Some(server) = app
        .lists
        .servers
        .iter()
        .find(|server| app.server == Some(server.id))
    {
        items = items.push(text(server.name.clone()).size(17));
        if server.permissions.invite {
            items = items.push(action(
                app,
                "Create invite",
                Ui::Run(Action::CreateInvite(server.id)),
                ButtonKind::Plain,
            ));
        }
        items = items.push(label(app, "Channels"));
        if server.permissions.manage_channels {
            items = items
                .push(input(app, "Channel name", &app.name, Field::Name))
                .push(
                    row![
                        action(
                            app,
                            "Text channel",
                            Ui::Run(Action::CreateChannel(server.id, "text")),
                            ButtonKind::Plain
                        ),
                        action(
                            app,
                            "Voice channel",
                            Ui::Run(Action::CreateChannel(server.id, "voice")),
                            ButtonKind::Plain
                        ),
                    ]
                    .spacing(7)
                    .wrap(),
                );
        }
        for channel in &app.channels {
            let event = if channel.kind == "voice" {
                Ui::StartCall(channel.id, channel.name.clone(), false)
            } else {
                Ui::Select(channel.id, channel.name.clone())
            };
            let prefix = if channel.kind == "voice" {
                t.get("Voice channel")
            } else {
                "#"
            };
            let item = chip(
                app,
                format!("{prefix} {}", channel.name),
                event,
                app.room() == Some(channel.id),
            )
            .width(Length::Fill);
            if server.permissions.manage_channels {
                items = items.push(
                    row![
                        item,
                        action(
                            app,
                            "Delete",
                            Ui::Confirm(Action::DeleteChannel(server.id, channel.id)),
                            ButtonKind::Plain
                        )
                    ]
                    .spacing(5),
                );
            } else {
                items = items.push(item);
            }
        }
        if app.channels.is_empty() {
            items = items.push(label(app, "Channels"));
        }
        if server.permissions.manage_roles {
            items = items.push(label(app, "Roles"));
            for role in &app.roles {
                let color = role
                    .color
                    .as_deref()
                    .and_then(hex_color)
                    .unwrap_or(c.text);
                items = items.push(
                    row![
                        text(role.name.clone()).size(13).color(color),
                        horizontal_space(),
                        action(
                            app,
                            "Delete",
                            Ui::Confirm(Action::DeleteRole(server.id, role.id)),
                            ButtonKind::Plain,
                        ),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                );
            }
            items = items
                .push(input(app, "Role name", &app.role_name, Field::RoleName))
                .push(input(app, "#rrggbb or empty", &app.role_color, Field::RoleColor))
                .push(action(
                    app,
                    "Create role",
                    Ui::Run(Action::CreateRole(
                        server.id,
                        app.role_name.trim().to_owned(),
                    )),
                    ButtonKind::Plain,
                ));
        }
    } else {
        items = items
            .push(input(app, "Name", &app.name, Field::Name))
            .push(
                row![
                    action(app, "Group", Ui::Run(Action::CreateRoom), ButtonKind::Plain),
                    action(
                        app,
                        "Create server",
                        Ui::Run(Action::CreateServer),
                        ButtonKind::Plain
                    ),
                ]
                .spacing(7)
                .wrap(),
            )
            .push(input(
                app,
                "Invitation code or URL",
                &app.invite,
                Field::Invite,
            ))
            .push(
                row![
                    action(
                        app,
                        "Join server",
                        Ui::Run(Action::JoinServer),
                        ButtonKind::Plain,
                    ),
                    action(
                        app,
                        "Public servers",
                        Ui::OpenDialog(Dialog::PublicServers),
                        ButtonKind::Plain,
                    ),
                ]
                .spacing(7)
                .wrap(),
            )
            .push(label(app, "Conversations"));
        for conversation in &app.conversations {
            let name = conversation.name.clone().unwrap_or_default();
            let selected = app.room() == Some(conversation.id);
            let mut content = row![text(name.clone()).size(14)]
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
            let remove = button(text("×").size(13))
                .padding([6, 8])
                .on_press(Ui::Confirm(Action::DeleteConversation(conversation.id)))
                .style(button_style(c, ButtonKind::Plain));
            items = items.push(row![open, remove].spacing(4).align_y(Alignment::Center));
        }
        items = items.push(label(app, "Friends"));
        for friend in &app.lists.friends {
            let presence = presence_status(app, friend.id, &friend.presence_status);
            items = items.push(
                row![
                    dot(app, presence),
                    chip(
                        app,
                        format!("{} {}", avatar(&friend.avatar_emoji), friend.display_name),
                        Ui::Run(Action::Dm(friend.username.clone())),
                        false
                    )
                    .width(Length::Fill),
                    icon_button(
                        app,
                        svg_bytes!("friends"),
                        "Profile",
                        Some(Ui::Profile(friend.id)),
                        33,
                        ButtonKind::Plain
                    ),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            );
        }
        items = items.push(label(app, "Friend requests"));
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
                    .spacing(7),
                );
        }
        items = items.push(label(app, "Group invitations"));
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
                    .spacing(7),
                );
        }
        items = items
            .push(label(app, "Find friends"))
            .push(input(app, "Search by name…", &app.search, Field::Search).on_submit(Ui::Search))
            .push(action(app, "Search", Ui::Search, ButtonKind::Plain));
        for profile in &app.found {
            items = items
                .push(chip(
                    app,
                    profile.display_name.clone(),
                    Ui::Profile(profile.id),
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
    let own = app.mine().and_then(|id| app.presence.get(&id));
    let own_status = own
        .and_then(|presence| presence.raw_status.as_deref())
        .unwrap_or("online");
    let bottom = container(
        column![
            row![
                dot(app, own_status),
                label(
                    app,
                    if app.connected {
                        "Connected"
                    } else {
                        "Reconnecting…"
                    }
                )
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            row![
                icon_button(
                    app,
                    svg_bytes!("settings"),
                    "Settings",
                    Some(Ui::Panel(Panel::Settings)),
                    38,
                    ButtonKind::Plain
                ),
                icon_button(
                    app,
                    svg_bytes!("heart"),
                    "Support Belka",
                    Some(Ui::OpenDialog(Dialog::Donation)),
                    38,
                    ButtonKind::Plain
                ),
                icon_button(
                    app,
                    svg_bytes!("grid"),
                    "Belka Workshop",
                    Some(Ui::OpenDialog(Dialog::Workshop)),
                    38,
                    ButtonKind::Plain
                ),
            ]
            .spacing(8),
            action(app, "Log out", Ui::Logout, ButtonKind::Plain),
        ]
        .spacing(8),
    )
    .padding(10)
    .width(Length::Fill)
    .style(surface(c, c.bg, true));
    container(column![scrollable(items).height(Length::Fill), bottom].spacing(10))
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

fn chat(app: &App) -> Element<'_, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let Some((id, title)) = &app.active else {
        return column![
            call(app),
            container(label(app, "Choose a conversation"))
                .center_x(Length::Fill)
                .center_y(Length::Fill)
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
    };
    let kind = conversation_kind(app, *id);
    let is_dm = kind == "dm";
    let is_group = kind == "group";
    let server = app
        .server
        .and_then(|server_id| app.lists.servers.iter().find(|s| s.id == server_id));
    let dm_peer = if is_dm {
        app.members
            .iter()
            .find(|member| Some(member.user_id) != app.mine())
            .map(|member| member.user_id)
    } else {
        None
    };
    let mut tools = row![]
        .spacing(9)
        .align_y(Alignment::Center);
    if is_dm {
        if let Some(peer) = dm_peer {
            tools = tools.push(label_action(
                app,
                t.get("Block").to_owned(),
                Ui::BlockDm(peer),
                ButtonKind::Plain,
            ));
        }
    }
    if is_group {
        tools = tools.push(icon_button(
            app,
            svg_bytes!("add_friend"),
            "Invite to group",
            Some(Ui::GroupInvite(*id)),
            38,
            ButtonKind::Plain,
        ));
    } else if server.is_some_and(|server| server.permissions.invite) {
        tools = tools.push(icon_button(
            app,
            svg_bytes!("add_friend"),
            "Create invite",
            Some(Ui::Run(Action::CreateInvite(app.server.unwrap_or_default()))),
            38,
            ButtonKind::Plain,
        ));
    }
    tools = tools
        .push(icon_button(
            app,
            svg_bytes!("lock"),
            "Verify keys",
            Some(Ui::Keys),
            38,
            ButtonKind::Plain,
        ))
        .push(icon_button(
            app,
            svg_bytes!("friends"),
            "Members",
            Some(Ui::Roster),
            38,
            if app.show_roster {
                ButtonKind::Selected
            } else {
                ButtonKind::Plain
            },
        ));
    if is_dm || is_group {
        let available = app.available_calls.get(id).copied();
        let event = if app.call.is_some() {
            None
        } else if let Some(_group) = available {
            Some(Ui::JoinAvailableCall(*id, title.clone(), true))
        } else {
            Some(Ui::StartCall(*id, title.clone(), true))
        };
        let _ = available;
        tools = tools.push(icon_button(
            app,
            svg_bytes!("phone"),
            if app.available_calls.contains_key(id) {
                "Return to call"
            } else {
                "Call"
            },
            event,
            38,
            if app.available_calls.contains_key(id) {
                ButtonKind::Selected
            } else {
                ButtonKind::Plain
            },
        ));
    }
    let header = container(
        row![
            column![label(app, "Messages"), text(title.clone()).size(19)].spacing(4),
            horizontal_space(),
            tools,
        ]
        .spacing(9)
        .align_y(Alignment::Center),
    )
    .padding([14, 24])
    .width(Length::Fill)
    .style(surface(c, c.surface, false));

    let gap = if app.settings.square { 12.0 } else { 10.0 };
    let mut messages = column![].spacing(10);
    if !app.messages.is_empty() {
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
        });
        messages = messages.push(bubble(app, item, stacked, gap));
        previous = Some(item);
    }
    let count = app.draft.chars().count();
    let muted = app.muted_by_server();
    let allowed = !muted && count > 0 && count <= app.message_limit;
    let mut composer = column![].spacing(7);
    if let Some(started) = app.recording_since {
        composer = composer.push(
            row![
                label(app, "Recording…"),
                text(format!("{} / 30 s", started.elapsed().as_secs().min(30))).size(12),
                action(
                    app,
                    "Stop and send",
                    Ui::FinishRecording(true),
                    ButtonKind::Primary
                ),
                action(app, "Cancel", Ui::FinishRecording(false), ButtonKind::Plain),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    if let Some(reply) = &app.reply {
        composer = composer.push(
            row![
                text(t.reply_label(&reply.author, &reply.text)).size(13),
                action(app, "Cancel", Ui::Unreply, ButtonKind::Plain)
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    if muted {
        composer = composer.push(
            container(
                text(t.get("You are temporarily muted"))
                    .size(14)
                    .color(c.muted),
            )
            .padding([10, 12])
            .width(Length::Fill)
            .style(plain_container(c, c.bg)),
        );
    } else {
        composer = composer.push(
            row![
                input(app, "Write a message…", &app.draft, Field::Draft)
                    .on_submit_maybe(allowed.then_some(Ui::Send)),
                text(format!("{count} / {}", app.message_limit))
                    .size(12)
                    .color(if count > app.message_limit {
                        rgb(DANGER_TEXT)
                    } else {
                        c.muted
                    }),
                icon_button(
                    app,
                    svg_bytes!("paperclip"),
                    "Attach",
                    Some(Ui::Attach),
                    48,
                    ButtonKind::Plain
                ),
                icon_button(
                    app,
                    svg_bytes!("mic"),
                    "Record voice message",
                    app.can_record_voice().then_some(Ui::RecordVoice),
                    48,
                    ButtonKind::Plain,
                ),
                icon_button(
                    app,
                    svg_bytes!("send"),
                    "Send",
                    allowed.then_some(Ui::Send),
                    48,
                    ButtonKind::Primary
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        );
    }
    column![
        header,
        call(app),
        scrollable(container(messages).padding([20, 28]).width(Length::Fill))
            .id(scrollable::Id::new("messages"))
            .height(Length::Fill),
        container(composer)
            .padding([13, 20])
            .width(Length::Fill)
            .style(surface(c, c.surface, false)),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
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
    let mut bars = row![].spacing(2).align_y(Alignment::End).height(22);
    for index in 0..14i64 {
        let height = 6 + ((voice_id.wrapping_mul(index + 7).wrapping_mul(13)).rem_euclid(16));
        let color = if active { c.accent } else { c.muted };
        bars = bars.push(
            container(Space::new(
                Length::Fixed(2.0),
                Length::Fixed(height as f32),
            ))
            .style(move |_| container::Style {
                background: Some(color.into()),
                border: Border::default().rounded(1),
                ..Default::default()
            }),
        );
    }
    bars.into()
}

fn bubble<'a>(
    app: &'a App,
    item: &'a ChatMessage,
    stacked: bool,
    gap: f32,
) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let mine = app.mine() == Some(item.wire.sender.user_id);
    let moderate = can_moderate(app);
    let mut contents = column![].spacing(6);
    if !stacked {
        let name_color = item
            .wire
            .role_color
            .as_deref()
            .and_then(hex_color)
            .unwrap_or(c.muted);
        let mut author = row![text(item.wire.display_name.clone())
            .size(13)
            .color(name_color)]
        .spacing(5)
        .align_y(Alignment::Center);
        if item.wire.badge.is_some() {
            author = author.push(badge_pills(app, item.wire.badge.as_deref(), false, true));
        }
        contents = contents.push(author);
    }
    if let Some(reply) = &item.reply {
        contents = contents.push(chip(
            app,
            format!("↪ {}: {}", reply.author, reply.text),
            Ui::Jump(reply.id),
            false,
        ));
    }
    if let Some(file) = &item.file {
        contents = contents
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
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            )
            .push(
                text(t.get("⚠ Don't open files from strangers: the link leads to a public third-party file host. The file is not protected by Belka end-to-end encryption. File sharing depends on external websites."))
                    .size(11)
                    .color(c.muted)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            );
        let mut actions = row![].spacing(8).align_y(Alignment::Center);
        if file.previewable {
            actions = actions.push(action(
                app,
                "Open",
                Ui::Link(file.url.clone()),
                ButtonKind::Plain,
            ));
        }
        actions = actions.push(action(
            app,
            "Download",
            Ui::Link(file.url.clone()),
            ButtonKind::Plain,
        ));
        contents = contents.push(actions);
    } else if let Some(voice) = &item.voice {
        let played = app.voice_played.contains(&voice.id);
        let error = app.voice_errors.get(&voice.id);
        let playing = app.playing == Some(voice.id);
        let mut card = row![].spacing(8).align_y(Alignment::Center);
        if !mine && played && error.is_none() {
            card = card.push(
                container(icon(svg_bytes!("check"), 18, c.accent))
                    .width(38)
                    .height(38)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .style(plain_container(c, c.bg)),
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
            .push(
                text(format_duration(voice.dur))
                    .size(12)
                    .color(c.muted),
            );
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
            card = card.push(text(t.get("Listened")).size(12).color(c.accent));
        } else if playing {
            card = card.push(text(t.get("Playing…")).size(12).color(c.muted));
        }
        contents = contents.push(card);
    } else {
        if item.error {
            contents = contents.push(
                text(t.get("Could not decrypt message"))
                    .color(rgb(DANGER_TEXT))
                    .size(13),
            );
        } else if !(item.invite_only && !item.invite_codes.is_empty()) {
            contents = contents.push(
                text(&item.body)
                    .size(15)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            );
        }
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
            contents = contents.push(
                container(card)
                    .padding(10)
                    .width(Length::Fill)
                    .style(plain_container(c, c.bg)),
            );
        }
    }
    if item.wire.created_at > 0 {
        let timestamp = format_stamp(item.wire.created_at);
        if !timestamp.is_empty() {
            contents = contents.push(
                container(text(timestamp).size(10).color(c.muted)).align_right(Length::Fill),
            );
        }
    }
    let mut controls = row![].spacing(5).align_y(Alignment::Center);
    for reaction in &item.wire.reactions {
        controls = controls.push(chip(
            app,
            format!("{} {}", reaction.emoji, reaction.count),
            Ui::Run(Action::Reaction(item.wire.id, reaction.emoji.clone())),
            reaction.selected,
        ));
    }
    if item.wire.reactions.is_empty() && !item.error {
        controls = controls.push(chip(
            app,
            "❤️".into(),
            Ui::Run(Action::Reaction(item.wire.id, "❤️".into())),
            false,
        ));
    }
    if !item.error {
        controls = controls.push(action(
            app,
            "Reply",
            Ui::Reply(belka_protocol::Reply {
                id: item.wire.id,
                author: item.wire.sender.username.clone(),
                text: item.body.chars().take(240).collect(),
            }),
            ButtonKind::Plain,
        ));
    }
    if let Some(voice) = &item.voice {
        if mine {
            controls = controls.push(label_action(
                app,
                t.get("Revoke voice message").to_owned(),
                Ui::Confirm(Action::DeleteVoice(voice.id)),
                ButtonKind::Plain,
            ));
        }
    }
    if mine || moderate {
        controls = controls.push(action(
            app,
            "Delete",
            Ui::Confirm(Action::DeleteMessage(item.wire.id)),
            ButtonKind::Plain,
        ));
    }
    contents = contents.push(controls.wrap());
    let background = if app.highlight == Some(item.wire.id) {
        c.soft
    } else if mine {
        c.raised
    } else {
        c.surface
    };
    let card = container(contents)
        .padding([9, 12])
        .max_width(520)
        .style(surface(c, background, true));
    let emoji: Element<'_, Ui> = if stacked {
        Space::new(42, 42).into()
    } else {
        button(
            container(text(avatar(&item.wire.avatar_emoji)).size(18))
                .center_x(Length::Fill)
                .center_y(Length::Fill),
        )
        .width(42)
        .height(42)
        .padding(0)
        .style(button_style(c, ButtonKind::Plain))
        .on_press(Ui::Profile(item.wire.sender.user_id))
        .into()
    };
    if mine {
        row![horizontal_space(), card, emoji]
            .spacing(gap)
            .align_y(Alignment::End)
            .width(Length::Fill)
            .into()
    } else {
        row![emoji, card, horizontal_space()]
            .spacing(gap)
            .align_y(Alignment::End)
            .width(Length::Fill)
            .into()
    }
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
        online_b
            .cmp(&online_a)
            .then_with(|| b.rank.cmp(&a.rank))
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
            presence_status(app, member.user_id, &member.presence_status)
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
        .on_press(Ui::Profile(member.user_id))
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
                            Ui::Confirm(Action::KickMember(
                                server.id,
                                member.user_id,
                                "unban",
                            )),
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
                            Ui::Run(Action::KickMember(
                                server.id,
                                member.user_id,
                                "promote",
                            )),
                            ButtonKind::Plain,
                        ));
                        controls = controls.push(label_action(
                            app,
                            t.get("Demote").to_owned(),
                            Ui::Run(Action::KickMember(
                                server.id,
                                member.user_id,
                                "demote",
                            )),
                            ButtonKind::Plain,
                        ));
                    }
                    if server.permissions.kick {
                        controls = controls.push(label_action(
                            app,
                            t.get("Kick").to_owned(),
                            Ui::Confirm(Action::KickMember(
                                server.id,
                                member.user_id,
                                "kick",
                            )),
                            ButtonKind::Plain,
                        ));
                    }
                    if server.permissions.ban {
                        controls = controls.push(label_action(
                            app,
                            t.get("Ban").to_owned(),
                            Ui::Confirm(Action::KickMember(
                                server.id,
                                member.user_id,
                                "ban",
                            )),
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
    container(scrollable(members))
        .width(225)
        .height(Length::Fill)
        .padding(13)
        .style(surface(c, c.surface, false))
        .into()
}

fn call_status(app: &App, call: &Call) -> String {
    let t = app.language;
    if !app.connected {
        return t.get("Reconnecting to voice…").to_owned();
    }
    if !call.ready {
        if call.attempts > 0 {
            return t.get("Media isn't connecting. Retrying…").to_owned();
        }
        return t.get("Connecting audio and video…").to_owned();
    }
    if call.playback.rtc_active() {
        return t.get("WebRTC audio").to_owned();
    }
    format!(
        "{} · {} {}",
        t.get("WebSocket relay"),
        t.get("In voice"),
        call.roster.len().max(1)
    )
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
    let mut name_row = row![text(label_text).size(12).color(name_color)]
        .spacing(4)
        .align_y(Alignment::Center);
    if admin_muted {
        name_row = name_row.push(text("🔇").size(11));
    } else if deafened {
        name_row = name_row.push(text("🔈").size(11));
    } else if self_muted {
        name_row = name_row.push(text("🎙").size(11));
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
        let mut info = column![
            text(avatar_emoji).size(36),
            name_row,
        ]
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
    if user_id == app.mine().unwrap_or(0) && video_kind == 1 {
        area = area.on_right_press(Ui::SwitchCamera);
    }
    area.into()
}

fn call<'a>(app: &'a App) -> Element<'a, Ui> {
    let Some(call) = &app.call else {
        return Space::new(0, 0).into();
    };
    let c = Colors::from(app);
    let t = app.language;
    let own = app.mine().unwrap_or(0);
    let heading = match call.phase {
        CallPhase::Incoming if call.invite.is_some() => "Voice channel invitation",
        CallPhase::Incoming => "Incoming call",
        CallPhase::Outgoing => "Calling…",
        CallPhase::Active if call.group => "Group call",
        CallPhase::Active if !call.direct => "Join voice",
        CallPhase::Active => "Voice call",
    };
    let mut controls =
        column![text(t.get(heading)).size(18), text(&call.label).size(15)].spacing(9);
    match call.phase {
        CallPhase::Incoming => {
            controls = controls.push(
                row![
                    action(app, "Accept", Ui::Answer(true), ButtonKind::Primary),
                    action(app, "Decline", Ui::Answer(false), ButtonKind::Danger),
                ]
                .spacing(10),
            )
        }
        CallPhase::Outgoing => {
            controls = controls.push(row![
                text(t.get("Calling…")).size(13).color(c.muted),
                action(app, "Hang up", Ui::Hangup, ButtonKind::Danger)
            ]
            .spacing(10)
            .align_y(Alignment::Center))
        }
        CallPhase::Active => {
            controls = controls.push(text(call_status(app, call)).size(12).color(c.muted));
            // Audio output selector (also available in settings).
            let mut output_row = row![label(app, "Audio output")].spacing(6).align_y(Alignment::Center);
            output_row = output_row.push(selected_chip(
                app,
                t.get("System default").to_owned(),
                Some(Ui::Field(Field::AudioOutput, String::new())),
                app.settings.output_device.is_empty(),
            ));
            for device in &app.audio_outputs {
                output_row = output_row.push(selected_chip(
                    app,
                    device.clone(),
                    Some(Ui::Field(Field::AudioOutput, device.clone())),
                    app.settings.output_device == *device,
                ));
            }
            controls = controls.push(output_row.wrap());

            // Participant tiles: real avatar/video tiles, per-camera zoom,
            // speaking border, hover overlay and moderator mute state.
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
                                    format!("{display} · {}", t.get("Screen sharing"))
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
                let self_user = call
                    .roster
                    .iter()
                    .find(|user| user.user_id == own);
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
            controls = controls.push(tiles.wrap());
            if !call.reactions.is_empty() {
                let mut reactions = row![].spacing(8).height(30);
                for (_, emoji, _) in &call.reactions {
                    reactions = reactions.push(text(emoji.clone()).size(22));
                }
                controls = controls.push(reactions);
            }
            // Per-person sound mix (local only).
            let peers: Vec<&belka_protocol::VoiceUser> = call
                .roster
                .iter()
                .filter(|user| user.user_id != own)
                .collect();
            if !peers.is_empty() {
                let mut mix = column![label(app, "Per-person sound")].spacing(5);
                for user in peers {
                    let display = if user.display_name.is_empty() {
                        user.username.clone()
                    } else {
                        user.display_name.clone()
                    };
                    let muted = call.playback.is_muted(user.user_id);
                    let volume = (call.playback.volume(user.user_id) * 100.0).round() as i32;
                    mix = mix.push(
                        row![
                            text(display).size(12),
                            label_action(
                                app,
                                t.get(if muted { "Unmute for me" } else { "Mute for me" })
                                    .to_owned(),
                                Ui::MixMute(user.user_id),
                                if muted {
                                    ButtonKind::Selected
                                } else {
                                    ButtonKind::Plain
                                },
                            ),
                            chip(app, "−".into(), Ui::MixVolume(user.user_id, -0.25), false),
                            text(format!("{volume}%")).size(11).color(c.muted),
                            chip(app, "+".into(), Ui::MixVolume(user.user_id, 0.25), false),
                        ]
                        .spacing(5)
                        .align_y(Alignment::Center),
                    );
                }
                controls = controls.push(mix);
            }
            // Server voice-channel moderators can mute a participant.
            if let Some(server) = app
                .server
                .and_then(|id| app.lists.servers.iter().find(|server| server.id == id))
            {
                if server.permissions.kick {
                    let mut moderation = row![].spacing(6);
                    for user in call.roster.iter().filter(|user| user.user_id != own) {
                        let display = if user.display_name.is_empty() {
                            user.username.clone()
                        } else {
                            user.display_name.clone()
                        };
                        moderation = moderation.push(label_action(
                            app,
                            format!(
                                "{}: {}",
                                display,
                                t.get(if user.admin_muted {
                                    "Unmute microphone"
                                } else {
                                    "Mute microphone"
                                })
                            ),
                            Ui::Run(Action::VoiceMute(
                                call.room,
                                user.user_id,
                                !user.admin_muted,
                            )),
                            ButtonKind::Plain,
                        ));
                    }
                    controls = controls.push(moderation.wrap());
                }
            }
            let camera_on = call.captures.contains_key(&Source::Camera);
            let screen_on = call.captures.contains_key(&Source::Screen);
            let screen_audio_on = app.controls.screen_audio.load(Ordering::Relaxed);
            let mut buttons = row![].spacing(0).align_y(Alignment::Center);
            buttons = buttons.push(call_control(
                app,
                svg_bytes!("mic"),
                "Microphone",
                (!call.admin_muted && !app.controls.deafened.load(Ordering::Relaxed))
                    .then_some(Ui::Mic),
                if app.controls.muted.load(Ordering::Relaxed)
                    || app.controls.deafened.load(Ordering::Relaxed)
                    || call.admin_muted
                {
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
                svg_bytes!("sound"),
                "Share audio",
                call.ready.then_some(Ui::ToggleScreenAudio),
                if screen_audio_on {
                    ButtonKind::Selected
                } else {
                    ButtonKind::Plain
                },
            ));
            buttons = buttons.push(call_control(
                app,
                svg_bytes!("heart"),
                "Reaction",
                Some(Ui::CallReaction("❤️")),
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
            buttons = buttons.push(call_control(
                app,
                svg_bytes!("hangup"),
                "Hang up",
                Some(Ui::Hangup),
                ButtonKind::Danger,
            ));
            controls = controls.push(buttons);
            if call.direct {
                controls = controls.push(
                    row![
                        input(app, "Add a participant", &app.group_user, Field::CallAdd),
                        action(app, "Add to call", Ui::CallAdd, ButtonKind::Plain)
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                );
            } else {
                controls = controls.push(
                    row![
                        input(app, "Username", &app.invite, Field::Invite),
                        action(
                            app,
                            "Invite",
                            Ui::Run(Action::InviteToVoice(app.invite.trim().into())),
                            ButtonKind::Plain
                        )
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                );
            }
        }
    }
    container(controls)
        .width(Length::Fill)
        .padding([14, 22])
        .style(surface(c, c.surface, false))
        .into()
}

fn settings(app: &App) -> Element<'_, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let profile = app.lists.profile.as_ref();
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
    let mut settings = column![
        row![
            text(t.get("Settings")).size(24),
            horizontal_space(),
            action(app, "Close", Ui::Panel(Panel::Chat), ButtonKind::Plain)
        ]
        .align_y(Alignment::Center),
        label(app, "Connection"),
        text(app.language.current_connection(
            t.get(network_name(app.settings.network)),
            instance.as_deref(),
        ))
        .size(17),
        text(t.get(explanation))
            .size(13)
            .color(c.muted)
            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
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
        text(t.get("You can switch servers anytime with this button. An active call will end on switch."))
            .size(11)
            .color(c.muted),
        label(app, "Account"),
    ]
    .spacing(14)
    .width(Length::Fill);
    if let Some(profile) = profile {
        let mut identity = row![label_action(
            app,
            format!(
                "{} {} · #{}",
                avatar(&profile.avatar_emoji),
                profile.display_name,
                profile.account_no
            ),
            Ui::Profile(profile.id),
            ButtonKind::Plain,
        )]
        .spacing(8)
        .align_y(Alignment::Center);
        if profile.is_admin || profile.badge.is_some() {
            identity = identity.push(badge_pills(app, profile.badge.as_deref(), profile.is_admin, true));
        }
        settings = settings.push(identity);
    }
    if let Some(fingerprint) = app.fingerprint() {
        settings = settings.push(text(fingerprint).size(12).color(c.muted));
    }
    // Bio and DM policy.
    settings = settings
        .push(label(app, "About me"))
        .push(input(app, "Write something about yourself", &app.bio, Field::Bio))
        .push(
            row![
                label_action(
                    app,
                    format!("{} ({})", t.get("Save profile"), app.bio.chars().count()),
                    Ui::Run(Action::UpdateBio(app.bio.trim().to_owned())),
                    ButtonKind::Plain,
                ),
            ]
            .spacing(8),
        )
        .push(label(app, "Who can message me"));
    settings = settings.push(
        row![
            chip(
                app,
                t.get("Everyone").to_owned(),
                Ui::Run(Action::UpdateDmPolicy("all".into())),
                app.dm_policy != "friends",
            ),
            chip(
                app,
                t.get("Friends only").to_owned(),
                Ui::Run(Action::UpdateDmPolicy("friends".into())),
                app.dm_policy == "friends",
            ),
        ]
        .spacing(8),
    );
    // Nickname rules.
    settings = settings
        .push(label(app, "Display name"))
        .push(
            text(t.get("Login stays the same — only the display name changes. Once per hour."))
                .size(11)
                .color(c.muted),
        )
        .push(
            row![
                input(app, "2–32 characters", &app.nickname, Field::Nickname),
                action(
                    app,
                    "Change nickname",
                    Ui::Run(Action::Nickname),
                    ButtonKind::Plain
                )
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .push(label(app, "Presence"));
    let mut presence = row![].spacing(8);
    let own = app
        .mine()
        .and_then(|id| app.presence.get(&id))
        .and_then(|presence| presence.raw_status.as_deref());
    for (key, title) in [
        ("online", "Online"),
        ("dnd", "Do not disturb"),
        ("invisible", "Invisible"),
    ] {
        presence = presence.push(action(
            app,
            title,
            Ui::Run(Action::SetPresence(key)),
            if own == Some(key) {
                ButtonKind::Selected
            } else {
                ButtonKind::Plain
            },
        ));
    }
    settings = settings
        .push(presence.wrap())
        .push(
            text(t.get("Invisible — others see you offline"))
                .size(11)
                .color(c.muted),
        )
        .push(check(
            app,
            "Mute notifications",
            app.settings.mute,
            Ui::Mute,
        ))
        .push(check(
            app,
            "Autoplay voice messages",
            app.settings.autoplay,
            Ui::Autoplay,
        ))
        .push(label(app, "Theme"));
    // Light theme swatches: OLED, Steam 2004, Ice. Selected swatch has a
    // bright ring and an explicit check mark.
    let mut choices = row![].spacing(10).align_y(Alignment::Center);
    for (index, title, color) in [
        (0u8, "OLED", 0xd6d6d6u32),
        (1, "Steam 2004", 0x6fae88),
        (2, "Ice", 0x8fb9db),
    ] {
        let selected = app.settings.theme == index;
        let swatch = stack![
            container(Space::new(Length::Fixed(34.0), Length::Fixed(34.0))).style(
                move |_| container::Style {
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
                },
            ),
            if selected {
                container(icon(svg_bytes!("check"), 16, rgb(0x171414)))
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
            } else {
                container(Space::new(0, 0))
            },
        ];
        let swatch_button = button(swatch)
            .padding(0)
            .on_press(Ui::Theme(index))
            .style(move |_, status| button::Style {
                background: Some(Background::Color(Color::TRANSPARENT)),
                text_color: c.text,
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: c.radius.into(),
                },
                shadow: Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, if status == button::Status::Hovered { 0.25 } else { 0.0 }),
                    offset: iced::Vector::new(0.0, 2.0),
                    blur_radius: 6.0,
                },
            });
        choices = choices.push(tooltip(
            swatch_button,
            text(t.get(title)).size(12),
            tooltip::Position::Top,
        ));
    }
    settings = settings
        .push(choices)
        .push(
            text(t.get("Background and accent change together — there is no separate color picker."))
                .size(11)
                .color(c.muted),
        )
        .push(check(
            app,
            "Square buttons",
            app.settings.square,
            Ui::Square,
        ))
        .push(label(app, "Language"));
    let mut languages = row![].spacing(8);
    for (value, name) in [
        ("", t.get("System")),
        ("ru", "Русский"),
        ("en", "English"),
        ("zh", "中文"),
        ("hi", "हिन्दी"),
    ] {
        languages = languages.push(chip(
            app,
            name.to_owned(),
            Ui::Language(value),
            app.settings.language == value,
        ));
    }
    settings = settings.push(languages.wrap());
    // Audio output devices.
    settings = settings.push(label(app, "Audio output"));
    let mut outputs = row![].spacing(8);
    outputs = outputs.push(chip(
        app,
        t.get("System default").to_owned(),
        Ui::Field(Field::AudioOutput, String::new()),
        app.settings.output_device.is_empty(),
    ));
    for device in &app.audio_outputs {
        outputs = outputs.push(chip(
            app,
            device.clone(),
            Ui::Field(Field::AudioOutput, device.clone()),
            app.settings.output_device == *device,
        ));
    }
    settings = settings
        .push(outputs.wrap())
        .push(action(
            app,
            "Two-factor authentication",
            Ui::TotpSettings,
            ButtonKind::Plain,
        ));
    // Badge and requests.
    settings = settings.push(label(app, "Badge"));
    let mut badge_line = row![].spacing(8).align_y(Alignment::Center);
    if let Some(profile) = profile {
        if profile.badge.is_some() || profile.is_admin {
            badge_line = badge_line.push(badge_pills(
                app,
                profile.badge.as_deref(),
                profile.is_admin,
                false,
            ));
        } else {
            badge_line = badge_line.push(label(app, "No badge"));
        }
        if profile.badge_url.starts_with("https://") || profile.badge_url.starts_with("http://") {
            badge_line = badge_line.push(action(
                app,
                "Artist link",
                Ui::Link(profile.badge_url.clone()),
                ButtonKind::Plain,
            ));
        }
    }
    settings = settings.push(badge_line);
    let mut badge_actions = row![
        action(
            app,
            "Request artist badge",
            Ui::OpenDialog(Dialog::BadgeRequest("artist")),
            ButtonKind::Plain
        ),
        action(
            app,
            "Prove donation",
            Ui::OpenDialog(Dialog::BadgeRequest("sponsor")),
            ButtonKind::Plain
        ),
        action(
            app,
            "Badge requests",
            Ui::OpenDialog(Dialog::BadgeRequests),
            ButtonKind::Plain
        ),
    ]
    .spacing(8);
    if profile.is_some_and(|profile| profile.is_admin) {
        badge_actions = badge_actions.push(action(
            app,
            "Patch notes",
            Ui::OpenDialog(Dialog::PatchNotes),
            ButtonKind::Plain,
        ));
    } else {
        badge_actions = badge_actions.push(action(
            app,
            "What's new",
            Ui::OpenDialog(Dialog::PatchNotes),
            ButtonKind::Plain,
        ));
    }
    settings = settings.push(badge_actions.wrap());
    if profile.is_some_and(|profile| profile.is_admin) {
        settings = settings.push(label(app, "Administration")).push(
            row![
                action(
                    app,
                    "Check GitHub updates",
                    Ui::CheckUpdate,
                    ButtonKind::Plain
                ),
                action(
                    app,
                    "Install GitHub update",
                    Ui::Confirm(Action::InstallUpdate),
                    ButtonKind::Danger
                ),
            ]
            .spacing(8)
            .wrap(),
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
                settings = settings.push(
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
                    .size(13),
                );
            }
            settings = settings.push(label(
                app,
                if check.github_token_configured {
                    "GitHub token configured"
                } else {
                    "GitHub token not configured"
                },
            ));
        }
    }
    settings = settings
        .push(label(app, "Danger zone"))
        .push(action(
            app,
            "Delete my account",
            Ui::OpenDialog(Dialog::DeleteAccount),
            ButtonKind::Danger,
        ));
    container(scrollable(settings))
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(24)
        .style(surface(c, c.surface, false))
        .into()
}

fn modal<'a>(app: &'a App, page: Element<'a, Ui>, dialog: &'a Dialog) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let inner: Element<'_, Ui> = match dialog {
        Dialog::Attach => column![
            text(app.language.get(
                "Attachments are not end-to-end encrypted. The file will be uploaded to GoFile."
            ))
            .size(16),
            row![
                action(
                    app,
                    "Choose file and upload",
                    Ui::Upload,
                    ButtonKind::Primary
                ),
                action(app, "Cancel", Ui::Close, ButtonKind::Plain)
            ]
            .spacing(10)
            .wrap(),
        ]
        .spacing(14)
        .into(),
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
            let totp_enabled = app.lists.profile.as_ref().is_some_and(|p| p.totp_enabled);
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
            let mut body = column![scrollable(notes).height(Length::Shrink)].spacing(12);
            if app.lists.profile.as_ref().is_some_and(|profile| profile.is_admin) {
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
                card = card.push(label_action(
                    app,
                    t.get(if server.joined { "Open" } else { "Join" }).to_owned(),
                    event,
                    if server.joined {
                        ButtonKind::Plain
                    } else {
                        ButtonKind::Primary
                    },
                ));
                list = list.push(
                    container(card)
                        .padding(10)
                        .width(Length::Fill)
                        .style(plain_container(c, c.bg)),
                );
            }
            column![
                scrollable(list).height(Length::Shrink),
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
                    .size(13)
                    .color(c.muted)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            );
            if let Some(info) = &app.donation {
                if !info.url.is_empty() {
                    content = content.push(action(
                        app,
                        "Open payment page",
                        Ui::Link(info.url.clone()),
                        ButtonKind::Primary,
                    ));
                }
                if let Some(links) = &info.links {
                    let mut methods = row![].spacing(8);
                    let mut any = false;
                    for (key, label_key) in [
                        ("sbp", "SBP"),
                        ("card", "Bank card (RF)"),
                        ("eur", "EUR card"),
                        ("usd", "USD card"),
                    ] {
                        if let Some(url) = links.get(key).and_then(|value| value.as_str()).filter(|url| !url.is_empty()) {
                            any = true;
                            methods = methods.push(action(
                                app,
                                label_key,
                                Ui::Link(url.to_owned()),
                                ButtonKind::Plain,
                            ));
                        }
                    }
                    if any {
                        content = content.push(methods.wrap());
                    }
                }
                if info.url.is_empty() && info.links.as_ref().is_none_or(|links| links.as_object().is_none_or(|map| map.is_empty())) {
                    content = content.push(text(t.get("Payment method is not configured yet.")).size(13).color(c.muted));
                }
            } else {
                content = content.push(label(app, "Loading…"));
            }
            content = content.push(action(
                app,
                "Prove donation",
                Ui::OpenDialog(Dialog::BadgeRequest("sponsor")),
                ButtonKind::Plain,
            ));
            if app.lists.profile.as_ref().is_some_and(|profile| profile.is_admin) {
                content = content
                    .push(label(app, "Set up payments"))
                    .push(
                        text(t.get("One HTTPS link to the payment page. The user enters the donation amount on the payment page."))
                            .size(11)
                            .color(c.muted),
                    )
                    .push(input(app, "Donation link", &app.donation_url, Field::DonationUrl))
                    .push(action(
                        app,
                        "Save",
                        Ui::Run(Action::DonationSave(app.donation_url.trim().to_owned())),
                        ButtonKind::Primary,
                    ));
            }
            content = content.push(action(app, "Close", Ui::Close, ButtonKind::Plain));
            content.into()
        }
        Dialog::BadgeRequest(kind) => {
            let sponsor = *kind == "sponsor";
            let title = if sponsor { "Prove donation" } else { "Request artist badge" };
            column![
                text(t.get(title)).size(20),
                input(app, "Link to profile or page", &app.badge_url, Field::BadgeUrl),
                input(app, "Name on payment / note", &app.badge_note, Field::BadgeNote),
                row![
                    action(app, "Submit", Ui::Run(Action::RequestBadge(*kind)), ButtonKind::Primary),
                    action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                ]
                .spacing(8)
                .wrap(),
            ]
            .spacing(12)
            .into()
        }
        Dialog::BadgeRequests => {
            let admin = app.lists.profile.as_ref().is_some_and(|profile| profile.is_admin);
            let mut list = column![text(t.get("Badge requests")).size(20)].spacing(8);
            if app.badge_requests.is_empty() {
                list = list.push(text(t.get("No pending requests")).size(13).color(c.muted));
            }
            for item in &app.badge_requests {
                let id = item["id"].as_i64().unwrap_or(0);
                let username = item["username"].as_str().unwrap_or("");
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
                    text(format!("{} · {} · {}", username, t.get(kind_label(kind)), t.get(status_key))).size(14),
                    text(url.to_owned()).size(11).color(c.muted).wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                ]
                .spacing(4);
                if !note.is_empty() {
                    card = card.push(text(note.to_owned()).size(11).color(c.muted));
                }
                if admin && status == "pending" {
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
                scrollable(list).height(Length::Shrink),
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
            let version_line: Element<'_, Ui> = if let Some(info) = &app.android_update {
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
                text(t.get("Belka Workshop")).size(20),
                text(t.get("Native Belka apps: everything on the site, but as a native client without extra installs or a browser."))
                    .size(13)
                    .color(c.muted)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                text(format!("• {}", t.get("Two networks in one app: Clearnet every day and Yggdrasil when regular internet is unavailable (censorship, allowlists). Switched in settings; accounts on servers are separate.")))
                    .size(12)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                text(format!("• {}", t.get("Calls with camera and screen sharing with sound, voice messages and file sharing.")))
                    .size(12)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                text(format!("• {}", t.get("Updates install right from the app (Settings → Updates): the server serves the fresh version itself.")))
                    .size(12)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                action(
                    app,
                    "Download Android client",
                    Ui::Link(download),
                    ButtonKind::Primary,
                ),
                version_line,
                text(t.get("The APK installs like a normal app; updates come from inside the app"))
                    .size(11)
                    .color(c.muted),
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
            let (prompt, confirm): (&'static str, &'static str) = match event {
                Action::InstallUpdate => ("Install the server update?", "Install GitHub update"),
                Action::DeleteChannel(_, _) => ("Delete this channel?", "Delete"),
                Action::DeleteMessage(_) => ("Delete this message?", "Delete"),
                Action::DeleteVoice(_) => ("Delete this voice message for everyone?", "Delete"),
                Action::BlockUser(_, true) => (
                    "Block this user? Friendship will be removed; direct messages and new group invitations will become unavailable.",
                    "Block",
                ),
                Action::ResetPin(_) => (
                    "Replace the pinned key for this user? Verify the fingerprint first.",
                    "Reset pinned key",
                ),
                Action::DeleteConversation(_) => ("Delete this conversation?", "Delete"),
                Action::OpenLink(_) => ("Open this link in your browser?", "Open"),
                Action::AdminDeleteUser(_) => ("Delete this account?", "Delete account"),
                Action::KickMember(_, _, "kick") => ("Kick this member from the server?", "Kick"),
                Action::KickMember(_, _, "ban") => ("Ban this member from the server?", "Ban"),
                Action::KickMember(_, _, "unban") => ("Unban this member?", "Unban"),
                _ => ("Delete this message?", "Delete"),
            };
            let mut body = column![text(t.get(prompt)).size(17)].spacing(10);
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
                    action(app, confirm, Ui::Run(event.clone()), ButtonKind::Danger),
                    action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                ]
                .spacing(10),
            )
            .into()
        }
        Dialog::Keys(keys) => {
            let mut items = column![text(app.language.get("Verify keys")).size(20)].spacing(10);
            for (name, key) in keys {
                items = items
                    .push(text(name).size(14))
                    .push(text(key).size(12).color(c.muted));
            }
            column![
                scrollable(items).height(Length::Shrink),
                action(app, "Close", Ui::Close, ButtonKind::Plain)
            ]
            .spacing(12)
            .into()
        }
    };
    let outer = container(
        container(inner)
            .width(480)
            .max_height(580)
            .padding(23)
            .style(surface(c, c.surface, true)),
    )
    .padding(12)
    .center_x(Length::Fill)
    .center_y(Length::Fill);
    let shade = mouse_area(
        container(Space::new(Length::Fill, Length::Fill)).style(|_| container::Style {
            background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.58).into()),
            ..Default::default()
        }),
    )
    .on_press(Ui::Close);
    stack![page, shade, outer].into()
}

fn kind_label(kind: &str) -> &'static str {
    match kind {
        "sponsor" => "Sponsor",
        "tester" => "Tester",
        _ => "Artist",
    }
}
