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
            .chain(self.base.as_deref())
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
        // The dates of a style with a layout for each language are American.
        let shared = self.style.locales.iter().filter(|l| self.style.languages && l.lang.is_empty());
        let shared = shared.chain(self.style.languages.then_some(self.fallback.as_ref()));
        shared.chain(self.sources()).find_map(|l| l.dates.get(form))
    }
    pub(super) fn option(&self, key: &str) -> bool {
        self.sources().find_map(|l| l.options.attr(key)) == Some("true")
    }
    pub(super) fn ordinal(&self, n: usize, long: bool, variable: &str) -> String {
        let gender = self.sources().find_map(|l| l.genders.get(variable)).map_or("long", String::as_str);
        let genders = [gender, "long", "feminine", "masculine"];
        if long {
            let name = format!("long-ordinal-{n:02}");
            let word = self.sources().find_map(|l| genders.into_iter().find_map(|form| l.term(&name, form, false)));
            if let Some(word) = word.filter(|v| !v.is_empty()) {
                return word.into();
            }
        }
        let whole = format!("ordinal-{n:02}=");
        let two = format!("ordinal-{:02}~", n % 100);
        let digits = format!("ordinal-{:02}", n % 100);
        let last = format!("ordinal-{:02}", n % 10);
        // A language gives the endings of its own gender first.
        let suffix = self
            .sources()
            .find_map(|l| {
                let keys = [&*whole, &*two, &*digits, &*last, "ordinal"];
                genders.into_iter().find_map(|gender| keys.into_iter().find_map(|key| l.term(key, gender, false)))
            })
            .unwrap_or("");
        format!("{n}{suffix}")
    }
}
