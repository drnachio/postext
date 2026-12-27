//! Long dates of a document: "October 24, 2026", "24 d’octubre del 2026".
//! The host's locale data is not available to a pure layout engine, so the
//! month names of the languages Postext documents ship in are kept here.
use super::tag::{normalized, parts};
use crate::DigitSystem;

struct Dates {
    language: &'static str,
    /// Month names as a full date writes them.
    months: &'static str,
    /// Month names beside a year alone, where the language inflects them.
    alone: &'static str,
    day: &'static str,
    month: &'static str,
}

const fn dates(
    language: &'static str,
    day: &'static str,
    month: &'static str,
    months: &'static str,
    alone: &'static str,
) -> Dates {
    Dates { language, months, alone, day, month }
}

// `d`, `m` and `y` stand for the day, the month and the year.
const ENGLISH: Dates = dates(
    "en",
    "{m} {d}, {y}",
    "{m} {y}",
    "January February March April May June July August September October November December",
    "",
);
const TABLE: [Dates; 20] = [
    dates(
        "es",
        "{d} de {m} de {y}",
        "{m} de {y}",
        "enero febrero marzo abril mayo junio julio agosto septiembre octubre noviembre diciembre",
        "",
    ),
    dates(
        "fr",
        "{d} {m} {y}",
        "{m} {y}",
        "janvier février mars avril mai juin juillet août septembre octobre novembre décembre",
        "",
    ),
    dates(
        "de",
        "{d}. {m} {y}",
        "{m} {y}",
        "Januar Februar März April Mai Juni Juli August September Oktober November Dezember",
        "",
    ),
    dates(
        "it",
        "{d} {m} {y}",
        "{m} {y}",
        "gennaio febbraio marzo aprile maggio giugno luglio agosto settembre ottobre novembre dicembre",
        "",
    ),
    dates(
        "pt",
        "{d} de {m} de {y}",
        "{m} de {y}",
        "janeiro fevereiro março abril maio junho julho agosto setembro outubro novembro dezembro",
        "",
    ),
    dates(
        "ca",
        "{d} {m} del {y}",
        "{m} del {y}",
        "de_gener de_febrer de_març d’abril de_maig de_juny de_juliol d’agost de_setembre d’octubre de_novembre de_desembre",
        "gener febrer març abril maig juny juliol agost setembre octubre novembre desembre",
    ),
    dates(
        "gl",
        "{d} de {m} de {y}",
        "{m} de {y}",
        "xaneiro febreiro marzo abril maio xuño xullo agosto setembro outubro novembro decembro",
        "",
    ),
    dates(
        "el",
        "{d} {m} {y}",
        "{m} {y}",
        "Ιανουαρίου Φεβρουαρίου Μαρτίου Απριλίου Μαΐου Ιουνίου Ιουλίου Αυγούστου Σεπτεμβρίου Οκτωβρίου Νοεμβρίου Δεκεμβρίου",
        "Ιανουάριος Φεβρουάριος Μάρτιος Απρίλιος Μάιος Ιούνιος Ιούλιος Αύγουστος Σεπτέμβριος Οκτώβριος Νοέμβριος Δεκέμβριος",
    ),
    dates(
        "ru",
        "{d} {m} {y} г.",
        "{m} {y} г.",
        "января февраля марта апреля мая июня июля августа сентября октября ноября декабря",
        "январь февраль март апрель май июнь июль август сентябрь октябрь ноябрь декабрь",
    ),
    dates(
        "uk",
        "{d} {m} {y} р.",
        "{m} {y} р.",
        "січня лютого березня квітня травня червня липня серпня вересня жовтня листопада грудня",
        "січень лютий березень квітень травень червень липень серпень вересень жовтень листопад грудень",
    ),
    dates(
        "pl",
        "{d} {m} {y}",
        "{m} {y}",
        "stycznia lutego marca kwietnia maja czerwca lipca sierpnia września października listopada grudnia",
        "styczeń luty marzec kwiecień maj czerwiec lipiec sierpień wrzesień październik listopad grudzień",
    ),
    dates(
        "cs",
        "{d}. {m} {y}",
        "{m} {y}",
        "ledna února března dubna května června července srpna září října listopadu prosince",
        "leden únor březen duben květen červen červenec srpen září říjen listopad prosinec",
    ),
    dates(
        "nl",
        "{d} {m} {y}",
        "{m} {y}",
        "januari februari maart april mei juni juli augustus september oktober november december",
        "",
    ),
    dates(
        "sv",
        "{d} {m} {y}",
        "{m} {y}",
        "januari februari mars april maj juni juli augusti september oktober november december",
        "",
    ),
    dates(
        "da",
        "{d}. {m} {y}",
        "{m} {y}",
        "januar februar marts april maj juni juli august september oktober november december",
        "",
    ),
    dates(
        "nb",
        "{d}. {m} {y}",
        "{m} {y}",
        "januar februar mars april mai juni juli august september oktober november desember",
        "",
    ),
    dates(
        "ro",
        "{d} {m} {y}",
        "{m} {y}",
        "ianuarie februarie martie aprilie mai iunie iulie august septembrie octombrie noiembrie decembrie",
        "",
    ),
    dates(
        "tr",
        "{d} {m} {y}",
        "{m} {y}",
        "Ocak Şubat Mart Nisan Mayıs Haziran Temmuz Ağustos Eylül Ekim Kasım Aralık",
        "",
    ),
    dates(
        "ar",
        "{d} {m} {y}",
        "{m} {y}",
        "يناير فبراير مارس أبريل مايو يونيو يوليو أغسطس سبتمبر أكتوبر نوفمبر ديسمبر",
        "",
    ),
    dates("ko", "{y}년 {m}월 {d}일", "{y}년 {m}월", "1 2 3 4 5 6 7 8 9 10 11 12", ""),
];
const CHINESE: Dates = dates("zh", "{y}年{m}月{d}日", "{y}年{m}月", "1 2 3 4 5 6 7 8 9 10 11 12", "");

/// An ISO day (`2026-10-24`) or month (`2026-10`) in the long form of
/// `locale`. Any other text returns `None`.
pub(crate) fn long(iso: &str, locale: &str) -> Option<String> {
    let bytes = iso.as_bytes();
    if !matches!(bytes.len(), 7 | 10)
        || !bytes.iter().enumerate().all(|(i, b)| if matches!(i, 4 | 7) { *b == b'-' } else { b.is_ascii_digit() })
    {
        return None;
    }
    let year: i64 = iso[..4].parse().ok()?;
    let month: usize = iso[5..7].parse().ok()?;
    let day: Option<i64> = iso.get(8..).and_then(|d| d.parse().ok());
    // The year 0 is that of a date left out.
    if year == 0 || !(1..=12).contains(&month) || day.is_some_and(|d| !(1..=31).contains(&d)) {
        return None;
    }
    let tag = normalized(locale);
    let parts = parts(&tag);
    let language = if parts.language == "no" { "nb" } else { parts.language };
    let set = match language {
        "zh" | "ja" => &CHINESE,
        _ => TABLE.iter().find(|t| t.language == language).unwrap_or(&ENGLISH),
    };
    let names = if day.is_none() && !set.alone.is_empty() { set.alone } else { set.months };
    // The Commonwealth writes the day first.
    let first = language == "en" && parts.explicit && !matches!(parts.region, "us" | "ca" | "ph");
    let pattern = match day {
        Some(_) if first => "{d} {m} {y}",
        Some(_) => set.day,
        None => set.month,
    };
    // Arabic without a country, and that of the Emirates, dates in 0–9.
    let digits = match (language, parts.region) {
        ("ar", "" | "ae") if !tag.contains("-u-") => DigitSystem::Latin,
        _ => DigitSystem::resolve(None, locale),
    };
    let number = |n: i64| digits.format(n, "decimal");
    Some(
        pattern
            .replace("{y}", &number(year))
            .replace("{d}", &day.map(number).unwrap_or_default())
            .replace("{m}", &names.split(' ').nth(month - 1)?.replace('_', " ")),
    )
}

#[cfg(test)]
mod tests {
    use super::long;

    #[test]
    fn long_dates_follow_the_language() {
        for (locale, day, month) in [
            ("en", "October 24, 2026", "October 2026"),
            ("en-GB", "24 October 2026", "October 2026"),
            ("es-MX", "24 de octubre de 2026", "octubre de 2026"),
            ("ca", "24 d’octubre del 2026", "octubre del 2026"),
            ("el", "24 Οκτωβρίου 2026", "Οκτώβριος 2026"),
            ("ru", "24 октября 2026 г.", "октябрь 2026 г."),
            ("ja", "2026年10月24日", "2026年10月"),
            ("ar", "24 أكتوبر 2026", "أكتوبر 2026"),
        ] {
            assert_eq!(long("2026-10-24", locale).as_deref(), Some(day));
            assert_eq!(long("2026-10", locale).as_deref(), Some(month));
        }
        assert_eq!(long("2026-10-24", "ar-EG").as_deref(), Some("٢٤ أكتوبر ٢٠٢٦"));
        for text in ["2026", "0000-01-01", "2026-13-01", "24-10-2026", "octubre-26"] {
            assert_eq!(long(text, "es"), None)
        }
    }
}
