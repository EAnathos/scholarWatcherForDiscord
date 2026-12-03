//! Translations loaded from `locales/*.json` at compile time.
//!
//! Keys are dot-separated paths (`commands.watch.toggle.enabled`) and values
//! may contain `{{name}}` placeholders.

use std::collections::HashMap;
use std::sync::LazyLock;

use serde_json::Value;

pub const DEFAULT_LANG: &str = "en";

static LOCALES: LazyLock<HashMap<&'static str, HashMap<String, String>>> = LazyLock::new(|| {
    [("en", include_str!("../locales/en.json")), ("fr", include_str!("../locales/fr.json"))]
        .into_iter()
        .map(|(lang, raw)| {
            let json: Value = serde_json::from_str(raw).expect("locale file is valid JSON");
            let mut keys = HashMap::new();
            flatten(&json, String::new(), &mut keys);
            (lang, keys)
        })
        .collect()
});

fn flatten(value: &Value, prefix: String, out: &mut HashMap<String, String>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let path = if prefix.is_empty() { key.clone() } else { format!("{prefix}.{key}") };
                flatten(child, path, out);
            }
        }
        Value::String(s) => {
            out.insert(prefix, s.clone());
        }
        other => {
            out.insert(prefix, other.to_string());
        }
    }
}

/// Translates `key` in `lang`, falling back to English, then to the key itself.
pub fn t(lang: &str, key: &str) -> String {
    tr(lang, key, &[])
}

/// Translates `key` and replaces each `{{name}}` placeholder from `args`.
pub fn tr(lang: &str, key: &str, args: &[(&str, &str)]) -> String {
    let template = [lang, DEFAULT_LANG]
        .iter()
        .find_map(|l| LOCALES.get(l).and_then(|keys| keys.get(key)))
        .map_or(key, String::as_str);

    args.iter().fold(template.to_owned(), |text, (name, value)| text.replace(&format!("{{{{{name}}}}}"), value))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn locales_have_the_same_keys() {
        let en: BTreeSet<_> = LOCALES["en"].keys().collect();
        let fr: BTreeSet<_> = LOCALES["fr"].keys().collect();
        assert_eq!(en, fr);
    }

    #[test]
    fn locales_have_no_empty_values() {
        for (lang, keys) in LOCALES.iter() {
            for (key, value) in keys {
                assert!(!value.trim().is_empty(), "{lang} key \"{key}\" is empty");
            }
        }
    }

    #[test]
    fn interpolates_and_falls_back() {
        assert_eq!(tr("fr", "commands.keywords.list.page", &[("current", "1"), ("total", "3")]), "Page 1/3");
        assert_eq!(t("de", "commands.watch.status.yes"), "Yes");
        assert_eq!(t("en", "does.not.exist"), "does.not.exist");
    }
}
