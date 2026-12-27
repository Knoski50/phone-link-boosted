//! The transport boundary carries application frames only after authentication.
use mobsync_protocol::{Frame, Route};
use std::{io, time::Duration};

pub trait AuthenticatedTransport {
    fn route(&self) -> Route;
    fn send(&mut self, frame: &Frame) -> io::Result<()>;
    fn receive(&mut self, timeout: Duration) -> io::Result<Option<Frame>>;
    fn disconnect(&mut self);
}

pub fn preferred_routes(internet: bool, relay: bool) -> impl Iterator<Item = Route> {
    [
        Some(Route::Lan),
        internet.then_some(Route::InternetP2p),
        (internet && relay).then_some(Route::Relay),
    ]
    .into_iter()
    .flatten()
}

pub fn reconnect_delay(attempt: u32, jitter_ms: u64) -> Duration {
    Duration::from_millis((1_000_u64 << attempt.min(8)).min(120_000) + jitter_ms.min(1_000))
}
