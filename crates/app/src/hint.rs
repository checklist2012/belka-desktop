//! Platform-aware, non-interactive hover hints for iced's custom-drawn UI.
//! This is an iced widget, not a system-owned popup. It uses system appearance
//! preferences, delays hovering, and flips sides instead of covering the anchor.

use std::{
    hash::{DefaultHasher, Hash, Hasher},
    process::Command,
    sync::OnceLock,
    time::{Duration, Instant},
};

use iced::{
    advanced::{
        layout::{self, Layout},
        mouse, overlay, renderer,
        widget::{self, Tree},
        Clipboard, Shell, Widget,
    },
    event::{self, Event},
    widget::{container, text},
    window, Border, Color, Element, Font, Length, Point, Rectangle, Renderer, Shadow, Size, Theme,
    Vector,
};

use crate::state::Ui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Clone, Copy)]
struct Appearance {
    background: Color,
    foreground: Color,
    outline: Color,
    radius: f32,
    font: Font,
    font_size: u16,
    padding: [u16; 2],
    gap: f32,
    delay: Duration,
    shadow: Shadow,
}

static SYSTEM_APPEARANCE: OnceLock<Appearance> = OnceLock::new();

pub fn initialize() {
    // Read the OS preferences once at launch, never on a pointer event.
    let _ = SYSTEM_APPEARANCE.get_or_init(system_appearance);
}

fn rgb(value: u32) -> Color {
    Color::from_rgb8((value >> 16) as u8, (value >> 8) as u8, value as u8)
}

fn appearance(dark: bool, radius: f32, font: &'static str) -> Appearance {
    let (background, foreground, outline) = if dark {
        (0x303030, 0xf5f5f5, 0x484848)
    } else {
        (0xf9f9f9, 0x202020, 0xd1d1d1)
    };
    Appearance {
        background: rgb(background),
        foreground: rgb(foreground),
        outline: rgb(outline),
        radius,
        font: Font::with_name(font),
        font_size: 12,
        padding: [4, 8],
        gap: 9.0,
        delay: Duration::from_millis(500),
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.20),
            offset: Vector::new(0.0, 2.0),
            blur_radius: 6.0,
        },
    }
}

fn command_output(command: &mut Command) -> Option<String> {
    let output = command.output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

#[cfg(target_os = "macos")]
fn system_appearance() -> Appearance {
    let dark = command_output(Command::new("defaults").args(["read", "-g", "AppleInterfaceStyle"]))
        .is_some_and(|value| value.eq_ignore_ascii_case("dark"));
    let mut look = appearance(dark, 6.0, "Helvetica Neue");
    if !dark {
        look.background = rgb(0xffffeb);
        look.outline = rgb(0xd7d7c8);
    }
    look.font_size = 12;
    look.gap = 10.0;
    look
}

#[cfg(target_os = "windows")]
fn system_appearance() -> Appearance {
    use std::os::windows::process::CommandExt;
    let mut command = Command::new("reg.exe");
    command
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
            "/v",
            "AppsUseLightTheme",
        ])
        .creation_flags(0x08000000); // CREATE_NO_WINDOW
    let dark = command_output(&mut command)
        .is_some_and(|value| value.split_whitespace().last() == Some("0x0"));
    let mut look = appearance(dark, 4.0, "Segoe UI");
    look.padding = [5, 8];
    look
}

#[cfg(target_os = "linux")]
fn config_file(name: &str) -> Option<String> {
    let directory = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".config"))
        })?;
    let path = directory.join(name);
    // Don't read arbitrarily large configuration files.
    if std::fs::metadata(&path).ok()?.len() > 1024 * 1024 {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

#[cfg(any(target_os = "linux", test))]
fn ini_value<'a>(input: &'a str, group: &str, key: &str) -> Option<&'a str> {
    let mut in_group = false;
    for line in input.lines().map(str::trim) {
        if line.starts_with('[') && line.ends_with(']') {
            in_group = &line[1..line.len() - 1] == group;
        } else if in_group {
            if let Some((name, value)) = line.split_once('=') {
                if name.trim() == key {
                    return Some(value.trim());
                }
            }
        }
    }
    None
}

#[cfg(any(target_os = "linux", test))]
fn kde_color(value: &str) -> Option<Color> {
    let mut components = value.split(',').map(|part| part.trim().parse::<u8>());
    let (r, g, b) = (
        components.next()?.ok()?,
        components.next()?.ok()?,
        components.next()?.ok()?,
    );
    if components.next().is_some() {
        return None;
    }
    Some(Color::from_rgb8(r, g, b))
}

#[cfg(target_os = "linux")]
fn system_appearance() -> Appearance {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_ascii_lowercase();
    if desktop.contains("kde") || desktop.contains("plasma") {
        let config = config_file("kdeglobals").unwrap_or_default();
        let scheme = ini_value(&config, "General", "ColorScheme").unwrap_or_default();
        let mut look = appearance(
            scheme.to_ascii_lowercase().contains("dark"),
            5.0,
            "Noto Sans",
        );
        // Use the active KDE palette when it supplies actual tooltip colors.
        if let Some(color) =
            ini_value(&config, "Colors:Tooltip", "BackgroundNormal").and_then(kde_color)
        {
            look.background = color;
        }
        if let Some(color) =
            ini_value(&config, "Colors:Tooltip", "ForegroundNormal").and_then(kde_color)
        {
            look.foreground = color;
        }
        if let Some(color) =
            ini_value(&config, "Colors:Tooltip", "DecorationFocus").and_then(kde_color)
        {
            // Keep the frame subtle even for bright Plasma accent colors.
            look.outline = Color::from_rgb(
                look.background.r * 0.8 + color.r * 0.2,
                look.background.g * 0.8 + color.g * 0.2,
                look.background.b * 0.8 + color.b * 0.2,
            );
        }
        look
    } else {
        // GTK-based desktops and lightweight compositors (including Niri)
        // have no common system tooltip API. Read the GTK/desktop preference
        // and use a neutral Adwaita-like fallback rather than opening a GTK
        // window or pulling a second GUI toolkit into the renderer.
        let gtk = config_file("gtk-3.0/settings.ini").unwrap_or_default();
        let gtk_theme = std::env::var("GTK_THEME")
            .ok()
            .or_else(|| ini_value(&gtk, "Settings", "gtk-theme-name").map(str::to_owned))
            .or_else(|| {
                command_output(Command::new("gsettings").args([
                    "get",
                    "org.gnome.desktop.interface",
                    "gtk-theme",
                ]))
            })
            .unwrap_or_default();
        let scheme = command_output(Command::new("gsettings").args([
            "get",
            "org.gnome.desktop.interface",
            "color-scheme",
        ]))
        .unwrap_or_default();
        let dark = gtk_theme.to_ascii_lowercase().contains("dark")
            || scheme.contains("prefer-dark")
            || ini_value(&gtk, "Settings", "gtk-application-prefer-dark-theme")
                .is_some_and(|value| matches!(value, "1" | "true"));
        let font = if desktop.contains("gnome") {
            "Cantarell"
        } else {
            "Noto Sans"
        };
        let mut look = appearance(dark, 6.0, font);
        look.padding = [6, 9];
        look
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
fn system_appearance() -> Appearance {
    appearance(true, 5.0, "Noto Sans")
}

// A hint is never interactive and must not affect its anchor's size hint.
pub fn hint<'a>(
    content: impl Into<Element<'a, Ui>>,
    label: impl Into<String>,
    position: Position,
) -> Element<'a, Ui> {
    let look = *SYSTEM_APPEARANCE.get_or_init(system_appearance);
    let mut label = label.into();
    // Long profile bios can be opened in the profile dialog; the hover hint
    // remains compact even in narrow windows.
    if let Some((end, _)) = label.char_indices().nth(180) {
        label.truncate(end);
        label.push('…');
    }
    let mut hasher = DefaultHasher::new();
    label.hash(&mut hasher);
    let key = hasher.finish();
    let bubble = container(
        container(
            text(label)
                .font(look.font)
                .size(look.font_size)
                .line_height(1.3)
                .shaping(iced::widget::text::Shaping::Advanced)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                .color(look.foreground),
        )
        .padding(look.padding)
        .style(move |_| container::Style {
            background: Some(look.background.into()),
            border: Border::default().rounded((look.radius - 1.0).max(0.0)),
            ..Default::default()
        }),
    )
    .padding(1)
    .max_width(300)
    .style(move |_| container::Style {
        background: Some(look.outline.into()),
        border: Border::default().rounded(look.radius),
        shadow: look.shadow,
        ..Default::default()
    });
    Element::new(Hint {
        content: content.into(),
        bubble: bubble.into(),
        key,
        position,
        look,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hover {
    Idle,
    Pending(Instant),
    Visible,
    Suppressed,
}

impl Hover {
    fn next(self, over: bool, dismiss: bool, now: Instant, delay: Duration) -> Self {
        if !over {
            Self::Idle
        } else if dismiss {
            Self::Suppressed
        } else {
            match self {
                Self::Idle => Self::Pending(now + delay),
                Self::Pending(until) if now >= until => Self::Visible,
                state => state,
            }
        }
    }
}

struct HintState {
    key: u64,
    hover: Hover,
}

struct Hint<'a> {
    content: Element<'a, Ui>,
    bubble: Element<'a, Ui>,
    key: u64,
    position: Position,
    look: Appearance,
}

impl Widget<Ui, Theme, Renderer> for Hint<'_> {
    fn tag(&self) -> widget::tree::Tag {
        widget::tree::Tag::of::<HintState>()
    }

    fn state(&self) -> widget::tree::State {
        widget::tree::State::new(HintState {
            key: self.key,
            hover: Hover::Idle,
        })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content), Tree::new(&self.bubble)]
    }

    fn diff(&self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<HintState>();
        if state.key != self.key {
            state.key = self.key;
            state.hover = Hover::Idle;
        }
        tree.diff_children(&[self.content.as_widget(), self.bubble.as_widget()]);
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        self.content
            .as_widget()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Ui>,
        viewport: &Rectangle,
    ) -> event::Status {
        let state = tree.state.downcast_mut::<HintState>();
        let previous = state.hover;
        let over = cursor.is_over(layout.bounds())
            && cursor.is_over(*viewport)
            && !matches!(&event, Event::Mouse(mouse::Event::CursorLeft));
        let dismiss = matches!(
            &event,
            Event::Mouse(mouse::Event::ButtonPressed(_) | mouse::Event::WheelScrolled { .. })
                | Event::Keyboard(iced::keyboard::Event::KeyPressed { .. })
                | Event::Window(window::Event::Unfocused)
        );
        let now = match &event {
            Event::Window(window::Event::RedrawRequested(now)) => *now,
            _ => Instant::now(),
        };
        state.hover = state.hover.next(over, dismiss, now, self.look.delay);
        if (previous == Hover::Visible) != (state.hover == Hover::Visible) {
            shell.invalidate_layout();
            shell.request_redraw(window::RedrawRequest::NextFrame);
        }
        if let Hover::Pending(deadline) = state.hover {
            shell.request_redraw(window::RedrawRequest::At(deadline));
        }

        self.content.as_widget_mut().on_event(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        )
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Ui, Theme, Renderer>> {
        let visible = tree.state.downcast_ref::<HintState>().hover == Hover::Visible;
        let (content_state, bubble_state) = tree.children.split_at_mut(1);
        let content_overlay = self.content.as_widget_mut().overlay(
            &mut content_state[0],
            layout,
            renderer,
            translation,
        );
        // A real interactive overlay, if present, takes priority over a hint.
        if content_overlay.is_some() {
            return content_overlay;
        }
        visible.then(|| {
            let origin = layout.position() + translation;
            let anchor = Rectangle {
                x: origin.x,
                y: origin.y,
                width: layout.bounds().width,
                height: layout.bounds().height,
            };
            overlay::Element::new(Box::new(HintOverlay {
                bubble: &self.bubble,
                tree: &mut bubble_state[0],
                anchor,
                position: self.position,
                gap: self.look.gap,
            }))
        })
    }
}

const MARGIN: f32 = 8.0;

/// Try the preferred side, then alternatives. Clamp only the cross axis:
/// clamping the main axis can put the hint on top of the control itself.
fn place(
    anchor: Rectangle,
    bubble: Size,
    viewport: Size,
    preferred: Position,
    gap: f32,
) -> Option<Point> {
    use Position::*;
    let x_max = viewport.width - MARGIN - bubble.width;
    let y_max = viewport.height - MARGIN - bubble.height;
    if x_max < MARGIN || y_max < MARGIN || bubble.width <= 0.0 || bubble.height <= 0.0 {
        return None;
    }
    let horizontal_center = anchor.x + (anchor.width - bubble.width) / 2.0;
    let vertical_center = anchor.y + (anchor.height - bubble.height) / 2.0;
    let sides = match preferred {
        Top => [Top, Bottom, Right, Left],
        Bottom => [Bottom, Top, Right, Left],
        Right => [Right, Bottom, Top, Left],
        Left => [Left, Bottom, Top, Right],
    };
    for side in sides {
        let (x, y) = match side {
            Top => (
                horizontal_center.clamp(MARGIN, x_max),
                anchor.y - gap - bubble.height,
            ),
            Bottom => (
                horizontal_center.clamp(MARGIN, x_max),
                anchor.y + anchor.height + gap,
            ),
            Left => (
                anchor.x - gap - bubble.width,
                vertical_center.clamp(MARGIN, y_max),
            ),
            Right => (
                anchor.x + anchor.width + gap,
                vertical_center.clamp(MARGIN, y_max),
            ),
        };
        if x >= MARGIN && x <= x_max && y >= MARGIN && y <= y_max {
            return Some(Point::new(x, y));
        }
    }
    None
}

struct HintOverlay<'a, 'b> {
    bubble: &'b Element<'a, Ui>,
    tree: &'b mut Tree,
    anchor: Rectangle,
    position: Position,
    gap: f32,
}

impl overlay::Overlay<Ui, Theme, Renderer> for HintOverlay<'_, '_> {
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        let max = Size::new(
            (bounds.width - MARGIN * 2.0).max(0.0),
            (bounds.height - MARGIN * 2.0).max(0.0),
        );
        let body = self.bubble.as_widget().layout(
            self.tree,
            renderer,
            &layout::Limits::new(Size::ZERO, max),
        );
        if let Some(point) = place(self.anchor, body.size(), bounds, self.position, self.gap) {
            body.move_to(point)
        } else {
            // If all sides are blocked, hide rather than cover the username.
            layout::Node::new(Size::ZERO)
        }
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
    ) {
        if layout.bounds().width > 0.0 && layout.bounds().height > 0.0 {
            self.bubble.as_widget().draw(
                self.tree,
                renderer,
                theme,
                style,
                layout,
                mouse::Cursor::Unavailable,
                &layout.bounds(),
            );
        }
    }

    fn is_over(&self, _layout: Layout<'_>, _renderer: &Renderer, _cursor: Point) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hint_preserves_anchor_size_hint() {
        let anchor: Element<'_, Ui> = container(text("name")).width(120).height(24).into();
        let size = anchor.as_widget().size_hint();
        let wrapped = hint(anchor, "a longer status hint", Position::Right);
        assert_eq!(wrapped.as_widget().size_hint(), size);
    }

    #[test]
    fn hovering_waits_and_click_suppresses_until_pointer_leaves() {
        let now = Instant::now();
        let delay = Duration::from_millis(500);
        let pending = Hover::Idle.next(true, false, now, delay);
        assert_eq!(pending, Hover::Pending(now + delay));
        assert_eq!(
            pending.next(true, false, now + Duration::from_millis(499), delay),
            pending
        );
        let visible = pending.next(true, false, now + delay, delay);
        assert_eq!(visible, Hover::Visible);
        let suppressed = visible.next(true, true, now + delay, delay);
        assert_eq!(suppressed, Hover::Suppressed);
        assert_eq!(
            suppressed.next(true, false, now + delay, delay),
            Hover::Suppressed
        );
        assert_eq!(
            suppressed.next(false, false, now + delay, delay),
            Hover::Idle
        );
    }

    #[test]
    fn near_top_edge_hint_flips_below_and_never_covers_anchor() {
        let anchor = Rectangle {
            x: 9.0,
            y: 12.0,
            width: 100.0,
            height: 25.0,
        };
        let point = place(
            anchor,
            Size::new(130.0, 30.0),
            Size::new(300.0, 200.0),
            Position::Top,
            9.0,
        )
        .unwrap();
        assert_eq!(point.y, 46.0);
        assert!(point.x >= MARGIN);
    }

    #[test]
    fn sidebar_hint_prefers_the_right_of_the_username() {
        let anchor = Rectangle {
            x: 20.0,
            y: 100.0,
            width: 200.0,
            height: 20.0,
        };
        let point = place(
            anchor,
            Size::new(100.0, 30.0),
            Size::new(600.0, 350.0),
            Position::Right,
            9.0,
        )
        .unwrap();
        assert_eq!(point.x, 229.0);
    }

    #[test]
    fn hint_is_hidden_if_all_sides_are_blocked() {
        let anchor = Rectangle {
            x: 10.0,
            y: 10.0,
            width: 180.0,
            height: 180.0,
        };
        assert_eq!(
            place(
                anchor,
                Size::new(70.0, 30.0),
                Size::new(200.0, 200.0),
                Position::Top,
                9.0
            ),
            None
        );
    }

    #[test]
    fn kde_palette_uses_tooltip_group_not_window_palette() {
        let config = "[Colors:Window]\nBackgroundNormal=12,34,56\n[Colors:Tooltip]\nBackgroundNormal=220,220,220\nForegroundNormal=20,20,20\n";
        assert_eq!(
            ini_value(config, "Colors:Tooltip", "BackgroundNormal").and_then(kde_color),
            Some(Color::from_rgb8(220, 220, 220))
        );
        assert!(kde_color("300,0,0").is_none());
    }
}
