// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! The small floating window shown while the main window is minimized or
//! closed: the all-time, session and range savings and the compressor at work.
//!
//! - Frameless and see-through (the page fades its own edges), always on top,
//!   no taskbar button. Size: a fifth of the monitor's width, a sixth of its height.
//! - First shown against the right edge of the screen, a sixth of the screen
//!   height from the top; after the user drags it, it comes back where they
//!   left it (kept in `<prez home>/mini.json`).
//! - A double-click opens PREZ; the red × hides it until the main window goes away again.

use crate::feed;
use crate::UserEvent;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use tao::dpi::{PhysicalPosition, PhysicalSize};
use tao::event_loop::EventLoopWindowTarget;
use tao::monitor::MonitorHandle;
use tao::window::{Window, WindowBuilder, WindowId};
use wry::{WebView, WebViewBuilder};

pub struct Mini {
    window: Window,
    view: WebView,
    visible: Cell<bool>,
    /// Where PREZ last put the window (a move elsewhere is the user's).
    placed: Cell<Option<PhysicalPosition<i32>>>,
    /// The user's chosen position, if they moved it.
    saved: Cell<Option<(i32, i32)>>,
    dirty: Cell<bool>,
    /// The monitor the main window was last seen on (a minimized window has none).
    monitor: RefCell<Option<MonitorHandle>>,
}

impl Mini {
    pub fn new(target: &EventLoopWindowTarget<UserEvent>, page: &str, ipc: impl Fn(String) + 'static) -> Option<Mini> {
        let builder = WindowBuilder::new()
            .with_title("PREZ")
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top(true)
            .with_resizable(false)
            .with_visible(false)
            .with_focused(false)
            .with_inner_size(PhysicalSize::new(384u32, 180u32));
        #[cfg(windows)]
        let builder = {
            use tao::platform::windows::WindowBuilderExtWindows;
            builder.with_skip_taskbar(true).with_undecorated_shadow(false)
        };
        let window = builder.build(target).ok()?;
        let view = WebViewBuilder::new()
            .with_html(page)
            .with_transparent(true)
            .with_background_color((0, 0, 0, 0))
            .with_devtools(cfg!(debug_assertions))
            .with_ipc_handler(move |req| ipc(req.body().clone()))
            .build(&window)
            .ok()?;
        Some(Mini {
            window,
            view,
            visible: Cell::new(false),
            placed: Cell::new(None),
            saved: Cell::new(load_position()),
            dirty: Cell::new(false),
            monitor: RefCell::new(None),
        })
    }

    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    pub fn view(&self) -> &WebView {
        &self.view
    }

    pub fn eval(&self, js: &str) {
        let _ = self.view.evaluate_script(js);
    }

    /// Note the main window's monitor while it is on screen.
    pub fn track(&self, main: &Window) {
        if !main.is_minimized() {
            if let Some(m) = main.current_monitor() {
                *self.monitor.borrow_mut() = Some(m);
            }
        }
    }

    pub fn show(&self, main: &Window) {
        self.track(main);
        let monitors: Vec<MonitorHandle> = main.available_monitors().collect();
        let on = |m: &MonitorHandle, (x, y): (i32, i32)| {
            let (p, s) = (m.position(), m.size());
            x >= p.x && y >= p.y && x < p.x + s.width as i32 && y < p.y + s.height as i32
        };
        // The user's spot if it is still on a screen, else the main window's screen.
        let saved = self.saved.get().filter(|&xy| monitors.iter().any(|m| on(m, xy)));
        let monitor = saved
            .and_then(|xy| monitors.iter().find(|m| on(m, xy)).cloned())
            .or_else(|| self.monitor.borrow().clone())
            .or_else(|| main.primary_monitor())
            .or_else(|| monitors.first().cloned());
        let Some(monitor) = monitor else { return };
        let (mp, ms) = (monitor.position(), monitor.size());
        let (w, h) = ((ms.width / 5).max(160), (ms.height / 6).max(90));
        let (x, y) = saved.unwrap_or((mp.x + ms.width as i32 - w as i32, mp.y + ms.height as i32 / 6));
        let x = x.clamp(mp.x, (mp.x + ms.width as i32 - w as i32).max(mp.x));
        let y = y.clamp(mp.y, (mp.y + ms.height as i32 - h as i32).max(mp.y));
        let pos = PhysicalPosition::new(x, y);
        self.placed.set(Some(pos));
        self.window.set_outer_position(pos);
        self.window.set_inner_size(PhysicalSize::new(w, h));
        if !self.visible.get() {
            show_window(&self.window, true);
            let _ = self.view.set_visible(true);
            self.eval("prez.visible(true)");
            self.visible.set(true);
        }
    }

    pub fn hide(&self) {
        if self.visible.get() {
            show_window(&self.window, false);
            let _ = self.view.set_visible(false);
            self.eval("prez.visible(false)");
            self.visible.set(false);
        }
        if self.dirty.replace(false) {
            if let Some((x, y)) = self.saved.get() {
                let _ = std::fs::write(position_file(), json!({"x": x, "y": y}).to_string());
            }
        }
    }

    /// Let Windows move the window while the left button is held.
    pub fn drag(&self) {
        let _ = self.window.drag_window();
    }

    pub fn moved(&self, p: PhysicalPosition<i32>) {
        if self.visible.get() && self.placed.get() != Some(p) {
            self.saved.set(Some((p.x, p.y)));
            self.placed.set(Some(p));
            self.dirty.set(true);
        }
    }
}

fn position_file() -> std::path::PathBuf {
    feed::prez_home().join("mini.json")
}

fn load_position() -> Option<(i32, i32)> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(position_file()).ok()?).ok()?;
    Some((v["x"].as_i64()? as i32, v["y"].as_i64()? as i32))
}

/// Show without taking the focus from whatever the user switched to, or hide.
#[cfg(windows)]
fn show_window(w: &Window, show: bool) {
    use tao::platform::windows::WindowExtWindows;
    use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE, SW_SHOWNOACTIVATE};
    unsafe {
        ShowWindow(w.hwnd() as _, if show { SW_SHOWNOACTIVATE } else { SW_HIDE });
    }
}

#[cfg(not(windows))]
fn show_window(w: &Window, show: bool) {
    w.set_visible(show);
}
