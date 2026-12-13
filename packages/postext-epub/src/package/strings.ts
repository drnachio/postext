// The few words the package writes itself: navigation headings and
// landmark names, in the book's language (English when it has none here).
import { LATIN_NAV_STRINGS, latinKeyOf } from './latinStrings.js';
import { INDIC_NAV_STRINGS } from './indicStrings.js';
import { SEA_NAV_STRINGS } from './seaStrings.js';

export interface NavStrings {
  contents: string;
  landmarks: string;
  pages: string;
  cover: string;
  bodymatter: string;
  /** Prefix of a page-list entry (`Page 12`) where a label needs one. */
  page: string;
  /** Landmarks of a book's back matter. */
  index: string;
  bibliography: string;
  /** Landmarks of the lists of resources (#1949): of illustrations, of
   *  tables, of videos. */
  loi: string;
  lot: string;
  lov: string;
}

const STRINGS: Readonly<Record<string, NavStrings>> = {
  en: { contents: 'Contents', landmarks: 'Landmarks', pages: 'Pages', cover: 'Cover', bodymatter: 'Start of content', page: 'Page', index: 'Index', bibliography: 'Bibliography', loi: 'List of illustrations', lot: 'List of tables', lov: 'List of videos' },
  es: { contents: 'Índice', landmarks: 'Puntos de referencia', pages: 'Páginas', cover: 'Cubierta', bodymatter: 'Inicio del contenido', page: 'Página', index: 'Índice alfabético', bibliography: 'Bibliografía', loi: 'Índice de figuras', lot: 'Índice de tablas', lov: 'Índice de vídeos' },
  ca: { contents: 'Índex', landmarks: 'Punts de referència', pages: 'Pàgines', cover: 'Coberta', bodymatter: 'Inici del contingut', page: 'Pàgina', index: 'Índex alfabètic', bibliography: 'Bibliografia', loi: 'Índex de figures', lot: 'Índex de taules', lov: 'Índex de vídeos' },
  fr: { contents: 'Table des matières', landmarks: 'Repères', pages: 'Pages', cover: 'Couverture', bodymatter: 'Début du contenu', page: 'Page', index: 'Index', bibliography: 'Bibliographie', loi: 'Table des figures', lot: 'Liste des tableaux', lov: 'Liste des vidéos' },
  pt: { contents: 'Sumário', landmarks: 'Pontos de referência', pages: 'Páginas', cover: 'Capa', bodymatter: 'Início do conteúdo', page: 'Página', index: 'Índice remissivo', bibliography: 'Bibliografia', loi: 'Lista de figuras', lot: 'Lista de tabelas', lov: 'Lista de vídeos' },
  it: { contents: 'Indice', landmarks: 'Punti di riferimento', pages: 'Pagine', cover: 'Copertina', bodymatter: 'Inizio del contenuto', page: 'Pagina', index: 'Indice analitico', bibliography: 'Bibliografia', loi: 'Elenco delle figure', lot: 'Elenco delle tabelle', lov: 'Elenco dei video' },
  el: { contents: 'Περιεχόμενα', landmarks: 'Σημεία αναφοράς', pages: 'Σελίδες', cover: 'Εξώφυλλο', bodymatter: 'Αρχή του περιεχομένου', page: 'Σελίδα', index: 'Ευρετήριο', bibliography: 'Βιβλιογραφία', loi: 'Κατάλογος εικόνων', lot: 'Κατάλογος πινάκων', lov: 'Κατάλογος βίντεο' },
  ru: { contents: 'Содержание', landmarks: 'Ориентиры', pages: 'Страницы', cover: 'Обложка', bodymatter: 'Начало текста', page: 'Страница', index: 'Указатель', bibliography: 'Список литературы', loi: 'Список иллюстраций', lot: 'Список таблиц', lov: 'Список видео' },
  uk: { contents: 'Зміст', landmarks: 'Орієнтири', pages: 'Сторінки', cover: 'Обкладинка', bodymatter: 'Початок тексту', page: 'Сторінка', index: 'Покажчик', bibliography: 'Список літератури', loi: 'Перелік ілюстрацій', lot: 'Перелік таблиць', lov: 'Перелік відео' },
  be: { contents: 'Змест', landmarks: 'Арыенціры', pages: 'Старонкі', cover: 'Вокладка', bodymatter: 'Пачатак тэксту', page: 'Старонка', index: 'Паказальнік', bibliography: 'Спіс літаратуры', loi: 'Спіс ілюстрацый', lot: 'Спіс табліц', lov: 'Спіс відэа' },
  bg: { contents: 'Съдържание', landmarks: 'Ориентири', pages: 'Страници', cover: 'Корица', bodymatter: 'Начало на текста', page: 'Страница', index: 'Показалец', bibliography: 'Библиография', loi: 'Списък на илюстрациите', lot: 'Списък на таблиците', lov: 'Списък на видеоклиповете' },
  sr: { contents: 'Садржај', landmarks: 'Оријентири', pages: 'Странице', cover: 'Корице', bodymatter: 'Почетак текста', page: 'Страница', index: 'Регистар', bibliography: 'Библиографија', loi: 'Списак илустрација', lot: 'Списак табела', lov: 'Списак видео-записа' },
  mk: { contents: 'Содржина', landmarks: 'Ориентири', pages: 'Страници', cover: 'Корица', bodymatter: 'Почеток на текстот', page: 'Страница', index: 'Регистар', bibliography: 'Библиографија', loi: 'Список на илустрации', lot: 'Список на табели', lov: 'Список на видеа' },
  kk: { contents: 'Мазмұны', landmarks: 'Бағдарлар', pages: 'Беттер', cover: 'Мұқаба', bodymatter: 'Мәтіннің басы', page: 'Бет', index: 'Көрсеткіш', bibliography: 'Әдебиеттер тізімі', loi: 'Суреттер тізімі', lot: 'Кестелер тізімі', lov: 'Бейнелер тізімі' },
  ky: { contents: 'Мазмуну', landmarks: 'Багыттар', pages: 'Беттер', cover: 'Мукаба', bodymatter: 'Тексттин башы', page: 'Бет', index: 'Көрсөткүч', bibliography: 'Адабияттар тизмеси', loi: 'Сүрөттөрдүн тизмеси', lot: 'Таблицалардын тизмеси', lov: 'Видеолордун тизмеси' },
  tt: { contents: 'Эчтәлек', landmarks: 'Юнәлешләр', pages: 'Битләр', cover: 'Тышлык', bodymatter: 'Текст башы', page: 'Бит', index: 'Күрсәткеч', bibliography: 'Әдәбият исемлеге', loi: 'Рәсемнәр исемлеге', lot: 'Таблицалар исемлеге', lov: 'Видеолар исемлеге' },
  ba: { contents: 'Йөкмәткеһе', landmarks: 'Йүнәлештәр', pages: 'Биттәр', cover: 'Тышлыҡ', bodymatter: 'Текст башы', page: 'Бит', index: 'Күрһәткес', bibliography: 'Әҙәбиәт исемлеге', loi: 'Рәсемдәр исемлеге', lot: 'Таблицалар исемлеге', lov: 'Видеолар исемлеге' },
  tg: { contents: 'Мундариҷа', landmarks: 'Нишонаҳо', pages: 'Саҳифаҳо', cover: 'Муқова', bodymatter: 'Оғози матн', page: 'Саҳифа', index: 'Феҳрист', bibliography: 'Рӯйхати адабиёт', loi: 'Рӯйхати тасвирҳо', lot: 'Рӯйхати ҷадвалҳо', lov: 'Рӯйхати видеоҳо' },
  mn: { contents: 'Гарчиг', landmarks: 'Тэмдэглэгээ', pages: 'Хуудсууд', cover: 'Хавтас', bodymatter: 'Эхийн эхлэл', page: 'Хуудас', index: 'Хэлхээс', bibliography: 'Ном зүй', loi: 'Зургийн жагсаалт', lot: 'Хүснэгтийн жагсаалт', lov: 'Видеоны жагсаалт' },
  de: { contents: 'Inhalt', landmarks: 'Orientierungspunkte', pages: 'Seiten', cover: 'Umschlag', bodymatter: 'Beginn des Inhalts', page: 'Seite', index: 'Register', bibliography: 'Literaturverzeichnis', loi: 'Abbildungsverzeichnis', lot: 'Tabellenverzeichnis', lov: 'Videoverzeichnis' },
  zh: { contents: '目录', landmarks: '导航', pages: '页码', cover: '封面', bodymatter: '正文', page: '第', index: '索引', bibliography: '参考文献', loi: '插图目录', lot: '表格目录', lov: '视频目录' },
  ja: { contents: '目次', landmarks: 'ランドマーク', pages: 'ページ', cover: '表紙', bodymatter: '本文', page: 'p.', index: '索引', bibliography: '参考文献', loi: '図目次', lot: '表目次', lov: '動画目次' },
  ko: { contents: '목차', landmarks: '랜드마크', pages: '쪽 목록', cover: '표지', bodymatter: '본문', page: '쪽', index: '색인', bibliography: '참고 문헌', loi: '그림 목차', lot: '표 목차', lov: '동영상 목차' },
  ar: { contents: 'المحتويات', landmarks: 'معالم الكتاب', pages: 'الصفحات', cover: 'الغلاف', bodymatter: 'بداية المحتوى', page: 'صفحة', index: 'الفهرس الأبجدي', bibliography: 'المراجع', loi: 'قائمة الأشكال', lot: 'قائمة الجداول', lov: 'قائمة مقاطع الفيديو' },
  ...LATIN_NAV_STRINGS,
  ...INDIC_NAV_STRINGS,
  ...SEA_NAV_STRINGS,
};

/** The navigation strings of a BCP 47 language tag. */
export function navStrings(language: string): NavStrings {
  const primary = language.toLowerCase().split(/[-_]/)[0] ?? 'en';
  return STRINGS[latinKeyOf(language)] ?? STRINGS[primary] ?? STRINGS.en!;
}

/** Whether a language is written right to left (its base direction). */
export function isRtlLanguage(language: string): boolean {
  const primary = language.toLowerCase().split(/[-_]/)[0] ?? '';
  return ['ar', 'he', 'fa', 'ur', 'ps', 'sd', 'ug', 'yi', 'dv', 'ckb'].includes(primary);
}

/** The EPUB structural semantics of a list of resources of type `type`
 *  (#1949): `loi` (list of illustrations) for figures and pictures, `lot`
 *  for tables, `lov` for videos; undefined for any other type. */
export function listNavType(type: string): 'loi' | 'lot' | 'lov' | undefined {
  if (type === 'table') return 'lot';
  if (type === 'video') return 'lov';
  if (type === 'figure' || type === 'picture' || type === 'illustration' || type === 'plate' || type === 'map' || type === 'photo') return 'loi';
  return undefined;
}
