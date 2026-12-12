// The built-in words of the Latin-script languages of #1965, one table per
// use, keyed as `stringsKeyOf` keys a tag (`sr-latn` for Serbian in Latin
// letters; Norwegian Nynorsk falls back to Bokmål where it has none). Each
// table is spread into the one of its use beside the languages already
// there.

const NBSP = '\u{00A0}';

type TypeStrings = { name: string; namePlural: string; shortLabel: string; captionPrefix: string };
type Types = { figure: TypeStrings; table: TypeStrings; video: TypeStrings; example: TypeStrings };

/** Name, plural, short label and caption prefix, in that order. */
const t = (name: string, namePlural: string, shortLabel: string, captionPrefix = name): TypeStrings => ({ name, namePlural, shortLabel, captionPrefix });

/** Figure, table, video and music example. */
export const LATIN_RESOURCE_TYPE_STRINGS: Readonly<Record<string, Types>> = {
  pl: { figure: t('Rysunek', 'Rysunki', 'rys.'), table: t('Tabela', 'Tabele', 'tab.'), video: t('Wideo', 'Wideo', 'wideo'), example: t('Przykład', 'Przykłady', 'przykł.') },
  cs: { figure: t('Obrázek', 'Obrázky', 'obr.'), table: t('Tabulka', 'Tabulky', 'tab.'), video: t('Video', 'Videa', 'video'), example: t('Příklad', 'Příklady', 'př.') },
  sk: { figure: t('Obrázok', 'Obrázky', 'obr.'), table: t('Tabuľka', 'Tabuľky', 'tab.'), video: t('Video', 'Videá', 'video'), example: t('Príklad', 'Príklady', 'pr.') },
  hu: { figure: t('Ábra', 'Ábrák', 'ábra'), table: t('Táblázat', 'Táblázatok', 'táblázat'), video: t('Videó', 'Videók', 'videó'), example: t('Kottapélda', 'Kottapéldák', 'kottapélda') },
  sv: { figure: t('Figur', 'Figurer', 'fig.'), table: t('Tabell', 'Tabeller', 'tab.'), video: t('Video', 'Videor', 'video'), example: t('Notexempel', 'Notexempel', 'ex.') },
  da: { figure: t('Figur', 'Figurer', 'fig.'), table: t('Tabel', 'Tabeller', 'tab.'), video: t('Video', 'Videoer', 'video'), example: t('Nodeeksempel', 'Nodeeksempler', 'eks.') },
  nb: { figure: t('Figur', 'Figurer', 'fig.'), table: t('Tabell', 'Tabeller', 'tab.'), video: t('Video', 'Videoer', 'video'), example: t('Noteeksempel', 'Noteeksempler', 'eks.') },
  nn: { figure: t('Figur', 'Figurar', 'fig.'), table: t('Tabell', 'Tabellar', 'tab.'), video: t('Video', 'Videoar', 'video'), example: t('Notedøme', 'Notedøme', 'd.') },
  fi: { figure: t('Kuva', 'Kuvat', 'kuva'), table: t('Taulukko', 'Taulukot', 'taulukko'), video: t('Video', 'Videot', 'video'), example: t('Nuottiesimerkki', 'Nuottiesimerkit', 'esim.') },
  is: { figure: t('Mynd', 'Myndir', 'mynd'), table: t('Tafla', 'Töflur', 'tafla'), video: t('Myndband', 'Myndbönd', 'myndband'), example: t('Nótnadæmi', 'Nótnadæmi', 'dæmi') },
  et: { figure: t('Joonis', 'Joonised', 'joon.'), table: t('Tabel', 'Tabelid', 'tabel'), video: t('Video', 'Videod', 'video'), example: t('Noodinäide', 'Noodinäited', 'näide') },
  lt: { figure: t('Paveikslas', 'Paveikslai', 'pav.'), table: t('Lentelė', 'Lentelės', 'lent.'), video: t('Vaizdo įrašas', 'Vaizdo įrašai', 'vaizdo įr.'), example: t('Pavyzdys', 'Pavyzdžiai', 'pvz.') },
  lv: { figure: t('Attēls', 'Attēli', 'att.'), table: t('Tabula', 'Tabulas', 'tab.'), video: t('Video', 'Video', 'video'), example: t('Piemērs', 'Piemēri', 'piem.') },
  hr: { figure: t('Slika', 'Slike', 'sl.'), table: t('Tablica', 'Tablice', 'tabl.'), video: t('Videozapis', 'Videozapisi', 'video'), example: t('Notni primjer', 'Notni primjeri', 'pr.') },
  sl: { figure: t('Slika', 'Slike', 'sl.'), table: t('Tabela', 'Tabele', 'tab.'), video: t('Video', 'Videi', 'video'), example: t('Notni primer', 'Notni primeri', 'pr.') },
  'sr-latn': { figure: t('Slika', 'Slike', 'sl.'), table: t('Tabela', 'Tabele', 'tab.'), video: t('Video', 'Video', 'video'), example: t('Primer', 'Primeri', 'prim.') },
  ro: { figure: t('Figura', 'Figuri', 'fig.'), table: t('Tabelul', 'Tabele', 'tab.'), video: t('Video', 'Videoclipuri', 'video'), example: t('Exemplul', 'Exemple', 'ex.') },
  tr: { figure: t('Şekil', 'Şekiller', 'Şek.'), table: t('Tablo', 'Tablolar', 'Tab.'), video: t('Video', 'Videolar', 'Video'), example: t('Örnek', 'Örnekler', 'Örn.') },
  cy: { figure: t('Ffigur', 'Ffigurau', 'Ffig.'), table: t('Tabl', 'Tablau', 'Tabl'), video: t('Fideo', 'Fideos', 'Fideo'), example: t('Enghraifft', 'Enghreifftiau', 'Engh.') },
  ga: { figure: t('Figiúr', 'Figiúir', 'Fig.'), table: t('Tábla', 'Táblaí', 'Tábla'), video: t('Físeán', 'Físeáin', 'Físeán'), example: t('Sampla', 'Samplaí', 'Sampla') },
  eu: { figure: t('Irudia', 'Irudiak', 'Ir.'), table: t('Taula', 'Taulak', 'Taula'), video: t('Bideoa', 'Bideoak', 'Bideoa'), example: t('Adibidea', 'Adibideak', 'Adib.') },
  gl: { figure: t('Figura', 'Figuras', 'Fig.'), table: t('Táboa', 'Táboas', 'Táboa'), video: t('Vídeo', 'Vídeos', 'Vídeo'), example: t('Exemplo', 'Exemplos', 'Ex.') },
  af: { figure: t('Figuur', 'Figure', 'Fig.'), table: t('Tabel', 'Tabelle', 'Tab.'), video: t('Video', "Video's", 'Video'), example: t('Voorbeeld', 'Voorbeelde', 'Vb.') },
  la: { figure: t('Figura', 'Figurae', 'Fig.'), table: t('Tabula', 'Tabulae', 'Tab.'), video: t('Pellicula', 'Pelliculae', 'Pell.'), example: t('Exemplum', 'Exempla', 'Ex.') },
};

/** A split table's title suffix and the marker at a page's foot. */
export const LATIN_CONTINUATION_STRINGS: Readonly<Record<string, { continuedSuffix: string; continuesMarker: string }>> = Object.fromEntries(Object.entries({
  pl: ['(cd.)', 'Ciąg dalszy'], cs: ['(pokrač.)', 'Pokračování'], sk: ['(pokrač.)', 'Pokračovanie'], hu: ['(folyt.)', 'Folytatódik'],
  sv: ['(forts.)', 'Fortsätter'], da: ['(fortsat)', 'Fortsættes'], nb: ['(forts.)', 'Fortsetter'], nn: ['(forts.)', 'Held fram'],
  fi: ['(jatkoa)', 'Jatkuu'], is: ['(frh.)', 'Framhald'], et: ['(järg)', 'Järgneb'], lt: ['(tęsinys)', 'Bus tęsiama'],
  lv: ['(turpin.)', 'Turpinājums'], hr: ['(nastavak)', 'Nastavlja se'], sl: ['(nadalj.)', 'Se nadaljuje'], 'sr-latn': ['(nastavak)', 'Nastavlja se'],
  ro: ['(cont.)', 'Continuare'], tr: ['(devamı)', 'Devam ediyor'], cy: ['(parhad)', 'Yn parhau'], ga: ['(ar lean)', 'Ar lean'],
  eu: ['(jarr.)', 'Jarraitzen du'], gl: ['(cont.)', 'Continúa'], af: ['(vervolg)', 'Word vervolg'], la: ['(cont.)', 'Continuatur'],
}).map(([k, [continuedSuffix, continuesMarker]]) => [k, { continuedSuffix, continuesMarker }]));

/** Chapter, section and page, `{n}` the number, joined by a no-break
 *  space. */
const ref = (chapter: string, section: string, page: string) => ({
  chapter: chapter.replace(' ', NBSP), section: section.replace(' ', NBSP), page: page.replace(' ', NBSP),
});

/** The words of a cross-reference. */
export const LATIN_CROSS_REF_STRINGS: Readonly<Record<string, { chapter: string; section: string; page: string }>> = {
  pl: ref('rozdział {n}', 'podrozdział {n}', 's. {n}'),
  cs: ref('kapitola {n}', 'oddíl {n}', 's. {n}'),
  sk: ref('kapitola {n}', 'oddiel {n}', 's. {n}'),
  hu: ref('{n}. fejezet', '{n}. szakasz', '{n}. oldal'),
  sv: ref('kapitel {n}', 'avsnitt {n}', 's. {n}'),
  da: ref('kapitel {n}', 'afsnit {n}', 's. {n}'),
  nb: ref('kapittel {n}', 'avsnitt {n}', 's. {n}'),
  nn: ref('kapittel {n}', 'avsnitt {n}', 's. {n}'),
  fi: ref('luku {n}', 'kohta {n}', 's. {n}'),
  is: ref('kafli {n}', 'hluti {n}', 'bls. {n}'),
  et: ref('{n}. peatükk', '{n}. jaotis', 'lk {n}'),
  lt: ref('{n} skyrius', '{n} poskyris', 'p. {n}'),
  lv: ref('{n}. nodaļa', '{n}. sadaļa', '{n}. lpp.'),
  hr: ref('poglavlje {n}', 'odjeljak {n}', 'str. {n}'),
  sl: ref('poglavje {n}', 'razdelek {n}', 'str. {n}'),
  'sr-latn': ref('poglavlje {n}', 'odeljak {n}', 'str. {n}'),
  ro: ref('capitolul {n}', 'secțiunea {n}', 'p. {n}'),
  tr: ref('bölüm {n}', 'kısım {n}', 's. {n}'),
  cy: ref('pennod {n}', 'adran {n}', 't. {n}'),
  ga: ref('caibidil {n}', 'alt {n}', 'lch. {n}'),
  eu: ref('{n}. kapitulua', '{n}. atala', '{n}. or.'),
  gl: ref('capítulo {n}', 'sección {n}', 'páx. {n}'),
  af: ref('hoofstuk {n}', 'afdeling {n}', 'bl. {n}'),
  la: ref('caput {n}', 'sectio {n}', 'p. {n}'),
};

/** The see, see also and symbols headings of a back-of-book index. */
export const LATIN_INDEX_LABELS: Readonly<Record<string, { see: string; seeAlso: string; symbols: string }>> = Object.fromEntries(Object.entries({
  pl: ['Zob.', 'Zob. też', 'Symbole'], cs: ['Viz', 'Viz též', 'Symboly'], sk: ['Pozri', 'Pozri aj', 'Symboly'], hu: ['Lásd', 'Lásd még', 'Szimbólumok'],
  sv: ['Se', 'Se även', 'Symboler'], da: ['Se', 'Se også', 'Symboler'], nb: ['Se', 'Se også', 'Symboler'], nn: ['Sjå', 'Sjå også', 'Symbol'],
  fi: ['Katso', 'Katso myös', 'Symbolit'], is: ['Sjá', 'Sjá einnig', 'Tákn'], et: ['Vt', 'Vt ka', 'Sümbolid'], lt: ['Žr.', 'Taip pat žr.', 'Simboliai'],
  lv: ['Sk.', 'Sk. arī', 'Simboli'], hr: ['Vidi', 'Vidi i', 'Simboli'], sl: ['Glej', 'Glej tudi', 'Simboli'], 'sr-latn': ['V.', 'V. i', 'Simboli'],
  ro: ['Vezi', 'Vezi și', 'Simboluri'], tr: ['Bkz.', 'Ayrıca bkz.', 'Simgeler'], cy: ['Gweler', 'Gweler hefyd', 'Symbolau'], ga: ['Féach', 'Féach freisin', 'Siombailí'],
  eu: ['Ikus', 'Ikus, halaber', 'Ikurrak'], gl: ['Véxase', 'Véxase tamén', 'Símbolos'], af: ['Sien', 'Sien ook', 'Simbole'], la: ['Vide', 'Vide etiam', 'Signa'],
}).map(([k, [see, seeAlso, symbols]]) => [k, { see, seeAlso, symbols }]));

/** The title of a bibliography. */
export const LATIN_BIBLIOGRAPHY_TITLES: Readonly<Record<string, string>> = {
  pl: 'Bibliografia', cs: 'Literatura', sk: 'Literatúra', hu: 'Irodalom', sv: 'Litteratur', da: 'Litteratur',
  nb: 'Litteratur', nn: 'Litteratur', fi: 'Lähteet', is: 'Heimildir', et: 'Kirjandus', lt: 'Literatūra',
  lv: 'Literatūra', hr: 'Literatura', sl: 'Literatura', 'sr-latn': 'Literatura', ro: 'Bibliografie', tr: 'Kaynakça',
  cy: 'Llyfryddiaeth', ga: 'Leabharliosta', eu: 'Bibliografia', gl: 'Bibliografía', af: 'Bibliografie', la: 'Bibliographia',
};
