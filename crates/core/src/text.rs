use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    En,
    Tr,
}

/// A name stored in both supported languages.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LocalText {
    pub en: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tr: String,
}

impl LocalText {
    pub fn same(text: impl Into<String>) -> Self {
        Self { en: text.into(), tr: String::new() }
    }

    pub fn get(&self, lang: Lang) -> &str {
        match lang {
            Lang::Tr if !self.tr.is_empty() => &self.tr,
            _ => &self.en,
        }
    }
}
