//! Server-side translations, like Laravel's `lang/` directory. English is the source language, so
//! `lang/es.json` is keyed by the English text the application and the framework write.

use std::collections::HashMap;
use std::sync::LazyLock;

use laravel::validation::InvalidInput;
use serde::Deserialize;

use super::Locale;

static SPANISH: LazyLock<Catalog> = LazyLock::new(|| Catalog::parse(include_str!("../../lang/es.json")));

/// Translates text into the language of the request being handled, like `__()`. Text without a
/// translation is returned as written.
pub fn trans(text: &str) -> String {
    translate(Locale::current(), text)
}

pub fn translate(locale: Locale, text: &str) -> String {
    match catalog(locale) {
        Some(catalog) => catalog.message(text),
        None => text.to_owned(),
    }
}

/// The same errors with every message translated, or `None` when they are already in the language.
pub fn invalid_input(locale: Locale, invalid: &InvalidInput) -> Option<InvalidInput> {
    let catalog = catalog(locale)?;
    let mut translated = InvalidInput::new();

    for (field, messages) in invalid.errors() {
        for message in messages {
            translated.add(field, catalog.message(message));
        }
    }

    // Errors without an explicit form report "default", and naming it would stop the framework
    // from working out the form the request submitted.
    Some(match invalid.form() {
        "default" => translated,
        form => translated.for_form(form),
    })
}

/// The first message and how many more there are, as the framework writes it in English.
pub fn summary(locale: Locale, invalid: &InvalidInput) -> String {
    let mut messages = invalid.errors().values().flatten();

    let Some(first) = messages.next() else {
        return translate(locale, "The given data was invalid.");
    };

    match messages.count() {
        0 => first.clone(),
        1 => format!("{first} {}", translate(locale, "(and 1 more error)")),
        more => {
            let others = translate(locale, "(and :count more errors)").replace(":count", &more.to_string());

            format!("{first} {others}")
        }
    }
}

fn catalog(locale: Locale) -> Option<&'static Catalog> {
    match locale {
        Locale::En => None,
        Locale::Es => Some(&SPANISH),
    }
}

struct Catalog {
    phrases: HashMap<String, String>,
    attributes: HashMap<String, String>,
    validation: Vec<(Template, Template)>,
}

#[derive(Deserialize)]
struct CatalogFile {
    phrases: HashMap<String, String>,
    attributes: HashMap<String, String>,
    validation: HashMap<String, String>,
}

impl Catalog {
    fn parse(json: &str) -> Self {
        let file: CatalogFile = serde_json::from_str(json).expect("the lang file should be valid JSON");

        let mut validation: Vec<(String, String)> = file.validation.into_iter().collect();
        validation.sort();

        let mut validation: Vec<_> = validation
            .iter()
            .map(|(english, translation)| (Template::parse(english), Template::parse(translation)))
            .collect();
        // A rendered message can fit two templates ("at least :min." and "at least :min characters."),
        // so the one with the most fixed text is tried first.
        validation.sort_by_key(|(english, _)| std::cmp::Reverse(english.fixed_len()));

        Self {
            phrases: file.phrases,
            attributes: file.attributes,
            validation,
        }
    }

    fn message(&self, message: &str) -> String {
        if let Some(phrase) = self.phrases.get(message) {
            return phrase.clone();
        }

        // The framework hands over finished sentences without the rule that wrote them, so the
        // rule's template is recognised from its wording.
        self.validation
            .iter()
            .find_map(|(english, translation)| {
                let values: Vec<_> = english
                    .captures(message)?
                    .into_iter()
                    .map(|(name, value)| (name, self.value(name, value)))
                    .collect();

                Some(translation.fill(&values))
            })
            .unwrap_or_else(|| message.to_owned())
    }

    fn value(&self, placeholder: &str, value: &str) -> String {
        match placeholder {
            "attribute" | "other" => self.attribute(value),
            _ => value.to_owned(),
        }
    }

    /// A field's name, falling back to its last segment for nested fields such as `items.0.label`.
    fn attribute(&self, name: &str) -> String {
        let field = name.rsplit('.').next().unwrap_or(name).replace('_', " ");

        self.attributes
            .get(name)
            .or_else(|| self.attributes.get(&field))
            .cloned()
            .unwrap_or_else(|| name.to_owned())
    }
}

enum Part {
    Text(String),
    Placeholder(String),
}

/// A message with `:name` placeholders, split the way the framework's validator reads them.
struct Template(Vec<Part>);

impl Template {
    fn parse(template: &str) -> Self {
        let mut parts = Vec::new();
        let mut text = String::new();
        let mut rest = template;

        while let Some(start) = rest.find(':') {
            text.push_str(&rest[..start]);
            rest = &rest[start + 1..];

            let end = rest
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .unwrap_or(rest.len());

            if end == 0 {
                text.push(':');
                continue;
            }

            if !text.is_empty() {
                parts.push(Part::Text(std::mem::take(&mut text)));
            }
            parts.push(Part::Placeholder(rest[..end].to_owned()));
            rest = &rest[end..];
        }

        text.push_str(rest);
        if !text.is_empty() {
            parts.push(Part::Text(text));
        }

        Self(parts)
    }

    fn fixed_len(&self) -> usize {
        self.0
            .iter()
            .map(|part| match part {
                Part::Text(text) => text.len(),
                Part::Placeholder(_) => 0,
            })
            .sum()
    }

    /// The placeholder values that turn this template into `message`, if it is one of its renderings.
    fn captures<'a>(&'a self, message: &'a str) -> Option<Vec<(&'a str, &'a str)>> {
        let mut captures = Vec::new();
        let mut rest = message;
        let mut parts = self.0.iter().peekable();

        while let Some(part) = parts.next() {
            match part {
                Part::Text(text) => rest = rest.strip_prefix(text.as_str())?,
                Part::Placeholder(name) => {
                    let (value, after) = match parts.next() {
                        None => (rest, ""),
                        Some(Part::Text(text)) if parts.peek().is_none() => (rest.strip_suffix(text.as_str())?, ""),
                        Some(Part::Text(text)) => rest.split_once(text.as_str())?,
                        Some(Part::Placeholder(_)) => return None,
                    };

                    if value.is_empty() {
                        return None;
                    }

                    captures.push((name.as_str(), value));
                    rest = after;
                }
            }
        }

        rest.is_empty().then_some(captures)
    }

    fn fill(&self, values: &[(&str, String)]) -> String {
        self.0
            .iter()
            .map(|part| match part {
                Part::Text(text) => text.clone(),
                Part::Placeholder(name) => values
                    .iter()
                    .find(|(key, _)| key == name)
                    .map_or_else(|| format!(":{name}"), |(_, value)| value.clone()),
            })
            .collect()
    }
}
