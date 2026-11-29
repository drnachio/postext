/**
 * Modern Greek numbers in words, monotonic, for heading templates
 * (`{1:words}`, `{1:ordinal}`, `{1:Ordinal-feminine}`) and the
 * `{numberWords}` / `{numberOrdinalWords}` design placeholders:
 * «Κεφάλαιο είκοσι ένα», «Πρώτο κεφάλαιο», «Ενότητα πρώτη», «Μέρος
 * δεύτερο».
 *
 * Greek numbers agree with the noun they count. The neuter is the default,
 * as a κεφάλαιο, a μέρος or a βιβλίο is numbered; `-feminine` agrees them
 * with an ενότητα or a λέξη, `-masculine` with a τόμος. Among the
 * cardinals only one, three, four, the hundreds from two hundred and a
 * thousand change (ένα / μία / ένας, τρία / τρεις, διακόσια / διακόσιες /
 * διακόσιοι, χίλια / χίλιες / χίλιοι); every word of an ordinal does
 * (εικοστό πρώτο, εικοστή πρώτη, εικοστός πρώτος). The thousands from two
 * are χιλιάδες, a feminine noun, so the number before it is feminine
 * whatever the gender of the counted noun (δύο χιλιάδες, είκοσι μία
 * χιλιάδες, διακόσιες χιλιάδες). A hundred is εκατό alone and εκατόν before
 * what follows it (εκατόν ένα). The forms are the standard written ones:
 * επτά, οκτώ, εννέα (not εφτά, οχτώ, εννιά), but εννιακόσια.
 *
 * The caller keeps the numbers in range: cardinals up to 999 999, ordinals
 * up to 999. The words are in lower case; capitals drop the accents
 * (ΕΙΚΟΣΙ ΠΡΩΤΟ), as every uppercase path does.
 */

export type GreekGender = 'masculine' | 'feminine' | 'neuter';

const EL_BELOW_20 = [
  '', 'ένα', 'δύο', 'τρία', 'τέσσερα', 'πέντε', 'έξι', 'επτά', 'οκτώ', 'εννέα', 'δέκα',
  'έντεκα', 'δώδεκα', 'δεκατρία', 'δεκατέσσερα', 'δεκαπέντε', 'δεκαέξι', 'δεκαεπτά', 'δεκαοκτώ', 'δεκαεννέα',
];
const EL_TENS = ['', '', 'είκοσι', 'τριάντα', 'σαράντα', 'πενήντα', 'εξήντα', 'εβδομήντα', 'ογδόντα', 'ενενήντα'];
/** The neuter hundreds; the masculine ends in -οι, the feminine in -ες. */
const EL_HUNDREDS = [
  '', 'εκατό', 'διακόσια', 'τριακόσια', 'τετρακόσια', 'πεντακόσια', 'εξακόσια', 'επτακόσια', 'οκτακόσια', 'εννιακόσια',
];

/** The forms of a neuter cardinal word that change with the gender. */
const EL_GENDERED: Readonly<Record<string, Readonly<Record<'masculine' | 'feminine', string>>>> = {
  'ένα': { masculine: 'ένας', feminine: 'μία' },
  'τρία': { masculine: 'τρεις', feminine: 'τρεις' },
  'τέσσερα': { masculine: 'τέσσερις', feminine: 'τέσσερις' },
  'δεκατρία': { masculine: 'δεκατρείς', feminine: 'δεκατρείς' },
  'δεκατέσσερα': { masculine: 'δεκατέσσερις', feminine: 'δεκατέσσερις' },
  'χίλια': { masculine: 'χίλιοι', feminine: 'χίλιες' },
};

/** Each word of a neuter cardinal in `gender`. */
function agree(words: string, gender: GreekGender): string {
  if (gender === 'neuter') return words;
  return words.replace(/[^ ]+/g, (w) => {
    const hit = EL_GENDERED[w];
    if (hit) return hit[gender];
    if (w.endsWith('κόσια')) return w.slice(0, -1) + (gender === 'masculine' ? 'οι' : 'ες');
    return w;
  });
}

function elBelow100(n: number): string {
  if (n < 20) return EL_BELOW_20[n]!;
  const unit = n % 10;
  return EL_TENS[Math.floor(n / 10)]! + (unit ? ` ${EL_BELOW_20[unit]}` : '');
}

/** A neuter number below a thousand. */
function elBelow1000(n: number): string {
  const hundreds = Math.floor(n / 100);
  const rest = n % 100;
  if (hundreds === 0) return elBelow100(rest);
  if (rest === 0) return EL_HUNDREDS[hundreds]!;
  return `${hundreds === 1 ? 'εκατόν' : EL_HUNDREDS[hundreds]} ${elBelow100(rest)}`;
}

export function greekCardinal(n: number, gender: GreekGender = 'neuter'): string {
  const thousands = Math.floor(n / 1000);
  const rest = n % 1000;
  const tail = rest ? agree(elBelow1000(rest), gender) : '';
  if (thousands === 0) return tail;
  const head = thousands === 1
    ? agree('χίλια', gender)
    : `${agree(elBelow1000(thousands), 'feminine')} χιλιάδες`;
  return tail ? `${head} ${tail}` : head;
}

/** The neuter ordinals of one to nine, of the tens and of the hundreds. */
const EL_ORDINAL_UNITS = ['', 'πρώτο', 'δεύτερο', 'τρίτο', 'τέταρτο', 'πέμπτο', 'έκτο', 'έβδομο', 'όγδοο', 'ένατο'];
const EL_ORDINAL_TENS = [
  '', 'δέκατο', 'εικοστό', 'τριακοστό', 'τεσσαρακοστό', 'πεντηκοστό', 'εξηκοστό', 'εβδομηκοστό', 'ογδοηκοστό', 'ενενηκοστό',
];
const EL_ORDINAL_HUNDREDS = [
  '', 'εκατοστό', 'διακοσιοστό', 'τριακοσιοστό', 'τετρακοσιοστό', 'πεντακοσιοστό', 'εξακοσιοστό',
  'επτακοσιοστό', 'οκτακοσιοστό', 'εννεακοσιοστό',
];

function elOrdinalBelow100(n: number): string {
  if (n === 11) return 'ενδέκατο';
  if (n === 12) return 'δωδέκατο';
  if (n < 10) return EL_ORDINAL_UNITS[n]!;
  const unit = n % 10;
  return EL_ORDINAL_TENS[Math.floor(n / 10)]! + (unit ? ` ${EL_ORDINAL_UNITS[unit]}` : '');
}

/** Every word of the ordinal in `gender`: the neuter ends in -ο, the
 *  masculine in -ος, the feminine in -η (εικοστή πρώτη, όγδοη). */
export function greekOrdinal(n: number, gender: GreekGender = 'neuter'): string {
  const hundreds = Math.floor(n / 100);
  const rest = n % 100;
  const neuter = [hundreds ? EL_ORDINAL_HUNDREDS[hundreds]! : '', rest ? elOrdinalBelow100(rest) : '']
    .filter(Boolean).join(' ');
  if (gender === 'neuter') return neuter;
  return neuter.replace(/([οό])(?= |$)/g, (o) =>
    gender === 'masculine' ? `${o}ς` : o === 'ό' ? 'ή' : 'η');
}
