use polyonga_core::Lang;
use std::collections::HashMap;
use std::sync::LazyLock;

type Table = HashMap<String, String>;

fn parse(text: &str) -> Table {
    serde_json::from_str(text).expect("built-in translations are valid")
}

static EN: LazyLock<Table> = LazyLock::new(|| parse(include_str!("../../../assets/i18n/en.json")));
static TR: LazyLock<Table> = LazyLock::new(|| parse(include_str!("../../../assets/i18n/tr.json")));
/// Turkish texts for the most common errors, which the core reports in English.
static TR_ERRORS: LazyLock<Table> = LazyLock::new(|| parse(include_str!("../../../assets/i18n/tr_errors.json")));

/// Looks up interface texts. Cheap to copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct I18n(pub Lang);

impl I18n {
    pub fn t(self, key: &str) -> &'static str {
        let table = if self.0 == Lang::Tr { &*TR } else { &*EN };
        table.get(key).or_else(|| EN.get(key)).map_or_else(
            || {
                polyonga_core::log::write(format!("missing text: {key}"));
                "?"
            },
            String::as_str,
        )
    }

    /// Text that only some things have.
    pub fn find(self, key: &str) -> Option<&'static str> {
        let table = if self.0 == Lang::Tr { &*TR } else { &*EN };
        table.get(key).map(String::as_str)
    }

    /// One sentence about what the thing with this key does.
    pub fn tip(self, key: &str) -> Option<&'static str> {
        self.find(&format!("tip.{key}"))
    }

    /// Text for `prefix.name`.
    pub fn sub(self, prefix: &str, name: &str) -> &'static str {
        self.t(&format!("{prefix}.{name}"))
    }

    /// Large number with a sign between the thousands.
    pub fn number(self, n: usize) -> String {
        let sign = if self.0 == Lang::Tr { '.' } else { ',' };
        let digits = n.to_string();
        let mut out = String::new();
        for (i, digit) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                out.push(sign);
            }
            out.push(digit);
        }
        out
    }

    pub fn has(key: &str) -> bool {
        EN.contains_key(key) && TR.contains_key(key)
    }

    pub fn error(self, message: &str) -> String {
        let translate = || {
            let whole = TR_ERRORS.get(message).cloned();
            // Details behind a colon come from the system and stay as they are.
            whole.or_else(|| {
                let (start, details) = message.split_once(": ")?;
                Some(format!("{}: {details}", TR_ERRORS.get(start)?))
            })
        };
        let translated = if self.0 == Lang::Tr { translate() } else { None };
        translated.unwrap_or_else(|| {
            // Starts like a sentence when shown on its own.
            let mut chars = message.chars();
            chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
        })
    }

    /// Keys that exist in only one language.
    pub fn untranslated() -> Vec<&'static str> {
        let one_way =
            |a: &'static Table, b: &'static Table| a.keys().filter(|k| !b.contains_key(*k)).map(String::as_str);
        one_way(&EN, &TR).chain(one_way(&TR, &EN)).collect()
    }
}
