// The words exercises, covers, the Word placeholders and the HTML version
// switch print in Thai, Lao, Khmer and Myanmar (Burmese) (#2015), keyed by
// the primary language subtag as those tables are.

/** Exercise, true/false letters, solutions, check, show and hide the
 *  solution, try again, right, wrong, hint, blank, score, across, down,
 *  check (n left), no checks left, try again (n left). Myanmar writes true
 *  and false out (မှန် and မှား share their first letter). */
type ExerciseRow = [string, [string, string], string, string, string, string, string, string, string, string, string, string, string, string, string, string, string];

const EXERCISE_ROWS: Readonly<Record<string, ExerciseRow>> = {
  th: ['แบบฝึกหัด', ['ถ', 'ผ'], 'เฉลย', 'ตรวจคำตอบ', 'แสดงเฉลย', 'ซ่อนเฉลย', 'ลองอีกครั้ง', 'ถูกต้อง!', 'ยังไม่ถูกทั้งหมด', 'คำใบ้', 'ช่องว่าง', '{right} จาก {total}', 'แนวนอน', 'แนวตั้ง', 'ตรวจคำตอบ (เหลือ {n} ครั้ง)', 'ไม่เหลือสิทธิ์ตรวจคำตอบแล้ว', 'ลองอีกครั้ง (เหลือ {n} ครั้ง)'],
  lo: ['ແບບຝຶກຫັດ', ['ຖ', 'ຜ'], 'ຄຳຕອບ', 'ກວດຄຳຕອບ', 'ສະແດງຄຳຕອບ', 'ເຊື່ອງຄຳຕອບ', 'ລອງໃໝ່', 'ຖືກຕ້ອງ!', 'ຍັງບໍ່ຖືກທັງໝົດ', 'ຄຳແນະນຳ', 'ບ່ອນຫວ່າງ', '{right} ຈາກ {total}', 'ລວງນອນ', 'ລວງຕັ້ງ', 'ກວດຄຳຕອບ (ເຫຼືອ {n} ເທື່ອ)', 'ບໍ່ມີການກວດເຫຼືອແລ້ວ', 'ລອງໃໝ່ (ເຫຼືອ {n} ເທື່ອ)'],
  km: ['លំហាត់', ['ត', 'ខ'], 'ចម្លើយ', 'ពិនិត្យ', 'បង្ហាញចម្លើយ', 'លាក់ចម្លើយ', 'សាកម្ដងទៀត', 'ត្រឹមត្រូវ!', 'មិនទាន់ត្រឹមត្រូវទាំងស្រុង', 'តម្រុយ', 'ចន្លោះទទេ', '{right} លើ {total}', 'ផ្ដេក', 'បញ្ឈរ', 'ពិនិត្យ (នៅសល់ {n})', 'អស់ការពិនិត្យហើយ', 'សាកម្ដងទៀត (នៅសល់ {n})'],
  my: ['လေ့ကျင့်ခန်း', ['မှန်', 'မှား'], 'အဖြေများ', 'စစ်ဆေးရန်', 'အဖြေပြရန်', 'အဖြေဖျောက်ရန်', 'ထပ်ကြိုးစားပါ', 'မှန်ပါသည်!', 'အပြည့်အဝ မမှန်သေးပါ', 'အရိပ်အမြွက်', 'ကွက်လပ်', '{total} တွင် {right}', 'အလျားလိုက်', 'ဒေါင်လိုက်', 'စစ်ဆေးရန် ({n} ကြိမ် ကျန်)', 'စစ်ဆေးခွင့် မကျန်တော့ပါ', 'ထပ်ကြိုးစားပါ ({n} ကြိမ် ကျန်)'],
};

/** The exercise words, as `defaults/boxes/exercises.ts` reads them. */
export const SEA_EXERCISE_WORDS = Object.fromEntries(Object.entries(EXERCISE_ROWS).map(([k, r]) => [k, {
  exercise: r[0], trueFalse: r[1], solutions: r[2], check: r[3], showSolution: r[4], hideSolution: r[5], reset: r[6], correct: r[7], wrong: r[8],
  hint: r[9], blank: r[10], score: r[11], across: r[12], down: r[13], checkLeft: r[14], noChecksLeft: r[15], resetLeft: r[16],
}]));

/** "ISBN of the complete work" on a volume's cover. */
export const SEA_WORK_ISBN: Readonly<Record<string, string>> = {
  th: 'ISBN ของชุดสมบูรณ์', lo: 'ISBN ຂອງຊຸດທັງໝົດ', km: 'ISBN នៃស្នាដៃទាំងមូល', my: 'စာအုပ်တစ်စုံလုံး၏ ISBN',
};

/** The Word placeholders of a composed page, a comic page and a strip,
 *  and where to see them. */
export const SEA_PAGE_WORDS: Readonly<Record<string, { composedPage: string; comicPage: string; strip: string; see: string }>> = Object.fromEntries(Object.entries({
  th: ['หน้าจัดวาง', 'หน้าการ์ตูน', 'การ์ตูนช่อง', 'ดูใน PDF'], lo: ['ໜ້າຈັດວາງ', 'ໜ້າກາຕູນ', 'ກາຕູນຊ່ອງ', 'ເບິ່ງໃນ PDF'],
  km: ['ទំព័ររៀបចំ', 'ទំព័ររឿងគំនូរ', 'រឿងគំនូរខ្លី', 'មើលក្នុង PDF'], my: ['ပုံစံချ စာမျက်နှာ', 'ကာတွန်း စာမျက်နှာ', 'ကာတွန်းအကွက်', 'PDF တွင် ကြည့်ပါ'],
}).map(([k, [composedPage, comicPage, strip, see]]) => [k, { composedPage, comicPage, strip, see }]));

/** The note in place of a word search or crossword grid in Word. */
export const SEA_GRID_NOTE: Readonly<Record<string, string>> = {
  th: 'ตารางอยู่ใน PDF', lo: 'ຕາລາງຢູ່ໃນ PDF', km: 'ក្រឡាមាននៅក្នុង PDF។', my: 'ဇယားကွက်သည် PDF တွင် ရှိသည်။',
};

/** The version switch of an HTML book with several versions. */
export const SEA_VERSION_WORDS: Readonly<Record<string, { version: string; showing: string }>> = Object.fromEntries(Object.entries({
  th: ['ฉบับ', 'กำลังแสดง: {version}'], lo: ['ສະບັບ', 'ກຳລັງສະແດງ: {version}'], km: ['កំណែ', 'កំពុងបង្ហាញ៖ {version}'], my: ['ဗားရှင်း', 'ပြသနေသည်- {version}'],
}).map(([k, [version, showing]]) => [k, { version, showing }]));
