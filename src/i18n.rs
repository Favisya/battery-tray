//! Two UI languages: Russian when the Windows display language is Russian, English otherwise.

use std::sync::OnceLock;
use windows::Win32::Globalization::GetUserDefaultUILanguage;

fn is_russian() -> bool {
    static RU: OnceLock<bool> = OnceLock::new();
    // LANG_RUSSIAN = 0x19 (primary language id = low 10 bits of LANGID)
    *RU.get_or_init(|| unsafe { GetUserDefaultUILanguage() } & 0x3FF == 0x19)
}

/// Pick the string for the current UI language.
pub fn t(ru: &'static str, en: &'static str) -> &'static str {
    if is_russian() { ru } else { en }
}
