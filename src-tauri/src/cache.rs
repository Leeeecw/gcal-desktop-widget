use crate::models::*;
use std::{fs, path::Path};

#[derive(Clone)]
pub struct MonitorWorkArea {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    pub primary: bool,
}
impl Default for WindowPrefs {
    fn default() -> Self {
        Self {
            x: i32::MAX,
            y: 0,
            width: 520,
            height: 460,
            locked: false,
        }
    }
}
pub fn clamp_window_prefs(p: WindowPrefs, monitors: &[MonitorWorkArea]) -> Option<WindowPrefs> {
    let mut best = None;
    let mut rank = None;
    for m in monitors
        .iter()
        .filter(|m| m.scale.is_finite() && m.scale > 0. && m.width > 0 && m.height > 0)
    {
        let (x, y, l, t) = (
            i64::from(p.x),
            i64::from(p.y),
            i64::from(m.x),
            i64::from(m.y),
        );
        let (r, b) = (l + m.width as i64, t + m.height as i64);
        let px = |v: u32| (v as f64 * m.scale).round() as i64;
        let logical = |v: u32| (v as f64 / m.scale).floor().max(1.) as u32;
        let w = px(p.width);
        let h = px(p.height);
        let area = ((x + w).min(r) - x.max(l)).max(0) * ((y + h).min(b) - y.max(t)).max(0);
        let contained = x >= l && y >= t && x + w <= r && y + h <= b;
        let score = (contained, area, m.primary);
        if rank.is_some_and(|s| s >= score) {
            continue;
        }
        rank = Some(score);
        let width = p.width.max(380).min(logical(m.width));
        let height = p.height.max(340).min(logical(m.height));
        let right = (r - px(width)).max(l);
        best = Some(WindowPrefs {
            x: if area == 0 { right } else { x.clamp(l, right) } as i32,
            y: if area == 0 {
                t
            } else {
                y.clamp(t, (b - px(height)).max(t))
            } as i32,
            width,
            height,
            locked: p.locked,
        });
    }
    best
}
const IO: &str = "로컬 캘린더 파일을 처리하지 못했습니다.";
pub(crate) fn atomic(dir: &Path, name: &str, data: &impl serde::Serialize) -> Result<(), String> {
    let tmp = dir.join(format!("{name}.tmp"));
    let value = serde_json::to_vec(data).map_err(|_| IO.to_string())?;
    fs::create_dir_all(dir)
        .and_then(|_| fs::write(&tmp, value))
        .and_then(|_| fs::rename(&tmp, dir.join(name)))
        .map_err(|_| {
            let _ = fs::remove_file(tmp);
            IO.to_string()
        })
}
pub fn load_window_prefs(dir: &Path) -> WindowPrefs {
    fs::read(dir.join("window.json"))
        .ok()
        .and_then(|v| serde_json::from_slice(&v).ok())
        .unwrap_or_default()
}
pub fn save_window_prefs(dir: &Path, p: &WindowPrefs) -> Result<(), String> {
    atomic(dir, "window.json", p)
}
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Month {
    schema_version: u32,
    session_id: String,
    month_key: String,
    events: Vec<CalendarEvent>,
}
pub fn save_cached_month(
    dir: &Path,
    v: &ViewRequest,
    events: &[CalendarEvent],
) -> Result<(), String> {
    atomic(
        dir,
        "events.json",
        &Month {
            schema_version: 2,
            session_id: v.session_id.clone(),
            month_key: v.month_key.clone(),
            events: events.to_vec(),
        },
    )
}
pub fn load_cached_month(
    dir: &Path,
    v: &ViewRequest,
) -> Result<Option<Vec<CalendarEvent>>, String> {
    let data = match fs::read(dir.join("events.json")) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(IO.into()),
    };
    match serde_json::from_slice::<Month>(&data) {
        Ok(m) if m.schema_version == 2 && m.session_id == v.session_id => {
            Ok((v.month_key == m.month_key).then_some(m.events))
        }
        _ => {
            clear_event_cache(dir)?;
            Ok(None)
        }
    }
}
pub fn clear_event_cache(dir: &Path) -> Result<(), String> {
    if !dir.exists() {
        return Ok(());
    }
    let mut result = Ok(());
    for e in fs::read_dir(dir).map_err(|_| IO.to_string())? {
        let path = e.map_err(|_| IO.to_string())?.path();
        let n = path.file_name().unwrap_or_default().to_string_lossy();
        if (n.starts_with("events") || n.starts_with("month-") || n.starts_with("cache"))
            && (n.ends_with(".tmp") || n.ends_with(".json"))
        {
            if fs::remove_file(&path).is_err() && fs::remove_file(&path).is_err() {
                result = Err(IO.to_string())
            }
        }
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recovers_header_and_preserves_mixed_dpi() {
        let screens = [
            MonitorWorkArea {
                x: 0,
                y: 40,
                width: 1920,
                height: 1040,
                scale: 1.,
                primary: true,
            },
            MonitorWorkArea {
                x: -1920,
                y: 0,
                width: 1920,
                height: 1080,
                scale: 1.5,
                primary: false,
            },
        ];
        let mut p = WindowPrefs {
            x: 100,
            y: -360,
            locked: true,
            ..Default::default()
        };
        assert!(clamp_window_prefs(p.clone(), &[]).is_none());
        assert_eq!(clamp_window_prefs(p.clone(), &screens).unwrap().y, 40);
        p.x = 3000;
        assert_eq!(clamp_window_prefs(p.clone(), &screens).unwrap().x, 1400);
        p.x = -1600;
        p.y = 100;
        assert_eq!(clamp_window_prefs(p.clone(), &screens).unwrap(), p);
        p.width = 4400;
        p.height = 1600;
        let small = clamp_window_prefs(p, &screens[1..]).unwrap();
        assert_eq!(
            (small.width, small.height, small.x, small.y, small.locked),
            (1280, 720, -1920, 0, true)
        );
        assert_eq!(clamp_window_prefs(small.clone(), &screens).unwrap(), small);
    }
    #[test]
    fn month_cache_roundtrip() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path();
        let mut v = ViewRequest {
            session_id: "A".into(),
            month_key: "2026-12".into(),
            request_id: 1,
        };
        save_window_prefs(dir, &WindowPrefs::default()).unwrap();
        let event: CalendarEvent = serde_json::from_value(
            serde_json::from_str::<serde_json::Value>(include_str!(
                "../../tests/fixtures/ipc.json"
            ))
            .unwrap()["event"]
                .clone(),
        )
        .unwrap();
        save_cached_month(dir, &v, &[event.clone()]).unwrap();
        assert_eq!(load_cached_month(dir, &v).unwrap(), Some(vec![event]));
        v.month_key = "2027-01".into();
        assert!(load_cached_month(dir, &v).unwrap().is_none());
        v.session_id = "B".into();
        v.month_key = "2026-12".into();
        assert!(load_cached_month(dir, &v).unwrap().is_none());
        fs::write(dir.join("events.json.tmp"), "old").unwrap();
        fs::write(dir.join("events.json"), "{}").unwrap();
        assert!(load_cached_month(dir, &v).unwrap().is_none());
        clear_event_cache(dir).unwrap();
        assert_eq!(fs::read_dir(dir).unwrap().count(), 1);
    }
}
