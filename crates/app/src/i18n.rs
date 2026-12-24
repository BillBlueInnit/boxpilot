//! UI translations: English, Simplified Chinese, Traditional Chinese, Russian.
//!
//! `t!("key")` returns the string for the active language; `t!("key", a, b)`
//! substitutes `{0}`, `{1}`, … Missing keys fall back to English, then the key.

use std::collections::HashMap;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::preferences::Language;

mod common;
mod network;
mod nodes;
mod routing;
mod settings;

type Entry = (&'static str, [&'static str; 4]);

fn entries() -> impl Iterator<Item = &'static Entry> {
    [
        common::STRINGS,
        network::STRINGS,
        nodes::STRINGS,
        routing::STRINGS,
        settings::STRINGS,
    ]
    .into_iter()
    .flatten()
}

static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// Resolves `pref` (following Windows for `System`) and makes it active.
pub fn set_language(pref: Language) -> Language {
    let lang = match pref {
        Language::System => Language::from_locale(&boxpilot_core::sys::ui_locale()),
        l => l,
    };
    let idx = match lang {
        Language::SimplifiedChinese => 1,
        Language::TraditionalChinese => 2,
        Language::Russian => 3,
        _ => 0,
    };
    CURRENT.store(idx, Ordering::Relaxed);
    gpui_kit::component::set_locale(match idx {
        1 => "zh-CN",
        2 => "zh-TW",
        _ => "en",
    });
    lang
}

#[allow(dead_code)]
pub fn active_language() -> Language {
    match CURRENT.load(Ordering::Relaxed) {
        1 => Language::SimplifiedChinese,
        2 => Language::TraditionalChinese,
        3 => Language::Russian,
        _ => Language::English,
    }
}

static INDEX: LazyLock<HashMap<&'static str, &'static [&'static str; 4]>> =
    LazyLock::new(|| entries().map(|(k, v)| (*k, v)).collect());

pub fn tr(key: &'static str) -> &'static str {
    match INDEX.get(key) {
        Some(v) => {
            let s = v[CURRENT.load(Ordering::Relaxed)];
            if s.is_empty() { v[0] } else { s }
        }
        None => {
            debug_assert!(false, "missing translation key `{key}`");
            key
        }
    }
}

/// Like [`tr`] for keys that are only known at runtime (e.g. notice keys).
pub fn tr_dyn(key: &str) -> String {
    INDEX
        .get(key)
        .map(|v| {
            let s = v[CURRENT.load(Ordering::Relaxed)];
            if s.is_empty() { v[0] } else { s }
        })
        .unwrap_or(key)
        .to_string()
}

pub fn fill(template: &str, args: &[&dyn std::fmt::Display]) -> String {
    // Values are opaque. A node name containing "{1}" must survive substitution.
    let mut out = String::with_capacity(template.len());
    let mut tail = template;
    while let Some((before, after)) = tail.split_once('{') {
        out.push_str(before);
        if let Some((index, rest)) = after.split_once('}')
            && let Ok(i) = index.parse::<usize>()
            && let Some(arg) = args.get(i)
        {
            out.push_str(&arg.to_string());
            tail = rest;
        } else {
            out.push('{');
            tail = after;
        }
    }
    out.push_str(tail);
    out
}

#[macro_export]
macro_rules! t {
    ($key:literal) => {
        $crate::i18n::tr($key)
    };
    ($key:literal, $($arg:expr),+ $(,)?) => {
        $crate::i18n::fill($crate::i18n::tr($key), &[$(&$arg as &dyn ::std::fmt::Display),+])
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn table_is_complete_and_unique() {
        let mut seen = std::collections::HashSet::new();
        for (k, v) in super::entries() {
            assert!(seen.insert(*k), "duplicate key {k}");
            for (i, s) in v.iter().enumerate() {
                assert!(!s.is_empty(), "{k}[{i}] is empty");
                fn placeholders(value: &str) -> Vec<&str> {
                    let mut fields: Vec<_> = value
                        .split('{')
                        .skip(1)
                        .filter_map(|s| s.split_once('}').map(|(key, _)| key))
                        .collect();
                    fields.sort_unstable();
                    fields
                }
                assert_eq!(
                    placeholders(v[0]),
                    placeholders(s),
                    "{k}[{i}] placeholders differ"
                );
            }
        }
    }

    #[test]
    fn values_are_not_treated_as_more_placeholders() {
        assert_eq!(
            super::fill("{0} / {1} / {name}", &[&"node {1}", &42]),
            "node {1} / 42 / {name}"
        );
    }
}
