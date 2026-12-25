//! Styles of the exercises and the book's exercise settings.
use super::{Review, SettingNotice, fields, items, string};
use serde_json::Value;

const ASSESSMENT: &str = "maxChecks reset maxResets showSolution";
const SHOWN: &str = "always afterCheck noChecksLeft never";

/// One part of an exercise style: its keys, then its words of closed lists.
type Part = (&'static str, &'static str, &'static [(&'static str, &'static str, &'static str)]);

const PARTS: [Part; 8] = [
    ("instruction", "bold italic color fontFamily fontSize", &[]),
    (
        "options",
        "labels prefix suffix marker layout columns shuffle indent bracket",
        &[("marker", "none box circle", "none"), ("layout", "stack row", "stack")],
    ),
    (
        "blank",
        "look width extra minWidth color weight",
        &[("look", "line dots box none", "line"), ("width", "answer longest", "longest")],
    ),
    ("trueFalse", "labels look place", &[("look", "boxes bracket", "boxes"), ("place", "end start", "end")]),
    ("match", "look gap dotSize color", &[("look", "dots letters", "dots")]),
    ("bank", "box order separator", &[("order", "shuffle alpha written", "shuffle")]),
    ("area", "kind lines spacing color weight", &[("kind", "lines dots grid seyes tianzige box none", "lines")]),
    ("grid", "cell fontFamily fontSize color rule ruleWidth blocked uppercase", &[]),
];

fn counts(value: &Value) -> bool {
    value.as_str().is_some_and(|name| crate::numerals::known_counter(name.trim()))
}

impl Review {
    pub(super) fn exercises(&mut self, c: &Value) {
        for (i, style) in items(&c["exerciseStyles"]).filter(|(_, style)| style.is_object()) {
            self.exercise_style(style, &format!("exerciseStyles[{i}]"));
        }
        let book = &c["exercises"];
        self.keys(book, "exercises", "edition solutions seed digital");
        self.choice(book.get("edition"), "exercises.edition", "student teacher", "student");
        self.solutions(&book["solutions"], "exercises.solutions");
        let digital = &book["digital"];
        self.keys(digital, "exercises.digital", &format!("interactive persist check keys passingScore {ASSESSMENT}"));
        self.choice(digital.get("check"), "exercises.digital.check", "button instant", "button");
        self.choice(digital.get("keys"), "exercises.digital.keys", "embed omit", "embed");
        self.choice(digital.get("showSolution"), "exercises.digital.showSolution", SHOWN, "always");
    }

    fn solutions(&mut self, solutions: &Value, path: &str) {
        self.keys(solutions, path, "placement box heading layout");
        let placement = "none after inverted chapterEnd directive";
        self.choice(solutions.get("placement"), format!("{path}.placement"), placement, "none");
        self.choice(solutions.get("layout"), format!("{path}.layout"), "key full", "full");
    }

    fn counter(&mut self, value: Option<&Value>, path: String) {
        if let Some(value) = value.filter(|v| !counts(v)) {
            self.0.push(SettingNotice::new("unknownNumberFormat", path, string(value), "decimal"));
        }
    }

    fn exercise_style(&mut self, style: &Value, at: &str) {
        self.keys(
            style,
            at,
            "id name extends box number instruction options blank trueFalse match bank area grid arithmetic level icons \
             answers solutions digital marginTop marginBottom itemSpacing",
        );
        let number = &style["number"];
        let path = format!("{at}.number");
        self.keys(
            number,
            &path,
            "show label shape color background fontFamily fontSize fontWeight suffix template resetOn counter format",
        );
        self.choice(number.get("shape"), format!("{path}.shape"), "none disc square rounded", "none");
        self.plain(number.get("resetOn"), format!("{path}.resetOn"), "never h1 h2 h3 h4 h5 h6", "h1");
        self.counter(number.get("format"), format!("{path}.format"));
        for (name, known, lists) in PARTS {
            let part = &style[name];
            let path = format!("{at}.{name}");
            self.keys(part, &path, known);
            if name == "options" {
                self.counter(part.get("labels").filter(|v| *v != "none"), format!("{path}.labels"));
            }
            for (key, list, used) in lists {
                // The width of a blank is a length or one of two words.
                let value = part.get(key).filter(|v| *key != "width" || v.is_string());
                self.choice(value, format!("{path}.{key}"), list, used);
            }
        }
        let sums = &style["arithmetic"];
        let path = format!("{at}.arithmetic");
        self.keys(sums, &path, "division columns partialProducts working");
        self.choice(sums.get("division"), format!("{path}.division"), "bracket potence inline", "bracket");
        self.choice(sums.get("working"), format!("{path}.working"), "products remainders", "products");
        self.keys(&style["level"], &format!("{at}.level"), "glyph empty max color");
        for (id, icon) in fields(&style["icons"]) {
            self.keys(icon, &format!("{at}.icons.{id}"), "resourceId glyph fontFamily color alt size");
        }
        self.keys(&style["answers"], &format!("{at}.answers"), "color fontFamily italic");
        self.solutions(&style["solutions"], &format!("{at}.solutions"));
        let digital = &style["digital"];
        self.keys(digital, &format!("{at}.digital"), &format!("correctColor wrongColor {ASSESSMENT}"));
        self.choice(digital.get("showSolution"), format!("{at}.digital.showSolution"), SHOWN, "always");
    }
}
