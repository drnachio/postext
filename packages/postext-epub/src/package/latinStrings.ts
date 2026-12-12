// The navigation words of the Latin-script languages of #1965 (Polish,
// Czech, Swedish…), keyed by the primary language subtag; Serbian in
// Latin letters under `sr-latn`.
import type { NavStrings } from './strings.js';

/** Contents, landmarks, pages, cover, start of content, page, index,
 *  bibliography, list of illustrations, of tables, of videos. */
type Row = [string, string, string, string, string, string, string, string, string, string, string];

const ROWS: Readonly<Record<string, Row>> = {
  pl: ['Spis treści', 'Punkty orientacyjne', 'Strony', 'Okładka', 'Początek tekstu', 'Strona', 'Indeks', 'Bibliografia', 'Spis ilustracji', 'Spis tabel', 'Spis filmów'],
  cs: ['Obsah', 'Orientační body', 'Strany', 'Obálka', 'Začátek textu', 'Strana', 'Rejstřík', 'Literatura', 'Seznam obrázků', 'Seznam tabulek', 'Seznam videí'],
  sk: ['Obsah', 'Orientačné body', 'Strany', 'Obálka', 'Začiatok textu', 'Strana', 'Register', 'Literatúra', 'Zoznam obrázkov', 'Zoznam tabuliek', 'Zoznam videí'],
  hu: ['Tartalom', 'Tájékozódási pontok', 'Oldalak', 'Borító', 'A szöveg eleje', 'Oldal', 'Tárgymutató', 'Irodalom', 'Ábrajegyzék', 'Táblázatjegyzék', 'Videójegyzék'],
  sv: ['Innehåll', 'Landmärken', 'Sidor', 'Omslag', 'Textens början', 'Sida', 'Register', 'Litteratur', 'Figurförteckning', 'Tabellförteckning', 'Videoförteckning'],
  da: ['Indhold', 'Pejlemærker', 'Sider', 'Omslag', 'Tekstens begyndelse', 'Side', 'Register', 'Litteratur', 'Figurliste', 'Tabeloversigt', 'Videoliste'],
  nb: ['Innhold', 'Landemerker', 'Sider', 'Omslag', 'Tekstens begynnelse', 'Side', 'Register', 'Litteratur', 'Figurliste', 'Tabelliste', 'Videoliste'],
  nn: ['Innhald', 'Landemerke', 'Sider', 'Omslag', 'Byrjinga av teksten', 'Side', 'Register', 'Litteratur', 'Figurliste', 'Tabelliste', 'Videoliste'],
  fi: ['Sisällys', 'Maamerkit', 'Sivut', 'Kansi', 'Tekstin alku', 'Sivu', 'Hakemisto', 'Lähteet', 'Kuvaluettelo', 'Taulukkoluettelo', 'Videoluettelo'],
  is: ['Efnisyfirlit', 'Kennileiti', 'Síður', 'Kápa', 'Upphaf texta', 'Síða', 'Atriðaskrá', 'Heimildir', 'Myndaskrá', 'Töfluskrá', 'Myndbandaskrá'],
  et: ['Sisukord', 'Orientiirid', 'Leheküljed', 'Kaas', 'Teksti algus', 'Lehekülg', 'Register', 'Kirjandus', 'Jooniste loend', 'Tabelite loend', 'Videote loend'],
  lt: ['Turinys', 'Orientyrai', 'Puslapiai', 'Viršelis', 'Teksto pradžia', 'Puslapis', 'Rodyklė', 'Literatūra', 'Iliustracijų sąrašas', 'Lentelių sąrašas', 'Vaizdo įrašų sąrašas'],
  lv: ['Saturs', 'Orientieri', 'Lappuses', 'Vāks', 'Teksta sākums', 'Lappuse', 'Rādītājs', 'Literatūra', 'Attēlu saraksts', 'Tabulu saraksts', 'Video saraksts'],
  hr: ['Sadržaj', 'Orijentiri', 'Stranice', 'Naslovnica', 'Početak teksta', 'Stranica', 'Kazalo', 'Literatura', 'Popis slika', 'Popis tablica', 'Popis videozapisa'],
  sl: ['Kazalo', 'Orientacijske točke', 'Strani', 'Naslovnica', 'Začetek besedila', 'Stran', 'Stvarno kazalo', 'Literatura', 'Seznam slik', 'Seznam tabel', 'Seznam videov'],
  'sr-latn': ['Sadržaj', 'Orijentiri', 'Stranice', 'Korice', 'Početak teksta', 'Stranica', 'Registar', 'Bibliografija', 'Spisak ilustracija', 'Spisak tabela', 'Spisak video-zapisa'],
  ro: ['Cuprins', 'Repere', 'Pagini', 'Copertă', 'Începutul textului', 'Pagina', 'Index', 'Bibliografie', 'Lista ilustrațiilor', 'Lista tabelelor', 'Lista videoclipurilor'],
  tr: ['İçindekiler', 'Yer imleri', 'Sayfalar', 'Kapak', 'Metnin başı', 'Sayfa', 'Dizin', 'Kaynakça', 'Şekiller listesi', 'Tablolar listesi', 'Videolar listesi'],
  cy: ['Cynnwys', 'Tirnodau', 'Tudalennau', 'Clawr', 'Dechrau’r testun', 'Tudalen', 'Mynegai', 'Llyfryddiaeth', 'Rhestr ddarluniau', 'Rhestr dablau', 'Rhestr fideos'],
  ga: ['Clár ábhair', 'Sainchomharthaí', 'Leathanaigh', 'Clúdach', 'Tús an téacs', 'Leathanach', 'Innéacs', 'Leabharliosta', 'Liosta léaráidí', 'Liosta táblaí', 'Liosta físeán'],
  eu: ['Aurkibidea', 'Erreferentzia-puntuak', 'Orrialdeak', 'Azala', 'Testuaren hasiera', 'Orrialdea', 'Aurkibide alfabetikoa', 'Bibliografia', 'Irudien zerrenda', 'Taulen zerrenda', 'Bideoen zerrenda'],
  gl: ['Índice', 'Puntos de referencia', 'Páxinas', 'Cuberta', 'Inicio do contido', 'Páxina', 'Índice alfabético', 'Bibliografía', 'Índice de figuras', 'Índice de táboas', 'Índice de vídeos'],
  af: ['Inhoud', 'Landmerke', 'Bladsye', 'Omslag', 'Begin van die teks', 'Bladsy', 'Indeks', 'Bibliografie', 'Lys van illustrasies', 'Lys van tabelle', 'Lys van video’s'],
  la: ['Index capitum', 'Signa', 'Paginae', 'Tegumentum', 'Initium textus', 'Pagina', 'Index rerum', 'Bibliographia', 'Index figurarum', 'Index tabularum', 'Index pellicularum'],
};

/** The navigation words, as `strings.ts` reads them. */
export const LATIN_NAV_STRINGS: Readonly<Record<string, NavStrings>> = Object.fromEntries(Object.entries(ROWS).map(([k, r]) => [k, {
  contents: r[0], landmarks: r[1], pages: r[2], cover: r[3], bodymatter: r[4], page: r[5], index: r[6], bibliography: r[7], loi: r[8], lot: r[9], lov: r[10],
}]));

/** The accessible name of a footnote's link back to its marker. */
export const LATIN_BACK_LABELS: Readonly<Record<string, string>> = {
  pl: 'Powrót do tekstu', cs: 'Zpět k textu', sk: 'Späť na text', hu: 'Vissza a szöveghez', sv: 'Tillbaka till texten', da: 'Tilbage til teksten',
  nb: 'Tilbake til teksten', nn: 'Tilbake til teksten', fi: 'Takaisin tekstiin', is: 'Aftur í textann', et: 'Tagasi teksti juurde', lt: 'Grįžti į tekstą',
  lv: 'Atpakaļ uz tekstu', hr: 'Natrag na tekst', sl: 'Nazaj na besedilo', 'sr-latn': 'Nazad na tekst', ro: 'Înapoi la text', tr: 'Metne dön',
  cy: 'Yn ôl i’r testun', ga: 'Ar ais go dtí an téacs', eu: 'Itzuli testura', gl: 'Volver ao texto', af: 'Terug na die teks', la: 'Ad textum redi',
};

/** The key of a BCP 47 tag in these tables, or of the table it falls
 *  back on: its primary subtag, `sr-latn` for Serbian (or
 *  Serbo-Croatian, Bosnian) in Latin letters, `nb` for Norwegian. */
export function latinKeyOf(language: string): string {
  const parts = language.toLowerCase().split(/[-_]/);
  const primary = parts[0] ?? 'en';
  if ((primary === 'sr' || primary === 'sh' || primary === 'bs') && parts.includes('latn')) return 'sr-latn';
  if (primary === 'bs' || primary === 'sh') return 'sr-latn';
  return primary === 'no' ? 'nb' : primary;
}
