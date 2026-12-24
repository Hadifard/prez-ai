// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! PREZ: live view of how many tokens Claude uses and how many PREZ saves.
//!
//! - Double-click: the window opens and everything starts at once.
//! - Closing the window keeps PREZ running in the notification area; quit
//!   from the tray icon's menu.
//! - Started with `--background` (at sign-in), it stays in the tray and opens
//!   its window whenever Claude starts.
//! - A second launch only brings the running window to the front.
//! - While the window is minimized or closed, a small floating window
//!   (`mini.rs`) shows the savings and the compressor at work.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod feed;
mod icon;
mod install;
mod mini;
#[cfg(windows)]
mod tray;
mod watch;

use prez_core::settings::{self, Config};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Icon, Theme, Window, WindowBuilder};
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use wry::WebViewBuilder;

/// The dashboard page; the mini window loads it too, in mini mode.
const PAGE: &str = include_str!("../ui/index.html");

/// Local port used only to tell a running PREZ to show its window.
const INSTANCE_PORT: u16 = 47815;

enum UserEvent {
    /// JavaScript to run in the page.
    Script(String),
    /// A message from the page.
    Ipc(String),
    /// JavaScript to run in both pages (the data feed).
    Feed(String),
    /// A message from the mini window's page.
    MiniIpc(String),
    /// Start the data feed even if the mini page has not reported ready.
    StartFeed,
    /// Bring the window to the front.
    Show,
    Menu(MenuId),
}

fn main() {
    // Setup: `--install` (silent), or a double-click on PREZ-Setup-*.exe or on
    // the copy unpacked from a release zip (asks first). The installed copy is
    // then started by the Task Scheduler. `--uninstall` comes from Settings → Apps.
    let args: Vec<String> = std::env::args().collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    if has("--uninstall") {
        install::uninstall(!has("--quiet"));
        return;
    }
    if has("--install") || (install::is_installer() && !has("--no-install") && !has("--background")) {
        install::run(!has("--install"));
        return;
    }
    let background = has("--background");

    // Single instance: if PREZ already runs, ask it to show itself and leave.
    let listener = match TcpListener::bind(("127.0.0.1", INSTANCE_PORT)) {
        Ok(l) => l,
        Err(_) => {
            if !background {
                if let Ok(mut s) = TcpStream::connect(("127.0.0.1", INSTANCE_PORT)) {
                    let _ = s.write_all(b"show\n");
                }
            }
            return;
        }
    };
    settings::migrate_legacy();
    thread::spawn(install::ensure_start_menu);

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title("PREZ")
        .with_inner_size(LogicalSize::new(1440.0, 860.0))
        .with_min_inner_size(LogicalSize::new(1180.0, 680.0))
        .with_window_icon(Icon::from_rgba(icon::rgba(64), 64, 64).ok())
        .with_theme(Some(Theme::Dark))
        .with_visible(!background)
        .build(&event_loop)
        .expect("could not open the window");
    fit_to_screen(&window);

    let ipc = event_loop.create_proxy();
    let webview = WebViewBuilder::new()
        .with_html(PAGE)
        .with_background_color((11, 13, 16, 255))
        .with_devtools(cfg!(debug_assertions))
        .with_ipc_handler(move |req| {
            let _ = ipc.send_event(UserEvent::Ipc(req.body().clone()));
        })
        .build(&window)
        .expect("could not create the web view (is WebView2 installed?)");

    // The floating mini window: the same page in mini mode, hidden until the main window goes away.
    let mipc = event_loop.create_proxy();
    let mini = mini::Mini::new(&event_loop, &PAGE.replacen("<head>", "<head><script>window.PREZ_MINI = true;</script>", 1), move |body| {
        let _ = mipc.send_event(UserEvent::MiniIpc(body));
    });

    // Tray icon and its menu.
    let open_item = MenuItem::new("Open PREZ", true, None);
    let pause_item = MenuItem::new(if Config::load().paused { "Resume compression" } else { "Pause compression" }, true, None);
    let quit_item = MenuItem::new("Quit PREZ", true, None);
    let menu = Menu::new();
    let _ = menu.append_items(&[&open_item, &PredefinedMenuItem::separator(), &pause_item, &PredefinedMenuItem::separator(), &quit_item]);
    #[cfg(windows)]
    tray::clean_last();
    let mut tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("PREZ")
        .with_icon(tray_icon::Icon::from_rgba(icon::rgba(32), 32, 32).expect("icon"))
        .build()
        .ok();
    #[cfg(windows)]
    if let Some(t) = &tray {
        tray::remember(t.window_handle());
    }
    let p = std::sync::Mutex::new(event_loop.create_proxy());
    MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
        if let Ok(p) = p.lock() {
            let _ = p.send_event(UserEvent::Menu(e.id));
        }
    })));
    let p = std::sync::Mutex::new(event_loop.create_proxy());
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            if let Ok(p) = p.lock() {
                let _ = p.send_event(UserEvent::Show);
            }
        }
    }));

    // Other launches ask us to show the window.
    let p = event_loop.create_proxy();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut line = String::new();
            let _ = BufReader::new(stream).read_line(&mut line);
            if line.trim() == "show" {
                let _ = p.send_event(UserEvent::Show);
            }
        }
    });
    // Open when Claude starts.
    let p = event_loop.create_proxy();
    watch::on_claude_start(!background, move || {
        let _ = p.send_event(UserEvent::Show);
    });

    let proxy = event_loop.create_proxy();
    // "This session" starts when the app starts, or at the last RESET.
    let mut session_start = feed::now_ms();
    let mut started = false;
    // Tracked here: Window::is_visible() can report false for a maximized window.
    let mut shown = !background;
    let mut minimized = false;
    // The data feed starts once both pages can take it (the mini page may be missing).
    let (mut main_ready, mut mini_ready) = (false, mini.is_none());
    let mut range: u64 = 86_400_000;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        let _ = &tray; // keep the tray icon alive
        match event {
            // The web view is created before the window is really on screen, so
            // WebView2 starts out hidden (paused). Make it visible once running.
            Event::NewEvents(tao::event::StartCause::Init) if shown => show(&window, &webview),
            Event::UserEvent(UserEvent::Script(js)) => {
                let _ = webview.evaluate_script(&js);
            }
            Event::UserEvent(UserEvent::Feed(js)) => {
                let _ = webview.evaluate_script(&js);
                if let Some(m) = &mini {
                    m.eval(&js);
                }
            }
            Event::UserEvent(UserEvent::StartFeed) if !started => {
                started = true;
                start_feed(proxy.clone());
            }
            Event::UserEvent(UserEvent::Show) => {
                shown = true;
                show(&window, &webview);
                if let Some(m) = &mini {
                    m.hide();
                }
            }
            Event::UserEvent(UserEvent::Menu(id)) => {
                if id == *open_item.id() {
                    shown = true;
                    show(&window, &webview);
                    if let Some(m) = &mini {
                        m.hide();
                    }
                } else if id == *pause_item.id() {
                    let mut c = Config::load();
                    c.paused = !c.paused;
                    let _ = c.save();
                    push_config(&webview, &c, None);
                    if let Some(m) = &mini {
                        push_config(m.view(), &c, None);
                    }
                    pause_item.set_text(if c.paused { "Resume compression" } else { "Pause compression" });
                } else if id == *quit_item.id() {
                    if let Some(m) = &mini {
                        m.hide();
                    }
                    tray = None; // takes the icon away
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(UserEvent::Ipc(msg)) => {
                let Ok(m) = serde_json::from_str::<Value>(&msg) else { return };
                match m["t"].as_str().unwrap_or("") {
                    "ready" if !main_ready => {
                        main_ready = true;
                        push_config(&webview, &Config::load(), Some(session_start));
                        let _ = webview.evaluate_script(&format!("prez.visible({shown})"));
                        if mini_ready {
                            let _ = proxy.send_event(UserEvent::StartFeed);
                        } else {
                            // Do not hold the dashboard up if the mini page never loads.
                            let p = proxy.clone();
                            thread::spawn(move || {
                                thread::sleep(Duration::from_secs(4));
                                let _ = p.send_event(UserEvent::StartFeed);
                            });
                        }
                    }
                    "range" => {
                        range = m["v"].as_u64().unwrap_or(range);
                        if let Some(mw) = &mini {
                            mw.eval(&format!("prez.range({range})"));
                        }
                    }
                    "run" | "pause" => {
                        let mut c = Config::load();
                        c.paused = m["t"] == "pause";
                        let _ = c.save();
                        pause_item.set_text(if c.paused { "Resume compression" } else { "Pause compression" });
                        push_config(&webview, &c, None);
                        if let Some(mw) = &mini {
                            push_config(mw.view(), &c, None);
                        }
                    }
                    "level" => {
                        let mut c = Config::load();
                        c.level = m["v"].as_u64().unwrap_or(settings::RECOMMENDED_LEVEL as u64).clamp(1, settings::LEVELS.len() as u64) as u8;
                        let _ = c.save();
                        push_config(&webview, &c, None);
                        if let Some(mw) = &mini {
                            push_config(mw.view(), &c, None);
                        }
                    }
                    "reset" => {
                        // Only the session counters start again; the history and all-time totals stay.
                        session_start = feed::now_ms();
                        push_config(&webview, &Config::load(), Some(session_start));
                        if let Some(mw) = &mini {
                            push_config(mw.view(), &Config::load(), Some(session_start));
                        }
                    }
                    "install-hook" => {
                        let p = proxy.clone();
                        thread::spawn(move || {
                            let ok = enable_hook();
                            let _ = p.send_event(UserEvent::Script(format!("prez.hookResult({ok}); prez.hook({})", feed::hook_installed())));
                        });
                    }
                    "tip" => {
                        if let (Some(t), Some(tray)) = (m["v"].as_str(), tray.as_ref()) {
                            let _ = tray.set_tooltip(Some(t));
                        }
                    }
                    "open" => {
                        // Only the project's own GitHub page, opened in the default browser.
                        if let Some(url) = m["v"].as_str().filter(|u| u.starts_with("https://github.com/")) {
                            let _ = std::process::Command::new("explorer").arg(url).spawn();
                        }
                    }
                    "jserr" => debug_log(&format!("page error: {}", m["m"])),
                    _ => {}
                }
            }
            Event::UserEvent(UserEvent::MiniIpc(msg)) => {
                let (Ok(m), Some(mw)) = (serde_json::from_str::<Value>(&msg), &mini) else { return };
                match m["t"].as_str().unwrap_or("") {
                    "ready" if !mini_ready => {
                        mini_ready = true;
                        push_config(mw.view(), &Config::load(), Some(session_start));
                        mw.eval(&format!("prez.range({range})"));
                        if main_ready {
                            let _ = proxy.send_event(UserEvent::StartFeed);
                        }
                    }
                    // A double-click on the mini window opens PREZ.
                    "mini-open" => {
                        mw.hide();
                        shown = true;
                        show(&window, &webview);
                    }
                    "mini-close" => mw.hide(),
                    "hold" => mw.hold_start(m["d"].as_str().unwrap_or(""), m["x"].as_f64().unwrap_or(0.0), m["y"].as_f64().unwrap_or(0.0)),
                    "hold-move" => mw.hold_move(),
                    "hold-end" => mw.hold_end(),
                    "jserr" => debug_log(&format!("mini page error: {}", m["m"])),
                    _ => {}
                }
            }
            Event::WindowEvent { window_id, event, .. } if window_id == window.id() => match event {
                WindowEvent::CloseRequested => {
                    // Keep running in the notification area, with the mini window on screen.
                    window.set_visible(false);
                    let _ = webview.set_visible(false);
                    shown = false;
                    let _ = webview.evaluate_script("prez.visible(false)");
                    if let Some(m) = &mini {
                        m.show(&window);
                    }
                }
                WindowEvent::Moved(_) => {
                    if let Some(m) = &mini {
                        m.track(&window);
                    }
                }
                WindowEvent::Resized(_) => {
                    // Minimized: the mini window appears; restored or maximized: it goes away.
                    let now_min = window.is_minimized();
                    if let Some(m) = &mini {
                        m.track(&window);
                    }
                    if now_min != minimized {
                        minimized = now_min;
                        let _ = webview.evaluate_script(&format!("prez.visible({})", shown && !now_min));
                        if let Some(m) = &mini {
                            if now_min {
                                m.show(&window);
                            } else if shown {
                                m.hide();
                            }
                        }
                    }
                }
                WindowEvent::Focused(true) => {
                    if let Some(m) = &mini {
                        m.hide();
                    }
                }
                _ => {}
            },
            Event::WindowEvent { window_id, event, .. } if mini.as_ref().is_some_and(|m| m.id() == window_id) => match event {
                WindowEvent::Moved(p) => {
                    if let Some(m) = &mini {
                        m.moved(p);
                    }
                }
                WindowEvent::CloseRequested => {
                    if let Some(m) = &mini {
                        m.hide();
                    }
                }
                _ => {}
            },
            _ => {}
        }
    });
}

fn show(window: &Window, webview: &wry::WebView) {
    window.set_visible(true);
    let _ = webview.set_visible(true);
    window.set_minimized(false);
    window.set_focus();
    let _ = webview.evaluate_script("prez.visible(true)");
}

fn fit_to_screen(window: &Window) {
    if let Some(m) = window.current_monitor() {
        let scale = m.scale_factor();
        let screen = m.size().to_logical::<f64>(scale);
        if screen.width < 1500.0 || screen.height < 900.0 {
            window.set_maximized(true);
        } else {
            let pos = m.position().to_logical::<f64>(scale);
            window.set_outer_position(tao::dpi::LogicalPosition::new(
                pos.x + (screen.width - 1440.0) / 2.0,
                pos.y + (screen.height - 860.0) / 2.0 - 20.0,
            ));
        }
    }
}

fn push_config(webview: &wry::WebView, c: &Config, session_start: Option<u64>) {
    let levels: Vec<Value> = settings::LEVELS.iter().map(|l| json!({"n": l.n, "name": l.name, "budget": l.budget})).collect();
    let mut v = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "paused": c.paused,
        "level": c.level,
        "levels": levels,
        "recommended": settings::RECOMMENDED_LEVEL,
        "safe_max": settings::SAFE_MAX_LEVEL,
    });
    if let Some(t) = session_start {
        v["session_start"] = json!(t);
    }
    let _ = webview.evaluate_script(&format!("prez.config({v})"));
}

/// Follow both data sources and push changes to the page.
fn start_feed(proxy: EventLoopProxy<UserEvent>) {
    thread::spawn(move || {
        let mut feed = feed::Feed::new();
        let mut last_hook = Instant::now() - Duration::from_secs(60);
        loop {
            if last_hook.elapsed() > Duration::from_secs(4) {
                let js = format!("prez.hook({})", feed::hook_installed());
                if proxy.send_event(UserEvent::Script(js)).is_err() {
                    return;
                }
                last_hook = Instant::now();
            }
            if let Some(batch) = feed.poll() {
                if proxy.send_event(UserEvent::Feed(format!("prez.ingest({batch})"))).is_err() {
                    return;
                }
            }
            thread::sleep(Duration::from_millis(200));
        }
    });
}

/// Diagnostics go to `<prez home>/app.log` (a windowed app has no console).
fn debug_log(line: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(feed::prez_home().join("app.log")) {
        let _ = writeln!(f, "{} {line}", feed::now_ms());
    }
}

/// Run `prez init` with the prez.exe installed next to this app.
fn enable_hook() -> bool {
    let candidates = [
        std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("prez.exe"))),
        Some(feed::prez_home().join("bin").join("prez.exe")),
    ];
    for exe in candidates.into_iter().flatten().filter(|p| p.exists()) {
        if let Ok(st) = install::hidden(&mut std::process::Command::new(&exe)).arg("init").status() {
            return st.success();
        }
    }
    false
}
