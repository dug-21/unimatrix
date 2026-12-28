//! Sliding-window rate limiter behind `SecurityGateway` (S2, ADR #6401).

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use crate::services::{CallerId, ServiceError};

/// Most windows tracked per `RateClass`.
const MAX_WINDOWS_PER_CLASS: usize = 1000;
/// Longer caller ids are keyed by their SHA-256 digest, so a key has a maximum size.
const MAX_KEY_ID_BYTES: usize = 256;
/// Characters of an `agent_id` that reach a log line.
const MAX_LOGGED_ID_CHARS: usize = 64;

/// Operation class. Selects both the window and its limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum RateClass {
    /// `context_search` and `context_briefing`.
    Search,
    /// `context_store`, `context_correct`, `context_tag` and `context_edge`.
    Write,
}

/// Admitted calls of one caller in one class.
#[derive(Debug, Default)]
struct SlidingWindow {
    /// Oldest first.
    timestamps: VecDeque<Instant>,
    /// The latest call was rejected. Only the first rejection after an admitted call is
    /// logged.
    limited: bool,
}

impl SlidingWindow {
    fn prune(&mut self, now: Instant, length: Duration) {
        while let Some(front) = self.timestamps.front() {
            if now.duration_since(*front) < length {
                break;
            }
            self.timestamps.pop_front();
        }
    }
}

type WindowKey = (RateClass, CallerId);

/// In-memory limiter with one window per `(RateClass, CallerId)`.
///
/// Holds at most `MAX_WINDOWS_PER_CLASS` windows per class: a new caller is always
/// admitted, evicting the least-used window of its class if necessary. No background
/// timer; state resets on server restart.
#[derive(Debug)]
pub(super) struct RateLimiter {
    windows: Mutex<HashMap<WindowKey, SlidingWindow>>,
    /// When each class last logged an eviction. Never locked together with `windows`.
    eviction_logged: Mutex<HashMap<RateClass, Instant>>,
    search_limit: u32,
    write_limit: u32,
    window_secs: u64,
}

impl RateLimiter {
    pub(super) fn new(search_limit: u32, write_limit: u32, window_secs: u64) -> Self {
        for (class, limit) in [
            (RateClass::Search, search_limit),
            (RateClass::Write, write_limit),
        ] {
            if limit == 0 {
                tracing::warn!(
                    ?class,
                    "rate limit is 0: every rate-limited call in this class is refused"
                );
            }
        }
        RateLimiter {
            windows: Mutex::new(HashMap::new()),
            eviction_logged: Mutex::new(HashMap::new()),
            search_limit,
            write_limit,
            window_secs,
        }
    }

    /// Check a call against its class limit, recording it if admitted.
    pub(super) fn check_rate(
        &self,
        caller: &CallerId,
        class: RateClass,
    ) -> Result<(), ServiceError> {
        self.check_rate_at(caller, class, Instant::now())
    }

    /// `check_rate` at an explicit time.
    fn check_rate_at(
        &self,
        caller: &CallerId,
        class: RateClass,
        now: Instant,
    ) -> Result<(), ServiceError> {
        // C-07 (vnc-005): only UdsSession is exempt; no other variant may inherit this.
        if matches!(caller, CallerId::UdsSession(_)) {
            return Ok(());
        }

        let limit = match class {
            RateClass::Search => self.search_limit,
            RateClass::Write => self.write_limit,
        };
        let rejected = |retry_after_secs| ServiceError::RateLimited {
            limit,
            window_secs: self.window_secs,
            retry_after_secs,
        };
        if limit == 0 {
            return Err(rejected(self.window_secs));
        }

        let length = Duration::from_secs(self.window_secs);
        let key = (class, bounded_id(caller));
        let mut windows = self.windows.lock().unwrap_or_else(|e| e.into_inner());

        if let Some(window) = windows.get_mut(&key) {
            window.prune(now, length);
            if window.timestamps.len() as u32 >= limit {
                let retry_after_secs = window
                    .timestamps
                    .front()
                    .map_or(length, |oldest| {
                        length.saturating_sub(now.duration_since(*oldest))
                    })
                    .as_secs();
                let first_rejection = !std::mem::replace(&mut window.limited, true);
                drop(windows);
                if first_rejection {
                    tracing::warn!(
                        ?class,
                        caller = %loggable(caller),
                        limit,
                        window_secs = self.window_secs,
                        retry_after_secs,
                        "rate limit reached"
                    );
                }
                return Err(rejected(retry_after_secs));
            }
            window.timestamps.push_back(now);
            window.limited = false;
            return Ok(());
        }

        let evicted = make_room(&mut windows, class, now, length);
        windows.entry(key).or_default().timestamps.push_back(now);
        drop(windows);
        if evicted {
            self.log_eviction(class, now, length);
        }
        Ok(())
    }

    /// Warn that a live window was evicted, at most once per class per window length.
    fn log_eviction(&self, class: RateClass, now: Instant, length: Duration) {
        let due = {
            let mut logged = self
                .eviction_logged
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let due = logged
                .get(&class)
                .is_none_or(|last| now.duration_since(*last) >= length);
            if due {
                logged.insert(class, now);
            }
            due
        };
        if due {
            tracing::warn!(
                ?class,
                max_windows = MAX_WINDOWS_PER_CLASS,
                "rate limiter full: evicted the least-used window"
            );
        }
    }
}

/// Drop expired windows in both classes, then evict one window of `class` if it is still
/// at the cap: fewest live calls first, then oldest latest call. Returns whether a live
/// window was evicted.
fn make_room(
    windows: &mut HashMap<WindowKey, SlidingWindow>,
    class: RateClass,
    now: Instant,
    length: Duration,
) -> bool {
    let mut in_class = 0;
    windows.retain(|key, window| {
        window.prune(now, length);
        let live = !window.timestamps.is_empty();
        in_class += usize::from(live && key.0 == class);
        live
    });
    if in_class < MAX_WINDOWS_PER_CLASS {
        return false;
    }
    let victim = windows
        .iter()
        .filter(|(key, _)| key.0 == class)
        .min_by_key(|(_, window)| (window.timestamps.len(), window.timestamps.back()))
        .map(|(key, _)| key.clone());
    victim.is_some_and(|key| windows.remove(&key).is_some())
}

/// `caller` with an over-long id replaced by its SHA-256 digest.
fn bounded_id(caller: &CallerId) -> CallerId {
    let bound = |id: &str| {
        if id.len() > MAX_KEY_ID_BYTES {
            format!("sha256:{:x}", Sha256::digest(id.as_bytes()))
        } else {
            id.to_string()
        }
    };
    match caller {
        CallerId::Agent(id) => CallerId::Agent(bound(id)),
        CallerId::UdsSession(id) => CallerId::UdsSession(bound(id)),
        CallerId::HttpBearer(id) => CallerId::HttpBearer(bound(id)),
    }
}

/// Caller text for a log line: truncated and escaped, without any bearer value.
fn loggable(caller: &CallerId) -> String {
    match caller {
        CallerId::Agent(id) | CallerId::UdsSession(id) => {
            let head: String = id.chars().take(MAX_LOGGED_ID_CHARS).collect();
            format!("{head:?}")
        }
        CallerId::HttpBearer(_) => "HttpBearer".to_string(),
    }
}

/// Configuration for rate limiter thresholds.
///
/// Production defaults: 300 searches, 60 writes, 3600s window.
#[derive(Debug, Clone)]
pub(crate) struct RateLimitConfig {
    pub search_limit: u32,
    pub write_limit: u32,
    pub window_secs: u64,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        // UNIMATRIX_WRITE_RATE_LIMIT overrides write_limit for integration
        // testing (e.g. volume suite needs >60 stores per session).
        let write_limit = std::env::var("UNIMATRIX_WRITE_RATE_LIMIT")
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(60);
        RateLimitConfig {
            search_limit: 300,
            write_limit,
            window_secs: 3600,
        }
    }
}

#[cfg(test)]
#[path = "rate_limiter_tests.rs"]
mod rate_limiter_tests;
