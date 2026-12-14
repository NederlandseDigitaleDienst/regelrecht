//! Fixed-window counters: how many times something may happen per window.
//!
//! Used by the editor-api for its GitHub fetch budget and by the site-api for
//! the signup form.
//!
//! [`FixedWindow`] is one counter. [`KeyedLimiter`] keeps one per key, such as
//! a client address, for a bounded number of keys.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// At most `max` events per `window`.
#[derive(Clone, Copy, Debug)]
pub struct Limit {
    /// How many events a window holds.
    pub max: u32,
    /// How long a window lasts.
    pub window: Duration,
}

/// One counter that starts over when its window has passed.
#[derive(Default, Debug)]
pub struct FixedWindow {
    window_start: Option<Instant>,
    used: u32,
}

impl FixedWindow {
    /// Count one event at `now`.
    ///
    /// # Errors
    ///
    /// When the window is full: the error holds how long until it starts
    /// over. The refused event is not counted.
    pub fn take(&mut self, now: Instant, limit: Limit) -> Result<(), Duration> {
        let start = match self.window_start {
            Some(start) if now.duration_since(start) < limit.window => start,
            _ => {
                self.used = 0;
                *self.window_start.insert(now)
            }
        };
        if self.used >= limit.max {
            return Err(limit.window.saturating_sub(now.duration_since(start)));
        }
        self.used += 1;
        Ok(())
    }

    fn is_over(&self, now: Instant, limit: Limit) -> bool {
        self.window_start
            .is_none_or(|start| now.duration_since(start) >= limit.window)
    }
}

/// How many keys a [`KeyedLimiter`] holds at most.
const MAX_KEYS: usize = 10_000;

/// A [`FixedWindow`] per key, for at most [`MAX_KEYS`] keys at a time.
///
/// A new key that finds the limiter full first drops the windows that have
/// passed. When none have, it counts in one window shared by every key that
/// did not fit, so a flood of fresh keys cannot grow the memory and gets one
/// limit between them instead of one each.
#[derive(Debug)]
pub struct KeyedLimiter {
    limit: Limit,
    windows: Mutex<Windows>,
}

#[derive(Debug, Default)]
struct Windows {
    by_key: HashMap<String, FixedWindow>,
    /// Counts the keys that found `by_key` full.
    overflow: FixedWindow,
}

impl KeyedLimiter {
    /// A limiter that allows `limit` per key.
    pub fn new(limit: Limit) -> Self {
        Self {
            limit,
            windows: Mutex::new(Windows::default()),
        }
    }

    /// Count one event for `key` at `now`.
    ///
    /// # Errors
    ///
    /// When the window of `key` is full; see [`FixedWindow::take`]. For a key
    /// that did not fit, when the shared window is full.
    pub fn take(&self, key: &str, now: Instant) -> Result<(), Duration> {
        // A poisoned lock only means another thread panicked mid-count; the
        // counters themselves are still usable.
        let mut windows = self
            .windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(window) = windows.by_key.get_mut(key) {
            return window.take(now, self.limit);
        }
        if windows.by_key.len() >= MAX_KEYS {
            let limit = self.limit;
            windows
                .by_key
                .retain(|_, window| !window.is_over(now, limit));
        }
        if windows.by_key.len() >= MAX_KEYS {
            return windows.overflow.take(now, self.limit);
        }
        windows
            .by_key
            .entry(key.to_string())
            .or_default()
            .take(now, self.limit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO_PER_MINUTE: Limit = Limit {
        max: 2,
        window: Duration::from_secs(60),
    };

    #[test]
    fn a_window_runs_out_says_how_long_to_wait_and_refills() {
        let start = Instant::now();
        let mut window = FixedWindow::default();
        assert_eq!(window.take(start, TWO_PER_MINUTE), Ok(()));
        assert_eq!(window.take(start, TWO_PER_MINUTE), Ok(()));
        assert_eq!(
            window.take(start + Duration::from_secs(15), TWO_PER_MINUTE),
            Err(Duration::from_secs(45))
        );
        assert_eq!(
            window.take(start + Duration::from_secs(60), TWO_PER_MINUTE),
            Ok(())
        );
    }

    #[test]
    fn each_key_counts_on_its_own() {
        let now = Instant::now();
        let limiter = KeyedLimiter::new(Limit {
            max: 1,
            window: Duration::from_secs(60),
        });
        assert!(limiter.take("192.0.2.1", now).is_ok());
        assert!(limiter.take("192.0.2.2", now).is_ok());
        assert!(limiter.take("192.0.2.1", now).is_err());
    }

    fn key_count(limiter: &KeyedLimiter) -> usize {
        limiter
            .windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .by_key
            .len()
    }

    #[test]
    fn expired_keys_are_dropped_once_the_limiter_is_full() {
        let start = Instant::now();
        let limiter = KeyedLimiter::new(TWO_PER_MINUTE);
        for i in 0..MAX_KEYS {
            assert!(limiter.take(&i.to_string(), start).is_ok());
        }
        let later = start + Duration::from_secs(61);
        assert!(limiter.take("new", later).is_ok());
        assert_eq!(key_count(&limiter), 1);
    }

    #[test]
    fn keys_that_do_not_fit_share_one_window_and_add_no_memory() {
        let now = Instant::now();
        let limiter = KeyedLimiter::new(TWO_PER_MINUTE);
        for i in 0..MAX_KEYS {
            assert!(limiter.take(&i.to_string(), now).is_ok());
        }
        assert!(limiter.take("extra-1", now).is_ok());
        assert!(limiter.take("extra-2", now).is_ok());
        assert_eq!(
            limiter.take("extra-3", now),
            Err(Duration::from_secs(60)),
            "the third key that did not fit shares the first two's window"
        );
        assert_eq!(key_count(&limiter), MAX_KEYS);
        // A key that got its own window keeps it.
        assert!(limiter.take("0", now).is_ok());
        assert!(limiter.take("0", now).is_err());
    }
}
