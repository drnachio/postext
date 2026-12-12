// The player's words in the Latin-script languages of #1965, keyed by the
// primary language subtag (`sr-latn` for Serbian in Latin letters).
import type { ScormWords } from './types.js';

/** Previous, next, contents, position, content. */
const ROWS: Readonly<Record<string, [string, string, string, string, string]>> = {
  pl: ['Wstecz', 'Dalej', 'Spis treści', '{n} z {total}', 'Treść'],
  cs: ['Zpět', 'Další', 'Obsah', '{n} z {total}', 'Obsah'],
  sk: ['Späť', 'Ďalej', 'Obsah', '{n} z {total}', 'Obsah'],
  hu: ['Előző', 'Következő', 'Tartalom', '{n}/{total}', 'Tartalom'],
  sv: ['Föregående', 'Nästa', 'Innehåll', '{n} av {total}', 'Innehåll'],
  da: ['Forrige', 'Næste', 'Indhold', '{n} af {total}', 'Indhold'],
  nb: ['Forrige', 'Neste', 'Innhold', '{n} av {total}', 'Innhold'],
  nn: ['Førre', 'Neste', 'Innhald', '{n} av {total}', 'Innhald'],
  fi: ['Edellinen', 'Seuraava', 'Sisällys', '{n}/{total}', 'Sisältö'],
  is: ['Fyrri', 'Næsta', 'Efnisyfirlit', '{n} af {total}', 'Efni'],
  et: ['Eelmine', 'Järgmine', 'Sisukord', '{n}/{total}', 'Sisu'],
  lt: ['Ankstesnis', 'Kitas', 'Turinys', '{n} iš {total}', 'Turinys'],
  lv: ['Iepriekšējais', 'Nākamais', 'Saturs', '{n} no {total}', 'Saturs'],
  hr: ['Prethodno', 'Sljedeće', 'Sadržaj', '{n} od {total}', 'Gradivo'],
  sl: ['Prejšnje', 'Naslednje', 'Kazalo', '{n} od {total}', 'Vsebina'],
  'sr-latn': ['Prethodno', 'Sledeće', 'Sadržaj', '{n} od {total}', 'Gradivo'],
  ro: ['Înapoi', 'Înainte', 'Cuprins', '{n} din {total}', 'Conținut'],
  tr: ['Önceki', 'Sonraki', 'İçindekiler', '{n}/{total}', 'İçerik'],
  cy: ['Blaenorol', 'Nesaf', 'Cynnwys', '{n} o {total}', 'Cynnwys'],
  ga: ['Roimhe seo', 'Ar aghaidh', 'Clár ábhair', '{n} as {total}', 'Ábhar'],
  eu: ['Aurrekoa', 'Hurrengoa', 'Aurkibidea', '{n}/{total}', 'Edukia'],
  gl: ['Anterior', 'Seguinte', 'Índice', '{n} de {total}', 'Contido'],
  af: ['Vorige', 'Volgende', 'Inhoud', '{n} van {total}', 'Inhoud'],
  la: ['Prior', 'Sequens', 'Index', '{n} ex {total}', 'Materia'],
};

export const LATIN_SCORM_WORDS: Readonly<Record<string, ScormWords>> = Object.fromEntries(Object.entries(ROWS).map(([k, [previous, next, contents, position, content]]) => [k, { previous, next, contents, position, content }]));

/** The key of a tag in the player's words: its primary subtag, `sr-latn`
 *  for Serbian (Serbo-Croatian, Bosnian) in Latin letters, `nb` for
 *  Norwegian. */
export function scormKeyOf(language: string): string {
  const parts = language.toLowerCase().split(/[-_]/);
  const primary = parts[0] ?? 'en';
  if (primary === 'bs' || primary === 'sh' || (primary === 'sr' && parts.includes('latn'))) return 'sr-latn';
  return primary === 'no' ? 'nb' : primary;
}
