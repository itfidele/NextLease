//! Native GPU-rendered interface (GPUI + GPUI Kit).
pub mod assets;
pub mod form;
pub mod kit;
pub mod pages;
pub mod theme;
#[cfg(feature = "screenshots")]
pub mod tour;
pub mod workspace;

use gpui_kit::component::WindowExt;
use gpui_kit::*;

actions!(nextlease, [Quit, OpenSearch, RecordPayment, OpenSettings, LicenseTerms, BackUp, OpenDataFolder, Dismiss, GoBack, Support]);

fn open_license_terms(window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, |dialog, _, _| {
        dialog.title("Software license").w(px(720.)).child(include_str!("../../LICENSE"))
    });
}

pub fn run() {
    let application = gpui_kit::application().with_assets(assets::AppAssets);
    application.run(|cx: &mut App| {
        gpui_kit::init(cx);
        theme::apply(cx.window_appearance(), None, cx);
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.on_action(|_: &Support, cx| cx.open_url("https://nexttek.io"));
        let mac = cfg!(target_os = "macos");
        let key = |m: &'static str, o: &'static str| if mac { m } else { o };
        cx.bind_keys([
            KeyBinding::new(key("cmd-q", "ctrl-q"), Quit, None),
            KeyBinding::new(key("cmd-k", "ctrl-k"), OpenSearch, Some("Workspace")),
            KeyBinding::new(key("cmd-r", "ctrl-r"), RecordPayment, Some("Workspace")),
            KeyBinding::new(key("cmd-,", "ctrl-,"), OpenSettings, Some("Workspace")),
            KeyBinding::new(key("cmd-[", "alt-left"), GoBack, Some("Workspace")),
            KeyBinding::new("escape", Dismiss, Some("Workspace")),
        ]);
        cx.set_menus([
            Menu::new("NextLease").items([
                MenuItem::action("Settings…", OpenSettings),
                MenuItem::separator(),
                MenuItem::action("Quit NextLease", Quit),
            ]),
            Menu::new("File").items([
                MenuItem::action("Record Payment…", RecordPayment),
                MenuItem::action("Search…", OpenSearch),
                MenuItem::separator(),
                MenuItem::action("Back Up Data…", BackUp),
                MenuItem::action("Open Data Folder", OpenDataFolder),
            ]),
            Menu::new("Help").items([
                MenuItem::action("Software License…", LicenseTerms),
                MenuItem::action("Nexttek Support", Support),
            ]),
        ]);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        open_main(cx);
        #[cfg(feature = "screenshots")]
        tour::start(cx);
    });
}

pub fn open_main(cx: &mut App) {
    let size = size(px(1360.), px(880.));
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size, cx))),
        titlebar: Some(TitlebarOptions {
            title: Some("NextLease".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(18.), px(20.))),
        }),
        window_min_size: Some(gpui_kit::size(px(1100.), px(680.))),
        app_id: Some("io.nexttek.nextlease".into()),
        focus: true,
        show: true,
        ..WindowOptions::default()
    };
    match gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| workspace::Workspace::new(window, cx))) {
        Ok(_) => cx.activate(true),
        Err(e) => eprintln!("NextLease cannot open its window: {e}"),
    }
}
