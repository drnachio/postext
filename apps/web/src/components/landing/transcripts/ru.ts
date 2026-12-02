// The Russian transcript of each narrated video, block by block. Russian has
// no cut of its own yet and plays the English one, so the times and the
// on-screen text follow the English cut.
import type { TranscriptBlock, TranscriptVideo } from "../transcripts";

export const TRANSCRIPTS_RU: Record<TranscriptVideo, TranscriptBlock[]> = {
  showreel: [
    {
      time: "0:00",
      scene: "Тёмная карточка с надписью «MAINZ · 1455» над тонкой золотой линейкой. За заголовком «For five centuries, print learned to set a page.» огромные контурные цифры отсчитывают годы с 1455 до 2026, а вокруг появляются термины набора: Justification, Kerning, Widows, orphans, Balanced columns, Leading, Baseline grid, hy·phen·a·tion, Measure, Floats, Running heads, Rivers. Камера ныряет в последнюю точку, и та заливает экран золотом.",
      narration: "Пять веков печатники учились набирать страницу.",
    },
    {
      time: "0:05",
      scene: "Заголовок: «The web learned to lay out interfaces. It never learned to set a page.» В окне браузера по адресу example.com/longform/article статья «Why the web can’t set a page» в три колонки с выключкой по формату; красные метки отмечают коридоры, висячие строки внизу и вверху колонки, иллюстрацию, наехавшую на текст, и невыровненную последнюю колонку. Рядом плашка с кодом «column-count: 3;», затем «…and little else.» и перечёркнутый список тех же пяти огрехов. Окно дрожит и рассыпается.",
      narration: "Веб научился верстать интерфейсы. Страницы — нет. Поэтому длинный текст до сих пор ломается: коридоры, висячие строки, наложения.",
    },
    {
      time: "0:18",
      scene: "После белой вспышки и синих, золотых и красных полос на место встают логотип и название Postext с подзаголовком «The programmable typesetter for the web». Ниже: OPEN SOURCE · MIT LICENCE · v1.7.0 · RUNS IN YOUR BROWSER.",
      narration: "Знакомьтесь: Postext, программируемая система вёрстки для веба.",
    },
    {
      time: "0:24",
      scene: "Раздел 01 из 07, «Content in»: «Markdown says what things are.» Файл Markdown 03-why-postext.md набирается сам: директива части, заголовок «Why Postext» с вводкой, абзац со ссылкой :ref на рисунок fig-flow, строка ::resource и блок :::callout. Рядом config.ts вызывает buildDocument с двухколоночной вёрсткой, выключкой основного текста и переносами для en-us под строкой «Configuration decides how they look. Nothing about layout lives in the text.»",
      narration: "Вы пишете семантический Markdown, который говорит, что есть что. Как это выглядит, решает конфигурация.",
    },
    {
      time: "0:32",
      scene: "Раздел 02, «Pretext measures»: «Measured without touching the DOM.» Заголовок, абзац и врезка сканируются один за другим, размерные линии показывают их высоту в пунктах; на панели кода prepare(text, '25px Lora') и layout(prepared, width, 38) возвращают высоту и число строк. Две полосы наперегонки проходят 10 000 абзацев: «Browser reflow · DOM» едва движется, а «Pretext · canvas metrics + arithmetic» заполняется сразу; счётчик доходит до 600× над надписями «faster text measurement than the DOM, so a whole book reflows as you type» и «Powered by @chenglou/pretext».",
      narration: "Каждый абзац измеряется без обращения к DOM, до шестисот раз быстрее, благодаря библиотеке Pretext, которая сделала это возможным.",
    },
    {
      time: "0:42",
      scene: "Раздел 03, «Postext decides»: «Every line placed before a pixel is drawn.» По очереди загораются семь сегментов кольца: Structure, Measure, Place, Float, Refine, Balance и Rhythm, каждый с пояснением в одну строку, а рядом собирается двухколоночная страница руководства по Postext: подписанные блоки влетают в колонки, рисунок встаёт на место под пометкой «:ref{id=\"fig-flow\"} → column foot», опускается плашка начальной полосы, появляются строки, колонки выравниваются, сверху вниз проходит сетка базовых линий. Кольцо проходит итерации с 1 по 3 и показывает «Settled in 3 iterations» с галочкой; выноска приводит рамку и базовую линию одной строки.",
      narration: "Затем решает Postext. Семь проходов ставят каждую строку, размещают каждый рисунок и выравнивают каждую колонку, пока всё не встанет на место.",
    },
    {
      time: "0:54",
      scene: "Раздел 04, «The virtual document»: «Change a word. Only what changed is set again.» с пометкой «Like React’s virtual DOM, but for pages: the VDT, a virtual document tree.» Семь страниц, p. 7–p. 13, стоят в ряд; курсор отмечает правку на p. 11, остаток той колонки становится золотым с меткой DIRTY, край переходит на p. 12, которая получает галочку и SETTLED; страницы до неё помечены SKIPPED, после неё UNTOUCHED. Три пункта излагают правило, а панель renderToHtmlIndexed() отмечает изменённые узлы дерева документа как PATCHED.",
      narration: "Всё это живёт в виртуальном документе, как виртуальный DOM в React. Измените слово, и заново наберётся только то, что изменилось.",
    },
    {
      time: "1:03",
      scene: "«A long document? Only what’s on screen gets painted.» Столбец страниц книги прокручивается через золотую рамку VIEWPORT с запасом 200 пикселей сверху и снизу: страницы внутри нарисованы полностью, снаружи показаны пунктиром. Крупный счётчик сообщает, сколько из 48 страниц нарисовано в этот момент (IntersectionObserver · +200 px), рядом «Geometry: every page. Pixels: only what you see.»",
      narration: "А в длинной книге рисуются только те страницы, что сейчас на экране.",
    },
    {
      time: "1:10",
      scene: "Раздел 05, «Knuth–Plass justification»: «Every way to break the paragraph. At once.» Слева абзац о разбиении на строки набран жадно, как в браузере, и самые разреженные строки краснеют. Ниже каждое слово становится точкой на линии: красные дуги отмечают жадные разрывы, бледно-синие перебирают все возможные, золотой путь выбирает лучший набор. Справа вариант Кнута — Пласса с ровными пробелами, плохостью каждой строки, формулой «(1 + badness + penalty)²» и меньшей итоговой суммой.",
      narration: "Браузер разбивает строки жадно, по одной. Postext использует алгоритм Кнута — Пласса, который лежит в основе TeX. Он взвешивает все способы разбить абзац целиком и оставляет самый ровный.",
    },
    {
      time: "1:24",
      scene: "Раздел 06, «One layout, five outputs»: «What you see is what goes to press.» Под строкой кода const vdt = buildDocument(content, config); одна страница расходится на пять. У Canvas (renderToCanvas(), pixel-accurate bitmaps) появляется лупа над пиксельной сеткой; в HTML (renderToHtml(), selectable, resize-aware) каждый блок обведён и подписан <h1>, <p>, <figure> и так далее; в PDF (renderToPdf(), print-ready, PDF/UA, CMYK) четыре цветовые формы совмещаются, затем появляются метки обреза и цветовая шкала. EPUB 3 (renderToEpub(), e-book, fixed or reflowable) показывает страницу в устройстве для чтения с меткой «Fixed layout»; экран сужается до размеров телефона, текст перетекает, и метка меняется на «Reflowable». Folio (postext-folio, a 3D book, pages that turn) раскрывает страницу в разворот и перелистывает лист через корешок.",
      narration: "Одна вёрстка, пять форматов: canvas, HTML, готовый к печати PDF, EPUB 3, фиксированный или адаптивный, и книга в 3D. Что вы видите, то и уходит в печать.",
    },
    {
      time: "1:41",
      scene: "Раздел 07, «Why an open standard»: «LaTeX set the bar for print. Publishing now lives on every screen, too.» Две карточки: LaTeX, 1984, с крестиками у пунктов «Built for the printed page», «Builds tied to one machine’s fonts & packages», «Compile, wait, repeat» и «No editorial layout on the responsive web»; Postext, 2026, с галочками у «Web, print-ready PDF & EPUB 3 from one layout», «One portable .postext file carries it all», «Reflows live, as you type» и «Runs in any browser · zero servers · MIT». Карточка Postext загорается.",
      narration: "LaTeX задал стандарт для печати. Но теперь издания живут на всех экранах.",
    },
    {
      time: "1:48",
      scene: "Надзаголовок «One file, the whole book», заголовок «An open standard for publishing, beyond where LaTeX reaches.» Значок файла .postext разлетается на пять частей: preset.json (configuration & design), chapters/*.md (one Markdown file per chapter), fonts/*.woff2 (the typefaces themselves), images/ · SVG (every picture, embedded) и resources (tables, figures & captions). Подпись: «A plain ZIP: open, documented, MIT-licensed. Any tool can read and write it.»",
      narration: "Postext — открытый стандарт: один переносимый файл, описанный в документации, под лицензией MIT, который может прочесть и записать любая программа.",
    },
    {
      time: "1:58",
      scene: "«The showcase · set by the real engine»: стена книжных страниц уходит в перспективу, а счётчик доходит до 48 страниц. Текст: «12 chapters, 3 parts, a cover, laid out in about half a second. Every page of the Postext guide, computed in a browser by postext v1.7.0 for this film. Nothing placed by hand.» Далее метки: Textbooks, Magazines, Literary editions, Catalogues.",
      narration: "Вот почему он верстает книги в сотни страниц за десятые доли секунды.",
    },
    {
      time: "2:05",
      scene: "Финальная карточка: логотип Postext с подзаголовком «The programmable typesetter for the web», адрес postext.dev, строка терминала, где набирается «$ pnpm add postext», и нижняя строка «Open source · MIT · github.com/drnachio/postext».",
      narration: "Postext. Открытый код, postext.dev.",
    },
  ],
  tutorial: [
    {
      time: "0:00",
      scene: "Титульная карточка: логотип Postext, надзаголовок «Tutorial · 5 steps» и название «Turn your publication into Postext with an AI agent. No code.»",
    },
    {
      time: "0:03",
      scene: "«Your publication already exists.» Одна за другой падают три страницы, набранные Postext: книга, инструкция и журнал с пометками InDesign (IDML), Word (DOCX) и PDF. Они собираются слева, пунктирная золотая стрелка проходит через значок «AI agent», и появляется файл my-book.postext под надписью «An agent turns it into Postext. Five steps. A few well-written requests.»",
      narration: "У вас уже есть издание: книга, инструкция, журнал. Оно живёт в InDesign, в Word или в PDF. В этом уроке ИИ-агент превратит его в Postext за вас. Без кода: пять шагов и несколько хорошо составленных запросов.",
    },
    {
      time: "0:23",
      scene: "«The plan»: по мере того как называют шаги, появляются пять пронумерованных карточек: 01 Prepare the folder, 02 Bring the vector originals, 03 Add a reference, 04 Ask the agent, 05 Check in the sandbox.",
      narration: "Вот план: подготовить папку, добавить исходники иллюстраций и образец, попросить агента и проверить результат.",
    },
    {
      time: "0:33",
      scene: "Шаг 01, папка: «One project, one folder.» Большая папка my-book/ парит среди десяти разрозненных файлов, таких как MinionPro-Regular.otf, cover.jpg, fig-2-1.ai, chapter-01.docx, map.svg, book.idml и chart.pdf. Открывается окно с деревом папок, и каждый файл, когда его называют, летит в свою подпапку: reference.pdf (how it must look, step 03), fonts/ (Minion Pro, Myriad…, .otf .ttf .woff2), images/ (photos, .jpg .png), artwork/ (vector originals, .ai .svg .pdf) и text/ (Word, InDesign IDML…).",
      narration: "Шаг первый: соберите всё в одной папке на компьютере. Один проект, одна папка. Внутри отведите каждому виду материала свою подпапку: шрифтам, изображениям, иллюстрациям и текстовым файлам.",
    },
    {
      time: "0:50",
      scene: "Строка fonts/ подсвечена, и карточка «Fonts» показывает крупное «Aa», начертания Regular, Italic и Bold, форматы OTF, TTF и WOFF2 и пометку «Only the fonts you include can be used.» Затем «The tidier the folder, the less it guesses.», и каждая подпапка в дереве получает галочку.",
      narration: "Не забудьте шрифты. Они дают дизайну голос, и агент может использовать только те, что вы положили. Чем аккуратнее папка, тем меньше агенту придётся угадывать.",
    },
    {
      time: "1:03",
      scene: "Шаг 02, векторные исходники: «Bring the originals.» Схема, диаграмма и карта нарисованы контуром с видимыми опорными точками, и появляются три значка файлов: .ai Illustrator, .svg SVG и .pdf PDF.",
      narration: "Шаг второй: если ваши иллюстрации векторные, то есть схемы, диаграммы или карты, найдите исходные файлы: Illustrator, SVG или PDF.",
    },
    {
      time: "1:14",
      scene: "Две панели показывают один и тот же рисунок, схему, где Manuscript и Template указывают на Pages, с подписью «Fig. 2.1 Content and design meet.» Слева «Cut from the PDF: a photo of the drawing» при увеличении расплывается на квадраты; справа «The original: the drawing itself» остаётся резким. Левая панель гаснет, подписи исходника перенабираются по-испански (Manuscrito, Plantilla, Páginas), его обрамляют метки обреза, и три галочки сообщают «Sharp at any size», «Labels are live text» и «Print master → press».",
      narration: "Рисунок, вырезанный из готового PDF, — это почти фотография чертежа. Исходник — это сам чертёж. По нему агент строит каждый рисунок заново: резким при любом размере, с подписями в виде настоящего текста, готовыми к переводу. А в печать уходит исходник без изменений.",
    },
    {
      time: "1:37",
      scene: "Шаг 03, образец: «Show how it should look.» В дереве папок подсвечен reference.pdf с меткой «In the root»; из него вылетает страница и становится крупной двухколоночной книжной страницей с пометкой reference.pdf.",
      narration: "Шаг третий обязателен: положите в корень папки файл, по которому ясно видно, как должен выглядеть готовый продукт. Лучше всего PDF.",
    },
    {
      time: "1:47",
      scene: "Над страницей появляются размеры: контуры колонок, средник 9 мм, поле 20 мм, подписи заголовка (Fraunces 28 pt), основного текста (Lora 9.4/13.6 pt) и врезки (tinted, 1 rule), базовые линии с интерлиньяжем 13.6 pt. Файл spec-sheet.md заполняется: страница 210 × 280 мм; поля 24 · 20 · 22 · 20 мм, зеркальные; 2 колонки, средник 9 мм; сетка базовых линий 13.6 pt; основной текст Lora 9.4 / 13.6 pt, выключка по формату; заголовки Fraunces 28 pt · Geist; начальные полосы с цветной плашкой 101 мм; врезки с заливкой и линейкой слева. Затем слово «Guess» зачёркивается, и загорается золотом «Measure.»",
      narration: "Агент читает дизайн с этих страниц. Он измеряет поля, колонки, шрифты и отбивки и записывает их правилами вёрстки. Без образца ему пришлось бы угадывать. С образцом он измеряет.",
    },
    {
      time: "2:03",
      scene: "Шаг 04, агент: «Ask for it in plain words.» Окно «Agent · ~/my-book» открывается рядом со значками Claude Code, Codex и «or any other agent». Набирается сообщение YOU: «Install the Postext skill: `npx skills add drnachio/postext --skill postext-port`», и агент отвечает «✓ Skill installed: postext-port». Карточка навыка postext-port перечисляет «A proven workflow», «Everything about Postext» и «Tools to check its own work».",
      narration: "Шаг четвёртый: откройте в этой папке своего агента, Claude Code, Codex или любого другого, и попросите установить навык Postext. Навык — это набор знаний специалиста. Этот учит агента переносить издание в Postext и даёт ему инструменты, чтобы проверять собственную работу.",
    },
    {
      time: "2:24",
      scene: "Набирается следующий запрос: «Use the postext-port skill to convert this book to Postext. The design is in reference.pdf, the fonts are in fonts/ and the original illustrations are in artwork/: use them instead of cutting figures out of the PDF. Start with chapter 1 only, and show me the spec sheet before you build it.» Рядом, по мере того как запрос их называет, в дереве папок загораются reference.pdf, fonts/ и artwork/, и появляется карточка «Ch. 1».",
      narration: "Затем простыми словами попросите то, что вам нужно. Скажите, где образец, шрифты и исходники, и попросите начать с одной главы.",
    },
    {
      time: "2:37",
      scene: "Сетка из двенадцати приглушённых книжных страниц; первая обведена золотом. Круговая стрелка считает на ней круги доводки, пока не появится галочка, затем загораются остальные одиннадцать. Внизу: Sample chapter → Polish → Extend.",
      narration: "Если материал большой, начните с пробной главы. Доведите её до совершенства и только потом переходите к остальным.",
    },
    {
      time: "2:46",
      scene: "Агент спрашивает «Faithful copy or redesign?», «Which languages?» и «Print, screen, or both?». Список дел проходит по пунктам Take inventory, Measure the design, Extract the text, Fonts and images, Compare page by page и Pack the file, и появляется файл my-book.postext. Набирается третий запрос: «Chapter 1 is approved. Convert the remaining chapters with the same design, compare each one with reference.pdf, and pack everything into a single .postext file.» Агент отвечает «✓ 12 chapters · 0 warnings · my-book.postext».",
      narration: "Агент задаст несколько вопросов: точная копия или новый дизайн, какие языки, печать или экран. Затем он измеряет, извлекает, собирает и проверяет. И отдаёт вам файл Postext. Когда пробная глава готова, распространить её на всю книгу — ещё один запрос.",
    },
    {
      time: "3:14",
      scene: "Шаг 05, Sandbox: «Check it, page by page.» В окне браузера набирается адрес postext.dev/sandbox. Указатель нажимает на боковой панели Books, затем New, затем «Open a .postext file…»; файл влетает в окно, вверху списка появляется «My book, 12 chapters · 184 pages», и первые страницы открываются в виде Canvas; вкладки видов: Canvas, HTML, PDF, Folio и EPUB 3.",
      narration: "Шаг пятый: откройте Sandbox Postext по адресу postext.dev. В панели «Книги» нажмите «Создать» и откройте свой файл.",
    },
    {
      time: "3:24",
      scene: "Страница образца и страница Postext стоят рядом с подписями Reference и Postext, и золотая линия проходит по обеим сверху вниз. Открывается панель Checks с числом 3 и перечисляет Widow (p. 4), Loose line (p. 7) и Figure does not fit (p. 9); красные рамки отмечают каждую проблему на странице Postext.",
      narration: "Просмотрите книгу страницу за страницей рядом с образцом. Панель проверок сама укажет на проблемы: висячие строки, разреженные строки, рисунки, которые не помещаются.",
    },
    {
      time: "3:35",
      scene: "Два ряда схематичных страниц, «Reference · PDF» и «Postext · reflowed». В ряду Postext рисунок переезжает с первой страницы в верх второй, пунктир связывает два его места. Текст: «Same rules, not the same pages. The content flows: a figure or a page break may land elsewhere.» Затем знак равенства соединяет пары страниц под надписью «What must match»: Margins and baseline grid, Typography, Figure and box styles, Clean pages: no widows, even columns. Красная панель со знаком ≠ гласит «Hand-made craft decisions: not rules, so they can’t set changing content».",
      narration: "Имейте в виду: страницам не обязательно совпадать с вашим PDF. Postext усвоил правила вёрстки, а содержание теперь течёт, поэтому рисунок или разрыв страницы может оказаться в другом месте. Совпадать должно качество: тот же уровень исполнения. Когда мы верстаем вручную, мы принимаем мелкие решения, которые не являются правилами. А меняющееся содержание могут набирать только правила.",
    },
    {
      time: "4:03",
      scene: "Окно агента возвращается с четвёртым запросом: «In the sandbox, chapter 2, page 7: the “Remember” box is split across two columns, and the running head is missing. Checks shows 3 loose lines. Fix it and pack the file again.» Приложен снимок экрана screenshot-ch2-p7.png. Затем цикл между Sandbox (check) и Agent (fix) проходит круги с 1 по 3, число предупреждений падает с 3 до 0, и всё завершает галочка с надписью «Exactly right.»",
      narration: "Затем скажите агенту, что вы видите, как можно точнее: глава, страница и что не так. Снимок экрана поможет. Откройте новую версию, проверьте снова и повторите. Каждый круг приближает к цели, пока всё не станет как надо.",
    },
    {
      time: "4:23",
      scene: "«Not just a Postext version.» Файл my-book.postext делится надвое по золотой линии. Слева Content (what it says): chapters/en/02-the-cell.md с заголовком «The cell», фразой со ссылкой на рисунок fig-cell и врезкой «remember». Справа Form (how it looks): шаблон, выведенный из вашего оригинала: страница 210 × 280 мм с зеркальными полями, 2 колонки со средником 9 мм, основной текст Lora 9.4/13.6 с выключкой по формату, нумерованные заголовки Fraunces, врезки «remember» с заливкой и линейкой и рисунки, вынесенные в верх колонки.",
      narration: "И вот что лучше всего: вы не просто сделали версию в Postext. Вы отделили содержание от формы. Текст живёт в чистых главах. Дизайн живёт в шаблоне с правилами вёрстки, выведенными из вашего оригинала.",
    },
    {
      time: "4:39",
      scene: "Над рядом книжных страниц загораются плашки Correct, Extend и Translate: строка подсвечивается, и по страницам пробегает блик, добавляются ещё две страницы, и страницы переворачиваются на испанское издание. Набирается запрос: «Add a Spanish edition: translate the chapters, captions and diagram labels, and keep the same design.» Подпись: «Same rules. New content. Pages set themselves.» Затем «One file, the whole book.»: от значка .postext расходятся ветви к странице с метками обреза (Print-ready PDF), к устройству для чтения, где текст перетёк под его экран (EPUB e-book), к окну браузера (Web reader) и к паре страниц (Every page, set).",
      narration: "Поэтому, когда содержание меняется, когда вы его правите, дополняете или переводите, о вёрстке думать не нужно. Postext набирает всё заново по тем же правилам. Один файл на всю книгу: готовый к печати PDF, электронная книга EPUB, чтение в вебе и страницы, которые набирают себя сами.",
    },
    {
      time: "5:03",
      scene: "Финальная карточка: логотип Postext, подзаголовок «The programmable typesetter for the web», postext.dev, плашка «The prompts from this video are in the description ↓» и нижняя строка «Open source · MIT · github.com/drnachio/postext».",
      narration: "Postext. Открытый код, postext.dev. Примеры запросов вы найдёте в описании.",
    },
  ],
};
