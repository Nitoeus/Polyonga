use polyonga_ai::chat::AiSettings;
use polyonga_core::Lang;
use polyonga_core::paths::{data_dir, write_atomic};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Projects in the menu of recent files.
const MAX_RECENT: usize = 8;

/// Preferences that survive a restart.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: Lang,
    pub dark: bool,
    pub snap: bool,
    /// Grid step in meters.
    pub grid: f32,
    /// Rotation step in degrees.
    pub angle: f32,
    /// Lets `polyonga mcp` control the open editor.
    pub live: bool,
    /// Which AI answers in the chat.
    pub ai: AiSettings,
    pub check_updates: bool,
    /// Shows the settings of the selected objects.
    pub inspector: bool,
    /// Groups of settings that the user closed.
    pub closed: BTreeSet<String>,
    pub skipped_version: String,
    /// Projects that were open last, newest first.
    pub recent: Vec<PathBuf>,
    /// Size of the window when it is not maximized.
    pub window: Option<[f32; 2]>,
    pub maximized: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lang: crate::system::language(),
            dark: true,
            snap: true,
            grid: 0.25,
            angle: 15.0,
            live: true,
            ai: AiSettings::default(),
            check_updates: true,
            inspector: true,
            closed: BTreeSet::new(),
            skipped_version: String::new(),
            recent: Vec::new(),
            window: None,
            maximized: false,
        }
    }
}

fn file() -> PathBuf {
    data_dir().join("settings.json")
}

impl Settings {
    pub fn remember(&mut self, project: &Path) {
        self.recent.retain(|p| p != project);
        self.recent.insert(0, project.to_owned());
        self.recent.truncate(MAX_RECENT);
    }

    /// Repairs values that were changed by hand.
    fn check(mut self) -> Self {
        self.grid = self.grid.clamp(0.01, 10.0);
        self.angle = self.angle.clamp(1.0, 90.0);
        self
    }

    /// Falls back to defaults; the second value explains why.
    pub fn load() -> (Self, Option<String>) {
        let text = match std::fs::read_to_string(file()) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Self::default(), None),
            Err(e) => return (Self::default(), Some(format!("could not read the settings: {e}"))),
        };
        match serde_json::from_str::<Self>(&text) {
            Ok(settings) => (settings.check(), None),
            Err(e) => (Self::default(), Some(format!("could not read the settings: {e}"))),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let text = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        write_atomic(&file(), &text)
    }
}
