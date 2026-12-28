//! Limiter behaviour per ADR #6401. Time is synthetic: no test sleeps.

use super::*;

const WINDOW_SECS: u64 = 3600;
const REACHED: &str = "rate limit reached";
const EVICTED: &str = "evicted the least-used window";

fn agent(id: &str) -> CallerId {
    CallerId::Agent(id.to_string())
}

fn secs(s: u64) -> Duration {
    Duration::from_secs(s)
}

/// Admit `n` calls at `now`.
fn admit(rl: &RateLimiter, id: &str, class: RateClass, n: usize, now: Instant) {
    for i in 0..n {
        rl.check_rate_at(&agent(id), class, now)
            .unwrap_or_else(|e| panic!("{id} call {i}: {e}"));
    }
}

/// Admit one call from each of `n` new callers at `now`.
fn admit_new(rl: &RateLimiter, prefix: &str, class: RateClass, n: usize, now: Instant) {
    for i in 0..n {
        admit(rl, &format!("{prefix}-{i}"), class, 1, now);
    }
}

fn tracked(rl: &RateLimiter, class: RateClass) -> usize {
    let windows = rl.windows.lock().expect("lock");
    windows.keys().filter(|key| key.0 == class).count()
}

fn is_tracked(rl: &RateLimiter, id: &str, class: RateClass) -> bool {
    let windows = rl.windows.lock().expect("lock");
    windows.contains_key(&(class, agent(id)))
}

fn count_warns(lines: &[&str], message: &str) -> usize {
    lines
        .iter()
        .filter(|l| l.contains("WARN") && l.contains(message))
        .count()
}

/// Assert how many WARN lines contain `message`, for `logs_assert`.
fn expect_warns(message: &'static str, want: usize) -> impl Fn(&[&str]) -> Result<(), String> {
    move |lines| match count_warns(lines, message) {
        got if got == want => Ok(()),
        got => Err(format!(
            "{got} warns for {message:?}, want {want}: {lines:?}"
        )),
    }
}

// -- Separate windows per class (GH #1196) --

#[test]
fn test_check_rate_exhausted_searches_leave_full_write_budget() {
    let rl = RateLimiter::new(300, 60, WINDOW_SECS);
    let now = Instant::now();
    admit(&rl, "a", RateClass::Search, 300, now);
    assert!(
        rl.check_rate_at(&agent("a"), RateClass::Search, now)
            .is_err()
    );
    admit(&rl, "a", RateClass::Write, 60, now);
    assert!(
        rl.check_rate_at(&agent("a"), RateClass::Write, now)
            .is_err()
    );
}

#[test]
fn test_check_rate_exhausted_writes_leave_full_search_budget() {
    let rl = RateLimiter::new(5, 20, WINDOW_SECS);
    let now = Instant::now();
    admit(&rl, "a", RateClass::Write, 20, now);
    assert!(
        rl.check_rate_at(&agent("a"), RateClass::Write, now)
            .is_err()
    );
    admit(&rl, "a", RateClass::Search, 5, now);
    assert!(
        rl.check_rate_at(&agent("a"), RateClass::Search, now)
            .is_err()
    );
}

#[test]
fn test_check_rate_interleaved_classes_reject_at_own_limit() {
    let rl = RateLimiter::new(5, 3, WINDOW_SECS);
    let now = Instant::now();
    let mut admitted = [0, 0];
    for _ in 0..8 {
        for (i, (class, own_limit)) in [(RateClass::Search, 5), (RateClass::Write, 3)]
            .into_iter()
            .enumerate()
        {
            match rl.check_rate_at(&agent("a"), class, now) {
                Ok(()) => admitted[i] += 1,
                Err(ServiceError::RateLimited { limit, .. }) => assert_eq!(limit, own_limit),
                Err(e) => panic!("{e}"),
            }
        }
    }
    assert_eq!(admitted, [5, 3]);
}

#[test]
fn test_check_rate_retry_after_counts_from_oldest_call_in_class() {
    let rl = RateLimiter::new(5, 2, WINDOW_SECS);
    let t0 = Instant::now();
    admit(&rl, "a", RateClass::Search, 1, t0);
    admit(&rl, "a", RateClass::Write, 2, t0 + secs(100));
    assert!(matches!(
        rl.check_rate_at(&agent("a"), RateClass::Write, t0 + secs(200)),
        Err(ServiceError::RateLimited {
            retry_after_secs: 3500,
            ..
        })
    ));
    // Admitted again once the window has passed.
    admit(&rl, "a", RateClass::Write, 1, t0 + secs(100 + WINDOW_SECS));
}

// -- Limit 0 (GH #1188) --

#[tracing_test::traced_test]
#[test]
fn test_check_rate_limit_zero_refuses_without_window() {
    let rl = RateLimiter::new(5, 0, WINDOW_SECS);
    let now = Instant::now();
    for _ in 0..3 {
        assert!(matches!(
            rl.check_rate_at(&agent("a"), RateClass::Write, now),
            Err(ServiceError::RateLimited {
                limit: 0,
                window_secs: WINDOW_SECS,
                retry_after_secs: WINDOW_SECS,
            })
        ));
    }
    assert_eq!(tracked(&rl, RateClass::Write), 0);
    admit(&rl, "a", RateClass::Search, 5, now);
    logs_assert(expect_warns("rate limit is 0", 1));
    logs_assert(expect_warns(REACHED, 0));
}

// -- Rejection log line --

#[tracing_test::traced_test]
#[test]
fn test_check_rate_logs_first_rejection_after_admitted_call() {
    let rl = RateLimiter::new(5, 1, WINDOW_SECS);
    let t0 = Instant::now();
    admit(&rl, "a", RateClass::Write, 1, t0);
    logs_assert(expect_warns(REACHED, 0));
    for _ in 0..5 {
        assert!(rl.check_rate_at(&agent("a"), RateClass::Write, t0).is_err());
    }
    logs_assert(expect_warns(REACHED, 1));

    // An admitted call re-arms the line.
    let t1 = t0 + secs(WINDOW_SECS);
    admit(&rl, "a", RateClass::Write, 1, t1);
    for _ in 0..5 {
        assert!(rl.check_rate_at(&agent("a"), RateClass::Write, t1).is_err());
    }
    logs_assert(expect_warns(REACHED, 2));
}

#[tracing_test::traced_test]
#[test]
fn test_check_rate_log_escapes_and_truncates_agent_id() {
    let rl = RateLimiter::new(5, 1, WINDOW_SECS);
    let now = Instant::now();
    let id = format!("x\nFORGED{}", "\u{1F600}".repeat(200));
    admit(&rl, &id, RateClass::Write, 1, now);
    assert!(
        rl.check_rate_at(&agent(&id), RateClass::Write, now)
            .is_err()
    );

    // 64 characters: "x", the newline, "FORGED" and 56 emoji.
    let logged = format!("caller=\"x\\nFORGED{}\"", "\u{1F600}".repeat(56));
    assert!(logs_contain(&logged));
    logs_assert(
        |lines| match lines.iter().any(|l| l.starts_with("FORGED")) {
            true => Err("agent_id forged a log line".to_string()),
            false => Ok(()),
        },
    );
}

#[tracing_test::traced_test]
#[test]
fn test_check_rate_log_omits_bearer_value() {
    let rl = RateLimiter::new(1, 1, WINDOW_SECS);
    let now = Instant::now();
    let caller = CallerId::HttpBearer("bearer-value".to_string());
    assert!(rl.check_rate_at(&caller, RateClass::Write, now).is_ok());
    assert!(rl.check_rate_at(&caller, RateClass::Write, now).is_err());
    assert!(logs_contain("caller=HttpBearer"));
    assert!(!logs_contain("bearer-value"));
}

// -- Bound (ADR #6401) --

#[test]
fn test_bound_new_callers_admitted_at_cap() {
    let rl = RateLimiter::new(300, 60, WINDOW_SECS);
    admit_new(&rl, "n", RateClass::Write, 1500, Instant::now());
    assert_eq!(tracked(&rl, RateClass::Write), MAX_WINDOWS_PER_CLASS);
}

#[test]
fn test_bound_search_callers_never_evict_write_window() {
    let rl = RateLimiter::new(300, 60, WINDOW_SECS);
    let t0 = Instant::now();
    admit(&rl, "writer", RateClass::Write, 1, t0);
    admit_new(&rl, "n", RateClass::Search, 1500, t0 + secs(1));
    assert!(is_tracked(&rl, "writer", RateClass::Write));
    assert_eq!(tracked(&rl, RateClass::Search), MAX_WINDOWS_PER_CLASS);
}

#[test]
fn test_bound_exhausted_caller_stays_limited_under_new_callers() {
    let rl = RateLimiter::new(300, 60, WINDOW_SECS);
    let t0 = Instant::now();
    admit(&rl, "busy", RateClass::Write, 60, t0);
    admit_new(&rl, "n", RateClass::Write, 5000, t0 + secs(1));
    assert!(
        rl.check_rate_at(&agent("busy"), RateClass::Write, t0 + secs(2))
            .is_err()
    );
}

#[test]
fn test_bound_evicts_fewest_calls_before_oldest() {
    let rl = RateLimiter::new(300, 60, WINDOW_SECS);
    let t0 = Instant::now();
    admit(&rl, "old-but-used", RateClass::Write, 2, t0);
    admit_new(&rl, "used", RateClass::Write, 998, t0 + secs(1));
    admit_new(&rl, "used", RateClass::Write, 998, t0 + secs(1));
    admit(&rl, "recent-but-light", RateClass::Write, 1, t0 + secs(2));
    admit(&rl, "new", RateClass::Write, 1, t0 + secs(3));
    assert!(is_tracked(&rl, "old-but-used", RateClass::Write));
    assert!(!is_tracked(&rl, "recent-but-light", RateClass::Write));
    assert!(is_tracked(&rl, "new", RateClass::Write));
}

#[test]
fn test_bound_tie_evicts_oldest_latest_call() {
    let rl = RateLimiter::new(300, 60, WINDOW_SECS);
    let t0 = Instant::now();
    // "refreshed" has the oldest first call; "stale" has the oldest latest call.
    admit(&rl, "refreshed", RateClass::Write, 1, t0);
    admit(&rl, "stale", RateClass::Write, 2, t0 + secs(1));
    admit_new(&rl, "n", RateClass::Write, 998, t0 + secs(2));
    admit_new(&rl, "n", RateClass::Write, 998, t0 + secs(2));
    admit(&rl, "refreshed", RateClass::Write, 1, t0 + secs(3));
    admit(&rl, "new", RateClass::Write, 1, t0 + secs(4));
    assert!(is_tracked(&rl, "refreshed", RateClass::Write));
    assert!(!is_tracked(&rl, "stale", RateClass::Write));
}

#[tracing_test::traced_test]
#[test]
fn test_bound_new_caller_drops_expired_windows_in_both_classes() {
    let rl = RateLimiter::new(300, 60, WINDOW_SECS);
    let t0 = Instant::now();
    admit_new(&rl, "s", RateClass::Search, 1000, t0);
    admit_new(&rl, "w", RateClass::Write, 1000, t0);
    admit(&rl, "live", RateClass::Search, 1, t0 + secs(1));
    logs_assert(expect_warns(EVICTED, 1));

    admit(&rl, "new", RateClass::Write, 1, t0 + secs(WINDOW_SECS));
    assert_eq!(tracked(&rl, RateClass::Write), 1);
    assert_eq!(tracked(&rl, RateClass::Search), 1);
    assert!(is_tracked(&rl, "live", RateClass::Search));
    // Expired windows are dropped, not evicted.
    logs_assert(expect_warns(EVICTED, 1));
}

#[test]
fn test_bound_only_admitted_limited_callers_create_windows() {
    let rl = RateLimiter::new(0, 1, WINDOW_SECS);
    let now = Instant::now();
    for i in 0..100 {
        let id = format!("n-{i}");
        assert!(
            rl.check_rate_at(&agent(&id), RateClass::Search, now)
                .is_err()
        );
        let uds = CallerId::UdsSession(id);
        assert!(rl.check_rate_at(&uds, RateClass::Write, now).is_ok());
    }
    admit(&rl, "a", RateClass::Write, 1, now);
    assert!(
        rl.check_rate_at(&agent("a"), RateClass::Write, now)
            .is_err()
    );
    assert_eq!(rl.windows.lock().expect("lock").len(), 1);
}

#[test]
fn test_bound_long_ids_keyed_by_digest() {
    let rl = RateLimiter::new(300, 1, WINDOW_SECS);
    let now = Instant::now();
    let at_limit = "x".repeat(MAX_KEY_ID_BYTES);
    let long_a = format!("{}a", "x".repeat(100_000));
    let long_b = format!("{}b", "x".repeat(100_000));
    for id in [&at_limit, &long_a, &long_b] {
        // Each id has its own budget, even with a shared prefix.
        admit(&rl, id, RateClass::Write, 1, now);
        assert!(rl.check_rate_at(&agent(id), RateClass::Write, now).is_err());
    }
    assert!(is_tracked(&rl, &at_limit, RateClass::Write));
    let digest = format!("sha256:{:x}", Sha256::digest(long_a.as_bytes()));
    assert!(is_tracked(&rl, &digest, RateClass::Write));
    assert!(!is_tracked(&rl, &long_a, RateClass::Write));
    assert_eq!(tracked(&rl, RateClass::Write), 3);
}

#[tracing_test::traced_test]
#[test]
fn test_bound_eviction_warns_once_per_class_per_window() {
    let rl = RateLimiter::new(300, 60, WINDOW_SECS);
    let t0 = Instant::now();
    admit_new(&rl, "a", RateClass::Write, 1000, t0);
    logs_assert(expect_warns(EVICTED, 0));
    admit_new(&rl, "b", RateClass::Write, 50, t0);
    logs_assert(expect_warns(EVICTED, 1));
    admit_new(&rl, "a", RateClass::Search, 1050, t0);
    logs_assert(expect_warns(EVICTED, 2));

    // Still inside the write class's logging window, then past it.
    admit_new(&rl, "c", RateClass::Write, 1000, t0 + secs(WINDOW_SECS - 1));
    logs_assert(expect_warns(EVICTED, 2));
    admit_new(&rl, "d", RateClass::Write, 50, t0 + secs(WINDOW_SECS));
    logs_assert(expect_warns(EVICTED, 3));
}
