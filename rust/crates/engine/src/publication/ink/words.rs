// Derived from the 1.x ink and die-line vocabulary by migration/idml/ink-words.py.
#[rustfmt::skip]
pub(super) const VARNISH: super::Terms = super::Terms {
    whole: &["barniz", "drucklack", "lack", "lacquer", "overprint varnish", "spot uv", "spot-lack", "spot-uv", "spotlack", "spotuv", "uv coating", "uv lack", "uv varnish", "uv-coating", "uv-lack", "uv-varnish", "uvcoating", "uvi", "uvlack", "uvvarnish", "varnish", "vernice", "vernis", "verniz", "vernís", "вернис", "верніс", "лак", "уф-лак", "уфлак"],
    prefix: &["βερνίκ", "βερνικ", "лакировк"],
    anywhere: &["ニス", "バーニッシュ", "光油", "上光", "ورنيش"],
};
#[rustfmt::skip]
pub(super) const FOIL: super::Terms = super::Terms {
    whole: &["dorure", "dorure à chaud", "estampacion", "estampación", "estampado en caliente", "estampagem", "estampagem a quente", "estampat", "foil", "foil stamping", "folienpragung", "folienprägung", "heissfolie", "heißfolie", "hot foil", "hot stamp", "hot stamping", "hot-foil", "hot-stamp", "hot-stamping", "hotfoil", "hotstamp", "hotstamping", "lamina", "lámina", "marquage à chaud", "pragefolie", "prägefolie", "stampa a caldo", "stamping foil", "φοιλ", "φόιλ"],
    prefix: &["αργυροτυπ", "θερμοτυπ", "χρυσοτυπ", "тиснени", "фольг"],
    anywhere: &["烫金", "烫银", "燙金", "箔押し", "箔", "ホイル", "رقائق", "بصمة ساخنة", "ختم حراري"],
};
#[rustfmt::skip]
pub(super) const FLUORESCENT: super::Terms = super::Terms {
    whole: &["fluo", "fluor", "fluorescent", "fluorescente", "fluoreszenz", "fluoreszierend", "flúor", "neon", "neón"],
    prefix: &["leucht", "φθορίζ", "φθοριζ", "φωσφορίζ", "φωσφοριζ", "неон", "флуоресцентн", "флюоресцентн"],
    anywhere: &["蛍光", "荧光", "螢光", "ネオン", "فلوري", "فسفوري", "فلورسنت", "نيون"],
};
#[rustfmt::skip]
pub(super) const METALLIC: super::Terms = super::Terms {
    whole: &["argent", "argentato", "argento", "argenté", "argentée", "bronce", "bronze", "bronzo", "cobre", "copper", "coure", "cuivre", "daurada", "daurat", "dorado", "dorato", "doré", "dorée", "dourado", "gold", "goldfarben", "kupfer", "metal", "metalica", "metalico", "metalizada", "metalizado", "metallic", "metallica", "metallico", "metallics", "metallisch", "metallizzata", "metallizzato", "metal·litzada", "metal·litzade", "metal·litzat", "metàl·lic", "metàl·lica", "metálica", "metálico", "métal", "métallique", "métallisé", "métallisée", "oro", "ouro", "plata", "plateado", "prata", "prateado", "rame", "silber", "silbern", "silver", "αργυρά", "αργυράς", "αργυρή", "αργυρής", "αργυρη", "αργυρης", "αργυρο", "αργυρος", "αργυρό", "αργυρός", "ασήμι", "ασημί", "ασημι", "μέταλλο", "μεταλλο", "χαλκί", "χαλκι", "χαλκο", "χαλκος", "χαλκό", "χαλκός", "χρυσή", "χρυσαφί", "χρυσαφι", "χρυση", "χρυσο", "χρυσος", "χρυσό", "χρυσός", "медь", "металлик"],
    prefix: &["ασημέν", "ασημεν", "μεταλλικ", "μπροντζ", "μπρουντζ", "μπρούντζ", "μπρόντζ", "χάλκιν", "χαλκιν", "χρυσαφέν", "χρυσαφεν", "бронз", "золот", "медн", "металлизированн", "серебр"],
    anywhere: &["金色", "银色", "銀色", "专金", "专银", "金属", "金屬", "ゴールド", "シルバー", "メタリック", "カッパー", "ブロンズ", "金", "銀", "银", "銅", "铜", "ذهب", "فضي", "فضة", "معدني", "نحاس", "برونز"],
};
#[rustfmt::skip]
pub(super) const WHITE: super::Terms = super::Terms {
    whole: &["bianco", "blanc", "blanca", "blanco", "branco", "deckweiss", "deckweiß", "opaque white", "weiss", "weiß", "white", "άσπρα", "άσπρας", "άσπρη", "άσπρης", "άσπρο", "άσπρος", "ασπρα", "ασπρας", "ασπρη", "ασπρης", "ασπρο", "ασπρος", "λευκά", "λευκάς", "λευκή", "λευκής", "λευκη", "λευκης", "λευκο", "λευκος", "λευκό", "λευκός", "белая", "белила", "белое", "белые", "белый"],
    prefix: &[],
    anywhere: &["白", "ホワイト", "أبيض", "بيضاء"],
};
#[rustfmt::skip]
pub(super) const SOFTTOUCH: super::Terms = super::Terms {
    whole: &["soft feel", "soft touch", "soft-feel", "soft-touch", "soft-touch-lack", "soft-touchlack", "softfeel", "softtouch", "softtouch-lack", "softtouchlack", "tacte suau", "tacto suave", "toque suave", "toucher doux", "απαλή αφή", "απαλή αφη", "απαλη αφή", "απαλη αφη", "софт-тач", "софттач"],
    prefix: &[],
    anywhere: &["ソフトタッチ", "触感", "肤感", "ملمس ناعم"],
};
#[rustfmt::skip]
pub(super) const SATIN: super::Terms = super::Terms {
    whole: &["acetinado", "satin", "satinada", "satinado", "satinato", "satiné", "satinée", "seidenglanz", "seidenmatt", "setinada", "setinat", "σατέν", "σατεν"],
    prefix: &["σατινέ", "σατινε", "полумат", "сатин"],
    anywhere: &["サテン", "丝光", "絲光", "ساتان"],
};
#[rustfmt::skip]
pub(super) const MATTE: super::Terms = super::Terms {
    whole: &["fosco", "mat", "mate", "matt", "matte", "mattiert", "opaco", "θαμπή", "θαμπη", "θαμπο", "θαμπό", "μάτ", "ματ"],
    prefix: &["матов"],
    anywhere: &["マット", "哑光", "亚光", "啞光", "مطفي"],
};
#[rustfmt::skip]
pub(super) const GLOSS: super::Terms = super::Terms {
    whole: &["brilhante", "brilho", "brillant", "brillante", "brillo", "glanz", "gloss", "glossy", "glänzend", "hochglanz", "lucido", "γγλος", "γγλός", "γκλος", "γκλός", "глянец"],
    prefix: &["γυαλιστερ", "глянц"],
    anywhere: &["グロス", "光沢", "亮光", "لامع"],
};
#[rustfmt::skip]
pub(super) const DIE: super::Terms = super::Terms {
    whole: &["cut contour", "cut line", "cutcontour", "cutline", "cutter", "decoupe", "die", "die cut", "die cutting", "die line", "diecut", "diecutting", "dieline", "découpe", "faca", "fustella", "kiss cut", "kisscut", "linea de troquel", "línea de troquel", "thru cut", "thrucut", "troquel", "troquelado"],
    prefix: &["stanz"],
    anywhere: &["模切", "刀模", "刀版", "抜き型", "トムソン", "قالب القص"],
};
