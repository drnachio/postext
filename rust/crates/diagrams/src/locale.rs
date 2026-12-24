//! Numbers and dates as the languages of a book write them.
//!
//! Each language is a row of [`ROWS`]. What a row leaves out is written as
//! in its base language (`pt` for `pt-PT`) or else as in English.
use crate::text::plain;
use std::fmt::Write;

const DAY_MS: f64 = 86_400_000.;

// The fields of a row.
/// Decimal sign, group sign, how digits are grouped (`1` by threes, `2`
/// from five digits on, `i` by twos after the thousands) and the digit zero.
const DIGITS: usize = 1;
const MINUS: usize = 2;
/// A percentage, `#` being the number.
const PERCENT: usize = 3;
/// Months standing alone: `short`, `short=long`, or `short+rest` when the
/// long name is the short one without its full stop and the rest.
const MONTHS: usize = 4;
/// Short months inside a date, where they differ.
const DATED_MONTHS: usize = 5;
/// Weekdays from Sunday, written as the months.
const WEEKDAYS: usize = 6;
// Patterns: `1` day, `2` short month, `3` month of a date, `4` long month,
// `5` and `6` number of the month, plain and with two digits, `7` year,
// `8` hour, `9` minute, `0` half of the day.
const DAY_MONTH: usize = 7;
const MONTH_YEAR: usize = 8;
const FULL: usize = 9;
const YEAR: usize = 10;
const CLOCK: usize = 11;
/// What follows a full date to add its time.
const TIMED: usize = 12;
const HALVES: usize = 13;

#[rustfmt::skip]
const ROWS: &str = "\
en|.,10|-|#%|Jan+uary,Feb+ruary,Mar+ch,Apr+il,May,Jun+e,Jul+y,Aug+ust,Sep+tember,Oct+ober,Nov+ember,Dec+ember||Sun+day,Mon+day,Tue+sday,Wed+nesday,Thu+rsday,Fri+day,Sat+urday|2 1|2 7|2 1, 7|7|8:9|, 8:9 0|AM,PM\n\
es|,.20||#\u{a0}%|ene+ro,feb+rero,mar+zo,abr+il,may+o,jun+io,jul+io,ago+sto,sept+iembre,oct+ubre,nov+iembre,dic+iembre||dom+ingo,lun+es,mar+tes,mié+rcoles,jue+ves,vie+rnes,sáb+ado|1 2||1 2 7|||, 8:9\n\
ca|,.10||#\u{a0}%|gen.+er,febr.+er,març,abr.+il,maig,juny,jul.+iol,ag.+ost,set.+embre,oct.+ubre,nov.+embre,des.+embre|de gen.,de febr.,de març,d’abr.,de maig,de juny,de jul.,d’ag.,de set.,d’oct.,de nov.,de des.|dg.=diumenge,dl.=dilluns,dt.=dimarts,dc.=dimecres,dj.=dijous,dv.=divendres,ds.=dissabte|1 3|2 del 7|1 3 del 7|||, 8:9\n\
fr|,\u{202f}10||#\u{a0}%|janv.+ier,févr.+ier,mars,avr.+il,mai,juin,juil.+let,août,sept.+embre,oct.+obre,nov.+embre,déc.+embre||dim.+anche,lun.+di,mar.+di,mer.+credi,jeu.+di,ven.+dredi,sam.+edi|1 2||1 2 7|||, 8:9\n\
de|,.10||#\u{a0}%|Jan+uar,Feb+ruar,Mär+z,Apr+il,Mai,Jun+i,Jul+i,Aug+ust,Sep+tember,Okt+ober,Nov+ember,Dez+ember|Jan.,Feb.,März,Apr.,Mai,Juni,Juli,Aug.,Sept.,Okt.,Nov.,Dez.|So+nntag,Mo+ntag,Di+enstag,Mi+ttwoch,Do+nnerstag,Fr+eitag,Sa+mstag|1. 3|3 7|1. 3 7|||, 8:9\n\
it|,.20|||gen+naio,feb+braio,mar+zo,apr+ile,mag+gio,giu+gno,lug+lio,ago+sto,set+tembre,ott+obre,nov+embre,dic+embre||dom+enica,lun+edì,mar+tedì,mer+coledì,gio+vedì,ven+erdì,sab+ato|1 2||1 2 7|||, 8:9\n\
pt|,.10|||jan.+eiro,fev.+ereiro,mar.+ço,abr.+il,mai.+o,jun.+ho,jul.+ho,ago.+sto,set.+embro,out.+ubro,nov.+embro,dez.+embro||dom.+ingo,seg.+unda-feira,ter.+ça-feira,qua.+rta-feira,qui.+nta-feira,sex.+ta-feira,sáb.+ado|1 de 2|2 de 7|1 de 2 de 7|||, 8:9\n\
pt-PT|,\u{a0}20|||||domingo,segunda+-feira,terça+-feira,quarta+-feira,quinta+-feira,sexta+-feira,sábado|1/6|6/7|1/6/7\n\
el|,.10|||Ιαν+ουαρίου,Φεβ+ρουαρίου,Μαρ+τίου,Απρ+ιλίου,Μαΐ+ου,Ιουν+ίου,Ιουλ+ίου,Αυγ+ούστου,Σεπ+τεμβρίου,Οκτ+ωβρίου,Νοε+μβρίου,Δεκ+εμβρίου||Κυρ+ιακή,Δευ+τέρα,Τρί+τη,Τετ+άρτη,Πέμ+πτη,Παρ+ασκευή,Σάβ+βατο|1 2||1 2 7||||π.μ.,μ.μ.\n\
ru|,\u{a0}10||#\u{a0}%|янв.+арь,февр.+аль,март,апр.+ель,май,июнь,июль,авг.+уст,сент.+ябрь,окт.+ябрь,нояб.+рь,дек.+абрь|янв.,февр.,мар.,апр.,мая,июн.,июл.,авг.,сент.,окт.,нояб.,дек.|вс=воскресенье,пн=понедельник,вт+орник,ср+еда,чт=четверг,пт=пятница,сб=суббота|1 3|2 7 г.|1 3 7 г.|||, 8:9\n\
zh||||5月=一月,二月,三月,四月,五月,六月,七月,八月,九月,十月,十一月,十二月||周日=星期日,周一=星期一,周二=星期二,周三=星期三,周四=星期四,周五=星期五,周六=星期六|5月1日|7年5月|7年5月1日|7年|| 8:9\n\
zh-Hant||||5月||週日=星期日,週一=星期一,週二=星期二,週三=星期三,週四=星期四,週五=星期五,週六=星期六|||||| 08:9|上午,下午\n\
ja||||5月||日+曜日,月+曜日,火+曜日,水+曜日,木+曜日,金+曜日,土+曜日|5月1日|7年5月|7年5月1日|7年|| 8:9\n\
ko||||5월||일+요일,월+요일,화+요일,수+요일,목+요일,금+요일,토+요일|2 1일|7년 2|7년 2 1일|7년|| 0 8:9|오전,오후\n\
ar||\u{200e}-|#\u{200e}%\u{200e}|يناير,فبراير,مارس,أبريل,مايو,يونيو,يوليو,أغسطس,سبتمبر,أكتوبر,نوفمبر,ديسمبر||الأحد,الاثنين,الثلاثاء,الأربعاء,الخميس,الجمعة,السبت|1 2||1 2 7|||، 8:9 0|ص,م\n\
nl|,.10|||jan+uari,feb+ruari,mrt=maart,apr+il,mei,jun+i,jul+i,aug+ustus,sep+tember,okt+ober,nov+ember,dec+ember||zo+ndag,ma+andag,di+nsdag,wo+ensdag,do+nderdag,vr+ijdag,za+terdag|1 2||1 2 7|||, 8:9\n\
pl|,\u{a0}20|||sty+czeń,lut+y,mar+zec,kwi+ecień,maj,cze+rwiec,lip+iec,sie+rpień,wrz+esień,paź+dziernik,lis+topad,gru+dzień||niedz.+iela,pon.+iedziałek,wt.+orek,śr.+oda,czw.+artek,pt.=piątek,sob.+ota|1 2||1 2 7|||, 8:9\n\
sv|,\u{a0}10|−|#\u{a0}%|jan.+uari,feb.+ruari,mars,apr.+il,maj,juni,juli,aug.+usti,sep.+tember,okt.+ober,nov.+ember,dec.+ember||sön+dag,mån+dag,tis+dag,ons+dag,tors+dag,fre+dag,lör+dag|1 2||1 2 7||| 8:9\n\
da|,.10||#\u{a0}%|jan.+uar,feb.+ruar,mar.+ts,apr.+il,maj,jun.+i,jul.+i,aug.+ust,sep.+tember,okt.+ober,nov.+ember,dec.+ember||søn.+dag,man.+dag,tirs.+dag,ons.+dag,tors.+dag,fre.+dag,lør.+dag|1. 2||1. 2 7||8.9|, 8.9\n\
nb|,\u{a0}10|−|#\u{a0}%|jan+uar,feb+ruar,mar+s,apr+il,mai,jun+i,jul+i,aug+ust,sep+tember,okt+ober,nov+ember,des+ember|jan.,feb.,mars,apr.,mai,juni,juli,aug.,sep.,okt.,nov.,des.|søn.+dag,man.+dag,tir.+sdag,ons.+dag,tor.+sdag,fre.+dag,lør.+dag|1. 3|3 7|1. 3 7|||, 8:9\n\
fi|,\u{a0}10|−|#\u{a0}%|tammi+kuu,helmi+kuu,maalis+kuu,huhti+kuu,touko+kuu,kesä+kuu,heinä+kuu,elo+kuu,syys+kuu,loka+kuu,marras+kuu,joulu+kuu||su+nnuntai,ma+anantai,ti+istai,ke+skiviikko,to+rstai,pe+rjantai,la+uantai|1.5.||1.5.7||8.9| klo 8.9\n\
cs|,\u{a0}10||#\u{a0}%|led+en,úno+r,bře+zen,dub+en,kvě+ten,čvn=červen,čvc=červenec,srp+en,zář+í,říj+en,lis+topad,pro+sinec||ne+děle,po+ndělí,út+erý,st+ředa,čt+vrtek,pá+tek,so+bota|1. 5.|4 7|1. 5. 7||| 8:9\n\
sk|,\u{a0}10||#\u{a0}%|jan+uár,feb+ruár,mar+ec,apr+íl,máj,jún,júl,aug+ust,sep+tember,okt+óber,nov+ember,dec+ember||ne+deľa,po+ndelok,ut+orok,st+reda,št+vrtok,pi+atok,so+bota|1. 5.|5/7|1. 5. 7|||, 8:9\n\
tr|,.10||%#|Oca+k,Şub+at,Mar+t,Nis+an,May+ıs,Haz+iran,Tem+muz,Ağu+stos,Eyl+ül,Eki+m,Kas+ım,Ara+lık||Paz+ar,Pzt=Pazartesi,Sal+ı,Çar+şamba,Per+şembe,Cum+a,Cmt=Cumartesi|1 2||1 2 7||| 8:9\n\
uk|,\u{a0}10|||січ.+ень,лют.+ий,бер.+езень,квіт.+ень,трав.+ень,черв.+ень,лип.+ень,серп.+ень,вер.+есень,жовт.+ень,лист.+опад,груд.+ень||нд=неділя,пн=понеділок,вт=вівторок,ср=середа,чт=четвер,пт=пʼятниця,сб=субота|1 2|2 7 р.|1 2 7 р.|||, 8:9\n\
ro|,.10||#\u{a0}%|ian.+uarie,feb.+ruarie,mar.+tie,apr.+ilie,mai,iun.+ie,iul.+ie,aug.+ust,sept.+embrie,oct.+ombrie,nov.=noiembrie,dec.+embrie||dum.+inică,lun.+i,mar.+ți,mie.+rcuri,joi,vin.+eri,sâm.+bătă|1 2||1 2 7|||, 8:9\n\
hu|,\u{a0}20|||jan.+uár,febr.+uár,márc.+ius,ápr.+ilis,máj.+us,jún.+ius,júl.+ius,aug.+usztus,szept.+ember,okt.+óber,nov.+ember,dec.+ember||V=vasárnap,H=hétfő,K=kedd,Sze=szerda,Cs=csütörtök,P=péntek,Szo=szombat|2 1.|7. 2|7. 2 1.|7.|| 8:9\n\
bg|,\u{a0}20|||6=януари,февруари,март,април,май,юни,юли,август,септември,октомври,ноември,декември||нд=неделя,пн=понеделник,вт+орник,ср+яда,чт=четвъртък,пт=петък,сб=събота|1.6|6.7 г.|1.6.7 г.|7 г.||, 8:9\n\
hr|,.10|−|#\u{a0}%|sij+ečanj,velj+ača,ožu+jak,tra+vanj,svi+banj,lip+anj,srp+anj,kol+ovoz,ruj+an,lis+topad,stu+deni,pro+sinac||ned+jelja,pon+edjeljak,uto+rak,sri+jeda,čet+vrtak,pet+ak,sub+ota|1. 2|2 7.|1. 2 7.|7.|| 8:9\n\
he||\u{200e}-||ינו׳+אר,פבר׳+ואר,מרץ,אפר׳+יל,מאי,יוני,יולי,אוג׳+וסט,ספט׳+מבר,אוק׳+טובר,נוב׳+מבר,דצמ׳+בר||יום א׳=יום ראשון,יום ב׳=יום שני,יום ג׳=יום שלישי,יום ד׳=יום רביעי,יום ה׳=יום חמישי,יום ו׳=יום שישי,שבת=יום שבת|1 ב2||1 ב2 7|||, 8:9\n\
fa|٫٬1۰|\u{200e}−|#٪|فروردین,اردیبهشت,خرداد,تیر,مرداد,شهریور,مهر,آبان,آذر,دی,بهمن,اسفند||یکشنبه,دوشنبه,سه\u{200c}شنبه,چهارشنبه,پنجشنبه,جمعه,شنبه|1 2||1 2 7|||، 8:9\n\
hi|.,i0|||जन॰+वरी,फ़र॰+वरी,मार्च,अप्रैल,मई,जून,जुल॰+ाई,अग॰+स्त,सित॰+ंबर,अक्टू॰+बर,नव॰+ंबर,दिस॰+ंबर||रवि+वार,सोम+वार,मंगल+वार,बुध+वार,गुरु+वार,शुक्र+वार,शनि+वार|1 2||1 2 7||||am,pm\n\
eu|,.10|−|%\u{a0}#|urt.+arrila,ots.+aila,mar.+txoa,api.+rila,mai.+atza,eka.+ina,uzt.+aila,abu.+ztua,ira.+ila,urr.+ia,aza.+roa,abe.+ndua||ig.+andea,al.=astelehena,ar.=asteartea,az.=asteazkena,og.=osteguna,or.=ostirala,lr.=larunbata|2 1(a)|7 2|7 2 1(a)||| (8:9)\n\
gl|,.10||#\u{a0}%|xan.+eiro,feb.+reiro,mar.+zo,abr.+il,maio,xuño,xul.+lo,ago.+sto,set.+embro,out.+ubro,nov.+embro,dec.+embro||dom.+ingo,luns,mar.+tes,mér.+cores,xov.+es,ven.+res,sáb.+ado|1 de 2|2 de 7|1 de 2 de 7|||, 8:9\n\
en-GB||||Jan+uary,Feb+ruary,Mar+ch,Apr+il,May,Jun+e,Jul+y,Aug+ust,Sept+ember,Oct+ober,Nov+ember,Dec+ember|||1 2||1 2 7|||, 8:9\n\
es-MX|.,10||#%|ene+ro,feb+rero,mar+zo,abr+il,may+o,jun+io,jul+io,ago+sto,sep+tiembre,oct+ubre,nov+iembre,dic+iembre||||||||, 8:9 0|a.m.,p.m.\n\
fr-CA|,\u{a0}10|||janv.+ier,févr.+ier,mars,avr.+il,mai,juin,juill.+et,août,sept.+embre,oct.+obre,nov.+embre,déc.+embre|||||||8 h 9|, 8 h 9\n\
de-CH|.'10||#%\n\
ar-EG|٫٬1٠|\u{61c}-|#٪\u{61c}";

/// What is printed of a date.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Date {
    Month,
    LongMonth,
    Weekday,
    LongWeekday,
    /// Hours and minutes of a day of 24 hours.
    Clock,
    DayMonth,
    MonthYear,
    Year,
    Full,
    FullTime,
}

/// A day of the Gregorian calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Civil {
    pub year: i64,
    /// From 0 to 11.
    pub month: usize,
    pub day: i64,
    /// From 0, a Sunday.
    pub weekday: usize,
}

/// Days from 1970 to an instant, within the days that a script can hold.
fn days(ms: f64) -> i64 {
    (ms / DAY_MS).floor().clamp(-1e8, 1e8) as i64
}

/// The day that holds an instant.
pub(crate) fn civil(ms: f64) -> Civil {
    let days = days(ms);
    // Years are counted from March, so that a leap day ends its year.
    let from = days + 719_468;
    let era = from.div_euclid(146_097);
    let of_era = from.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    Civil {
        year: year + era * 400 + i64::from(month >= 10),
        month: ((month + 2) % 12) as usize,
        day: of_year - (153 * month + 2) / 5 + 1,
        weekday: (days.rem_euclid(7) + 4) as usize % 7,
    }
}

/// Year, month from 0 and day of the Persian calendar.
fn persian(ms: f64) -> (i64, usize, i64) {
    let days = days(ms) + 492_268;
    let year = 1 + (33 * days + 3).div_euclid(12_053);
    let of_year = days - 365 * (year - 1) - (8 * year + 21).div_euclid(33);
    let month = if of_year < 216 { of_year / 31 } else { (of_year - 6) / 30 };
    (year, month as usize, of_year - month * 30 - month.min(6) + 1)
}

/// The rows a language is looked up in, its own first.
struct Locale([&'static str; 3]);

fn row(tag: &str) -> Option<&'static str> {
    ROWS.lines().find(|r| r.strip_prefix(tag).is_some_and(|r| r.starts_with('|')))
}

impl Locale {
    fn of(language: &str) -> Self {
        let tag = language.to_ascii_lowercase();
        let mut parts = tag.split(['-', '_']);
        let base = match parts.next().unwrap_or_default() {
            "no" | "nn" => "nb",
            "iw" => "he",
            base => base,
        };
        // Extensions follow a single letter.
        let parts: Vec<&str> = parts.take_while(|p| p.len() > 1).collect();
        let script = parts.first().copied().filter(|p| p.len() == 4);
        let region = parts.iter().copied().find(|p| p.len() == 2 || p.len() == 3 && p.as_bytes()[0].is_ascii_digit());
        let variant = match (base, region.unwrap_or_default()) {
            ("zh", _) if script == Some("hant") => "zh-Hant",
            ("zh", "tw" | "hk" | "mo") if script.is_none() => "zh-Hant",
            (_, "") => "",
            ("en", "us" | "as" | "gu" | "mh" | "mp" | "ph" | "pr" | "um" | "vi" | "ca" | "jp" | "bi") => "",
            ("en", _) => "en-GB",
            ("es", "mx" | "us" | "cu" | "do" | "419") => "es-MX",
            ("fr", "ca") => "fr-CA",
            ("de", "ch" | "li") => "de-CH",
            ("pt", region) if region != "br" => "pt-PT",
            // The Maghreb, the Emirates and the world write 0-9.
            ("ar", region) if !matches!(region, "ae" | "eh" | "001" | "dz" | "tn" | "ly" | "ma") => "ar-EG",
            _ => "",
        };
        let english = row("en").unwrap_or_default();
        let base = row(base).unwrap_or(english);
        Self([row(variant).unwrap_or(base), base, english])
    }

    fn get(&self, field: usize) -> &'static str {
        self.0.iter().filter_map(|r| r.split('|').nth(field)).find(|f| !f.is_empty()).unwrap_or_default()
    }

    fn name(&self, field: usize, n: usize, long: bool) -> String {
        let all = self.get(field);
        if let Some(all) = all.strip_prefix(['5', '6']) {
            // Months that are a number and a sign.
            let digits = if self.get(MONTHS).starts_with('6') { 2 } else { 1 };
            let (sign, names) = all.split_once('=').unwrap_or((all, ""));
            return match names.split(',').nth(n).filter(|s| long && !s.is_empty()) {
                Some(name) => name.into(),
                None => format!("{:0digits$}{sign}", n + 1),
            };
        }
        let name = all.split(',').nth(n).unwrap_or_default();
        if let Some((short, rest)) = name.split_once('+') {
            if long { format!("{}{rest}", short.trim_end_matches(['.', '॰', '׳'])) } else { short.into() }
        } else {
            let (short, whole) = name.split_once('=').unwrap_or((name, name));
            if long { whole } else { short }.into()
        }
    }

    /// Put the digits of the language in the place of 0-9.
    fn own_digits(&self, text: String) -> String {
        match self.get(DIGITS).chars().nth(3) {
            Some(zero) if zero != '0' => text
                .chars()
                .map(|c| c.to_digit(10).and_then(|d| char::from_u32(zero as u32 + d)).unwrap_or(c))
                .collect(),
            _ => text,
        }
    }

    fn number(&self, decimal: &Decimal) -> String {
        let mut signs = self.get(DIGITS).chars();
        let mut sign = || signs.next().unwrap_or_default();
        let (point, group, kind) = (sign(), sign(), sign());
        let whole = &decimal.whole;
        let grouped = whole.len() > if kind == '2' { 4 } else { 3 };
        let mut out = String::new();
        for (i, digit) in whole.chars().enumerate() {
            let left = whole.len() - i;
            let starts = if kind == 'i' && left > 3 { left % 2 == 1 } else { left.is_multiple_of(3) };
            if grouped && i > 0 && starts {
                out.push(group);
            }
            out.push(digit);
        }
        if !decimal.part.is_empty() {
            out.push(point);
            out += &decimal.part;
        }
        self.own_digits(out)
    }

    fn date(&self, ms: f64, what: Date) -> String {
        let day = civil(ms);
        let pattern = match what {
            Date::Month => "2",
            Date::LongMonth => "4",
            Date::Weekday => return self.name(WEEKDAYS, day.weekday, false),
            Date::LongWeekday => return self.name(WEEKDAYS, day.weekday, true),
            Date::Clock => self.get(CLOCK),
            Date::DayMonth => self.get(DAY_MONTH),
            Date::MonthYear => self.get(MONTH_YEAR),
            Date::Year => self.get(YEAR),
            Date::Full | Date::FullTime => self.get(FULL),
        };
        let timed = if what == Date::FullTime { self.get(TIMED) } else { "" };
        let (year, month, date) = if self.0[1].starts_with("fa|") {
            persian(ms)
        } else {
            // The year before 1 is the first one before Christ.
            (if day.year > 0 { day.year } else { 1 - day.year }, day.month, day.day)
        };
        // Years before the first of the Persian calendar.
        let year = if year < 0 { format!("{}{}", self.get(MINUS), -year) } else { year.to_string() };
        let minutes = ((ms - (ms / DAY_MS).floor() * DAY_MS) / 60_000.) as usize;
        let hour = minutes / 60;
        let mut out = String::new();
        for c in pattern.chars().chain(timed.chars()) {
            match c {
                '0' => out += self.get(HALVES).split(',').nth(hour / 12).unwrap_or_default(),
                '1' => write!(out, "{date}").unwrap(),
                '2' => out += &self.name(MONTHS, month, false),
                '3' => out += &self.name(DATED_MONTHS, month, false),
                '4' => out += &self.name(MONTHS, month, true),
                '5' => write!(out, "{}", month + 1).unwrap(),
                '6' => write!(out, "{:02}", month + 1).unwrap(),
                '7' => out += &year,
                '8' if timed.contains('0') => write!(out, "{:02}", (hour + 11) % 12 + 1).unwrap(),
                '8' => write!(out, "{hour:02}").unwrap(),
                '9' => write!(out, "{:02}", minutes % 60).unwrap(),
                c => out.push(c),
            }
        }
        self.own_digits(out)
    }
}

/// A number written out and rounded half away from zero.
struct Decimal {
    negative: bool,
    whole: String,
    part: String,
}

impl Decimal {
    /// `n` with its point moved `shift` places to the right and at most
    /// `digits` after it.
    fn new(n: f64, shift: usize, digits: usize) -> Self {
        let text = plain(n.abs());
        let (whole, part) = text.split_once('.').unwrap_or((&text, ""));
        let mut all: Vec<u8> = whole.bytes().chain(part.bytes()).map(|b| b - b'0').collect();
        let mut point = whole.len() + shift;
        all.resize(all.len().max(point), 0);
        let keep = point + digits;
        let up = all.get(keep).is_some_and(|d| *d >= 5);
        all.truncate(keep);
        if up {
            match all.iter().rposition(|d| *d < 9) {
                Some(i) => {
                    all[i] += 1;
                    all[i + 1..].fill(0);
                }
                None => {
                    all.fill(0);
                    all.insert(0, 1);
                    point += 1;
                }
            }
        }
        let write = |digits: &[u8]| digits.iter().map(|d| char::from(b'0' + d)).collect::<String>();
        let (whole, part) = all.split_at(point);
        let (whole, part) = (write(whole), write(part));
        let whole = whole.trim_start_matches('0');
        Self {
            negative: n.is_sign_negative(),
            whole: if whole.is_empty() { "0" } else { whole }.into(),
            part: part.trim_end_matches('0').into(),
        }
    }
}

/// A date as a language writes it. Every date is one of UTC.
pub(crate) fn date(ms: f64, language: &str, what: Date) -> String {
    if ms.abs() <= 1e8 * DAY_MS { Locale::of(language).date(ms, what) } else { String::new() }
}

/// A date with a short month, and its time of day.
pub(crate) fn short_date(ms: f64, language: &str, time: bool) -> String {
    date(ms, language, if time { Date::FullTime } else { Date::Full })
}

fn signed(n: f64, language: &str, shift: usize, digits: usize) -> String {
    let locale = Locale::of(language);
    let (negative, number) = if n.is_finite() {
        let n = Decimal::new(n, shift, digits);
        (n.negative, locale.number(&n))
    } else {
        (n < 0., if n.is_nan() { "NaN" } else { "∞" }.into())
    };
    let number = if shift > 0 { locale.get(PERCENT).replace('#', &number) } else { number };
    if negative { format!("{}{number}", locale.get(MINUS)) } else { number }
}

/// A number with at most `digits` decimals.
pub(crate) fn number(n: f64, language: &str, digits: usize) -> String {
    signed(n, language, 0, digits)
}

/// A share of 1 as a percentage with at most `digits` decimals.
pub(crate) fn percent(share: f64, language: &str, digits: usize) -> String {
    signed(share, language, 2, digits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_write_numbers_their_way() {
        let all = [("en", "12,345.68"), ("es", "12.345,68"), ("de-CH", "12'345.68"), ("ar-EG", "١٢٬٣٤٥٫٦٨")];
        for (language, text) in all {
            assert_eq!(number(12345.675, language, 2), text);
        }
        assert_eq!(number(1234., "es", 2), "1234");
        assert_eq!(number(1234567., "hi", 0), "12,34,567");
        assert_eq!(number(-1.5, "sv", 1), "−1,5");
        assert_eq!((percent(0.525, "fr", 0), percent(0.5, "tr", 0)), ("53\u{a0}%".into(), "%50".into()));
        assert_eq!(number(0.999, "xx", 1), "1");
    }

    #[test]
    fn languages_write_dates_their_way() {
        // Tuesday 5 March 2024, 13:07.
        let at = 1_709_644_020_000.;
        let all = [
            ("en", "Mar 5, 2024, 01:07 PM"),
            ("en-AU", "5 Mar 2024, 13:07"),
            ("ca", "5 de març del 2024, 13:07"),
            ("bg", "5.03.2024 г., 13:07"),
            ("zh-TW", "2024年3月5日 下午01:07"),
            ("fa", "۱۵ اسفند ۱۴۰۲، ۱۳:۰۷"),
        ];
        for (language, text) in all {
            assert_eq!(short_date(at, language, true), text);
        }
        assert_eq!(date(at, "de", Date::LongMonth), "März");
        assert_eq!(date(at, "pt-PT", Date::LongWeekday), "terça-feira");
        assert_eq!(date(at, "bg", Date::Month), "03");
        assert_eq!(short_date(f64::NAN, "en", false), "");
        assert_eq!(date(f64::MAX, "fa", Date::Clock), "");
    }
}
