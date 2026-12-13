// The words exercises, covers, the Word placeholders and the HTML version
// switch print in the Indic languages of #2014, keyed by the primary
// language subtag as those tables are.

/** Exercise, true/false letters, solutions, check, show and hide the
 *  solution, try again, right, wrong, hint, blank, score, across, down,
 *  check (n left), no checks left, try again (n left). */
type ExerciseRow = [string, [string, string], string, string, string, string, string, string, string, string, string, string, string, string, string, string, string];

const EXERCISE_ROWS: Readonly<Record<string, ExerciseRow>> = {
  hi: ['अभ्यास', ['स', 'ग'], 'हल', 'जाँचें', 'हल दिखाएँ', 'हल छिपाएँ', 'फिर से करें', 'सही!', 'पूरी तरह सही नहीं', 'संकेत', 'रिक्त स्थान', '{total} में से {right}', 'बाएँ से दाएँ', 'ऊपर से नीचे', 'जाँचें ({n} शेष)', 'कोई जाँच शेष नहीं', 'फिर से करें ({n} शेष)'],
  bn: ['অনুশীলনী', ['স', 'মি'], 'সমাধান', 'যাচাই করুন', 'সমাধান দেখুন', 'সমাধান লুকান', 'আবার চেষ্টা করুন', 'সঠিক!', 'পুরোপুরি ঠিক নয়', 'সংকেত', 'শূন্যস্থান', '{total}-এর মধ্যে {right}', 'পাশাপাশি', 'উপর-নিচ', 'যাচাই করুন ({n} বাকি)', 'আর যাচাই বাকি নেই', 'আবার চেষ্টা করুন ({n} বাকি)'],
  pa: ['ਅਭਿਆਸ', ['ਸ', 'ਗ'], 'ਹੱਲ', 'ਜਾਂਚੋ', 'ਹੱਲ ਦਿਖਾਓ', 'ਹੱਲ ਲੁਕਾਓ', 'ਮੁੜ ਕੋਸ਼ਿਸ਼ ਕਰੋ', 'ਸਹੀ!', 'ਪੂਰੀ ਤਰ੍ਹਾਂ ਸਹੀ ਨਹੀਂ', 'ਸੰਕੇਤ', 'ਖਾਲੀ ਥਾਂ', '{total} ਵਿੱਚੋਂ {right}', 'ਖੱਬੇ ਤੋਂ ਸੱਜੇ', 'ਉੱਪਰ ਤੋਂ ਹੇਠਾਂ', 'ਜਾਂਚੋ ({n} ਬਾਕੀ)', 'ਕੋਈ ਜਾਂਚ ਬਾਕੀ ਨਹੀਂ', 'ਮੁੜ ਕੋਸ਼ਿਸ਼ ਕਰੋ ({n} ਬਾਕੀ)'],
  gu: ['સ્વાધ્યાય', ['સા', 'ખો'], 'ઉકેલ', 'ચકાસો', 'ઉકેલ બતાવો', 'ઉકેલ છુપાવો', 'ફરી પ્રયાસ કરો', 'સાચું!', 'પૂરેપૂરું સાચું નથી', 'સંકેત', 'ખાલી જગ્યા', '{total}માંથી {right}', 'આડું', 'ઊભું', 'ચકાસો ({n} બાકી)', 'હવે ચકાસણી બાકી નથી', 'ફરી પ્રયાસ કરો ({n} બાકી)'],
  ta: ['பயிற்சி', ['ச', 'த'], 'விடைகள்', 'சரிபார்', 'விடையைக் காட்டு', 'விடையை மறை', 'மீண்டும் முயல்க', 'சரி!', 'முழுமையாகச் சரியில்லை', 'குறிப்பு', 'கோடிட்ட இடம்', '{total}-இல் {right}', 'குறுக்காக', 'நெடுக்காக', 'சரிபார் ({n} மீதம்)', 'சரிபார்ப்புகள் தீர்ந்தன', 'மீண்டும் முயல்க ({n} மீதம்)'],
  te: ['అభ్యాసం', ['ఒ', 'త'], 'సమాధానాలు', 'సరిచూడండి', 'సమాధానం చూపించు', 'సమాధానం దాచు', 'మళ్లీ ప్రయత్నించండి', 'సరైనది!', 'పూర్తిగా సరికాదు', 'సూచన', 'ఖాళీ', '{total}లో {right}', 'అడ్డం', 'నిలువు', 'సరిచూడండి ({n} మిగిలాయి)', 'ఇంకా సరిచూసే అవకాశాలు లేవు', 'మళ్లీ ప్రయత్నించండి ({n} మిగిలాయి)'],
  kn: ['ಅಭ್ಯಾಸ', ['ಸ', 'ತ'], 'ಉತ್ತರಗಳು', 'ಪರಿಶೀಲಿಸಿ', 'ಉತ್ತರ ತೋರಿಸಿ', 'ಉತ್ತರ ಮರೆಮಾಡಿ', 'ಮತ್ತೆ ಪ್ರಯತ್ನಿಸಿ', 'ಸರಿ!', 'ಪೂರ್ತಿ ಸರಿಯಲ್ಲ', 'ಸುಳಿವು', 'ಖಾಲಿ ಜಾಗ', '{total}ರಲ್ಲಿ {right}', 'ಅಡ್ಡ', 'ಉದ್ದ', 'ಪರಿಶೀಲಿಸಿ ({n} ಉಳಿದಿವೆ)', 'ಪರಿಶೀಲನೆಗಳು ಮುಗಿದಿವೆ', 'ಮತ್ತೆ ಪ್ರಯತ್ನಿಸಿ ({n} ಉಳಿದಿವೆ)'],
  ml: ['അഭ്യാസം', ['ശ', 'തെ'], 'ഉത്തരങ്ങൾ', 'പരിശോധിക്കുക', 'ഉത്തരം കാണിക്കുക', 'ഉത്തരം മറയ്ക്കുക', 'വീണ്ടും ശ്രമിക്കുക', 'ശരി!', 'പൂർണമായും ശരിയല്ല', 'സൂചന', 'വിട്ടുപോയ ഭാഗം', '{total}-ൽ {right}', 'വിലങ്ങനെ', 'നെടുകെ', 'പരിശോധിക്കുക ({n} ബാക്കി)', 'പരിശോധനകൾ തീർന്നു', 'വീണ്ടും ശ്രമിക്കുക ({n} ബാക്കി)'],
};

/** The exercise words, as `defaults/boxes/exercises.ts` reads them. */
export const INDIC_EXERCISE_WORDS = Object.fromEntries(Object.entries(EXERCISE_ROWS).map(([k, r]) => [k, {
  exercise: r[0], trueFalse: r[1], solutions: r[2], check: r[3], showSolution: r[4], hideSolution: r[5], reset: r[6], correct: r[7], wrong: r[8],
  hint: r[9], blank: r[10], score: r[11], across: r[12], down: r[13], checkLeft: r[14], noChecksLeft: r[15], resetLeft: r[16],
}]));

/** "ISBN of the complete work" on a volume's cover. */
export const INDIC_WORK_ISBN: Readonly<Record<string, string>> = {
  hi: 'संपूर्ण कृति का ISBN', bn: 'সম্পূর্ণ গ্রন্থের ISBN', pa: 'ਪੂਰੀ ਰਚਨਾ ਦਾ ISBN', gu: 'સંપૂર્ણ કૃતિનો ISBN',
  ta: 'முழுத் தொகுப்பின் ISBN', te: 'సంపూర్ణ గ్రంథం ISBN', kn: 'ಸಂಪೂರ್ಣ ಕೃತಿಯ ISBN', ml: 'സമ്പൂർണ കൃതിയുടെ ISBN',
};

/** The Word placeholders of a composed page, a comic page and a strip,
 *  and where to see them. */
export const INDIC_PAGE_WORDS: Readonly<Record<string, { composedPage: string; comicPage: string; strip: string; see: string }>> = Object.fromEntries(Object.entries({
  hi: ['रचित पृष्ठ', 'कॉमिक पृष्ठ', 'कॉमिक स्ट्रिप', 'PDF देखें'], bn: ['বিন্যস্ত পৃষ্ঠা', 'কমিক পৃষ্ঠা', 'কমিক স্ট্রিপ', 'PDF দেখুন'],
  pa: ['ਜੋੜਿਆ ਪੰਨਾ', 'ਕਾਮਿਕ ਪੰਨਾ', 'ਕਾਮਿਕ ਸਟ੍ਰਿਪ', 'PDF ਦੇਖੋ'], gu: ['ગોઠવેલું પાનું', 'કૉમિક પાનું', 'કૉમિક સ્ટ્રિપ', 'PDF જુઓ'],
  ta: ['வடிவமைத்த பக்கம்', 'படக்கதைப் பக்கம்', 'படக்கதைத் துண்டு', 'PDF-ஐக் காண்க'], te: ['కూర్చిన పుట', 'కామిక్ పుట', 'కామిక్ స్ట్రిప్', 'PDF చూడండి'],
  kn: ['ಸಂಯೋಜಿತ ಪುಟ', 'ಕಾಮಿಕ್ ಪುಟ', 'ಕಾಮಿಕ್ ಪಟ್ಟಿ', 'PDF ನೋಡಿ'], ml: ['സംവിധാനം ചെയ്ത പേജ്', 'കോമിക് പേജ്', 'കോമിക് സ്ട്രിപ്പ്', 'PDF കാണുക'],
}).map(([k, [composedPage, comicPage, strip, see]]) => [k, { composedPage, comicPage, strip, see }]));

/** The note in place of a word search or crossword grid in Word. */
export const INDIC_GRID_NOTE: Readonly<Record<string, string>> = {
  hi: 'ग्रिड PDF में है।', bn: 'গ্রিডটি PDF-এ আছে।', pa: 'ਗ੍ਰਿੱਡ PDF ਵਿੱਚ ਹੈ।', gu: 'ગ્રિડ PDFમાં છે.',
  ta: 'கட்டம் PDF-இல் உள்ளது.', te: 'గ్రిడ్ PDFలో ఉంది.', kn: 'ಗ್ರಿಡ್ PDFನಲ್ಲಿದೆ.', ml: 'ഗ്രിഡ് PDF-ൽ ഉണ്ട്.',
};

/** The version switch of an HTML book with several versions. */
export const INDIC_VERSION_WORDS: Readonly<Record<string, { version: string; showing: string }>> = Object.fromEntries(Object.entries({
  hi: ['संस्करण', 'दिखाया जा रहा है: {version}'], bn: ['সংস্করণ', 'দেখানো হচ্ছে: {version}'], pa: ['ਸੰਸਕਰਣ', 'ਦਿਖਾਇਆ ਜਾ ਰਿਹਾ: {version}'],
  gu: ['આવૃત્તિ', 'બતાવાય છે: {version}'], ta: ['பதிப்பு', 'காட்டப்படுவது: {version}'], te: ['సంచిక', 'చూపుతున్నది: {version}'],
  kn: ['ಆವೃತ್ತಿ', 'ತೋರಿಸುತ್ತಿರುವುದು: {version}'], ml: ['പതിപ്പ്', 'കാണിക്കുന്നത്: {version}'],
}).map(([k, [version, showing]]) => [k, { version, showing }]));
