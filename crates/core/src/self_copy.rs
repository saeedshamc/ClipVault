//! Self-copy loop prevention when ClipVault writes back to the clipboard.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::hash::content_hash;
use crate::model::FormatPayload;

/// Remembers recent outbound clipboard hashes for a short window.
#[derive(Debug)]
pub struct SelfCopyGuard {
    window: Duration,
    recent: Mutex<VecDeque<(String, Instant)>>,
}

impl Default for SelfCopyGuard {
    fn default() -> Self {
        Self::new(Duration::from_millis(750))
    }
}

impl SelfCopyGuard {
    pub fn new(window: Duration) -> Self {
        Self {
            window,
            recent: Mutex::new(VecDeque::new()),
        }
    }

    /// Record that we are about to write these formats to the system clipboard.
    pub fn remember(&self, formats: &[FormatPayload]) {
        let hash = content_hash(formats);
        if let Ok(mut q) = self.recent.lock() {
            q.push_back((hash, Instant::now()));
            while q.len() > 32 {
                q.pop_front();
            }
        }
    }

    /// Return true if an inbound event matches a recent self-write.
    pub fn should_ignore(&self, formats: &[FormatPayload]) -> bool {
        let hash = content_hash(formats);
        let Ok(mut q) = self.recent.lock() else {
            return false;
        };
        let now = Instant::now();
        while let Some((_, at)) = q.front() {
            if now.duration_since(*at) > self.window {
                q.pop_front();
            } else {
                break;
            }
        }
        q.iter().any(|(h, _)| h == &hash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::FormatPayload;

    #[test]
    fn ignores_recent_self_hash() {
        let guard = SelfCopyGuard::new(Duration::from_secs(1));
        let formats = vec![FormatPayload::text_plain("paste-me")];
        guard.remember(&formats);
        assert!(guard.should_ignore(&formats));
        assert!(!guard.should_ignore(&[FormatPayload::text_plain("other")]));
    }

    #[test]
    fn expires_after_window() {
        let guard = SelfCopyGuard::new(Duration::from_millis(20));
        let formats = vec![FormatPayload::text_plain("temp")];
        guard.remember(&formats);
        std::thread::sleep(Duration::from_millis(40));
        assert!(!guard.should_ignore(&formats));
    }
}
