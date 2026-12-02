// The table of the chapter on languages (#1296): how many settings each
// edition of the guide sets for itself over the general ones. The counts
// are held to the configurations by `guideClaims.test.ts`.
import type { TableModel } from 'postext';
import type { GuideLang } from './lang.js';
import { table } from './featureTables.js';

/** Settings each group of editions sets for itself (`editionOverride`):
 *  the fewest and the most among the Latin editions (English leaves its
 *  hyphenation to its locale), then each edition in a script of its own (the
 *  Greek and Russian ones share a row: the same faces, the same count).
 *  `general` is the size of the layer they share. */
export const EDITION_OVERRIDES = { general: 1436, latin: [42, 43], el: 115, ru: 115, ar: 338, zh: 524, ja: 552 };

const WORDS: Record<GuideLang, { head: [string, string, string]; latin: [string, string, string]; el: [string, string, string]; ar: [string, string]; zh: [string, string]; ja: [string, string] }> = {
  en: {
    head: ['Editions', 'Script and direction', 'Settings of their own'],
    latin: ['English, Spanish, Catalan, Brazilian Portuguese, French, German, Italian', 'Latin, left to right', 'words only'],
    el: ['Greek, Russian', 'Greek and Cyrillic, left to right', 'words and typefaces'],
    ar: ['Arabic', 'Arabic, right to left, bound on the right'],
    zh: ['Simplified Chinese', 'Han, vertical, bound on the right'],
    ja: ['Japanese', 'Kanji and kana, vertical, bound on the right'],
  },
  es: {
    head: ['Ediciones', 'Escritura y dirección', 'Ajustes propios'],
    latin: ['Inglés, español, catalán, portugués de Brasil, francés, alemán, italiano', 'Latina, de izquierda a derecha', 'solo palabras'],
    el: ['Griego, ruso', 'Griega y cirílica, de izquierda a derecha', 'palabras y tipos'],
    ar: ['Árabe', 'Árabe, de derecha a izquierda, encuadernada a la derecha'],
    zh: ['Chino simplificado', 'Caracteres han, en vertical, encuadernada a la derecha'],
    ja: ['Japonés', 'Kanji y kana, en vertical, encuadernada a la derecha'],
  },
  ca: {
    head: ['Edicions', 'Escriptura i direcció', 'Ajustos propis'],
    latin: ['Anglès, castellà, català, portuguès del Brasil, francès, alemany, italià', 'Llatina, d\'esquerra a dreta', 'només paraules'],
    el: ['Grec, rus', 'Grega i ciríl·lica, d\'esquerra a dreta', 'paraules i tipus'],
    ar: ['Àrab', 'Àrab, de dreta a esquerra, enquadernat per la dreta'],
    zh: ['Xinès simplificat', 'Han, vertical, enquadernat per la dreta'],
    ja: ['Japonès', 'Kanji i kana, vertical, enquadernat per la dreta'],
  },
  'pt-BR': {
    head: ['Edições', 'Escrita e direção', 'Configurações próprias'],
    latin: ['Inglês, espanhol, catalão, português do Brasil, francês, alemão, italiano', 'Latina, da esquerda para a direita', 'só palavras'],
    el: ['Grego, russo', 'Grega e cirílica, da esquerda para a direita', 'palavras e fontes'],
    ar: ['Árabe', 'Árabe, da direita para a esquerda, encadernada pela direita'],
    zh: ['Chinês simplificado', 'Han, vertical, encadernada pela direita'],
    ja: ['Japonês', 'Kanji e kana, vertical, encadernada pela direita'],
  },
  fr: {
    head: ['Éditions', 'Écriture et sens de lecture', 'Réglages propres'],
    latin: ['Anglais, espagnol, catalan, français, allemand, italien, portugais du Brésil', 'Latine, de gauche à droite', 'des mots seulement'],
    el: ['Grec, russe', 'Grecque et cyrillique, de gauche à droite', 'des mots et des caractères'],
    ar: ['Arabe', 'Arabe, de droite à gauche, reliure à droite'],
    zh: ['Chinois simplifié', 'Han, verticale, reliure à droite'],
    ja: ['Japonais', 'Kanji et kana, verticale, reliure à droite'],
  },
  de: {
    head: ['Ausgaben', 'Schrift und Richtung', 'Eigene Einstellungen'],
    latin: ['Englisch, Spanisch, Katalanisch, brasilianisches Portugiesisch, Französisch, Deutsch, Italienisch', 'Lateinisch, von links nach rechts', 'nur Wörter'],
    el: ['Griechisch, Russisch', 'Griechisch und Kyrillisch, von links nach rechts', 'Wörter und Schriften'],
    ar: ['Arabisch', 'Arabisch, von rechts nach links, rechts gebunden'],
    zh: ['Vereinfachtes Chinesisch', 'Han, vertikal, rechts gebunden'],
    ja: ['Japanisch', 'Kanji und Kana, vertikal, rechts gebunden'],
  },
  it: {
    head: ['Edizioni', 'Scrittura e direzione', 'Impostazioni proprie'],
    latin: ['Inglese, spagnolo, catalano, francese, tedesco, italiano, portoghese del Brasile', 'Latina, da sinistra a destra', 'solo parole'],
    el: ['Greco, russo', 'Greca e cirillica, da sinistra a destra', 'parole e caratteri'],
    ar: ['Arabo', 'Araba, da destra a sinistra, rilegatura a destra'],
    zh: ['Cinese semplificato', 'Caratteri han, in verticale, rilegatura a destra'],
    ja: ['Giapponese', 'Kanji e kana, in verticale, rilegatura a destra'],
  },
  el: {
    head: ['Εκδόσεις', 'Γραφή και κατεύθυνση', 'Δικές τους ρυθμίσεις'],
    latin: ['Αγγλικά, ισπανικά, καταλανικά, πορτογαλικά Βραζιλίας, γαλλικά, γερμανικά, ιταλικά', 'Λατινική, από αριστερά προς τα δεξιά', 'μόνο λέξεις'],
    el: ['Ελληνικά, ρωσικά', 'Ελληνική και κυριλλική, από αριστερά προς τα δεξιά', 'λέξεις και γραμματοσειρές'],
    ar: ['Αραβικά', 'Αραβική, από δεξιά προς τα αριστερά, δέσιμο δεξιά'],
    zh: ['Απλοποιημένα κινεζικά', 'Ιδεογράμματα Han, κατακόρυφα, δέσιμο δεξιά'],
    ja: ['Ιαπωνικά', 'Κάντζι και κάνα, κατακόρυφα, δέσιμο δεξιά'],
  },
  ru: {
    head: ['Языковые версии', 'Письменность и направление', 'Собственные настройки'],
    latin: ['Английская, испанская, каталанская, бразильская португальская, французская, немецкая, итальянская', 'Латиница, слева направо', 'только слова'],
    el: ['Греческая, русская', 'Греческое письмо и кириллица, слева направо', 'слова и шрифты'],
    ar: ['Арабская', 'Арабское письмо, справа налево, переплёт справа'],
    zh: ['Упрощённая китайская', 'Иероглифы, вертикально, переплёт справа'],
    ja: ['Японская', 'Кандзи и кана, вертикально, переплёт справа'],
  },
  ar: {
    head: ['الطبعات', 'الكتابة والاتجاه', 'إعدادات خاصة بها'],
    latin: ['الإنجليزية، والإسبانية، والكتالانية، والفرنسية، والألمانية، والإيطالية، والبرتغالية البرازيلية', 'لاتينية، من اليسار إلى اليمين', 'كلمات فقط'],
    el: ['اليونانية، والروسية', 'يونانية وسيريلية، من اليسار إلى اليمين', 'كلمات وخطوط'],
    ar: ['العربية', 'عربية، من اليمين إلى اليسار، مجلَّدة من اليمين'],
    zh: ['الصينية المبسّطة', 'صينية، عمودية، مجلَّدة من اليمين'],
    ja: ['اليابانية', 'كانجي وكانا، عمودية، مجلَّدة من اليمين'],
  },
  'zh-Hans': {
    head: ['版本', '文字与方向', '各自设置的项目'],
    latin: ['英文、西班牙文、加泰罗尼亚文、巴西葡萄牙文、法文、德文、意大利文', '拉丁字母，从左到右', '只有文字'],
    el: ['希腊文、俄文', '希腊字母和西里尔字母，从左到右', '文字和字体'],
    ar: ['阿拉伯文', '阿拉伯字母，从右到左，右侧装订'],
    zh: ['简体中文', '汉字，竖排，右侧装订'],
    ja: ['日文', '汉字和假名，竖排，右侧装订'],
  },
  ja: {
    head: ['版', '文字と組方向', '独自の設定'],
    latin: ['英語、スペイン語、カタルーニャ語、ブラジル・ポルトガル語、フランス語、ドイツ語、イタリア語', 'ラテン文字、左から右', '言葉だけ'],
    el: ['ギリシャ語、ロシア語', 'ギリシャ文字とキリル文字、左から右', '言葉と書体'],
    ar: ['アラビア語', 'アラビア文字、右から左、右綴じ'],
    zh: ['簡体字中国語', '漢字、縦組み、右綴じ'],
    ja: ['日本語', '漢字と仮名、縦組み、右綴じ'],
  },
};

export function editionLayersTableModel(lang: GuideLang): TableModel {
  const w = WORDS[lang];
  const n = EDITION_OVERRIDES;
  return table(w.head, [
    [w.latin[0], w.latin[1], `${n.latin[0]}–${n.latin[1]} (${w.latin[2]})`],
    [w.el[0], w.el[1], `${n.el} (${w.el[2]})`],
    [w.ar[0], w.ar[1], String(n.ar)],
    [w.zh[0], w.zh[1], String(n.zh)],
    [w.ja[0], w.ja[1], String(n.ja)],
  ]);
}
