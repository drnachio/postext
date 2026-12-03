// Number words of the Slavic languages written in Cyrillic (#1747).

/** Russian, Ukrainian, Belarusian, Bulgarian, Serbian, Macedonian. */
export type SlavicLanguage = 'ru' | 'uk' | 'be' | 'bg' | 'sr' | 'mk';
export type SlavicGender = 'masculine' | 'feminine' | 'neuter';

const w = (s: string): string[] => s.split(' ');

interface SlavicWords {
  /** One and two in the three genders. */
  one: [string, string, string];
  two: [string, string, string];
  /** 3…19. */
  small: string[];
  /** 20…90. */
  tens: string[];
  /** 100…900. */
  hundreds: string[];
  /** Thousand as one, as two to four and as five or more are counted. */
  thousand: [string, string, string];
  /** "one thousand" is said without its one (Serbian, Bulgarian…). */
  bareThousand?: boolean;
  /** Whether "and" goes before the last word of a number. */
  and?: string;
  /** Endings of a regular ordinal. */
  endings: [string, string, string];
  /** Ordinals as their stems, 1…19, then the tens, then the hundreds: a stem takes
   *  `endings`; `m/f/n` spells the three forms. */
  ordinals: string[];
  ordinalTens: string[];
  ordinalHundreds: string[];
}

const WORDS: Readonly<Record<SlavicLanguage, SlavicWords>> = {
  ru: {
    one: ['один', 'одна', 'одно'], two: ['два', 'две', 'два'],
    small: w('три четыре пять шесть семь восемь девять десять одиннадцать двенадцать тринадцать четырнадцать пятнадцать шестнадцать семнадцать восемнадцать девятнадцать'),
    tens: w('двадцать тридцать сорок пятьдесят шестьдесят семьдесят восемьдесят девяносто'),
    hundreds: w('сто двести триста четыреста пятьсот шестьсот семьсот восемьсот девятьсот'),
    thousand: ['тысяча', 'тысячи', 'тысяч'],
    endings: ['ый', 'ая', 'ое'],
    ordinals: w('перв второй/вторая/второе третий/третья/третье четвёрт пят шестой/шестая/шестое седьмой/седьмая/седьмое восьмой/восьмая/восьмое девят десят одиннадцат двенадцат тринадцат четырнадцат пятнадцат шестнадцат семнадцат восемнадцат девятнадцат'),
    ordinalTens: w('двадцат тридцат сороковой/сороковая/сороковое пятидесят шестидесят семидесят восьмидесят девяност'),
    ordinalHundreds: w('сот двухсот трёхсот четырёхсот пятисот шестисот семисот восьмисот девятисот'),
  },
  uk: {
    one: ['один', 'одна', 'одне'], two: ['два', 'дві', 'два'],
    small: w('три чотири п’ять шість сім вісім дев’ять десять одинадцять дванадцять тринадцять чотирнадцять п’ятнадцять шістнадцять сімнадцять вісімнадцять дев’ятнадцять'),
    tens: w('двадцять тридцять сорок п’ятдесят шістдесят сімдесят вісімдесят дев’яносто'),
    hundreds: w('сто двісті триста чотириста п’ятсот шістсот сімсот вісімсот дев’ятсот'),
    thousand: ['тисяча', 'тисячі', 'тисяч'],
    endings: ['ий', 'а', 'е'],
    ordinals: w('перш друг третій/третя/третє четверт п’ят шост сьом восьм дев’ят десят одинадцят дванадцят тринадцят чотирнадцят п’ятнадцят шістнадцят сімнадцят вісімнадцят дев’ятнадцят'),
    ordinalTens: w('двадцят тридцят сороков п’ятдесят шістдесят сімдесят вісімдесят дев’яност'),
    ordinalHundreds: w('сот двохсот трьохсот чотирьохсот п’ятисот шестисот семисот восьмисот дев’ятисот'),
  },
  be: {
    one: ['адзін', 'адна', 'адно'], two: ['два', 'дзве', 'два'],
    small: w('тры чатыры пяць шэсць сем восем дзевяць дзесяць адзінаццаць дванаццаць трынаццаць чатырнаццаць пятнаццаць шаснаццаць семнаццаць васямнаццаць дзевятнаццаць'),
    tens: w('дваццаць трыццаць сорак пяцьдзясят шэсцьдзясят семдзесят восемдзесят дзевяноста'),
    hundreds: w('сто дзвесце трыста чатырыста пяцьсот шэсцьсот семсот восемсот дзевяцьсот'),
    thousand: ['тысяча', 'тысячы', 'тысяч'],
    endings: ['ы', 'ая', 'ае'],
    ordinals: w('перш другі/другая/другое трэці/трэцяя/трэцяе чацвёрт пят шост сём восьм дзявят дзясят адзінаццат дванаццат трынаццат чатырнаццат пятнаццат шаснаццат семнаццат васямнаццат дзевятнаццат'),
    ordinalTens: w('дваццат трыццат саракавы/саракавая/саракавое пяцідзясят шасцідзясят сямідзясят васьмідзясят дзевяност'),
    ordinalHundreds: w('сот двухсот трохсот чатырохсот пяцісот шасцісот сямісот васьмісот дзевяцісот'),
  },
  bg: {
    one: ['един', 'една', 'едно'], two: ['два', 'две', 'две'],
    small: w('три четири пет шест седем осем девет десет единадесет дванадесет тринадесет четиринадесет петнадесет шестнадесет седемнадесет осемнадесет деветнадесет'),
    tens: w('двадесет тридесет четиридесет петдесет шестдесет седемдесет осемдесет деветдесет'),
    hundreds: w('сто двеста триста четиристотин петстотин шестстотин седемстотин осемстотин деветстотин'),
    thousand: ['хиляда', 'хиляди', 'хиляди'], bareThousand: true, and: 'и',
    endings: ['и', 'а', 'о'],
    ordinals: w('първ втор трет четвърт пет шест седм осм девет десет единадесет дванадесет тринадесет четиринадесет петнадесет шестнадесет седемнадесет осемнадесет деветнадесет'),
    ordinalTens: w('двадесет тридесет четиридесет петдесет шестдесет седемдесет осемдесет деветдесет'),
    ordinalHundreds: w('стотен/стотна/стотно двустотен/двустотна/двустотно тристотен/тристотна/тристотно четиристотен/четиристотна/четиристотно петстотен/петстотна/петстотно шестстотен/шестстотна/шестстотно седемстотен/седемстотна/седемстотно осемстотен/осемстотна/осемстотно деветстотен/деветстотна/деветстотно'),
  },
  sr: {
    one: ['један', 'једна', 'једно'], two: ['два', 'две', 'два'],
    small: w('три четири пет шест седам осам девет десет једанаест дванаест тринаест четрнаест петнаест шеснаест седамнаест осамнаест деветнаест'),
    tens: w('двадесет тридесет четрдесет педесет шездесет седамдесет осамдесет деведесет'),
    hundreds: w('сто двеста триста четиристо петсто шестсто седамсто осамсто деветсто'),
    thousand: ['хиљаду', 'хиљаде', 'хиљада'], bareThousand: true,
    endings: ['и', 'а', 'о'],
    ordinals: w('прв друг трећи/трећа/треће четврт пет шест седм осм девет десет једанаест дванаест тринаест четрнаест петнаест шеснаест седамнаест осамнаест деветнаест'),
    ordinalTens: w('двадесет тридесет четрдесет педесет шездесет седамдесет осамдесет деведесет'),
    ordinalHundreds: w('стот двестот тристот четиристот петстот шестстот седамстот осамстот деветстот'),
  },
  mk: {
    one: ['еден', 'една', 'едно'], two: ['два', 'две', 'две'],
    small: w('три четири пет шест седум осум девет десет единаесет дванаесет тринаесет четиринаесет петнаесет шеснаесет седумнаесет осумнаесет деветнаесет'),
    tens: w('дваесет триесет четириесет педесет шеесет седумдесет осумдесет деведесет'),
    hundreds: w('сто двесте триста четиристотини петстотини шестотини седумстотини осумстотини деветстотини'),
    thousand: ['илјада', 'илјади', 'илјади'], bareThousand: true, and: 'и',
    endings: ['и', 'а', 'о'],
    ordinals: w('прв/прва/прво втор/втора/второ трет/трета/трето четврт/четврта/четврто петт шест седм осм деветт десетт единаесетт дванаесетт тринаесетт четиринаесетт петнаесетт шеснаесетт седумнаесетт осумнаесетт деветнаесетт'),
    ordinalTens: w('дваесетт триесетт четириесетт педесетт шеесетт седумдесетт осумдесетт деведесетт'),
    ordinalHundreds: w('стот двестот тристот четиристот петстот шестстот седумстот осумстот деветстот'),
  },
};

const INDEX: Readonly<Record<SlavicGender, 0 | 1 | 2>> = { masculine: 0, feminine: 1, neuter: 2 };

/** The words of 1…999, one entry per word of the number. */
function below1000(n: number, words: SlavicWords, gender: SlavicGender): string[] {
  const out: string[] = [];
  const hundreds = Math.floor(n / 100);
  let rest = n % 100;
  if (hundreds) out.push(words.hundreds[hundreds - 1]!);
  if (rest >= 20) {
    out.push(words.tens[Math.floor(rest / 10) - 2]!);
    rest %= 10;
  }
  if (rest === 1) out.push(words.one[INDEX[gender]]);
  else if (rest === 2) out.push(words.two[INDEX[gender]]);
  else if (rest > 2) out.push(words.small[rest - 3]!);
  return out;
}

/** The words joined, "and" before the last where the language says it:
 *  двадесет и един, сто двадесет и един. */
function join(words: string[], and: string | undefined): string {
  if (!and || words.length < 2) return words.join(' ');
  return `${words.slice(0, -1).join(' ')} ${and} ${words[words.length - 1]!}`;
}

function thousandForm(n: number, words: SlavicWords): string {
  const last = n % 10;
  const teen = n % 100 > 10 && n % 100 < 20;
  if (!teen && last === 1) return words.thousand[0];
  return words.thousand[!teen && last > 1 && last < 5 ? 1 : 2];
}

/** `n` (1…999 999) in words: двадцать один, сто двадесет и един. */
export function slavicCardinal(n: number, lang: SlavicLanguage, gender: SlavicGender = 'masculine'): string {
  const words = WORDS[lang];
  const thousands = Math.floor(n / 1000);
  const rest = n % 1000;
  const tail = rest ? below1000(rest, words, gender) : [];
  if (!thousands) return join(tail, words.and);
  // A thousand is feminine in all six.
  const head = thousands === 1 && words.bareThousand
    ? words.thousand[0]
    : `${join(below1000(thousands, words, 'feminine'), words.and)} ${thousandForm(thousands, words)}`;
  if (!tail.length) return head;
  // «хиляда и двеста», but «хиляда двеста и десет»: one "and" a number.
  return join([head, ...tail], words.and);
}

/** `n` (1…999) as an ordinal; only its last word is one: двадцать первая,
 *  сто двадесет и първа. */
export function slavicOrdinal(n: number, lang: SlavicLanguage, gender: SlavicGender): string {
  const words = WORDS[lang];
  const hundreds = Math.floor(n / 100);
  const rest = n % 100;
  const tens = Math.floor(rest / 10);
  const unit = rest % 10;
  const form = (stem: string): string => {
    const forms = stem.split('/');
    return forms.length === 3 ? forms[INDEX[gender]]! : stem + words.endings[INDEX[gender]];
  };
  const out: string[] = [];
  if (hundreds) out.push(rest ? words.hundreds[hundreds - 1]! : form(words.ordinalHundreds[hundreds - 1]!));
  if (rest && rest < 20) out.push(form(words.ordinals[rest - 1]!));
  else if (rest) {
    out.push(unit ? words.tens[tens - 2]! : form(words.ordinalTens[tens - 2]!));
    if (unit) out.push(form(words.ordinals[unit - 1]!));
  }
  return join(out, words.and);
}

/** The gender a heading counts in when its template names none: глава is
 *  feminine in Russian and Bulgarian, розділ and раздзел masculine, поглавље
 *  and поглавје neuter. */
export const SLAVIC_HEADING_GENDER: Readonly<Record<SlavicLanguage, SlavicGender>> = {
  ru: 'feminine', uk: 'masculine', be: 'masculine', bg: 'feminine', sr: 'neuter', mk: 'neuter',
};
