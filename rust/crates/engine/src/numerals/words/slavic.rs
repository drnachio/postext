//! The Slavic languages written in Cyrillic. A stem takes the endings of its
//! language, and a slash separates forms that do not.
use super::Gender;

pub(super) struct Words {
    /// The gender of the noun a chapter is counted with: глава, розділ.
    pub(super) heading: Gender,
    one: [&'static str; 3],
    two: [&'static str; 3],
    /// From 3 to 19, then the tens from 20 and the hundreds.
    small: &'static str,
    tens: &'static str,
    hundreds: &'static str,
    /// As one, as two to four and as five or more are counted.
    thousand: [&'static str; 3],
    /// A single thousand is said without its one.
    bare_thousand: bool,
    and: bool,
    endings: [&'static str; 3],
    ordinals: &'static str,
    ordinal_tens: &'static str,
    ordinal_hundreds: &'static str,
}

const RU: Words = Words {
    heading: Gender::Feminine,
    one: ["один", "одна", "одно"],
    two: ["два", "две", "два"],
    small: "три четыре пять шесть семь восемь девять десять одиннадцать двенадцать тринадцать четырнадцать \
        пятнадцать шестнадцать семнадцать восемнадцать девятнадцать",
    tens: "двадцать тридцать сорок пятьдесят шестьдесят семьдесят восемьдесят девяносто",
    hundreds: "сто двести триста четыреста пятьсот шестьсот семьсот восемьсот девятьсот",
    thousand: ["тысяча", "тысячи", "тысяч"],
    bare_thousand: false,
    and: false,
    endings: ["ый", "ая", "ое"],
    ordinals: "перв второй/вторая/второе третий/третья/третье четвёрт пят шестой/шестая/шестое седьмой/седьмая/седьмое \
        восьмой/восьмая/восьмое девят десят одиннадцат двенадцат тринадцат четырнадцат пятнадцат шестнадцат \
        семнадцат восемнадцат девятнадцат",
    ordinal_tens: "двадцат тридцат сороковой/сороковая/сороковое пятидесят шестидесят семидесят восьмидесят девяност",
    ordinal_hundreds: "сот двухсот трёхсот четырёхсот пятисот шестисот семисот восьмисот девятисот",
};

const UK: Words = Words {
    heading: Gender::Masculine,
    one: ["один", "одна", "одне"],
    two: ["два", "дві", "два"],
    small: "три чотири п’ять шість сім вісім дев’ять десять одинадцять дванадцять тринадцять чотирнадцять \
        п’ятнадцять шістнадцять сімнадцять вісімнадцять дев’ятнадцять",
    tens: "двадцять тридцять сорок п’ятдесят шістдесят сімдесят вісімдесят дев’яносто",
    hundreds: "сто двісті триста чотириста п’ятсот шістсот сімсот вісімсот дев’ятсот",
    thousand: ["тисяча", "тисячі", "тисяч"],
    bare_thousand: false,
    and: false,
    endings: ["ий", "а", "е"],
    ordinals: "перш друг третій/третя/третє четверт п’ят шост сьом восьм дев’ят десят одинадцят дванадцят тринадцят \
        чотирнадцят п’ятнадцят шістнадцят сімнадцят вісімнадцят дев’ятнадцят",
    ordinal_tens: "двадцят тридцят сороков п’ятдесят шістдесят сімдесят вісімдесят дев’яност",
    ordinal_hundreds: "сот двохсот трьохсот чотирьохсот п’ятисот шестисот семисот восьмисот дев’ятисот",
};

const BE: Words = Words {
    heading: Gender::Masculine,
    one: ["адзін", "адна", "адно"],
    two: ["два", "дзве", "два"],
    small: "тры чатыры пяць шэсць сем восем дзевяць дзесяць адзінаццаць дванаццаць трынаццаць чатырнаццаць \
        пятнаццаць шаснаццаць семнаццаць васямнаццаць дзевятнаццаць",
    tens: "дваццаць трыццаць сорак пяцьдзясят шэсцьдзясят семдзесят восемдзесят дзевяноста",
    hundreds: "сто дзвесце трыста чатырыста пяцьсот шэсцьсот семсот восемсот дзевяцьсот",
    thousand: ["тысяча", "тысячы", "тысяч"],
    bare_thousand: false,
    and: false,
    endings: ["ы", "ая", "ае"],
    ordinals: "перш другі/другая/другое трэці/трэцяя/трэцяе чацвёрт пят шост сём восьм дзявят дзясят адзінаццат \
        дванаццат трынаццат чатырнаццат пятнаццат шаснаццат семнаццат васямнаццат дзевятнаццат",
    ordinal_tens: "дваццат трыццат саракавы/саракавая/саракавое пяцідзясят шасцідзясят сямідзясят васьмідзясят дзевяност",
    ordinal_hundreds: "сот двухсот трохсот чатырохсот пяцісот шасцісот сямісот васьмісот дзевяцісот",
};

const BG: Words = Words {
    heading: Gender::Feminine,
    one: ["един", "една", "едно"],
    two: ["два", "две", "две"],
    small: "три четири пет шест седем осем девет десет единадесет дванадесет тринадесет четиринадесет петнадесет \
        шестнадесет седемнадесет осемнадесет деветнадесет",
    tens: "двадесет тридесет четиридесет петдесет шестдесет седемдесет осемдесет деветдесет",
    hundreds: "сто двеста триста четиристотин петстотин шестстотин седемстотин осемстотин деветстотин",
    thousand: ["хиляда", "хиляди", "хиляди"],
    bare_thousand: true,
    and: true,
    endings: ["и", "а", "о"],
    ordinals: "първ втор трет четвърт пет шест седм осм девет десет единадесет дванадесет тринадесет четиринадесет \
        петнадесет шестнадесет седемнадесет осемнадесет деветнадесет",
    ordinal_tens: "двадесет тридесет четиридесет петдесет шестдесет седемдесет осемдесет деветдесет",
    ordinal_hundreds: "стотен/стотна/стотно двустотен/двустотна/двустотно тристотен/тристотна/тристотно \
        четиристотен/четиристотна/четиристотно петстотен/петстотна/петстотно шестстотен/шестстотна/шестстотно \
        седемстотен/седемстотна/седемстотно осемстотен/осемстотна/осемстотно \
        деветстотен/деветстотна/деветстотно",
};

const SR: Words = Words {
    heading: Gender::Neuter,
    one: ["један", "једна", "једно"],
    two: ["два", "две", "два"],
    small: "три четири пет шест седам осам девет десет једанаест дванаест тринаест четрнаест петнаест шеснаест \
        седамнаест осамнаест деветнаест",
    tens: "двадесет тридесет четрдесет педесет шездесет седамдесет осамдесет деведесет",
    hundreds: "сто двеста триста четиристо петсто шестсто седамсто осамсто деветсто",
    thousand: ["хиљаду", "хиљаде", "хиљада"],
    bare_thousand: true,
    and: false,
    endings: ["и", "а", "о"],
    ordinals: "прв друг трећи/трећа/треће четврт пет шест седм осм девет десет једанаест дванаест тринаест четрнаест \
        петнаест шеснаест седамнаест осамнаест деветнаест",
    ordinal_tens: "двадесет тридесет четрдесет педесет шездесет седамдесет осамдесет деведесет",
    ordinal_hundreds: "стот двестот тристот четиристот петстот шестстот седамстот осамстот деветстот",
};

const MK: Words = Words {
    heading: Gender::Neuter,
    one: ["еден", "една", "едно"],
    two: ["два", "две", "две"],
    small: "три четири пет шест седум осум девет десет единаесет дванаесет тринаесет четиринаесет петнаесет \
        шеснаесет седумнаесет осумнаесет деветнаесет",
    tens: "дваесет триесет четириесет педесет шеесет седумдесет осумдесет деведесет",
    hundreds: "сто двесте триста четиристотини петстотини шестотини седумстотини осумстотини деветстотини",
    thousand: ["илјада", "илјади", "илјади"],
    bare_thousand: true,
    and: true,
    endings: ["и", "а", "о"],
    ordinals: "прв/прва/прво втор/втора/второ трет/трета/трето четврт/четврта/четврто петт шест седм осм деветт десетт \
        единаесетт дванаесетт тринаесетт четиринаесетт петнаесетт шеснаесетт седумнаесетт осумнаесетт \
        деветнаесетт",
    ordinal_tens: "дваесетт триесетт четириесетт педесетт шеесетт седумдесетт осумдесетт деведесетт",
    ordinal_hundreds: "стот двестот тристот четиристот петстот шестстот седумстот осумстот деветстот",
};

pub(super) fn words(language: &str) -> Option<&'static Words> {
    Some(match language {
        "ru" => &RU,
        "uk" => &UK,
        "be" => &BE,
        "bg" => &BG,
        "sr" => &SR,
        "mk" => &MK,
        _ => return None,
    })
}

fn word(list: &'static str, i: usize) -> &'static str {
    list.split(' ').nth(i).unwrap_or_default()
}

impl Words {
    fn below_1000(&self, n: usize, gender: Gender, out: &mut Vec<&str>) {
        let (hundreds, mut rest) = (n / 100, n % 100);
        if hundreds > 0 {
            out.push(word(self.hundreds, hundreds - 1));
        }
        if rest >= 20 {
            out.push(word(self.tens, rest / 10 - 2));
            rest %= 10;
        }
        match rest {
            0 => (),
            1 => out.push(self.one[gender.index()]),
            2 => out.push(self.two[gender.index()]),
            _ => out.push(word(self.small, rest - 3)),
        }
    }

    /// One "and" a number, before its last word, where the language says it.
    fn join(&self, words: &[&str]) -> String {
        match words.split_last() {
            Some((last, head)) if self.and && !head.is_empty() => format!("{} и {last}", head.join(" ")),
            _ => words.join(" "),
        }
    }

    pub(super) fn cardinal(&self, n: usize, gender: Gender) -> String {
        let k = n / 1000;
        let head = if k == 1 && self.bare_thousand {
            self.thousand[0].to_owned()
        } else if k > 0 {
            let mut words = Vec::new();
            self.below_1000(k, Gender::Feminine, &mut words);
            let form = match (k % 100, k % 10) {
                (11..20, _) => 2,
                (_, 1) => 0,
                (_, 2..5) => 1,
                _ => 2,
            };
            format!("{} {}", self.join(&words), self.thousand[form])
        } else {
            String::new()
        };
        let mut words = Vec::new();
        if k > 0 {
            words.push(head.as_str());
        }
        self.below_1000(n % 1000, gender, &mut words);
        self.join(&words)
    }

    /// Only the last word of the number is an ordinal.
    pub(super) fn ordinal(&self, n: usize, gender: Gender) -> String {
        let i = gender.index();
        let form = |stem: &str| match stem.split_once('/') {
            Some(_) => stem.split('/').nth(i).unwrap_or(stem).to_owned(),
            None => format!("{stem}{}", self.endings[i]),
        };
        let (hundreds, rest) = (n / 100, n % 100);
        let mut head = Vec::new();
        if hundreds > 0 && rest > 0 {
            head.push(word(self.hundreds, hundreds - 1));
        }
        let last = match (rest / 10, rest % 10) {
            (0, 0) => form(word(self.ordinal_hundreds, hundreds - 1)),
            (0 | 1, _) => form(word(self.ordinals, rest - 1)),
            (tens, 0) => form(word(self.ordinal_tens, tens - 2)),
            (tens, unit) => {
                head.push(word(self.tens, tens - 2));
                form(word(self.ordinals, unit - 1))
            }
        };
        head.push(&last);
        self.join(&head)
    }
}
