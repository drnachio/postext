// The navigation words of Thai, Lao, Khmer and Myanmar (Burmese) (#2015),
// keyed by the primary language subtag.
import type { NavStrings } from './strings.js';

/** Contents, landmarks, pages, cover, start of content, page, index,
 *  bibliography, list of illustrations, of tables, of videos. */
type Row = [string, string, string, string, string, string, string, string, string, string, string];

const ROWS: Readonly<Record<string, Row>> = {
  th: ['สารบัญ', 'จุดสังเกต', 'หน้า', 'ปก', 'เริ่มเนื้อหา', 'หน้า', 'ดัชนี', 'บรรณานุกรม', 'สารบัญภาพ', 'สารบัญตาราง', 'สารบัญวิดีโอ'],
  lo: ['ສາລະບານ', 'ຈຸດສັງເກດ', 'ໜ້າ', 'ປົກ', 'ເລີ່ມເນື້ອໃນ', 'ໜ້າ', 'ດັດຊະນີ', 'ບັນນານຸກົມ', 'ສາລະບານຮູບ', 'ສາລະບານຕາຕະລາງ', 'ສາລະບານວິດີໂອ'],
  km: ['មាតិកា', 'ចំណុចសម្គាល់', 'ទំព័រ', 'គម្រប', 'ដើមអត្ថបទ', 'ទំព័រ', 'លិបិក្រម', 'គន្ថនិទ្ទេស', 'បញ្ជីរូបភាព', 'បញ្ជីតារាង', 'បញ្ជីវីដេអូ'],
  my: ['မာတိကာ', 'မှတ်တိုင်များ', 'စာမျက်နှာများ', 'မျက်နှာဖုံး', 'စာသား အစ', 'စာမျက်နှာ', 'အညွှန်း', 'ကျမ်းကိုးစာရင်း', 'ပုံများ စာရင်း', 'ဇယားများ စာရင်း', 'ဗီဒီယိုများ စာရင်း'],
};

/** The navigation words, as `strings.ts` reads them. */
export const SEA_NAV_STRINGS: Readonly<Record<string, NavStrings>> = Object.fromEntries(Object.entries(ROWS).map(([k, r]) => [k, {
  contents: r[0], landmarks: r[1], pages: r[2], cover: r[3], bodymatter: r[4], page: r[5], index: r[6], bibliography: r[7], loi: r[8], lot: r[9], lov: r[10],
}]));

/** The accessible name of a footnote's link back to its marker. */
export const SEA_BACK_LABELS: Readonly<Record<string, string>> = {
  th: 'กลับไปที่เนื้อความ', lo: 'ກັບໄປຫາເນື້ອໃນ', km: 'ត្រឡប់ទៅអត្ថបទវិញ', my: 'စာသားသို့ ပြန်သွားရန်',
};
