use crate::{cache::*, models::*};
use std::{path::PathBuf, sync::Mutex, time::Duration};
use tauri::{menu::CheckMenuItem, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewWindow};
struct Geometry {
    saved: WindowPrefs,
    generation: u64,
    locked: bool,
}
impl Geometry {
    fn schedule(&mut self) -> u64 {
        self.generation += 1;
        self.generation
    }
    fn settled(&self, generation: u64, sample: Option<WindowPrefs>) -> Option<WindowPrefs> {
        if generation != self.generation {
            return None;
        }
        let mut p = sample.unwrap_or_else(|| self.saved.clone());
        p.locked = self.locked;
        (p != self.saved).then_some(p)
    }
}
pub struct Desktop {
    geometry: Mutex<Geometry>,
    dir: PathBuf,
    lock_item: CheckMenuItem<tauri::Wry>,
}
impl Desktop {
    pub fn new(saved: WindowPrefs, dir: PathBuf, lock_item: CheckMenuItem<tauri::Wry>) -> Self {
        Self {
            geometry: Mutex::new(Geometry {
                locked: saved.locked,
                saved,
                generation: 0,
            }),
            dir,
            lock_item,
        }
    }
}
pub fn prefs(w: &WebviewWindow) -> WindowPrefs {
    let d = w.state::<Desktop>();
    let g = d.geometry.lock().unwrap();
    WindowPrefs {
        locked: g.locked,
        ..g.saved.clone()
    }
}
fn sample(x: i32, y: i32, width: u32, height: u32, scale: f64) -> Option<WindowPrefs> {
    if width == 0 || height == 0 || scale <= 0. || x <= -32000 || y <= -32000 {
        return None;
    }
    Some(WindowPrefs {
        x,
        y,
        width: (width as f64 / scale).round() as u32,
        height: (height as f64 / scale).round() as u32,
        locked: false,
    })
}
fn snapshot(w: &WebviewWindow) -> Option<WindowPrefs> {
    if w.is_minimized().ok()? || w.available_monitors().ok()?.is_empty() {
        return None;
    }
    let p = w.outer_position().ok()?;
    let sz = w.inner_size().ok()?;
    sample(p.x, p.y, sz.width, sz.height, w.scale_factor().ok()?)
}
fn write(w: &WebviewWindow, seq: u64) -> ApiResult<()> {
    let d = w.state::<Desktop>();
    if seq != d.geometry.lock().unwrap().generation {
        return Ok(());
    }
    let value = snapshot(w);
    let mut g = d.geometry.lock().unwrap();
    if let Some(p) = g.settled(seq, value) {
        save_window_prefs(&d.dir, &p)?;
        g.saved = p;
    }
    Ok(())
}
fn next(w: &WebviewWindow) -> u64 {
    w.state::<Desktop>().geometry.lock().unwrap().schedule()
}
pub fn debounce(w: &WebviewWindow) {
    let seq = next(w);
    let win = w.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(200)).await;
        let _ = write(&win, seq);
    });
}
pub fn flush(w: &WebviewWindow) {
    let _ = write(w, next(w));
}
pub fn set_lock(w: &WebviewWindow, locked: bool) -> ApiResult<WindowPrefs> {
    let d = w.state::<Desktop>();
    w.set_resizable(!locked)
        .map_err(|_| ApiErrorPayload::api("잠금 상태를 바꾸지 못했습니다."))?;
    d.geometry.lock().unwrap().locked = locked;
    let _ = d.lock_item.set_checked(locked);
    let _ = w.emit("widget://lock-changed", locked);
    write(w, next(w))?;
    Ok(prefs(w))
}
// Keep manual access possible even when a previous maximized window covered
// the whole monitor. Preserve custom sizes and the position lock otherwise.
fn login_geometry(p: WindowPrefs, screens: &[MonitorWorkArea]) -> WindowPrefs {
    let full = screens.iter().any(|m| {
        p.x == m.x && p.y == m.y
            && (p.width as f64 * m.scale).round() >= m.width as f64
            && (p.height as f64 * m.scale).round() >= m.height as f64
    });
    if full {
        let default = WindowPrefs::default();
        WindowPrefs { width: default.width, height: default.height, ..p }
    } else {
        p
    }
}

pub fn restore_desktop_widget(w: &WebviewWindow) {
    place(w, false);
}

pub fn reveal(w: &WebviewWindow, login: bool) {
    #[cfg(windows)]
    native::allow_foreground();
    place(w, login);
    let _ = w.set_focus();
}

pub fn return_to_desktop(w: &WebviewWindow) {
    #[cfg(windows)]
    native::send_back(w);
    #[cfg(not(windows))]
    let _ = w;
}

fn place(w: &WebviewWindow, login: bool) {
    let old = prefs(w);
    let primary = w.primary_monitor().ok().flatten();
    let areas: Vec<_> = w
        .available_monitors()
        .unwrap_or_default()
        .into_iter()
        .map(|m| {
            let a = m.work_area();
            MonitorWorkArea {
                x: a.position.x,
                y: a.position.y,
                width: a.size.width,
                height: a.size.height,
                scale: m.scale_factor(),
                primary: primary
                    .as_ref()
                    .is_some_and(|p| p.position() == m.position()),
            }
        })
        .collect();
    let old = if login { login_geometry(old, &areas) } else { old };
    if let Some(p) = clamp_window_prefs(old, &areas) {
        let _ = w.set_min_size(Some(LogicalSize::new(p.width.min(380), p.height.min(340))));
        let _ = w.set_position(PhysicalPosition::new(p.x, p.y));
        let _ = w.set_size(LogicalSize::new(p.width, p.height));
        let _ = w.set_resizable(!p.locked);
        debounce(w);
    }
    #[cfg(windows)]
    native::show(w);
    #[cfg(not(windows))]
    {
        let _ = w.unminimize();
        let _ = w.show();
    }
}
pub fn apply_desktop_widget_style(w: &WebviewWindow) {
    #[cfg(windows)]
    native::install(w);
    #[cfg(not(windows))]
    let _ = w;
}
#[cfg(windows)]
mod native {
    use super::*;
    use std::sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        OnceLock,
    };
    use windows_sys::Win32::{
        Foundation::HWND,
        UI::{
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    };
    static WINDOW: OnceLock<WebviewWindow> = OnceLock::new();
    static CHANGE: AtomicU64 = AtomicU64::new(0);
    static FOREGROUND: AtomicBool = AtomicBool::new(false);
    pub fn allow_foreground() {
        FOREGROUND.store(true, Ordering::Relaxed);
    }
    pub fn send_back(w: &WebviewWindow) {
        if FOREGROUND.swap(false, Ordering::Relaxed) {
            if let Ok(handle) = w.hwnd() {
                unsafe {
                    SetWindowPos(
                        handle.0 as HWND, HWND_BOTTOM, 0, 0, 0, 0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
            }
        }
    }
    fn recover_later() {
        let seq = CHANGE.fetch_add(1, Ordering::Relaxed) + 1;
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(380)).await;
            if CHANGE.load(Ordering::Relaxed) == seq {
                if let Some(w) = WINDOW.get() {
                    let _ = w.run_on_main_thread(move || restore_desktop_widget(w));
                }
            }
        });
    }
    unsafe extern "system" fn subclass(
        hwnd: HWND,
        msg: u32,
        wp: usize,
        lp: isize,
        id: usize,
        _: usize,
    ) -> isize {
        match msg {
            WM_WINDOWPOSCHANGING if lp != 0 && !FOREGROUND.load(Ordering::Relaxed) => {
                // Windows provides a writable WINDOWPOS for this message only.
                let pos = &mut *(lp as *mut WINDOWPOS);
                if pos.flags & SWP_NOZORDER == 0 {
                    pos.hwndInsertAfter = HWND_BOTTOM;
                }
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => recover_later(),
            WM_SIZE if wp == SIZE_MINIMIZED as usize => recover_later(),
            WM_SHOWWINDOW if wp == 0 => recover_later(),
            WM_NCDESTROY => {
                RemoveWindowSubclass(hwnd, Some(subclass), id);
            }
            _ => {}
        }
        DefSubclassProc(hwnd, msg, wp, lp)
    }
    pub fn install(w: &WebviewWindow) {
        let _ = window_vibrancy::apply_acrylic(w, Some((22, 28, 38, 185)));
        let _ = WINDOW.set(w.clone());
        if let Ok(handle) = w.hwnd() {
            let h = handle.0 as HWND;
            // The setup callback installs one subclass on the UI thread.
            unsafe {
                let flags = GetWindowLongW(h, GWL_EXSTYLE) as u32;
                SetWindowLongW(
                    h,
                    GWL_EXSTYLE,
                    ((flags | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW) as i32,
                );
                SetWindowSubclass(h, Some(subclass), 1, 0);
            }
        }
    }
    pub fn show(w: &WebviewWindow) {
        if let Ok(handle) = w.hwnd() {
            let h = handle.0 as HWND;
            unsafe {
                ShowWindow(h, SW_SHOWNOACTIVATE);
                SetWindowPos(
                    h,
                    if FOREGROUND.load(Ordering::Relaxed) { HWND_TOP } else { HWND_BOTTOM },
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
                );
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn login_recovers_full_screen_size_without_changing_normal_preferences() {
        let large = WindowPrefs {
            x: 0, y: 0, width: 2560, height: 1440, locked: true,
        };
        let bounds = MonitorWorkArea {
            x: 0, y: 0, width: 2560, height: 1400, scale: 1., primary: true,
        };
        let restored = login_geometry(large.clone(), &[bounds.clone()]);
        assert_eq!((restored.width, restored.height, restored.locked), (520, 460, true));
        assert_eq!(login_geometry(restored.clone(), &[bounds]), restored);
        assert_eq!(login_geometry(large.clone(), &[]), large);
    }
    #[test]
    fn geometry_burst_and_close_flush() {
        let mut g = Geometry {
            saved: WindowPrefs::default(),
            generation: 0,
            locked: false,
        };
        let a = g.schedule();
        let b = g.schedule();
        let c = g.schedule();
        let mut writes = vec![];
        let bounds = sample(42, 18, 780, 690, 1.5).unwrap();
        assert!(sample(0, 0, 0, 0, 1.0).is_none());
        g.locked = true;
        for seq in [a, b, c, c] {
            if let Some(p) = g.settled(seq, Some(bounds.clone())) {
                writes.push(p.clone());
                g.saved = p;
            }
        }
        assert_eq!(
            writes,
            vec![WindowPrefs {
                x: 42,
                y: 18,
                width: 520,
                height: 460,
                locked: true
            }]
        );
        let pending = g.schedule();
        g.locked = false;
        let close = g.schedule();
        assert!(!g.settled(close, None).unwrap().locked);
        assert!(g.settled(pending, Some(bounds)).is_none())
    }
}
