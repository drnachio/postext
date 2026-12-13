// The navigation words of the Indic languages of #2014 (Hindi, Bengali,
// Punjabi, Gujarati, Tamil, Telugu, Kannada, Malayalam), keyed by the
// primary language subtag.
import type { NavStrings } from './strings.js';

/** Contents, landmarks, pages, cover, start of content, page, index,
 *  bibliography, list of illustrations, of tables, of videos. */
type Row = [string, string, string, string, string, string, string, string, string, string, string];

const ROWS: Readonly<Record<string, Row>> = {
  hi: ['विषय-सूची', 'स्थलचिह्न', 'पृष्ठ', 'आवरण', 'पाठ का आरंभ', 'पृष्ठ', 'अनुक्रमणिका', 'संदर्भ ग्रंथ सूची', 'चित्रों की सूची', 'तालिकाओं की सूची', 'वीडियो की सूची'],
  bn: ['সূচিপত্র', 'ল্যান্ডমার্ক', 'পৃষ্ঠাসমূহ', 'প্রচ্ছদ', 'লেখার শুরু', 'পৃষ্ঠা', 'নির্ঘণ্ট', 'গ্রন্থপঞ্জি', 'চিত্রসূচি', 'সারণিসূচি', 'ভিডিও-সূচি'],
  pa: ['ਤਤਕਰਾ', 'ਨਿਸ਼ਾਨ', 'ਪੰਨੇ', 'ਕਵਰ', 'ਲਿਖਤ ਦੀ ਸ਼ੁਰੂਆਤ', 'ਪੰਨਾ', 'ਅਨੁਕ੍ਰਮਣਿਕਾ', 'ਪੁਸਤਕ ਸੂਚੀ', 'ਚਿੱਤਰਾਂ ਦੀ ਸੂਚੀ', 'ਸਾਰਣੀਆਂ ਦੀ ਸੂਚੀ', 'ਵੀਡੀਓ ਦੀ ਸੂਚੀ'],
  gu: ['અનુક્રમ', 'સીમાચિહ્નો', 'પાનાં', 'મુખપૃષ્ઠ', 'લખાણની શરૂઆત', 'પાનું', 'શબ્દસૂચિ', 'સંદર્ભ ગ્રંથસૂચિ', 'આકૃતિઓની યાદી', 'કોષ્ટકોની યાદી', 'વિડિયોની યાદી'],
  ta: ['பொருளடக்கம்', 'அடையாளங்கள்', 'பக்கங்கள்', 'அட்டை', 'உரையின் தொடக்கம்', 'பக்கம்', 'சொல்லடைவு', 'நூற்பட்டியல்', 'படங்களின் பட்டியல்', 'அட்டவணைகளின் பட்டியல்', 'காணொளிகளின் பட்டியல்'],
  te: ['విషయసూచిక', 'ముఖ్య స్థానాలు', 'పుటలు', 'ముఖచిత్రం', 'పాఠం ప్రారంభం', 'పుట', 'పదసూచిక', 'గ్రంథసూచి', 'చిత్రాల జాబితా', 'పట్టికల జాబితా', 'వీడియోల జాబితా'],
  kn: ['ಪರಿವಿಡಿ', 'ಹೆಗ್ಗುರುತುಗಳು', 'ಪುಟಗಳು', 'ಮುಖಪುಟ', 'ಪಠ್ಯದ ಆರಂಭ', 'ಪುಟ', 'ಪದಸೂಚಿ', 'ಗ್ರಂಥಸೂಚಿ', 'ಚಿತ್ರಗಳ ಪಟ್ಟಿ', 'ಕೋಷ್ಟಕಗಳ ಪಟ್ಟಿ', 'ವಿಡಿಯೋಗಳ ಪಟ್ಟಿ'],
  ml: ['ഉള്ളടക്കം', 'അടയാളങ്ങൾ', 'പേജുകൾ', 'പുറംചട്ട', 'പാഠത്തിന്റെ തുടക്കം', 'പേജ്', 'പദസൂചിക', 'ഗ്രന്ഥസൂചി', 'ചിത്രങ്ങളുടെ പട്ടിക', 'പട്ടികകളുടെ പട്ടിക', 'വീഡിയോകളുടെ പട്ടിക'],
};

/** The navigation words, as `strings.ts` reads them. */
export const INDIC_NAV_STRINGS: Readonly<Record<string, NavStrings>> = Object.fromEntries(Object.entries(ROWS).map(([k, r]) => [k, {
  contents: r[0], landmarks: r[1], pages: r[2], cover: r[3], bodymatter: r[4], page: r[5], index: r[6], bibliography: r[7], loi: r[8], lot: r[9], lov: r[10],
}]));

/** The accessible name of a footnote's link back to its marker. */
export const INDIC_BACK_LABELS: Readonly<Record<string, string>> = {
  hi: 'पाठ पर वापस जाएँ', bn: 'লেখায় ফিরে যান', pa: 'ਲਿਖਤ ਵੱਲ ਵਾਪਸ', gu: 'લખાણ પર પાછા જાઓ',
  ta: 'உரைக்குத் திரும்பு', te: 'పాఠానికి తిరిగి వెళ్లండి', kn: 'ಪಠ್ಯಕ್ಕೆ ಹಿಂತಿರುಗಿ', ml: 'പാഠത്തിലേക്ക് മടങ്ങുക',
};
