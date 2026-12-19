mod app;
mod data;
mod domain;
mod i18n;
mod icons;
#[cfg(test)]
mod integration_tests;
mod model;
#[cfg(test)]
mod property_tests;
mod theme;
mod ui;

use app::TazkApp;
use data::prefs::UserPrefs;
use gpui::{px, size, App, AppContext as _, Bounds, TitlebarOptions, WindowBounds, WindowOptions};
use theme::{Theme, WindowBlur};

fn main() {
    gpui_platform::application()
        .with_assets(icons::LucideAssets)
        .run(|cx: &mut App| {
            let prefs = UserPrefs::load();
            let initial_theme = Theme::from_prefs(&prefs);
            let background = initial_theme.window_background();
            cx.set_global(initial_theme);

            let bounds = Bounds::centered(None, size(px(1140.), px(740.)), cx);
            cx.open_window(
                WindowOptions {
                    app_id: Some("tazk".into()),
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(820.), px(560.))),
                    window_background: background,
                    titlebar: Some(TitlebarOptions {
                        title: Some("Tazk".into()),
                        appears_transparent: true,
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                |window, cx| {
                    WindowBlur::update(window, cx);
                    cx.new(|cx| TazkApp::new(prefs, window, cx))
                },
            )
            .detach();

            cx.activate(true);
        });
}
