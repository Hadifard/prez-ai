//! sqz Studio: a window that shows, live, how many tokens Claude uses and
//! how many sqz saves. Double-click and it starts.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod feed;
mod icon;
mod install;

use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Icon, Theme, WindowBuilder};
use wry::WebViewBuilder;

enum UserEvent {
    /// JavaScript to run in the page.
    Script(String),
    /// A message from the page.
    Ipc(String),
}

fn main() {
    if std::env::args().any(|a| a == "--install") {
        install::run();
        return;
    }
    thread::spawn(install::ensure_start_menu);

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let size = 64;
    let window = WindowBuilder::new()
        .with_title("sqz Studio")
        .with_inner_size(LogicalSize::new(1440.0, 900.0))
        .with_min_inner_size(LogicalSize::new(1040.0, 680.0))
        .with_window_icon(Icon::from_rgba(icon::rgba(size), size, size).ok())
        .with_theme(Some(Theme::Dark))
        .build(&event_loop)
        .expect("could not open the window");
    // Fit the screen: maximize on small screens, otherwise centre a large window.
    if let Some(m) = window.current_monitor() {
        let scale = m.scale_factor();
        let screen = m.size().to_logical::<f64>(scale);
        if screen.width < 1500.0 || screen.height < 940.0 {
            window.set_maximized(true);
        } else {
            let pos = m.position().to_logical::<f64>(scale);
            window.set_outer_position(tao::dpi::LogicalPosition::new(
                pos.x + (screen.width - 1440.0) / 2.0,
                pos.y + (screen.height - 900.0) / 2.0 - 20.0,
            ));
        }
    }

    let ipc = event_loop.create_proxy();
    let webview = WebViewBuilder::new()
        .with_html(include_str!("../ui/index.html"))
        .with_background_color((9, 11, 19, 255))
        .with_devtools(cfg!(debug_assertions))
        .with_ipc_handler(move |req| {
            let _ = ipc.send_event(UserEvent::Ipc(req.body().clone()));
        })
        .build(&window)
        .expect("could not create the web view (is WebView2 installed?)");

    let proxy = event_loop.create_proxy();
    let mut started = false;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Script(js)) => {
                let _ = webview.evaluate_script(&js);
            }
            Event::UserEvent(UserEvent::Ipc(msg)) => match msg.as_str() {
                "ready" if !started => {
                    started = true;
                    start_feed(proxy.clone());
                }
                "install-hook" => {
                    let p = proxy.clone();
                    thread::spawn(move || {
                        let ok = enable_hook();
                        let _ = p.send_event(UserEvent::Script(format!("window.sqz && sqz.hookResult({ok})")));
                        let _ = p.send_event(UserEvent::Script(format!("window.sqz && sqz.hook({})", feed::hook_installed())));
                    });
                }
                other => {
                    if let Some(err) = other.strip_prefix("jserr:") {
                        debug_log(&format!("page error: {err}"));
                    }
                }
            },
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => *control_flow = ControlFlow::Exit,
            _ => {}
        }
    });
}

/// Follow both data sources and push changes to the page.
fn start_feed(proxy: EventLoopProxy<UserEvent>) {
    thread::spawn(move || {
        let mut feed = feed::Feed::new();
        let mut first = true;
        let mut last_hook = Instant::now() - Duration::from_secs(60);
        loop {
            if last_hook.elapsed() > Duration::from_secs(4) {
                let js = format!("window.sqz && sqz.hook({})", feed::hook_installed());
                if proxy.send_event(UserEvent::Script(js)).is_err() {
                    return;
                }
                last_hook = Instant::now();
            }
            let started = Instant::now();
            if let Some(batch) = feed.poll() {
                let js = format!("window.sqz && sqz.ingest({batch})");
                debug_log(&format!(
                    "feed: {} batch, {} bytes, {} ms",
                    if first { "initial" } else { "next" },
                    js.len(),
                    started.elapsed().as_millis()
                ));
                if proxy.send_event(UserEvent::Script(js)).is_err() {
                    return; // window closed
                }
            }
            first = false;
            thread::sleep(Duration::from_millis(350));
        }
    });
}

/// Diagnostics go to `<sqz home>/studio.log` (a windowed app has no console).
fn debug_log(line: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(feed::sqz_home().join("studio.log")) {
        let _ = writeln!(f, "{} {line}", feed::now_ms());
    }
}

/// Run `sqz init` with the sqz.exe installed next to this app.
fn enable_hook() -> bool {
    let candidates: Vec<PathBuf> = [
        std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("sqz.exe"))),
        Some(feed::sqz_home().join("bin").join("sqz.exe")),
    ]
    .into_iter()
    .flatten()
    .collect();
    for exe in candidates.into_iter().filter(|p| p.exists()) {
        if let Ok(st) = install::hidden(&mut Command::new(&exe)).arg("init").status() {
            return st.success();
        }
    }
    false
}
