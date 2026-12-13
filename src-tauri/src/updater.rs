use crate::models::UpdateProgress;

const UNKNOWN_TOTAL_STEP_BYTES: u64 = 256 * 1024;

pub fn is_configured_pubkey(pubkey: &str) -> bool {
    !pubkey.trim().is_empty()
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
                    total,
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
    }
}
