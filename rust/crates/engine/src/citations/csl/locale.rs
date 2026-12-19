use super::{Locale, Node, Processor, catalog::language};

impl Processor {
    fn sources(&self) -> impl Iterator<Item = &Locale> {
        self.local().chain([self.fallback.as_ref()])
    }
    fn local(&self) -> impl Iterator<Item = &Locale> {
        [self.tag, language(self.tag), ""]
            .into_iter()
            .filter_map(|tag| self.style.locales.iter().find(|l| l.lang.eq_ignore_ascii_case(tag)))
            .chain([self.locale.as_ref()])
    }
    /// A locale term after applying the style's language overrides. An empty
    /// form requests the long form. An unknown term returns the empty string.
    pub fn term(&self, name: &str, form: &str, plural: bool) -> &str {
        let form = if form.is_empty() { "long" } else { form };
        let forms = [
            form,
            match form {
                "verb-short" => "verb",
                "symbol" => "short",
                _ => "long",
            },
            "long",
        ];
        for f in forms {
            if let Some(v) = self.local().find_map(|l| l.term(name, f, plural)) {
                return v;
            }
        }
        forms.iter().find_map(|f| self.fallback.term(name, f, plural)).unwrap_or("")
    }
    pub(super) fn date_format(&self, form: &str) -> Option<&Node> {
        self.sources().find_map(|l| l.dates.get(form))
    }
    pub(super) fn option(&self, key: &str) -> bool {
        self.sources().find_map(|l| l.options.attr(key)) == Some("true")
    }
    pub(super) fn ordinal(&self, n: usize, long: bool, variable: &str) -> String {
        if long {
            let v = self.term(&format!("long-ordinal-{n:02}"), "", false);
            if !v.is_empty() {
                return v.into();
            }
        }
        let gender = self.sources().find_map(|l| l.genders.get(variable)).map_or("long", String::as_str);
        let digits = format!("ordinal-{:02}", n % 100);
        let last = format!("ordinal-{:02}", n % 10);
        let suffix = self
            .sources()
            .find_map(|l| {
                [&*digits, &*last, "ordinal"].into_iter().find_map(|key| {
                    l.term(key, gender, false)
                        .or_else(|| l.term(key, "long", false))
                        .or_else(|| l.term(key, "feminine", false))
                        .or_else(|| l.term(key, "masculine", false))
                })
            })
            .unwrap_or("");
        format!("{n}{suffix}")
    }
}
