//! A page without words or usable art must not disappear in a review.
use super::{Result, Story, Writer};
use std::fmt::Write;

pub(super) enum Page {
    Composed,
    Comic,
    Strip,
}

impl Writer<'_> {
    pub(super) fn empty_page(&mut self, story: &mut Story<'_>, page: Page) -> Result<()> {
        let [composed, comic, strip, see] = words(&self.styles.locale);
        let (name, role) = match page {
            Page::Composed => (composed, "placeholder:composedPage"),
            Page::Comic => (comic, "placeholder:comicPage"),
            Page::Strip => (strip, "placeholder:strip"),
        };
        let runs =
            self.generated_ink(story, &format!("{name} — {see}"), role, r#"<w:i/><w:iCs/><w:color w:val="595959"/>"#)?;
        let width = self.measure(story).max(240);
        let side = r#"w:val="single" w:sz="6" w:space="0" w:color="9A9A9A""#;
        write!(
            self.body,
            r#"<w:tbl><w:tblPr><w:tblW w:w="{width}" w:type="dxa"/><w:jc w:val="center"/><w:tblBorders><w:top {side}/><w:left {side}/><w:bottom {side}/><w:right {side}/><w:insideH w:val="nil"/><w:insideV w:val="nil"/></w:tblBorders><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="{width}"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/><w:shd w:val="clear" w:color="auto" w:fill="F2F2F2"/></w:tcPr><w:p><w:pPr><w:pStyle w:val="Normal"/><w:spacing w:before="60" w:after="60"/><w:ind w:firstLine="0"/><w:jc w:val="center"/></w:pPr>{runs}</w:p></w:tc></w:tr></w:tbl>"#
        )?;
        Ok(())
    }
}

/// The vocabulary of the existing Word interchange, in document order.
fn words(locale: &str) -> [&'static str; 4] {
    match crate::project::label_key(locale).as_str() {
        "af" => ["Saamgestelde bladsy", "Strokiesbladsy", "Strokiesprent", "sien die PDF"],
        "ar" => ["صفحة مركّبة", "صفحة قصص مصوّرة", "شريط مصوّر", "انظر ملف PDF"],
        "be" => ["Макетная старонка", "Старонка комікса", "Комікс-стрып", "гл. PDF"],
        "bg" => ["Оформена страница", "Страница от комикс", "Комикс лента", "вж. PDF"],
        "bn" => ["বিন্যস্ত পৃষ্ঠা", "কমিক পৃষ্ঠা", "কমিক স্ট্রিপ", "PDF দেখুন"],
        "ca" => ["Pàgina composta", "Pàgina de còmic", "Tira de còmic", "vegeu el PDF"],
        "cs" => ["Sázená strana", "Komiksová strana", "Komiksový strip", "viz PDF"],
        "cy" => ["Tudalen gyfansawdd", "Tudalen comig", "Stribed comig", "gweler y PDF"],
        "da" => ["Komponeret side", "Tegneserieside", "Stribe", "se PDF’en"],
        "de" => ["Gestaltete Seite", "Comicseite", "Comicstreifen", "siehe das PDF"],
        "el" => ["Στοιχειοθετημένη σελίδα", "Σελίδα κόμικ", "Κόμικ σε λωρίδα", "δείτε το PDF"],
        "es" => ["Página compuesta", "Página de cómic", "Tira de cómic", "véase el PDF"],
        "et" => ["Küljendatud lehekülg", "Koomiksilehekülg", "Koomiksiriba", "vt PDF-i"],
        "eu" => ["Orrialde konposatua", "Komiki-orrialdea", "Komiki-tira", "ikus PDFa"],
        "fi" => ["Taitettu sivu", "Sarjakuvasivu", "Sarjakuvastrippi", "katso PDF"],
        "fr" => ["Page composée", "Planche de bande dessinée", "Strip de bande dessinée", "voir le PDF"],
        "ga" => ["Leathanach comhdhéanta", "Leathanach greannáin", "Stiall ghreannáin", "féach an PDF"],
        "gl" => ["Páxina composta", "Páxina de banda deseñada", "Tira de banda deseñada", "véxase o PDF"],
        "gu" => ["ગોઠવેલું પાનું", "કૉમિક પાનું", "કૉમિક સ્ટ્રિપ", "PDF જુઓ"],
        "hi" => ["रचित पृष्ठ", "कॉमिक पृष्ठ", "कॉमिक स्ट्रिप", "PDF देखें"],
        "hr" => ["Prelomljena stranica", "Stranica stripa", "Strip u traci", "vidi PDF"],
        "hu" => ["Tördelt oldal", "Képregényoldal", "Képsor", "lásd a PDF-et"],
        "is" => ["Umbrotin síða", "Myndasögusíða", "Myndasögurenningur", "sjá PDF-skjalið"],
        "it" => ["Pagina composta", "Tavola a fumetti", "Striscia a fumetti", "vedi il PDF"],
        "ja" => ["組版ページ", "マンガのページ", "コマ漫画", "PDF を参照"],
        "km" => ["ទំព័ររៀបចំ", "ទំព័ររឿងគំនូរ", "រឿងគំនូរខ្លី", "មើលក្នុង PDF"],
        "kn" => ["ಸಂಯೋಜಿತ ಪುಟ", "ಕಾಮಿಕ್ ಪುಟ", "ಕಾಮಿಕ್ ಪಟ್ಟಿ", "PDF ನೋಡಿ"],
        "ko" => ["조판 페이지", "만화 페이지", "네 컷 만화", "PDF 참조"],
        "la" => ["Pagina composita", "Pagina fabulae pictae", "Fascia fabulae pictae", "vide PDF"],
        "lo" => ["ໜ້າຈັດວາງ", "ໜ້າກາຕູນ", "ກາຕູນຊ່ອງ", "ເບິ່ງໃນ PDF"],
        "lt" => ["Maketuotas puslapis", "Komikso puslapis", "Komikso juosta", "žr. PDF"],
        "lv" => ["Maketēta lappuse", "Komiksa lappuse", "Komiksa josla", "sk. PDF"],
        "mk" => ["Обликувана страница", "Страница од стрип", "Стрип лента", "види PDF"],
        "ml" => ["സംവിധാനം ചെയ്ത പേജ്", "കോമിക് പേജ്", "കോമിക് സ്ട്രിപ്പ്", "PDF കാണുക"],
        "my" => ["ပုံစံချ စာမျက်နှာ", "ကာတွန်း စာမျက်နှာ", "ကာတွန်းအကွက်", "PDF တွင် ကြည့်ပါ"],
        "nb" => ["Komponert side", "Tegneserieside", "Stripe", "se PDF-en"],
        "nn" => ["Komponert side", "Teikneserieside", "Stripe", "sjå PDF-en"],
        "pa" => ["ਜੋੜਿਆ ਪੰਨਾ", "ਕਾਮਿਕ ਪੰਨਾ", "ਕਾਮਿਕ ਸਟ੍ਰਿਪ", "PDF ਦੇਖੋ"],
        "pl" => ["Strona składana", "Strona komiksu", "Pasek komiksowy", "zob. PDF"],
        "pt" => ["Página composta", "Página de quadrinhos", "Tirinha", "veja o PDF"],
        "ro" => ["Pagină compusă", "Pagină de bandă desenată", "Bandă desenată", "vezi PDF-ul"],
        "ru" => ["Макетная страница", "Страница комикса", "Комикс-стрип", "см. PDF"],
        "sk" => ["Sádzaná strana", "Komiksová strana", "Komiksový strip", "pozri PDF"],
        "sl" => ["Oblikovana stran", "Stran stripa", "Stripovski pas", "glej PDF"],
        "sr" => ["Преломљена страница", "Страница стрипа", "Стрип трака", "в. PDF"],
        "sr-latn" => ["Prelomljena strana", "Strana stripa", "Strip u traci", "vidi PDF"],
        "sv" => ["Komponerad sida", "Seriesida", "Tecknad serie", "se PDF:en"],
        "ta" => ["வடிவமைத்த பக்கம்", "படக்கதைப் பக்கம்", "படக்கதைத் துண்டு", "PDF-ஐக் காண்க"],
        "te" => ["కూర్చిన పుట", "కామిక్ పుట", "కామిక్ స్ట్రిప్", "PDF చూడండి"],
        "th" => ["หน้าจัดวาง", "หน้าการ์ตูน", "การ์ตูนช่อง", "ดูใน PDF"],
        "tr" => ["Dizilmiş sayfa", "Çizgi roman sayfası", "Karikatür şeridi", "PDF’e bakın"],
        "uk" => ["Макетна сторінка", "Сторінка коміксу", "Комікс-стрип", "див. PDF"],
        "zh-hans" | "zh-hant" => ["版式页", "漫画页", "条漫", "见 PDF"],
        _ => ["Composed page", "Comic page", "Comic strip", "see the PDF"],
    }
}
