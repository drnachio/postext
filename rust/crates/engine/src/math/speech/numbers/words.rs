use super::{Agreement, Numbers, digits};

impl Numbers {
    pub fn words(&self, number: f64, agree: Agreement) -> String {
        self.spell(number, false, agree)
    }
    /// Words of a number, of which some languages turn the end into the
    /// ordinal while they build it.
    pub(super) fn spell(&self, mut number: f64, mut ordinal: bool, agree: Agreement) -> String {
        if number == 0. {
            let first = ordinal && matches!(self.language, "nb" | "nn");
            return if first { self.special("smallOrdinals", 0.) } else { self.zero }.to_owned();
        }
        if number >= if self.language == "hi" { 1e32 } else { 1e36 } {
            return digits(number);
        }
        if self.language == "it" && number == 1. && agree.fraction {
            return "un".into();
        }
        if self.language == "hi" {
            return self.hindi(number);
        }
        let mut place = 0;
        let mut said = String::new();
        let sep = self.between;
        while number > 0. {
            let step = match self.language {
                "ko" => 10000.,
                "ca" if place > 1 => 1e6,
                _ => 1000.,
            };
            let part = number % step;
            let large = self.large.get(place).copied().unwrap_or("");
            // What is said already, after its space.
            let after = |sep: &str| if said.is_empty() { String::new() } else { format!("{sep}{said}") };
            if part != 0. {
                said = match self.language {
                    "af" if place == 0 => self.hundreds_af(part) + &after(sep),
                    "af" => format!("{}{sep}{large}{}", self.hundreds_af(part), after(sep)),
                    "ca" => match (place, part) {
                        (0, _) => self.hundreds_ca(part),
                        (1, 1.) => format!("{large}{}", after(sep)),
                        (1, _) => format!("{}{sep}{large}{}", self.hundreds_ca(part), after(sep)),
                        _ => {
                            let many = large.strip_suffix('ó').filter(|_| part != 1.).map(|l| format!("{l}ons"));
                            let large = many.unwrap_or_else(|| large.to_owned());
                            format!("{}{sep}{large}{}", self.spell(part, false, agree), after(sep))
                        }
                    },
                    "da" => {
                        let part_said = self.hundreds_da(part, ordinal && place == 0);
                        if place == 0 {
                            self.one_da(&part_said, false).to_owned() + &said
                        } else {
                            let many = if part > 1. { "er" } else { "" };
                            let first = self.one_da(&part_said, place <= 1);
                            format!("{first} {large}{many}{}", after(" og "))
                        }
                    }
                    "de" => {
                        let part_said = self.hundreds_de(part);
                        let first = self.one_de(&part_said, place > 1);
                        let many = match place > 1 && part > 1. {
                            true if large.ends_with('e') => "n",
                            true => "en",
                            false => "",
                        };
                        let large = if place == 0 { "" } else { large };
                        format!("{first}{large}{many}{said}")
                    }
                    "es" => match (place, part) {
                        (0, _) => self.hundreds_es(part),
                        (_, 1.) => {
                            // The original looks for bars that no word has.
                            format!("un {large}{}", after(" "))
                        }
                        _ => {
                            let many = large.strip_suffix("ón").map(|l| format!("{l}ones"));
                            let large = many.unwrap_or_else(|| large.to_owned());
                            format!("{} {large}{}", self.hundreds_es(part), after(" "))
                        }
                    },
                    "fr" => self.join_fr(part, place, large, &said),
                    "ko" => {
                        let large = if place > 0 { format!("{large}{sep}") } else { String::new() };
                        format!("{}{large}{said}", self.thousands_ko(part))
                    }
                    "nb" | "nn" => {
                        let hundreds = self.hundreds_nn(part, place == 0 && ordinal);
                        if place == 0 {
                            ordinal = false;
                            hundreds + &said
                        } else {
                            let many = if place > 1 && part > 1. { "er" } else { "" };
                            format!("{hundreds} {large}{many}{}", after(" "))
                        }
                    }
                    "sv" => {
                        let many = if part > 1. && place > 1 && !ordinal { "er" } else { "" };
                        let space = if place > 1 { " " } else { "" };
                        let first = match (place, part) {
                            (1, 1.) => String::new(),
                            (2.., 1.) => "en ".into(),
                            _ => self.hundreds_en(part) + space,
                        };
                        let large = if place > 0 { format!("{large}{many}{space}") } else { String::new() };
                        format!("{first}{large}{said}")
                    }
                    _ => {
                        let large = if place > 0 { format!("-{large}-") } else { String::new() };
                        format!("{}{large}{said}", self.hundreds_en(part))
                    }
                }
            }
            number = (number / step).floor();
            place += 1
        }
        match self.language {
            "en" | "it" | "fr" => said.strip_suffix('-').map(str::to_owned).unwrap_or(said),
            "ko" | "sv" => said.strip_suffix(' ').map(str::to_owned).unwrap_or(said),
            "de" if said.ends_with("ein") => said + "s",
            "nb" | "nn" if ordinal => {
                let end = if said.ends_with("tusen") { "de" } else { "te" };
                said + end
            }
            _ => said,
        }
    }
    /// English, Italian and Swedish: hundreds, tens and ones in a row.
    fn hundreds_en(&self, number: f64) -> String {
        let sep = self.between;
        let (hundreds, rest) = ((number / 100.).floor(), number % 100.);
        let hundred = match self.language {
            "it" => "cento",
            "sv" => "hundra",
            _ => "hundred",
        };
        let mut said = match self.one(hundreds) {
            "" => String::new(),
            _ if self.language == "sv" && hundreds == 1. => hundred.into(),
            one => format!("{one}{sep}{hundred}"),
        };
        if rest == 0. {
            return said;
        }
        if !said.is_empty() {
            said += sep
        }
        let one = self.one(rest);
        if !one.is_empty() {
            return said + one;
        }
        let last = rest % 10.;
        let mut ten = self.ten((rest / 10.).floor()).to_owned();
        if self.language == "it" && (last == 1. || last == 8.) {
            ten.pop();
        }
        said += &ten;
        if last != 0. { said + sep + self.one(last) } else { said }
    }
    fn hundreds_af(&self, number: f64) -> String {
        let sep = self.between;
        let rest = number % 100.;
        let mut said = match self.one((number / 100.).floor()) {
            "" => String::new(),
            one => format!("{one}{sep}honderd"),
        };
        if rest != 0. {
            if !said.is_empty() {
                said += sep
            }
            said += &match (self.one(rest), self.one(rest % 10.), self.ten((rest / 10.).floor())) {
                ("", "", ten) => ten.to_owned(),
                ("", one, ten) => format!("{one}-en-{ten}"),
                (one, ..) => one.to_owned(),
            }
        }
        said
    }
    fn hundreds_ca(&self, number: f64) -> String {
        let hundred = (number / 100.).floor();
        let hundreds = match hundred {
            0. => String::new(),
            1. => "cent".into(),
            _ => format!("{}-cents", self.one(hundred)),
        };
        let rest = number % 100.;
        let tens = if rest < 20. {
            self.one(rest).to_owned()
        } else {
            let place = (rest / 10.).floor();
            match (self.ten(place), self.one(rest % 10.)) {
                (ten, "") => ten.to_owned(),
                ("", one) => one.to_owned(),
                (ten, one) => format!("{ten}{}{one}", if place == 2. { "-i-" } else { "-" }),
            }
        };
        if hundreds.is_empty() || tens.is_empty() { hundreds + &tens } else { hundreds + self.between + &tens }
    }
    fn one_da<'a>(&self, said: &'a str, whole: bool) -> &'a str {
        match (said == self.one(1.), whole) {
            (true, true) => "et",
            (true, false) => "en",
            _ => said,
        }
    }
    fn hundreds_da(&self, number: f64, ordinal: bool) -> String {
        let rest = number % 100.;
        let mut said = match self.one((number / 100.).floor()) {
            "" => String::new(),
            one => format!("{} hundrede", self.one_da(one, true)),
        };
        if rest != 0. {
            if !said.is_empty() {
                said += " og "
            }
            let place = (rest / 10.).floor();
            let (one, ten) = if ordinal {
                (self.special("smallOrdinals", rest), self.special("tensOrdinals", place))
            } else {
                (self.one(rest), self.ten(place))
            };
            said += &match (one, self.one(rest % 10.)) {
                ("", "") => ten.to_owned(),
                ("", last) => format!("{}og{ten}", self.one_da(last, false)),
                _ => one.to_owned(),
            }
        }
        said
    }
    fn one_de<'a>(&self, said: &'a str, million: bool) -> &'a str {
        match (said == self.one(1.), million) {
            (true, true) => "eine",
            (true, false) => "ein",
            _ => said,
        }
    }
    fn hundreds_de(&self, number: f64) -> String {
        let rest = number % 100.;
        let mut said = match self.one((number / 100.).floor()) {
            "" => String::new(),
            one => format!("{}hundert", self.one_de(one, false)),
        };
        if rest != 0. {
            if !said.is_empty() {
                said += self.between
            }
            let ten = self.ten((rest / 10.).floor());
            said += &match (self.one(rest), self.one(rest % 10.)) {
                ("", "") => ten.to_owned(),
                ("", last) => format!("{}und{ten}", self.one_de(last, false)),
                (one, _) => one.to_owned(),
            }
        }
        said
    }
    fn hundreds_es(&self, number: f64) -> String {
        let hundred = (number / 100.).floor();
        let hundreds = self.special("hundreds", hundred);
        let rest = number % 100.;
        let tens = if rest < 30. {
            self.one(rest).to_owned()
        } else {
            match (self.ten((rest / 10.).floor()), self.one(rest % 10.)) {
                (ten, "") => ten.to_owned(),
                ("", one) => one.to_owned(),
                (ten, one) => format!("{ten} y {one}"),
            }
        };
        match (hundreds, &*tens) {
            (hundreds, "") => hundreds.to_owned(),
            (hundreds, tens) if hundred == 1. => format!("{hundreds}to {tens}"),
            ("", tens) => tens.to_owned(),
            (hundreds, tens) => format!("{hundreds} {tens}"),
        }
    }
    fn hundreds_fr(&self, number: f64) -> String {
        let rest = number % 100.;
        let mut said = match self.one((number / 100.).floor()) {
            "" => String::new(),
            one => format!("{one}-cent"),
        };
        if rest != 0. {
            if !said.is_empty() {
                said += "-"
            }
            let ten = self.ten((rest / 10.).floor());
            said += &match (self.one(rest), ten.strip_suffix("-dix"), rest % 10.) {
                ("", Some(ten), last) => format!("{ten}-{}", self.one(last + 10.)),
                ("", None, 0.) => ten.to_owned(),
                ("", None, last) => format!("{ten}-{}", self.one(last)),
                (one, ..) => one.to_owned(),
            }
        }
        // The s of quatre-vingts goes before another number.
        if let Some((head, last)) = said.rsplit_once('-')
            && let Some(head) = head.strip_suffix('s')
            && !last.is_empty()
            && last.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return format!("{head}-{last}");
        }
        match said.strip_suffix("-un") {
            Some(head) => format!("{head}-et-un"),
            None => said,
        }
    }
    fn join_fr(&self, part: f64, place: usize, large: &str, said: &str) -> String {
        let hundreds = self.hundreds_fr(part);
        if let Some(rest) = large.strip_prefix("mille ") {
            let one = rest.strip_suffix('s').unwrap_or(rest);
            if said.contains(rest) {
                return format!("{hundreds}-mille-{said}");
            }
            if said.contains(one) {
                return format!("{hundreds}-mille-{}", said.replacen(one, rest, 1));
            }
            return format!("{hundreds}-{large}-{said}");
        }
        if place == 0 {
            return hundreds + said;
        }
        let large = if part == 1. { large.strip_suffix('s').unwrap_or(large) } else { large };
        format!("{hundreds}-{large}-{said}")
    }
    fn hindi(&self, number: f64) -> String {
        let sep = self.between;
        let (hundreds, rest) = ((number % 1000. / 100.).floor(), number % 100.);
        let mut last = match self.one(hundreds) {
            "" => String::new(),
            one => format!("{one}{sep}{}", self.special("hundred", 0.)),
        };
        if rest != 0. {
            if !last.is_empty() {
                last += sep
            }
            last += self.one(rest)
        }
        let mut number = (number / 1000.).floor();
        if number == 0. || number.is_nan() {
            return last;
        }
        let (mut place, mut said) = (0., String::new());
        while number > 0. {
            let part = number % 100.;
            if part != 0. {
                let after = if said.is_empty() { said } else { format!("{sep}{said}") };
                said = format!("{}{sep}{}{after}", self.one(part), super::word(&self.large, place))
            }
            number = (number / 100.).floor();
            place += 1.
        }
        if last.is_empty() { said } else { said + sep + &last }
    }
    fn thousands_ko(&self, number: f64) -> String {
        let mut said = String::new();
        let mut rest = number;
        for (step, name) in [(1000., "천"), (100., "백")] {
            let count = (rest / step).floor();
            match self.one(count) {
                "" => {}
                _ if count == 1. => said += name,
                one => said = said + one + name,
            }
            rest %= step;
            if rest == 0. {
                return said;
            }
        }
        said += self.ten((rest / 10.).floor());
        if rest % 10. != 0. { said + self.one(rest % 10.) } else { said }
    }
    fn hundreds_nn(&self, number: f64, ordinal: bool) -> String {
        let hundreds = (number / 100.).floor();
        let rest = number % 100.;
        let mut said = match self.one(hundreds) {
            "" => String::new(),
            _ if hundreds == 1. => "hundre".into(),
            one => format!("{one}hundre"),
        };
        if rest != 0. {
            if !said.is_empty() {
                said += "og"
            }
            let ten = self.ten((rest / 10.).floor());
            if ordinal {
                let small = self.special("smallOrdinals", rest);
                if !small.is_empty() {
                    return said + small;
                }
                if rest % 10. != 0. {
                    return said + ten + self.special("smallOrdinals", rest % 10.);
                }
            }
            said += &match self.one(rest) {
                "" => format!("{ten}{}", if rest % 10. != 0. { self.one(rest % 10.) } else { "" }),
                one => one.to_owned(),
            }
        }
        if ordinal { self.ordinal_end(said) } else { said }
    }
    fn ordinal_end(&self, said: String) -> String {
        let end = self.special("endOrdinal", 0.);
        let short = end.starts_with('a');
        let cut = |by: usize| format!("{}{end}", &said[..said.len() - by]);
        if short && said.ends_with("en") {
            cut(2)
        } else if said.ends_with(['d', 'n']) || said.ends_with("hundre") {
            said + "de"
        } else if said.ends_with('i') {
            said + end
        } else if short && said.ends_with('e') {
            cut(1)
        } else {
            said + "nde"
        }
    }
}
