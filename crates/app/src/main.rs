#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod connection;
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
    let app = application("Belka", state::App::update, view::view)
        .style(view::application_style)
        .subscription(state::App::subscription)
        .theme(|_| iced::Theme::Dark)
        .window(iced::window::Settings {
            size: Size::new(1200.0, 780.0),
            icon: iced::window::icon::from_file_data(include_bytes!("../../../assets/logo.png"), None).ok(),
            ..Default::default()
        });
    let font_dir = std::env::var_os("BELKA_FONT_DIR").map(std::path::PathBuf::from);
    let app = [
        "NotoSansCJK-Regular.ttc",
        "NotoSansDevanagari-Regular.ttf",
        "NotoColorEmoji.ttf",
    ]
    .into_iter()
    .filter_map(|name| std::fs::read(font_dir.as_ref()?.join(name)).ok())
    .fold(app, |app, bytes| app.font(bytes));
    app.run_with(|| {
        let (app, startup) = state::App::new();
        if std::env::var_os("BELKA_SMOKE_TEST").is_some() {
            let close = iced::Task::future(async {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            })
            .then(|_| iced::window::get_latest())
            .and_then(iced::window::close);
            (app, iced::Task::batch([startup, close]))
        } else {
            (app, startup)
        }
    })
}
