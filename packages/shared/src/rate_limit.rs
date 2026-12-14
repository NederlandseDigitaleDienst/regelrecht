//! Fixed-window counters: how many times something may happen per window.
//!
//! Used by the editor-api for its GitHub fetch budget and by the site-api for
//! the signup form.
//!
//! [`FixedWindow`] is one counter. [`KeyedLimiter`] keeps one per key, such as
//! a client address, and forgets the windows that have passed.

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

/// How many keys a [`KeyedLimiter`] holds before it drops the expired ones.
const PRUNE_AT: usize = 10_000;

/// A [`FixedWindow`] per key. Memory stays bounded by the number of keys seen
/// within one window: past [`PRUNE_AT`] keys the expired windows are dropped.
#[derive(Debug)]
pub struct KeyedLimiter {
    limit: Limit,
    windows: Mutex<HashMap<String, FixedWindow>>,
}

impl KeyedLimiter {
    /// A limiter that allows `limit` per key.
    pub fn new(limit: Limit) -> Self {
        Self {
            limit,
            windows: Mutex::new(HashMap::new()),
        }
    }

    /// Count one event for `key` at `now`.
    ///
    /// # Errors
    ///
    /// When the window of `key` is full; see [`FixedWindow::take`].
    pub fn take(&self, key: &str, now: Instant) -> Result<(), Duration> {
        // A poisoned lock only means another thread panicked mid-count; the
        // counters themselves are still usable.
        let mut windows = self
            .windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if windows.len() >= PRUNE_AT {
            windows.retain(|_, window| !window.is_over(now, self.limit));
        }
        windows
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

    #[test]
    fn expired_keys_are_dropped_once_the_map_is_full() {
        let start = Instant::now();
        let limiter = KeyedLimiter::new(TWO_PER_MINUTE);
        for i in 0..PRUNE_AT {
            assert!(limiter.take(&i.to_string(), start).is_ok());
        }
        let later = start + Duration::from_secs(61);
        assert!(limiter.take("nieuw", later).is_ok());
        let len = limiter
            .windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .len();
        assert_eq!(len, 1);
    }
}
