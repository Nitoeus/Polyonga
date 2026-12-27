//! AI access to the editor. All tools change the project through the same session as the
//! user interface, so every AI edit can be inspected, changed and undone by hand.

pub mod chat;
pub mod connect;
pub mod live;
pub mod mcp;
pub mod tools;

pub use tools::{ToolOutput, Toolbox};

use polyonga_core::Session;
use std::sync::{Arc, Mutex, MutexGuard};

/// The open project, shared between the editor and the AI threads.
#[derive(Clone, Default)]
pub struct SharedSession(Arc<Mutex<Session>>);

impl SharedSession {
    /// A panic while editing cannot leave a half-changed document behind, because edits
    /// replace the document in one step. The lock therefore stays usable.
    pub fn lock(&self) -> MutexGuard<'_, Session> {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
