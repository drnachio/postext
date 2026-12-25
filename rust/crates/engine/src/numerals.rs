//! Counter series used by pages, headings, lists, resources and exercises.
//! All algorithms operate on Unicode scalars and are independent of OS locale.

mod policy;
pub use policy::{DigitSystem, parse_number_format};
mod words;
pub(crate) use words::Spelled;

/// Whether a counter template can count in the named style: a series, a
/// one-character token or numbers written out as words.
pub(crate) fn known_counter(name: &str) -> bool {
    matches!(name, "01" | "decimal-02") || Spelled::parse(name).is_some() || parse_number_format(name, "").is_some()
}

/// Format an integer using a named Postext counter series. Unknown series
/// fall back to decimal. A missing counter renders as an empty string except
/// in scripts with a dedicated zero. Roman numerals beyond 999,999 use
/// decimal to bound expansion of an untrusted counter.
pub fn format_numeral(n: i64, format: &str) -> String {
    if n < 0 {
        return String::new();
    }
    if n == 0 {
        return match format {
            "simp-chinese-informal"
            | "trad-chinese-informal"
            | "simp-chinese-formal"
            | "trad-chinese-formal"
            | "japanese-formal" => "零",
            "japanese-informal" | "cjk-decimal" => "〇",
            "circled-decimal" => "⓪",
            "fullwidth-decimal" => "０",
            "arabic-indic" | "arab" => "٠",
            "persian" | "arabext" => "۰",
            _ => "",
        }
        .into();
    }
    let n = n as u64;
    match format {
        "roman" | "lower-roman" | "roman-lower" | "roman-upper" | "upper-roman" | "Roman" if n < 1_000_000 => {
            let mut s = String::new();
            let mut rest = n;
            for (unit, letter) in [
                (1000, "M"),
                (900, "CM"),
                (500, "D"),
                (400, "CD"),
                (100, "C"),
                (90, "XC"),
                (50, "L"),
                (40, "XL"),
                (10, "X"),
                (9, "IX"),
                (5, "V"),
                (4, "IV"),
                (1, "I"),
            ] {
                while rest >= unit {
                    rest -= unit;
                    s.push_str(letter)
                }
            }
            if !matches!(format, "roman-upper" | "upper-roman" | "Roman") {
                s.make_ascii_lowercase()
            }
            s
        }
        "simp-chinese-informal"
        | "trad-chinese-informal"
        | "simp-chinese-formal"
        | "trad-chinese-formal"
        | "japanese-informal"
        | "japanese-formal" => ideographic(n, format),
        "arabic-abjad" | "arabic-abjad-maghrebi" => abjad(n, format.ends_with("maghrebi")),
        "decimal-02" => format!("{n:02}"),
        "arabic-indic" | "arab" => translate(n, "٠١٢٣٤٥٦٧٨٩"),
        "persian" | "arabext" => translate(n, "۰۱۲۳۴۵۶۷۸۹"),
        "cjk-decimal" => translate(n, "〇一二三四五六七八九"),
        "fullwidth-decimal" => translate(n, "０１２３４５６７８９"),
        "cjk-heavenly-stem" if n <= 10 => symbol("甲乙丙丁戊己庚辛壬癸", n - 1).into(),
        "cjk-earthly-branch" if n <= 12 => symbol("子丑寅卯辰巳午未申酉戌亥", n - 1).into(),
        "circled-decimal" if n <= 50 => {
            let code = match n {
                1..=20 => 0x2460 + n - 1,
                21..=35 => 0x3251 + n - 21,
                _ => 0x32b1 + n - 36,
            };
            char::from_u32(code as u32).unwrap().into()
        }
        _ => alphabet(format).map_or_else(
            || n.to_string(),
            |series| {
                let mut number = n;
                let len = series.chars().count() as u64;
                let mut digits = String::new();
                while number > 0 {
                    number -= 1;
                    digits.push(symbol(series, number % len));
                    number /= len;
                }
                let word: String = digits.chars().rev().collect();
                match format {
                    "abjad" | "hijai" => final_heh(word),
                    _ if format.contains("upper") => word.to_uppercase(),
                    _ => word,
                }
            },
        ),
    }
}
fn symbol(s: &str, n: u64) -> char {
    s.chars().nth(n as usize).unwrap()
}
fn translate(n: u64, s: &str) -> String {
    n.to_string().bytes().map(|b| symbol(s, (b - b'0') as u64)).collect()
}
fn alphabet(format: &str) -> Option<&'static str> {
    let name = format.strip_prefix("lower-").or_else(|| format.strip_prefix("upper-")).unwrap_or(format);
    Some(match name {
        "alpha" | "alpha-upper" | "alpha-lower" => "abcdefghijklmnopqrstuvwxyz",
        "russian" => "абвгдежзиклмнопрстуфхцчшщэюя",
        "ukrainian" => "абвгдеєжзиіклмнопрстуфхцчшюя",
        "belorussian" => "абвгдеёжзійклмнопрстуўфхцчшыьэюя",
        "bulgarian" => "абвгдежзийклмнопрстуфхцчшщъюя",
        "serbian" => "абвгдђежзијклљмнњопрстћуфхцчџш",
        "macedonian" => "абвгдѓежзѕијклљмнњопрстќуфхцчџш",
        "abjad" => "أبجدهوزحطيكلمنسعفصقرشتثخذضظغ",
        "hijai" => "أبتثجحخدذرزسشصضطظعغفقكلمنهوي",
        "hiragana" => {
            "あいうえおかきくけこさしすせそたちつてとなにぬねのはひふへほまみむめもやゆよらりるれろわゐゑをん"
        }
        "katakana" => {
            "アイウエオカキクケコサシスセソタチツテトナニヌネノハヒフヘホマミムメモヤユヨラリルレロワヰヱヲン"
        }
        "hiragana-iroha" => {
            "いろはにほへとちりぬるをわかよたれそつねならむうゐのおくやまけふこえてあさきゆめみしゑひもせす"
        }
        "katakana-iroha" => {
            "イロハニホヘトチリヌルヲワカヨタレソツネナラムウヰノオクヤマケフコエテアサキユメミシヱヒモセス"
        }
        _ => return None,
    })
}
fn final_heh(mut value: String) -> String {
    if value.ends_with('ه') && value.chars().rev().nth(1).is_none_or(|c| "اأإآدذرزو".contains(c)) {
        value.push('ـ')
    }
    value
}
fn abjad(n: u64, west: bool) -> String {
    if n > 999_999 {
        return n.to_string();
    }
    let hundreds = if west { "قرستثخذظغ" } else { "قرشتثخذضظ" };
    let tens = if west { "يكلمنصعفض" } else { "يكلمنسعفص" };
    let append = |s: &mut String, n: u64| {
        for (alphabet, digit) in [(hundreds, n / 100), (tens, n / 10 % 10), ("ابجدهوزحط", n % 10)] {
            if digit != 0 {
                s.push(symbol(alphabet, digit - 1))
            }
        }
    };
    let mut out = String::new();
    if n >= 2000 {
        append(&mut out, n / 1000)
    }
    if n >= 1000 {
        out.push(if west { 'ش' } else { 'غ' })
    }
    append(&mut out, n % 1000);
    final_heh(out)
}
fn ideographic(n: u64, style: &str) -> String {
    if n > 9_007_199_254_740_991 {
        return n.to_string();
    }
    let formal = style.ends_with("-formal");
    let jp = style.starts_with("japanese");
    let traditional = style.starts_with("trad");
    let symbols = match (formal, jp, traditional) {
        (false, _, _) => "零一二三四五六七八九",
        (_, true, _) => "零壱弐参四伍六七八九",
        (_, _, true) => "零壹貳參肆伍陸柒捌玖",
        _ => "零壹贰叁肆伍陆柒捌玖",
    };
    let markers = if !formal {
        ["", "十", "百", "千"]
    } else if jp {
        ["", "拾", "百", "阡"]
    } else {
        ["", "拾", "佰", "仟"]
    };
    let units = if jp && !formal {
        ["", "万", "億", "兆"]
    } else if jp || traditional {
        ["", "萬", "億", "兆"]
    } else {
        ["", "万", "亿", "万亿"]
    };
    let mut out = String::new();
    let mut zero = false;
    for i in (0..4).rev() {
        let g = (n / 10000u64.pow(i)) % 10000;
        if g == 0 {
            zero = !out.is_empty();
            continue;
        }
        if !jp && !out.is_empty() && (zero || g < 1000) {
            out.push('零')
        }
        zero = false;
        let mut started = false;
        let mut gap = false;
        for pos in (0..4).rev() {
            let digit = g / 10u64.pow(pos) % 10;
            if digit == 0 {
                gap = started;
                continue;
            }
            if gap && !jp {
                out.push('零')
            }
            gap = false;
            let implicit = !formal && digit == 1 && pos > 0 && (jp || (out.is_empty() && g < 20));
            if !implicit {
                out.push(symbol(symbols, digit))
            }
            out.push_str(markers[pos as usize]);
            started = true;
        }
        out.push_str(units[i as usize]);
    }
    out
}
