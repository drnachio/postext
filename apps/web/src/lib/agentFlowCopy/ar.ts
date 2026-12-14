import type { AgentFlowBundle } from "./types";

export const AR_AGENT_FLOW: AgentFlowBundle = {
  hero: {
    agentCta: "ابدأ مع وكيل ذكاء اصطناعي",
    agentTab: "مع وكيل ذكاء اصطناعي",
    devTab: "للمطوّرين",
    agentPrompt: "استخدم Postext (postext.dev) لتصميم وتنضيد هذه المطبوعة.",
    agentHint: "افتح Claude Code أو Antigravity أو Codex أو أي وكيل ذكاء اصطناعي والصق هذه الجملة — بلا برمجة.",
    devJump: "عرض البداية السريعة بـ TypeScript",
    copyPromptLabel: "نسخ المطالبة الأولية",
    copiedPromptLabel: "تم نسخ المطالبة الأولية",
    tablistLabel: "اختر طريقة البدء مع Postext",
  },
  section: {
    eyebrow: "بلا برمجة · من الصفر",
    title: "افتح وكيل الذكاء الاصطناعي واطلب منه استخدام Postext",
    lead: "لست بحاجة إلى معرفة Markdown أو برامج التنضيد أو كيفية عمل Postext من الداخل. افتح Claude Code أو Antigravity أو Codex أو أي وكيل تفضّله، ووجّه كتابك أو تقريرك أو مجلتك أو دورتك بلغة طبيعية بسيطة.",
    agentsLabel: "يعمل مع Claude Code وAntigravity وCodex وCursor وGemini CLI وأي وكيل متوافق",
    pillars: [
      {
        id: "replicate",
        title: "حاكِ أعمالك الحالية بأمانة",
        description: "ضع ملفات PDF أو Word أو PowerPoint أو InDesign أو EPUB في مجلد واحد، واطلب من وكيلك إعادة بنائها في Postext بدقة — أو تجديد تصميمها مع حفظ كل كلمة.",
      },
      {
        id: "create",
        title: "أنشئ مطبوعة جديدة من الصفر",
        description: "أحضر ملاحظاتك الأولية أو مسوداتك أو مجرد فكرة. سيقترح الوكيل البنية ويصمم الصفحات وينتج كتباً أو تقارير أو كراسات بجودة المطبعة.",
      },
      {
        id: "aesthetic",
        title: "وجّه الذوق الجمالي دون مصطلحات تقنية",
        description: "شارك لقطات لكتب تعجبك أو ألوان هويتك، أو صف الإحساس («رواية أدبية دافئة»، «تقرير سويسري أنيق»). قارن بين خيارين للفصل الأول قبل المواصلة.",
      },
      {
        id: "iterate",
        title: "راجع ونقّح بكل سلاسة",
        description: "افتح ملف .postext في ساحة المتصفح (Sandbox) لمعاينة الكتاب ثلاثي الأبعاد وPDF وHTML وEPUB. اطلب هوامش أوسع أو صناديق جديدة أو ترجمات كاملة دون أن يختل التصميم أبداً.",
      },
    ],
    exampleEyebrow: "هذا كل ما يلزم",
    exampleTitle: "محادثة بلغة طبيعية",
    turns: [
      {
        step: "01 · ابدأ",
        text: "«استخدم Postext (postext.dev) لتحويل ملاحظاتي في ./drafts إلى دليل ترحيبي بحجم A5 بافتتاحيات فصول واضحة وصناديق نصائح.»",
      },
      {
        step: "02 · الجمالية",
        text: "«استلهم الهوامش الواسعة من reference.png بألواننا الكحلي والرمل الدافئ. اعرض لي أولاً خيارين بصريين للفصل الأول.»",
      },
      {
        step: "03 · طوّر",
        text: "«أحببت الخيار الأول! امنح عناوين الفصول مزيداً من الفراغ، وأضف طبعة إنجليزية بالتصميم نفسه، ثم صدّر PDF و.postext.»",
      },
    ],
    ctaLabel: "اقرأ الدليل غير التقني للوكلاء",
    secondaryLabel: "جرّب كتاباً حيّاً في Sandbox",
  },
  install: {
    tablistLabel: "اختر نقطة البداية",
    agentTab: "مع وكيل ذكاء اصطناعي (بلا برمجة)",
    devTab: "باستخدام TypeScript",
    agentEyebrow: "بلا إعداد مسبق",
    agentTitle: "افتح وكيلك واطلب منه Postext",
    agentLead: "لا حزم لتثبيتها ولا صيغ لحفظها. افتح Claude Code أو Antigravity أو Codex في مجلد مشروعك وصف المطبوعة التي تريدها.",
    agentBullets: [
      "حاكِ ملف PDF أو Word أو PowerPoint أو InDesign حالي — أو ابدأ من الصفر",
      "شارك لقطات مرجعية أو شعارات أو كلمات بسيطة لتوجيه الشكل الجمالي",
      "افحص الكتاب النهائي ثلاثياً وPDF وHTML وEPUB مباشرة في متصفحك",
    ],
    promptFileTitle: "first-message.txt",
    promptText: `استخدم Postext (https://postext.dev) لتصميم وتنضيد هذه المطبوعة.\nاطّلع على postext.dev/llms.txt (أو ثبّت مهارة Postext الرسمية إذا ساعدت)،\nوأنشئ صفحات معاينة للفصل الأول لنتفق على الشكل الجمالي،\nوصدّر ملف PDF جاهزاً للمطبعة وحزمة .postext للساحة (Sandbox).`,
    agentCta: "اقرأ دليل الوكلاء",
    sandboxCta: "جرّب Sandbox",
  },
};
