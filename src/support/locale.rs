use laravel::context;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

/// The languages the interface is translated into. Each one has a dictionary in `resources/js/i18n` for
/// the pages and, except English, a catalog in `lang/` for the text the server writes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Locale {
    #[default]
    En,
    Es,
}

impl Locale {
    pub const COOKIE: &'static str = "locale";

    const CONTEXT: &'static str = "locale";

    /// The visitor's saved choice, then their browser's preferred language, then English.
    pub fn of(request: &Request) -> Self {
        request
            .cookie(Self::COOKIE)
            .and_then(|code| Self::parse(&code))
            .or_else(|| request.header("accept-language").and_then(Self::preferred))
            .unwrap_or_default()
    }

    /// The language of the request being handled, as `set_locale` resolved it.
    pub fn current() -> Self {
        context::get_hidden(Self::CONTEXT).unwrap_or_default()
    }

    pub fn set_current(self) {
        context::add_hidden(Self::CONTEXT, self);
    }

    pub fn code(self) -> &'static str {
        match self {
            Locale::En => "en",
            Locale::Es => "es",
        }
    }

    /// Regional tags such as `es-MX` resolve to their base language.
    fn parse(tag: &str) -> Option<Self> {
        let language = tag.trim().split(['-', '_']).next()?;

        match language.to_ascii_lowercase().as_str() {
            "en" => Some(Locale::En),
            "es" => Some(Locale::Es),
            _ => None,
        }
    }

    fn preferred(accept_language: &str) -> Option<Self> {
        accept_language
            .split(',')
            .filter_map(|entry| {
                let (tag, quality) = match entry.split_once(';') {
                    Some((tag, quality)) => (tag, quality.trim().strip_prefix("q=")?.parse().ok()?),
                    None => (entry, 1.0),
                };

                Some((Self::parse(tag)?, quality))
            })
            .filter(|(_, quality)| *quality > 0.0)
            .fold(None, |best: Option<(Self, f32)>, candidate| match best {
                Some((_, quality)) if quality >= candidate.1 => best,
                _ => Some(candidate),
            })
            .map(|(locale, _)| locale)
    }
}
