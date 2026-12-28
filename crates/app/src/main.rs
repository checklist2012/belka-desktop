#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod connection;
mod hint;
mod shortcuts;
mod state;
mod store;
mod text;
mod view;
mod ygg;

use iced::{application, Size};

fn main() -> iced::Result {
    if std::env::var_os("BELKA_CHECK_YGGSTACK").is_some() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("could not initialize the yggstack packaging check");
        std::process::exit(if runtime.block_on(ygg::check_binary()) { 0 } else { 1 });
    }
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "belka_ws=warn".into()),
        )
        .init();
    // mac-notification-sys otherwise looks up the literal name "use_default"
    // through Launch Services, which can display an application chooser.
    #[cfg(target_os = "macos")]
    if let Err(error) = notify_rust::set_application("space.djparkour.belka.desktop") {
        eprintln!("Could not initialize Belka notifications: {error}");
    }
    hint::initialize();
    let app = application("Belka", state::App::update, view::view)
        // MSAA для скруглённых форм: без него радиусы кнопок и аватарок
        // на ПК выглядят ступенчатыми.
        .antialiasing(true)
        .style(view::application_style)
        .subscription(state::App::subscription)
        .theme(|_| iced::Theme::Dark)
        .default_font(view::ui_font(iced::font::Weight::Normal))
        .window(iced::window::Settings {
            size: Size::new(1200.0, 780.0),
            min_size: Some(Size::new(880.0, 600.0)),
            icon: iced::window::icon::from_file_data(include_bytes!("../../../assets/logo.png"), None).ok(),
            decorations: false,
            exit_on_close_request: false,
            ..Default::default()
        });
    // UI text fonts are embedded so all platforms match the website family.
    // Color emoji comes from the platform font where one is guaranteed to exist
    // (Apple Color Emoji on macOS, Segoe UI Emoji on Windows); Linux embeds the
    // Noto Color Emoji fallback because not every distribution ships it.
    let mut fonts: Vec<&'static [u8]> = vec![
        include_bytes!("../../../assets/fonts/NotoSans-Regular.ttf").as_slice(),
        include_bytes!("../../../assets/fonts/NotoSans-Bold.ttf").as_slice(),
        include_bytes!("../../../assets/fonts/NotoSansDevanagari-Regular.ttf").as_slice(),
        include_bytes!("../../../assets/fonts/NotoSansDevanagari-Bold.ttf").as_slice(),
        include_bytes!("../../../assets/fonts/NotoSansCJK-Regular.ttc").as_slice(),
    ];
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    fonts.push(include_bytes!("../../../assets/fonts/NotoColorEmoji.ttf").as_slice());
    let app = fonts
        .into_iter()
        .fold(app, |app, bytes| app.font(bytes.to_vec()));
    app.run_with(|| {
        let (app, startup) = state::App::new();
        let window_id = iced::window::get_latest().map(state::Ui::WindowId);
        if std::env::var_os("BELKA_SMOKE_TEST").is_some() {
            let close = iced::Task::future(async {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            })
            .then(|_| iced::window::get_latest())
            .and_then(iced::window::close);
            (app, iced::Task::batch([startup, window_id, close]))
        } else {
            (app, iced::Task::batch([startup, window_id]))
        }
    })
}
