//! English and Brazilian Portuguese.
//!
//! Strings live next to the code that shows them: `tr!("Cancel", "Cancelar")`
//! picks one of the two at runtime. Both arms can be `format!(...)` too.

use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

/// The language setting.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    /// Follow the system.
    #[default]
    Auto,
    Pt,
    En,
}

static PORTUGUESE: AtomicBool = AtomicBool::new(false);

/// Whether the UI is currently in Portuguese.
pub fn is_pt() -> bool {
    PORTUGUESE.load(Ordering::Relaxed)
}

pub fn set(language: Language) {
    let pt = match language {
        Language::Pt => true,
        Language::En => false,
        Language::Auto => system_prefers_portuguese(),
    };
    PORTUGUESE.store(pt, Ordering::Relaxed);
}

/// Portuguese if it appears anywhere in the system's preferred languages:
/// with only two languages, someone who listed Portuguese at all reads it.
/// (e.g. macOS set to `en-BR, pt-BR`.)
pub fn system_prefers_portuguese() -> bool {
    sys_locale::get_locales().any(|l| is_portuguese(&l))
}

fn is_portuguese(locale: &str) -> bool {
    let lang = locale.split(['-', '_', '.']).next().unwrap_or("");
    lang.eq_ignore_ascii_case("pt")
}

/// `tr!(english, portuguese)`: the string for the current language.
#[macro_export]
macro_rules! tr {
    ($en:expr, $pt:expr $(,)?) => {
        if $crate::i18n::is_pt() {
            $pt
        } else {
            $en
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_portuguese_locales() {
        for l in ["pt", "pt-BR", "pt_BR.UTF-8", "PT-pt"] {
            assert!(is_portuguese(l), "{l}");
        }
        for l in ["en-BR", "en_US.UTF-8", "es-419", "C", ""] {
            assert!(!is_portuguese(l), "{l}");
        }
    }

    #[test]
    fn explicit_choice_wins() {
        set(Language::Pt);
        assert_eq!(tr!("Cancel", "Cancelar"), "Cancelar");
        set(Language::En);
        assert_eq!(tr!("Cancel", "Cancelar"), "Cancel");
    }
}
