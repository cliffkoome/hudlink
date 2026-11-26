// No console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod config;
mod engine;
mod ui;

use gpui::{px, size, App, AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions};

fn main() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,blade_graphics=warn,naga=warn"))
        .init();
    let cfg = config::Config::load();
    let engine = engine::Engine::start(cfg.device.clone(), cfg.layout.clone(), cfg.rate_hz, cfg.enabled)?;

    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1000.), px(760.)), cx);
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions { title: Some("HUDLink".into()), ..Default::default() }),
                app_id: Some("hudlink".into()),
                ..Default::default()
            },
            |_, cx| cx.new(|cx| ui::HudApp::new(engine, cfg, cx)),
        )
        .expect("open window");
        cx.activate(true);
    });
    Ok(())
}
