use std::sync::atomic::Ordering;

use chrono::{DateTime, Local};
use iced::{
    application,
    widget::{
        button, checkbox, column, container, horizontal_space, image, mouse_area, row, scrollable,
        stack, svg, text_input, tooltip, Space,
    },
    Alignment, Background, Border, Color, Element, Length, Shadow, Theme,
};

use crate::state::{Action, App, CallPhase, ChatMessage, Dialog, Field, Panel, TotpAction, Ui};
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

impl From<&App> for Colors {
    fn from(app: &App) -> Self {
        let theme = app.settings.theme;
        let [bg, surface, raised, border, text, muted, accent] = match theme {
            1 => GREEN,
            2 => BLUE,
            _ => BG,
        }
        .map(rgb);
        let button = if theme == 0 { rgb(0xc3c2c2) } else { accent };
        let ink = if luminance(button) > 0.179 {
            rgb(0x171414)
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

pub fn view(app: &App) -> Element<'_, Ui> {
    let page = if app.panel == Panel::Instances && app.online.is_none() {
        instances(app)
    } else if app.online.is_none() {
        login(app)
    } else {
        desktop(app)
    };
    if let Some(dialog) = &app.dialog {
        return modal(app, page, dialog);
    }
    page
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
        input(app, "Username", &app.username, Field::Username),
        password,
    ]
    .spacing(13);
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
    let box_ = fields
        .push(row![login, register].spacing(10))
        .push(check(
            app,
            "Remember this session",
            app.settings.remember,
            Ui::Remember,
        ))
        .push(label(app, "Only a nickname and password are needed."))
        .push(
            row![
                action(
                    app,
                    "Instances",
                    Ui::Panel(Panel::Instances),
                    ButtonKind::Plain
                ),
                text(&app.settings.endpoint)
                    .size(11)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .push(status(app));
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

fn instances(app: &App) -> Element<'_, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let mut picker = column![
        text(t.get("Choose an instance")).size(24),
        row![
            chip(
                app,
                "Clearnet".into(),
                Ui::Network(Network::Clear),
                app.settings.network == Network::Clear
            ),
            chip(
                app,
                "Yggdrasil".into(),
                Ui::Network(Network::Ygg),
                app.settings.network == Network::Ygg
            ),
            action(app, "Refresh", Ui::Discover, ButtonKind::Plain),
        ]
        .spacing(8),
    ]
    .spacing(12);
    for (network, instance) in &app.instances {
        if *network == app.settings.network {
            picker = picker.push(chip(
                app,
                instance.url.clone(),
                Ui::Instance(*network, instance.url.clone()),
                app.settings.endpoint.trim_end_matches('/') == instance.url.trim_end_matches('/'),
            ));
        }
    }
    picker = picker.push(input(
        app,
        "Custom HTTPS address",
        &app.settings.endpoint,
        Field::Endpoint,
    ));
    if app.settings.network == Network::Ygg {
        picker = picker.push(input(
            app,
            "SOCKS5 addresses, comma-separated (optional)",
            &app.settings.proxy,
            Field::Proxy,
        ));
    }
    picker = picker.push(
        row![
            action(
                app,
                "Choose TLS certificate",
                Ui::ChooseCa,
                ButtonKind::Plain
            ),
            action(app, "Clear TLS certificate", Ui::ClearCa, ButtonKind::Plain),
        ]
        .spacing(8),
    );
    if !app.settings.ca.as_os_str().is_empty() {
        picker = picker.push(
            text(app.settings.ca.to_string_lossy())
                .size(12)
                .color(c.muted),
        );
    }
    picker = picker.push(action(
        app,
        "Back",
        Ui::Panel(Panel::Chat),
        ButtonKind::Primary,
    ));
    container(
        container(scrollable(picker))
            .width(630)
            .padding(30)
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
        let c = Colors::from(app);
        let card = container(
            column![
                row![
                    text(avatar(&profile.avatar_emoji)).size(25),
                    text(profile.display_name.clone()).size(22)
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                text(format!("@{} · #{}", profile.username, profile.account_no))
                    .size(13)
                    .color(c.muted),
                text(profile.bio.clone()).wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                action(app, "Close", Ui::Close, ButtonKind::Plain),
            ]
            .spacing(9),
        )
        .width(275)
        .padding(16)
        .style(surface(c, c.raised, true));
        let overlay = stack![
            mouse_area(Space::new(Length::Fill, Length::Fill)).on_press(Ui::Close),
            container(card)
                .padding(14)
                .align_right(Length::Fill)
                .align_bottom(Length::Fill)
        ];
        return stack![page, overlay].into();
    }
    page.into()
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
    let mut items = column![text("Belka").size(22)].spacing(12);
    if let Some(server) = app.lists.servers.iter().find(|s| app.server == Some(s.id)) {
        items = items
            .push(text(server.name.clone()).size(17))
            .push(label(app, "Channels"));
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
            let prefix = if channel.kind == "voice" { "◖" } else { "#" };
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
                .spacing(7),
            )
            .push(input(
                app,
                "Invitation code or URL",
                &app.invite,
                Field::Invite,
            ))
            .push(action(
                app,
                "Join server",
                Ui::Run(Action::JoinServer),
                ButtonKind::Plain,
            ))
            .push(label(app, "Conversations"));
        for conversation in &app.conversations {
            let name = conversation.name.clone().unwrap_or_default();
            let unread = if conversation.unread > 0 {
                format!("  ·  {}", conversation.unread)
            } else {
                String::new()
            };
            items = items.push(
                chip(
                    app,
                    format!("{name}{unread}"),
                    Ui::Select(conversation.id, name),
                    app.room() == Some(conversation.id),
                )
                .width(Length::Fill),
            );
        }
        items = items.push(label(app, "Friends"));
        for friend in &app.lists.friends {
            let presence = app
                .presence
                .get(&friend.id)
                .map_or(friend.presence_status.as_str(), |p| p.status.as_str());
            items = items.push(
                row![
                    chip(
                        app,
                        format!("{} {}", avatar(&friend.avatar_emoji), friend.display_name),
                        Ui::Run(Action::Dm(friend.username.clone())),
                        false
                    )
                    .width(Length::Fill),
                    dot(presence),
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
                    .spacing(7),
                );
        }
    }
    let own = app.mine().and_then(|id| app.presence.get(&id));
    let bottom = container(
        column![
            row![
                dot(own
                    .and_then(|p| p.raw_status.as_deref())
                    .unwrap_or("offline")),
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
                action(app, "Log out", Ui::Logout, ButtonKind::Plain),
            ]
            .spacing(8),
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

fn dot<'a>(presence: &str) -> Element<'a, Ui> {
    let color = match presence {
        "online" => rgb(0x7fc99f),
        "dnd" => rgb(0xffa6b0),
        "invisible" => rgb(0xa8d8ff),
        _ => rgb(0x796c67),
    };
    container(Space::new(8, 8))
        .style(move |_| container::Style {
            background: Some(color.into()),
            border: Border::default().rounded(4),
            ..Default::default()
        })
        .into()
}

fn avatar(value: &str) -> String {
    if value.is_empty() {
        "🙂".into()
    } else {
        value.chars().take(12).collect()
    }
}

fn chat(app: &App) -> Element<'_, Ui> {
    let c = Colors::from(app);
    let Some((id, title)) = &app.active else {
        return column![
            call(app),
            status(app),
            container(label(app, "Choose a conversation"))
                .center_x(Length::Fill)
                .center_y(Length::Fill)
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
    };
    let header = container(
        row![
            column![label(app, "Messages"), text(title.clone()).size(19)].spacing(4),
            horizontal_space(),
            icon_button(
                app,
                svg_bytes!("add_friend"),
                "Invite to group",
                app.conversations
                    .iter()
                    .any(|conversation| conversation.id == *id && conversation.kind == "group")
                    .then_some(Ui::GroupInvite(*id)),
                38,
                ButtonKind::Plain,
            ),
            icon_button(
                app,
                svg_bytes!("lock"),
                "Verify keys",
                Some(Ui::Keys),
                38,
                ButtonKind::Plain
            ),
            icon_button(
                app,
                svg_bytes!("friends"),
                "Members",
                Some(Ui::Roster),
                38,
                if app.show_roster {
                    ButtonKind::Selected
                } else {
                    ButtonKind::Plain
                }
            ),
            icon_button(
                app,
                svg_bytes!("phone"),
                "Call",
                (app.connected && app.call.is_none() && app.server.is_none())
                    .then_some(Ui::StartCall(*id, title.clone(), true)),
                38,
                ButtonKind::Plain
            ),
        ]
        .spacing(9)
        .align_y(Alignment::Center),
    )
    .padding([14, 24])
    .width(Length::Fill)
    .style(surface(c, c.surface, false));
    let mut messages = column![action(app, "Older messages", Ui::More, ButtonKind::Plain)]
        .spacing(if app.settings.square { 12 } else { 10 })
        .width(Length::Fill);
    let mut previous: Option<&ChatMessage> = None;
    for item in &app.messages {
        let stacked = previous.is_some_and(|p| {
            p.wire.sender.user_id == item.wire.sender.user_id
                && p.reply.is_none()
                && item.reply.is_none()
        });
        messages = messages.push(bubble(app, item, stacked));
        previous = Some(item);
    }
    let count = app.draft.chars().count();
    let allowed =
        !app.muted_by_server() && count <= app.message_limit && !app.draft.trim().is_empty();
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
                text(format!("↪ {}: {}", reply.author, reply.text)).size(13),
                action(app, "Cancel", Ui::Unreply, ButtonKind::Plain)
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    composer = composer.push(
        row![
            input(
                app,
                if app.muted_by_server() {
                    "You are temporarily muted"
                } else {
                    "Write a message…"
                },
                &app.draft,
                Field::Draft
            )
            .on_submit_maybe(allowed.then_some(Ui::Send)),
            text(format!("{count} / {}", app.message_limit))
                .size(12)
                .color(if count > app.message_limit {
                    rgb(0xffa6b0)
                } else {
                    c.muted
                }),
            icon_button(
                app,
                svg_bytes!("paperclip"),
                "Attach",
                (!app.muted_by_server()).then_some(Ui::Attach),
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
    column![
        header,
        call(app),
        scrollable(container(messages).padding([20, 28]).width(Length::Fill))
            .id(scrollable::Id::new("messages"))
            .height(Length::Fill),
        status(app),
        container(composer)
            .padding([13, 20])
            .width(Length::Fill)
            .style(surface(c, c.surface, false)),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn bubble<'a>(app: &'a App, item: &'a ChatMessage, stacked: bool) -> Element<'a, Ui> {
    let c = Colors::from(app);
    let t = app.language;
    let mine = app.mine() == Some(item.wire.sender.user_id);
    let mut contents = column![].spacing(6);
    if !stacked {
        contents = contents.push(text(item.wire.display_name.clone()).size(13).color(c.muted));
    }
    if let Some(reply) = &item.reply {
        contents = contents.push(chip(
            app,
            format!("↪ {}: {}", reply.author, reply.text),
            Ui::Jump(reply.id),
            false,
        ));
    }
    if let Some((name, url)) = &item.file {
        contents = contents
            .push(
                text(name.clone())
                    .size(15)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            )
            .push(label(app, "Attachment is not end-to-end encrypted"))
            .push(
                row![
                    action(app, "Open", Ui::Link(url.clone()), ButtonKind::Plain),
                    action(app, "Download", Ui::Link(url.clone()), ButtonKind::Plain)
                ]
                .spacing(8),
            );
    } else if let Some(voice) = &item.voice {
        contents = contents.push(
            row![
                icon_button(
                    app,
                    if app.playing == Some(voice.id) {
                        svg_bytes!("pause")
                    } else {
                        svg_bytes!("play")
                    },
                    if app.playing == Some(voice.id) {
                        "Stop"
                    } else {
                        "Play"
                    },
                    Some(Ui::PlayVoice(voice.id)),
                    38,
                    ButtonKind::Plain
                ),
                text(format!("{} · {} s", t.get("Voice message"), voice.dur)).size(14),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    } else {
        if item.error {
            contents = contents.push(
                text(t.get("Could not decrypt message"))
                    .color(rgb(0xffa6b0))
                    .size(13),
            );
        }
        contents = contents.push(
            text(&item.body)
                .size(if item.error { 12 } else { 15 })
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
        );
    }
    let timestamp = DateTime::from_timestamp(item.wire.created_at, 0)
        .map(|time| {
            time.with_timezone(&Local)
                .format("%d.%m.%y %H:%M")
                .to_string()
        })
        .unwrap_or_default();
    contents =
        contents.push(container(text(timestamp).size(10).color(c.muted)).align_right(Length::Fill));
    let mut controls = row![].spacing(5);
    for reaction in &item.wire.reactions {
        controls = controls.push(chip(
            app,
            format!("{} {}", reaction.emoji, reaction.count),
            Ui::Run(Action::Reaction(item.wire.id, reaction.emoji.clone())),
            reaction.selected,
        ));
    }
    if !item.error {
        controls = controls.push(action(
            app,
            "Reply",
            Ui::Reply(belka_protocol::Reply {
                id: item.wire.id,
                author: item.wire.display_name.clone(),
                text: item.body.chars().take(240).collect(),
            }),
            ButtonKind::Plain,
        ));
    }
    controls = controls.push(chip(
        app,
        "❤️".into(),
        Ui::Run(Action::Reaction(item.wire.id, "❤️".into())),
        false,
    ));
    if mine {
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
            .spacing(10)
            .align_y(Alignment::End)
            .width(Length::Fill)
            .into()
    } else {
        row![emoji, card, horizontal_space()]
            .spacing(10)
            .align_y(Alignment::End)
            .width(Length::Fill)
            .into()
    }
}

fn roster(app: &App) -> Element<'_, Ui> {
    let c = Colors::from(app);
    let mut members = column![label(app, "Members")].spacing(9);
    for member in &app.members {
        let presence = app
            .presence
            .get(&member.user_id)
            .map_or("offline", |p| p.status.as_str());
        members = members.push(
            row![
                dot(presence),
                chip(
                    app,
                    format!("{} {}", avatar(&member.avatar_emoji), member.display_name),
                    Ui::Profile(member.user_id),
                    false
                )
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );
    }
    container(scrollable(members))
        .width(225)
        .height(Length::Fill)
        .padding(13)
        .style(surface(c, c.surface, false))
        .into()
}

fn call(app: &App) -> Element<'_, Ui> {
    let Some(call) = &app.call else {
        return Space::new(0, 0).into();
    };
    let c = Colors::from(app);
    let t = app.language;
    let heading = match call.phase {
        CallPhase::Incoming if call.invite.is_some() => "Voice channel invitation",
        CallPhase::Incoming => "Incoming call",
        CallPhase::Outgoing => "Calling…",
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
            controls = controls.push(action(app, "Hang up", Ui::Hangup, ButtonKind::Danger))
        }
        CallPhase::Active => {
            let mut participants = row![].spacing(9);
            for user in &call.roster {
                let mut name = user.display_name.clone();
                if name.is_empty() {
                    name = user.username.clone();
                }
                if call.speaking.contains(&user.user_id) {
                    name.push_str(&format!(" · {}", t.get("Speaking")));
                }
                participants = participants.push(
                    container(text(name).size(13))
                        .padding(10)
                        .style(surface(c, c.raised, true)),
                );
            }
            let mut video = row![].spacing(8);
            for (&key, (_, handle)) in &call.video {
                if call.zoom.is_some_and(|zoom| zoom != key) {
                    continue;
                }
                video = video.push(
                    button(image(handle.clone()).width(if call.zoom.is_some() {
                        480
                    } else {
                        215
                    }))
                    .padding(3)
                    .on_press(Ui::Zoom(key))
                    .style(button_style(c, ButtonKind::Plain)),
                );
            }
            controls = controls
                .push(participants.wrap())
                .push(video.wrap())
                .push(
                    row![
                        icon_button(
                            app,
                            svg_bytes!("mic"),
                            "Microphone",
                            Some(Ui::Mic),
                            52,
                            if app.controls.muted.load(Ordering::Relaxed) {
                                ButtonKind::Danger
                            } else {
                                ButtonKind::Plain
                            }
                        ),
                        icon_button(
                            app,
                            svg_bytes!("headphones"),
                            "Deafen",
                            Some(Ui::Deafen),
                            52,
                            if app.controls.deafened.load(Ordering::Relaxed) {
                                ButtonKind::Danger
                            } else {
                                ButtonKind::Plain
                            }
                        ),
                        icon_button(
                            app,
                            svg_bytes!("video"),
                            "Camera",
                            call.ready.then_some(Ui::Capture(Source::Camera)),
                            52,
                            if call.captures.contains_key(&Source::Camera) {
                                ButtonKind::Selected
                            } else {
                                ButtonKind::Plain
                            },
                        ),
                        icon_button(
                            app,
                            svg_bytes!("screen"),
                            "Share screen",
                            call.ready.then_some(Ui::Capture(Source::Screen)),
                            52,
                            if call.captures.contains_key(&Source::Screen) {
                                ButtonKind::Selected
                            } else {
                                ButtonKind::Plain
                            },
                        ),
                        icon_button(
                            app,
                            svg_bytes!("hangup"),
                            "Hang up",
                            Some(Ui::Hangup),
                            52,
                            ButtonKind::Danger
                        ),
                    ]
                    .spacing(12),
                )
                .push(label(
                    app,
                    if call.playback.rtc_active() {
                        "WebRTC audio"
                    } else if call.ready {
                        "WebSocket relay"
                    } else {
                        "Connecting media…"
                    },
                ));
            if !call.direct {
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
    let mut settings = column![
        row![
            text(t.get("Settings")).size(24),
            horizontal_space(),
            action(app, "Close", Ui::Panel(Panel::Chat), ButtonKind::Plain)
        ]
        .align_y(Alignment::Center),
        label(app, "Account"),
    ]
    .spacing(14)
    .width(Length::Fill);
    if let Some(profile) = &app.lists.profile {
        settings = settings.push(chip(
            app,
            format!(
                "{} {} · #{}",
                avatar(&profile.avatar_emoji),
                profile.display_name,
                profile.account_no
            ),
            Ui::Profile(profile.id),
            false,
        ));
    }
    if let Some(fingerprint) = app.fingerprint() {
        settings = settings.push(text(fingerprint).size(12).color(c.muted));
    }
    settings = settings
        .push(
            row![
                input(app, "New nickname", &app.nickname, Field::Nickname),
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
        .and_then(|p| p.raw_status.as_deref());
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
    let mut choices = row![].spacing(8);
    for (index, title, color) in [
        (0, "Brown", BG[2]),
        (1, "Green", GREEN[2]),
        (2, "Blue", BLUE[2]),
    ] {
        let swatch = container(Space::new(16, 16)).style(move |_| container::Style {
            background: Some(rgb(color).into()),
            border: Border {
                color: c.muted,
                width: 1.0,
                radius: c.radius.into(),
            },
            ..Default::default()
        });
        choices = choices.push(
            button(
                row![swatch, text(t.get(title)).size(13)]
                    .spacing(6)
                    .align_y(Alignment::Center),
            )
            .padding(9)
            .on_press(Ui::Theme(index))
            .style(button_style(
                c,
                if app.settings.theme == index {
                    ButtonKind::Selected
                } else {
                    ButtonKind::Plain
                },
            )),
        );
        settings = settings.push(action(
            app,
            "Two-factor authentication",
            Ui::TotpSettings,
            ButtonKind::Plain,
        ));
    }
    settings = settings
        .push(choices.wrap())
        .push(check(
            app,
            "Square geometry",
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
    if app.lists.profile.as_ref().is_some_and(|p| p.is_admin) {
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
    settings = settings.push(status(app));
    container(scrollable(settings))
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(24)
        .style(surface(c, c.surface, false))
        .into()
}

fn status(app: &App) -> Element<'_, Ui> {
    if app.status.is_empty() {
        return Space::new(0, 0).into();
    }
    container(
        text(&app.status)
            .size(13)
            .color(rgb(0xffa6b0))
            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
    )
    .padding([6, 12])
    .width(Length::Fill)
    .into()
}

fn modal<'a>(app: &'a App, page: Element<'a, Ui>, dialog: &'a Dialog) -> Element<'a, Ui> {
    let c = Colors::from(app);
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
                .push(status(app)).into()
        }
        Dialog::Confirm(event) => {
            let (prompt, confirm) = match event {
                Action::InstallUpdate => ("Install the server update?", "Install GitHub update"),
                Action::DeleteChannel(_, _) => ("Delete this channel?", "Delete"),
                _ => ("Delete this message?", "Delete"),
            };
            column![
                text(app.language.get(prompt)).size(17),
                row![
                    action(app, confirm, Ui::Run(event.clone()), ButtonKind::Danger),
                    action(app, "Cancel", Ui::Close, ButtonKind::Plain),
                ]
                .spacing(10)
            ]
            .spacing(14)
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
            .width(470)
            .max_height(560)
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
