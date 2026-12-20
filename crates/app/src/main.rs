#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod state;
mod store;
mod text;
mod view;
mod ygg;

use iced::{application, Size};

fn main() -> iced::Result {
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
        .window_size(Size::new(1200.0, 780.0));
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
