//! Whether the chosen AI can be used.

use polyonga_ai::chat::Provider;
use std::time::{Duration, Instant};

/// Files are read again after this time, because the user adds a key in another program.
const RECHECK: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct Access {
    last: Option<(String, Instant, bool)>,
}

impl Access {
    /// Whether the service has its key or needs none.
    pub fn check(&mut self, provider: &Provider) -> bool {
        if let Some((id, time, has_access)) = &self.last
            && *id == provider.id
            && time.elapsed() < RECHECK
        {
            return *has_access;
        }
        let has_access = provider.has_access();
        self.last = Some((provider.id.clone(), Instant::now(), has_access));
        has_access
    }
}
