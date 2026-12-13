use crate::models::{ApiErrorPayload, ApiResult, UpdateInfo, UpdateProgress};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use tauri::{Emitter, WebviewWindow};
use tauri_plugin_updater::{Update, UpdaterExt};

const UNKNOWN_TOTAL_STEP_BYTES: u64 = 256 * 1024;

pub fn is_configured_pubkey(pubkey: &str) -> bool {
    !pubkey.trim().is_empty()
}

pub fn configured_pubkey(app: &tauri::AppHandle) -> &str {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|v| v.get("pubkey"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
}

fn is_network_error_message(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    lower.contains("error sending request")
        || lower.contains("dns error")
        || lower.contains("timed out")
        || lower.contains("connection")
        || lower.contains("network")
        || lower.contains("failed to fetch")
        || lower.contains("could not fetch")
}

fn map_updater_error(err: &tauri_plugin_updater::Error, fallback: &str) -> ApiErrorPayload {
    let mut cur: Option<&(dyn std::error::Error + 'static)> = Some(err);
    while let Some(e) = cur {
        if let Some(req) = e.downcast_ref::<reqwest::Error>() {
            if req.is_connect() || req.is_timeout() || req.is_request() {
                return ApiErrorPayload::offline();
            }
        }
        cur = e.source();
    }
    if is_network_error_message(&err.to_string()) {
        return ApiErrorPayload::offline();
    }
    ApiErrorPayload::api(fallback)
}

#[derive(Default)]
pub struct UpdateManager {
    busy: AtomicBool,
    pending: Mutex<Option<Update>>,
}

struct BusyGuard<'a>(&'a AtomicBool);

impl Drop for BusyGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

impl UpdateManager {
    pub fn new() -> Self {
        Self::default()
    }

    fn try_acquire(&self) -> ApiResult<BusyGuard<'_>> {
        if self
            .busy
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err(ApiErrorPayload::api("업데이트를 처리하는 중입니다."));
        }
        Ok(BusyGuard(&self.busy))
    }

    pub async fn check(&self, app: &tauri::AppHandle) -> ApiResult<Option<UpdateInfo>> {
        let _guard = self.try_acquire()?;
        if !is_configured_pubkey(configured_pubkey(app)) {
            return Err(ApiErrorPayload::api(
                "업데이트 서명 키가 설정되지 않았습니다.",
            ));
        }

        let updater = app
            .updater()
            .map_err(|e| map_updater_error(&e, "업데이트를 확인할 수 없습니다."))?;
        let maybe_update = updater
            .check()
            .await
            .map_err(|e| map_updater_error(&e, "업데이트를 확인할 수 없습니다."))?;

        match maybe_update {
            Some(update) => {
                let info = UpdateInfo {
                    version: update.version.clone(),
                    current_version: update.current_version.clone(),
                    notes: update.body.clone(),
                };
                *self.pending.lock().unwrap() = Some(update);
                Ok(Some(info))
            }
            None => {
                *self.pending.lock().unwrap() = None;
                Ok(None)
            }
        }
    }

    pub async fn install(&self, window: &WebviewWindow) -> ApiResult<()> {
        let _guard = self.try_acquire()?;
        let update = self
            .pending
            .lock()
            .unwrap()
            .take()
            .ok_or_else(|| {
                ApiErrorPayload::api("설치할 업데이트가 없습니다. 다시 확인해 주세요.")
            })?;

        let mut tracker = ProgressTracker::new();
        let bytes = match update
            .download(
                |chunk, total| {
                    if let Some(progress) = tracker.advance(chunk, total) {
                        let _ = window.emit("widget://update-progress", progress);
                    }
                },
                || {},
            )
            .await
        {
            Ok(bytes) => bytes,
            Err(err) => {
                *self.pending.lock().unwrap() = Some(update);
                return Err(map_updater_error(&err, "업데이트를 다운로드하지 못했습니다."));
            }
        };

        // Flush window geometry/lock state before NSIS exits and relaunches the app.
        crate::win_desktop::flush(window);
        if let Err(err) = update.install(bytes) {
            *self.pending.lock().unwrap() = Some(update);
            return Err(map_updater_error(&err, "업데이트를 설치하지 못했습니다."));
        }
        Ok(())
    }
}

#[derive(Debug, Default)]
pub struct ProgressTracker {
    downloaded: u64,
    last_percent: Option<u8>,
    last_bytes: u64,
}

impl ProgressTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn advance(&mut self, chunk: usize, total: Option<u64>) -> Option<UpdateProgress> {
        self.downloaded = self.downloaded.saturating_add(chunk as u64);

        match total.filter(|&t| t > 0) {
            Some(total_bytes) => {
                let percent = ((self.downloaded as u128 * 100) / total_bytes as u128).min(100) as u8;
                let should_emit = match self.last_percent {
                    None => percent == 0 || percent >= 2,
                    Some(prev) => (percent == 100 && prev < 100) || percent >= prev.saturating_add(2),
                };
                if !should_emit {
                    return None;
                }
                self.last_percent = Some(percent);
                self.last_bytes = self.downloaded;
                Some(UpdateProgress {
                    downloaded: self.downloaded,
                    total,
                    percent: Some(percent),
                })
            }
            None => {
                if self.downloaded.saturating_sub(self.last_bytes) < UNKNOWN_TOTAL_STEP_BYTES {
                    return None;
                }
                self.last_bytes = self.downloaded;
                Some(UpdateProgress {
                    downloaded: self.downloaded,
                    total: None,
                    percent: None,
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pubkey_rejects_empty_or_whitespace() {
        assert!(!is_configured_pubkey(""));
        assert!(!is_configured_pubkey("   \n\t "));
        assert!(is_configured_pubkey("dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWdu"));
    }

    #[test]
    fn progress_throttles_and_clamps() {
        let mut tracker = ProgressTracker::new();
        assert_eq!(
            tracker.advance(0, Some(1000)),
            Some(UpdateProgress {
                downloaded: 0,
                total: Some(1000),
                percent: Some(0),
            })
        );
        assert_eq!(tracker.advance(10, Some(1000)), None);
        assert_eq!(
            tracker.advance(10, Some(1000)),
            Some(UpdateProgress {
                downloaded: 20,
                total: Some(1000),
                percent: Some(2),
            })
        );
        assert_eq!(
            tracker.advance(970, Some(1000)),
            Some(UpdateProgress {
                downloaded: 990,
                total: Some(1000),
                percent: Some(99),
            })
        );
        assert_eq!(
            tracker.advance(10, Some(1000)),
            Some(UpdateProgress {
                downloaded: 1000,
                total: Some(1000),
                percent: Some(100),
            })
        );
        assert_eq!(tracker.advance(500, Some(1000)), None);

        let mut clamped = ProgressTracker::new();
        assert_eq!(
            clamped.advance(1500, Some(1000)),
            Some(UpdateProgress {
                downloaded: 1500,
                total: Some(1000),
                percent: Some(100),
            })
        );

        let mut unknown = ProgressTracker::new();
        assert_eq!(unknown.advance(100_000, None), None);
        assert_eq!(
            unknown.advance(162_144, None),
            Some(UpdateProgress {
                downloaded: 262_144,
                total: None,
                percent: None,
            })
        );
        assert_eq!(unknown.advance(100_000, None), None);

        let mut zero_total = ProgressTracker::new();
        assert_eq!(zero_total.advance(100, Some(0)), None);
        assert_eq!(
            zero_total.advance(262_144, Some(0)),
            Some(UpdateProgress {
                downloaded: 262_244,
                total: None,
                percent: None,
            })
        );
    }

    #[test]
    fn busy_guard_rejects_concurrent_update_ops() {
        let manager = UpdateManager::new();
        let guard = manager.try_acquire().unwrap();
        let err = match manager.try_acquire() {
            Ok(_) => panic!("expected busy error while guard is held"),
            Err(err) => err,
        };
        assert_eq!(err.kind, crate::models::AppErrorKind::ApiError);
        assert_eq!(err.message, "업데이트를 처리하는 중입니다.");

        drop(guard);
        assert!(manager.try_acquire().is_ok());
    }

    #[test]
    fn network_error_message_classification() {
        assert!(is_network_error_message(
            "error sending request for url (https://github.com/...)"
        ));
        assert!(is_network_error_message("dns error: failed to lookup"));
        assert!(is_network_error_message("Could not fetch a valid release JSON"));
        assert!(!is_network_error_message("invalid minisign signature"));
    }
}
