// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! The small floating window shown while the main window is minimized or
//! closed: the all-time, session and range savings and the compressor at work.
//!
//! - Frameless and see-through (the page fades its own edges), always on top,
//!   no taskbar button. Smallest size: a fifth of the monitor's width, a sixth of its
//!   height. Dragging an edge or a corner scales it, in proportion, up to twice that.
//! - First shown against the right edge of the screen, a sixth of the screen
//!   height from the top; after the user moves or resizes it, it comes back as
//!   they left it (kept in `<prez home>/mini.json`).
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

/// Largest size, as a multiple of the smallest one.
const MAX_SCALE: f64 = 2.0;

/// A window rectangle in screen pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

/// A move or resize in progress: what the window and the pointer looked like when it began.
#[derive(Clone, Copy)]
struct Hold {
    from: Rect,
    base: (i32, i32),
    cursor: (f64, f64),
    /// Which way the dragged edge points: -1 left/top, 1 right/bottom, 0 not dragged.
    /// (0, 0): no edge, the whole window moves.
    dir: (i32, i32),
    /// Keep the right / bottom edge in place instead of the left / top one.
    keep: (bool, bool),
}

pub struct Mini {
    window: Window,
    view: WebView,
    visible: Cell<bool>,
    /// Where PREZ last put the window (a move elsewhere is the user's).
    placed: Cell<Option<PhysicalPosition<i32>>>,
    /// The user's chosen position, if they moved it.
    saved: Cell<Option<(i32, i32)>>,
    /// The user's chosen size, as a multiple of the smallest one.
    scale: Cell<f64>,
    hold: Cell<Option<Hold>>,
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
        let (saved, scale) = load_place();
        Some(Mini {
            window,
            view,
            visible: Cell::new(false),
            placed: Cell::new(None),
            saved: Cell::new(saved),
            scale: Cell::new(scale),
            hold: Cell::new(None),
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
        let (w, h) = scaled(base_size(&monitor), self.scale.get());
        let (x, y) = saved.unwrap_or((mp.x + ms.width as i32 - w, mp.y + ms.height as i32 / 6));
        let x = x.clamp(mp.x, (mp.x + ms.width as i32 - w).max(mp.x));
        let y = y.clamp(mp.y, (mp.y + ms.height as i32 - h).max(mp.y));
        let pos = PhysicalPosition::new(x, y);
        self.placed.set(Some(pos));
        self.window.set_outer_position(pos);
        self.window.set_inner_size(PhysicalSize::new(w as u32, h as u32));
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
        self.hold.set(None);
        self.save();
    }

    /// Keep the place and size for next time, if the user changed them.
    fn save(&self) {
        if self.dirty.replace(false) {
            let mut v = json!({"scale": (self.scale.get() * 1000.0).round() / 1000.0});
            if let Some((x, y)) = self.saved.get() {
                v["x"] = json!(x);
                v["y"] = json!(y);
            }
            let _ = std::fs::write(place_file(), v.to_string());
        }
    }

    /// The user took hold of an edge or a corner ("n", "se", "w"...) to resize,
    /// or of anything else ("") to move the window. PREZ does the moving itself:
    /// tao's `drag_window` never works again once the button is released before
    /// Windows starts the drag, as in a quick flick.
    /// (gx, gy) is the point held, in pixels from the window's corner; it stays under the pointer.
    pub fn hold_start(&self, edge: &str, gx: f64, gy: f64) {
        let (Ok(p), Some(m)) = (self.window.outer_position(), self.window.current_monitor()) else { return };
        let (s, mp, ms) = (self.window.outer_size(), m.position(), m.size());
        let from = Rect { x: p.x, y: p.y, w: s.width as i32, h: s.height as i32 };
        let pull = |neg: char, pos: char| if edge.contains(neg) { -1 } else { i32::from(edge.contains(pos)) };
        let dir = (pull('w', 'e'), pull('n', 's'));
        // An edge that is not dragged grows towards the middle of the screen.
        let far = |d: i32, start: i32, len: i32, m0: i32, ml: u32| d < 0 || (d == 0 && start + len / 2 > m0 + ml as i32 / 2);
        let keep = (far(dir.0, from.x, from.w, mp.x, ms.width), far(dir.1, from.y, from.h, mp.y, ms.height));
        self.hold.set(Some(Hold { from, base: base_size(&m), cursor: (p.x as f64 + gx, p.y as f64 + gy), dir, keep }));
    }

    /// The pointer moved while the window or an edge is held.
    pub fn hold_move(&self) {
        let (Some(r), Ok(c)) = (self.hold.get(), self.window.cursor_position()) else { return };
        let (dx, dy) = (c.x - r.cursor.0, c.y - r.cursor.1);
        let rect = if r.dir == (0, 0) {
            Rect { x: r.from.x + dx.round() as i32, y: r.from.y + dy.round() as i32, ..r.from }
        } else {
            let (rect, scale) = resized(&r, dx, dy);
            if scale == self.scale.replace(scale) {
                return;
            }
            rect
        };
        self.dirty.set(true);
        self.saved.set(Some((rect.x, rect.y)));
        self.placed.set(Some(PhysicalPosition::new(rect.x, rect.y)));
        place_window(&self.window, rect);
    }

    pub fn hold_end(&self) {
        if self.hold.replace(None).is_some() {
            self.save();
        }
    }

    pub fn moved(&self, p: PhysicalPosition<i32>) {
        if self.visible.get() && self.placed.get() != Some(p) {
            self.saved.set(Some((p.x, p.y)));
            self.placed.set(Some(p));
            self.dirty.set(true);
        }
    }
}

/// The smallest size on a monitor: a fifth of its width, a sixth of its height.
fn base_size(m: &MonitorHandle) -> (i32, i32) {
    let s = m.size();
    ((s.width / 5).max(160) as i32, (s.height / 6).max(90) as i32)
}

fn scaled((w, h): (i32, i32), k: f64) -> (i32, i32) {
    ((w as f64 * k).round() as i32, (h as f64 * k).round() as i32)
}

/// Where the window goes when the pointer has moved by (dx, dy), and its scale.
/// Both sides keep their proportion, so the page fits at every size.
fn resized(r: &Hold, dx: f64, dy: f64) -> (Rect, f64) {
    let (bw, bh) = (r.base.0 as f64, r.base.1 as f64);
    let (w, h) = (r.from.w as f64 + dx * r.dir.0 as f64, r.from.h as f64 + dy * r.dir.1 as f64);
    let k = match r.dir {
        (_, 0) => w / bw,
        (0, _) => h / bh,
        // A corner follows the pointer along the window's diagonal.
        _ => (w * bw + h * bh) / (bw * bw + bh * bh),
    };
    let k = k.clamp(1.0, MAX_SCALE);
    let (w, h) = scaled(r.base, k);
    let x = if r.keep.0 { r.from.x + r.from.w - w } else { r.from.x };
    let y = if r.keep.1 { r.from.y + r.from.h - h } else { r.from.y };
    (Rect { x, y, w, h }, k)
}

fn place_file() -> std::path::PathBuf {
    feed::prez_home().join("mini.json")
}

fn load_place() -> (Option<(i32, i32)>, f64) {
    parse_place(&std::fs::read_to_string(place_file()).unwrap_or_default())
}

/// The saved position (if the user moved the window) and size.
fn parse_place(text: &str) -> (Option<(i32, i32)>, f64) {
    let v: Value = serde_json::from_str(text).unwrap_or_default();
    let at = v["x"].as_i64().zip(v["y"].as_i64()).map(|(x, y)| (x as i32, y as i32));
    (at, v["scale"].as_f64().unwrap_or(1.0).clamp(1.0, MAX_SCALE))
}

/// Move and resize in one step, so the edge that stays in place does not shake.
#[cfg(windows)]
fn place_window(w: &Window, r: Rect) {
    use tao::platform::windows::WindowExtWindows;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER};
    unsafe {
        SetWindowPos(w.hwnd() as _, std::ptr::null_mut(), r.x, r.y, r.w, r.h, SWP_NOACTIVATE | SWP_NOZORDER);
    }
}

#[cfg(not(windows))]
fn place_window(w: &Window, r: Rect) {
    w.set_outer_position(PhysicalPosition::new(r.x, r.y));
    w.set_inner_size(PhysicalSize::new(r.w as u32, r.h as u32));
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

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: (i32, i32) = (272, 128);

    fn grab(dir: (i32, i32), keep: (bool, bool)) -> Hold {
        Hold { from: Rect { x: 1000, y: 100, w: 272, h: 128 }, base: BASE, cursor: (0.0, 0.0), dir, keep }
    }

    #[test]
    fn grows_to_twice_the_size_and_never_below_the_smallest() {
        let (r, k) = resized(&grab((1, 1), (false, false)), 5000.0, 5000.0);
        assert_eq!((r, k), (Rect { x: 1000, y: 100, w: 544, h: 256 }, 2.0));
        let (r, k) = resized(&grab((1, 1), (false, false)), -5000.0, -5000.0);
        assert_eq!((r, k), (Rect { x: 1000, y: 100, w: 272, h: 128 }, 1.0));
    }

    #[test]
    fn the_far_corner_stays_in_place() {
        // Bottom-left corner dragged out: the right and top edges do not move.
        let (r, k) = resized(&grab((-1, 1), (true, false)), -136.0, 64.0);
        assert_eq!(k, 1.5);
        assert_eq!((r.x + r.w, r.y), (1272, 100));
        assert_eq!((r.w, r.h), (408, 192));
    }

    #[test]
    fn a_single_edge_keeps_the_proportion() {
        let (r, _) = resized(&grab((-1, 0), (true, false)), -68.0, 900.0);
        assert_eq!((r.w, r.h), (340, 160));
        let (r, _) = resized(&grab((0, 1), (true, false)), 900.0, 32.0);
        assert_eq!((r.w, r.h, r.x), (340, 160, 1272 - 340));
    }

    #[test]
    fn reads_old_and_new_saved_places() {
        assert_eq!(parse_place(r#"{"x":183,"y":85}"#), (Some((183, 85)), 1.0));
        assert_eq!(parse_place(r#"{"x":1,"y":2,"scale":1.4}"#), (Some((1, 2)), 1.4));
        assert_eq!(parse_place(r#"{"scale":9}"#), (None, 2.0));
        assert_eq!(parse_place(""), (None, 1.0));
    }
}
