//! Two UI languages: Russian when the system UI language is Russian, English otherwise.
//! The language comes from the Windows display language, the macOS preferred languages
//! or `LANGUAGE`/`LC_ALL`/`LC_MESSAGES`/`LANG` on Linux.

use std::sync::OnceLock;

fn is_russian() -> bool {
    static RU: OnceLock<bool> = OnceLock::new();
    *RU.get_or_init(|| sys_locale::get_locale().is_some_and(|l| l.to_lowercase().starts_with("ru")))
}

/// Pick the string for the current UI language.
pub fn t(ru: &'static str, en: &'static str) -> &'static str {
    if is_russian() {
        ru
    } else {
        en
    }
}
