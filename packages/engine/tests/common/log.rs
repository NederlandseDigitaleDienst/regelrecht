//! What the engine logs while a test runs, for the test to read: a finding
//! that is reported and does not refuse leaves the engine only as a warning
//! in the log.

#![allow(clippy::unwrap_used)]

use std::io;
use std::sync::{Arc, Mutex};

use tracing_subscriber::fmt::MakeWriter;

/// What the engine logs, for a test to read.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl io::Write for Log {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Log {
    type Writer = Log;

    fn make_writer(&'a self) -> Log {
        self.clone()
    }
}

/// What `run` gives, with what the engine logged while it ran.
pub fn logged<T>(run: impl FnOnce() -> T) -> (T, String) {
    let log = Log::default();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(log.clone())
        .with_ansi(false)
        .finish();
    let result = tracing::subscriber::with_default(subscriber, || {
        // Another test thread may have reached the warning first, without a
        // subscriber, and left its callsite cached as of no interest.
        tracing::callsite::rebuild_interest_cache();
        run()
    });
    let text = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    (result, text)
}
