mod arena;
mod audio;
mod base;
mod board;
mod camera;
mod chart;
mod command;
mod draw;
mod field_panel;
mod field_view;
mod landscape;
mod menus;
mod panels;
mod school;
mod stage;
mod theater;
mod ui;
use gpui::{
    App, Application, Bounds, KeyBinding, Menu, MenuItem, TitlebarOptions, WindowBounds,
    WindowOptions, actions, point, prelude::*, px, size,
};
use ui::Harbor;

actions!(harbor, [Quit]);
fn main() {
    Application::new().run(|cx: &mut App| {
        cx.bind_keys([
            KeyBinding::new("cmd-q", Quit, None),
            KeyBinding::new("cmd-w", Quit, None),
        ]);
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.set_menus(vec![Menu {
            name: "铁湾远征".into(),
            items: vec![MenuItem::action("保存并退出铁湾远征", Quit)],
        }]);
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let screen = cx
            .primary_display()
            .map(|d| d.bounds().size)
            .unwrap_or(size(px(1440.), px(900.)));
        let width = (f32::from(screen.width) - 60.).clamp(960., 1440.);
        let height = (f32::from(screen.height) - 98.)
            .clamp(640., 900.)
            .min(width * 0.71);
        let compact = std::env::var_os("IRON_HARBOR_COMPACT").is_some();
        let launch = if compact {
            size(px(960.), px(640.))
        } else {
            size(px(width), px(height))
        };
        let bounds = Bounds::centered(None, launch, cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(960.), px(640.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("铁湾远征 · 前线".into()),
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(15.), px(27.))),
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| Harbor::new(window, cx)),
        )
        .expect("打开战区");
        cx.activate(true);
    });
}
