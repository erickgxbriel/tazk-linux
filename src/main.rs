mod app;
mod autostart;
mod data;
mod domain;
mod i18n;
mod icons;
mod instance;
#[cfg(test)]
mod integration_tests;
mod model;
#[cfg(test)]
mod property_tests;
mod theme;
mod tray;
mod ui;

use app::TazkApp;
use data::prefs::UserPrefs;
use gpui::{App, AppContext as _, QuitMode};
use theme::Theme;

fn main() {
    let (action_tx, action_rx) = async_channel::unbounded();
    let Some(_instance_guard) = instance::acquire_or_notify(action_tx.clone()) else {
        return;
    };

    gpui_platform::application()
        .with_assets(icons::LucideAssets)
        .with_quit_mode(QuitMode::Explicit)
        .run(|cx: &mut App| {
            cx.set_quit_mode(QuitMode::Explicit);
            let prefs = UserPrefs::load();
            tray::set_close_to_tray(prefs.close_to_tray);
            let initial_theme = Theme::from_prefs(&prefs);
            cx.set_global(initial_theme);

            let tray_handle = tray::spawn_tray(prefs.language, action_tx.clone());
            let app_entity = cx.new(|cx| TazkApp::new(prefs, cx));
            cx.set_global(tray::TrayRuntime {
                tray: tray_handle,
                action_tx,
                app: app_entity.clone(),
                window: None,
            });
            app::open_main_window(cx, app_entity);

            // With QuitMode::Explicit, closing the last window only quits when
            // close_to_tray is disabled; otherwise the app stays alive in the tray.
            cx.on_window_closed(|cx, _window_id| {
                if cx.windows().is_empty() {
                    if cx.has_global::<tray::TrayRuntime>() {
                        cx.global_mut::<tray::TrayRuntime>().window = None;
                    }
                    if !tray::close_to_tray_enabled() {
                        if let Some(runtime) = cx.try_global::<tray::TrayRuntime>() {
                            runtime.tray.shutdown();
                        }
                        cx.quit();
                    }
                }
            })
            .detach();

            cx.spawn(async move |cx: &mut gpui::AsyncApp| {
                while let Ok(action) = action_rx.recv().await {
                    let quit = action == tray::TrayAction::Quit;
                    cx.update(|cx| tray::dispatch_tray_action(action, cx));
                    if quit {
                        break;
                    }
                }
            })
            .detach();

            cx.activate(true);
        });
}
