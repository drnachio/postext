// Independent expansions of the original 192-case measurement corpus.
// Pass --extended for word and span variants, --settings for line controls.
export function extendedCases(span) {
  return {
    hard: [span('A long passage is followed by a hard\nline. A word must fit here as well.')],
    dash: [span('Earth—namely, a world from 1984–1985. Imagine—the difference varies with the size of the type.')],
    ref: [
      span('Open '),
      span('the table', false, false, { links: [{ start: 0, end: 9, href: 'https://example.org/a' }] }),
      span(' on the following page. Some text ends here.'),
    ],
    partlink: [
      span('Here we meet a visitor who likes the weather.', false, false, {
        links: [{ start: 8, end: 12, href: '#meet' }],
      }),
    ],
    script: [
      span('Water is H'),
      span('2', false, false, { script: 'sub' }),
      span('O. Compare 10'),
      span('3', false, false, { script: 'sup' }),
      span(' with the number one thousand.'),
    ],
    blank: [span('    ')],
    glued: [span('costs 14.500,00\u00a0kg or 6.7e−4\u202fcm. Across a\u00a0b place.')],
    spaces: [span('  Some   leading    spaces are here    and here.\tOn the end.  ')],
    names: [
      span('A ', true),
      span('s'),
      span('mal', true),
      span('l'),
      span(' dog', false, true),
      span(' in a field. Here is a cat running across the path.'),
    ],
    url: [span('See https://example.org/only/a/really-long/proposal?query=test now. It was very clear.')],
    tab: [span('one\ttwo\tthree. A paragraph with teletype stops.')],
    smallcaps: [
      span('Yesterday '),
      span('London', false, false, { smallCaps: true }),
      span(' was quiet. Today more trains are due to leave.'),
    ],
    explicit: [
      span('Let us consider in\u00adter\u00adna\u00adtional hy\u00adphen\u00adation. Two more words at the en\u00add.'),
    ],
    breakable: [span('before // after /etc/test the train. Some words with character-12, 340–510, 341–400.')],
    overwide: [span('An extraordinarilylongunbreakablewordfollowedbyanothersay. The end.')],
    marks: [
      span('On the bench. '),
      span('Vérifier en français', true, true),
      span(' et en anglais. ', false, true),
      span('Today is tomorrow.'),
    ],
  };
}
export function settingsCases(api, fonts, span, justify) {
  const optionsCases = {
    pinned: ['One two three four five. Try the second chapter after this one.', {
      givenBreaks: [{ offset: 3 }, { offset: 13 }],
    }],
    pinnedhyphen: ['The international office. It was warm.', { givenBreaks: [{ offset: 9, hyphen: true }] }],
    cut: ['One two three four five. Try the second chapter after this one.', { breakAt: 7 }],
    cutmark: [[
      span('One ', true),
      span('two', false, true),
      span(' three four five. Try the second chapter after this one.'),
    ], { breakAt: 7 }],
    forced: ['One two\u2028three four five. Try the second chapter after this one.', {}],
    forcedfill: ['One two\u2028three four five. Try the second chapter after this one.', { justifyForcedBreaks: true }],
    label: [[
      span(' ', false, false, { labelTab: 'lead' }),
      span('[2]'),
      span(' ', false, false, { labelTab: 'gap' }),
      span('The second chapter follows on the next page.'),
    ], { labelColumnPx: 48 }],
    interval: [[span('Paris'), span('\t', false, false, { tab: {} }), span('15.4')], {
      tabs: { stops: [], intervalPx: 50 },
    }],
    decimal: [[span('Paris'), span('\t', false, false, { tab: {} }), span('15.4')], {
      tabs: { stops: [{ at: 86, decimalChar: '.', align: 'decimal', gapPx: 0 }] },
    }],
    leader: [[span('Paris'), span('\t', false, false, { tab: {} }), span('15.4')], {
      tabs: { stops: [{ at: 'end', decimalChar: ',', align: 'end', leader: '.', gapPx: 4 }] },
    }],
    inline: [[
      span('Paris'),
      span('\t', false, false, { tab: { px: { at: { percent: 65 }, decimalChar: '.', align: 'center', gapPx: 3 } } }),
      span('15.4'),
    ], {}],
    stacked: [[
      span('X'),
      span('5', false, false, { script: 'sub' }),
      span('23', false, false, { script: 'sup' }),
      span(' today and tomorrow.'),
    ], {}],
    stacked2: [[
      span('X'),
      span('5', false, false, { script: 'sup' }),
      span('23', false, false, { script: 'sub' }),
      span(' again.'),
    ], {}],
    capped: [[span('All of the following words are in LOWERcase, you know.', false, false, { smallCaps: true })], {}],
    keep: ['Chapter 12, edition 1, © 2001. I went to the market on the last train.', {
      spaceBreaks: { citations: 1e5, operators: 1e5, ties: 50000, tieLanguage: 'cs' },
      stacks: { minChars: 2, demerits: 1e4 },
    }],
    runts: ['Have you seen the first carriage from the market? I saw him then.', {
      runtPenalty: 1e4,
      runtMinCharacters: 12,
      runtGraded: true,
    }],
    tracking: ['Have you seen the first carriage from the market? I saw him then.', { justifyTrackingPx: .5 }],
    dashes: ['Have you seen the first—carriage from the super-long train? I saw him.', {
      breakAfterHyphens: true,
      breakAfterDashes: true,
      repeatHyphen: true,
    }],
    blankspace: [[
      span('Today is'),
      span(' ', false, false, { fixedSpace: true }),
      span('away from those old memories.'),
    ], {}],
    direction: [[
      span('This is '),
      span('a different', false, false, { direction: { id: 1, dir: 'rtl', lang: 'en' } }),
      span(' sentence.'),
    ], {}],
    urlspan: [[
      span('See '),
      span('folder.domain.org/abc/def/folder', false, false, { url: true }),
      span(' when ready.'),
    ], {}],
    leftindent: ['One two three four five six and then another group of words.', {
      lineIndentsPx: [9, 17, 3],
      restWidths: [{ fromLine: 1, maxWidthPx: 104 }],
    }],
    unbreakable: ['The short\u00a0sentence should remain on one line in this example.', {}],
    thin: ['The short\u2009sentence\u2002is here. Here it is, on one line.', {}],
    figure: ['The short\u2007sentence\u2007is here. Here it is, on one line.', {}],
    accents: ['Try fifi and foffi when the weather is lovely. A lifetime of love.', {
      letterSpacingPx: .5,
      wordSpacingPx: 2,
    }],
  };
  const cases = [];
  for (const [name, [parts, opts]] of Object.entries(optionsCases)) {
    const spans = typeof parts === 'string' ? [span(parts)] : parts;
    const text = spans.map((s) => s.text).join('');
    for (
      const [mode, config] of Object.entries({
        left: {},
        justify,
        ragged: { ...justify, optimalRagged: true, textAlign: 'left' },
      })
    ) {
      for (const width of [112, 163, 246]) {
        const id = [name, mode, width].join('/');
        const options = { ...config, ...opts };
        if (typeof parts === 'string') {
          cases.push(['plain/' + id, () => api.measureBlock(text, fonts[0], width, 20, options)]);
        }
        cases.push(['rich/' + id, () => api.measureRichBlock(spans, ...fonts, width, 20, options)]);
      }
    }
  }

  return cases;
}

// Run independently of the bundled fonts and of host font discovery.
export function scriptCases(api, span, justify, register) {
  const families = { zh: 'noto-serif-sc', ja: 'noto-serif-jp', ar: 'noto-naskh-arabic' };
  for (const [id, folder] of Object.entries(families)) {
    for (const weight of [400, 700]) {
      register('Probe-' + id, folder, weight);
    }
  }
  const texts = {
    zh: [
      '此開卷第一回也作者自云因曾歷過一番夢幻之後。',
      '秋天，读书的人都回来了吗？“再读一次！”她回答。',
      '请点击这里查看详情，接着看第二页。',
      '这是 Postext 新版的 3 张插图，内容为 A1、A2 和 B。',
      '【导言】您好，世界。第一章 21 世纪图书……',
      '一、三五四二四三。二、三四五六。',
    ],
    ja: [
      '吾輩は猫である。名前はまだ無い。',
      '最初の「風の声」は、どこから聞こえたのでしょうか。',
      '2025年12月の出来事（第2章）の説明です。',
      'これは――彼女の言葉だ。明日も行ってみよう……。',
      '第1章　遠い町の本屋。AとB、12人を呼んだ。',
    ],
    ar: [
      'هذا كتاب في فنون الطباعة العربية ومبادئها الأساسية، وهو كتاب في الفن.',
      'الفصل الثاني: في كل يوم يذهب الناس إلى السوق.',
      'في عام 2024، صدر العدد 12 (PDF) من مجلة اليوم.',
      'تَجْرِبَةُ تَصْمِيمٍ عَرَبِيَّةٍ جَدِيدَةٍ.',
      'سنة ٢٠٢٢ يوم ١٠ في مدينة القاهرة ٣ مرات.',
    ],
  };
  const cases = [];
  for (const [id, set] of Object.entries(texts)) {
    for (const [j, text] of set.entries()) {
      const name = id + j;
      const base = id == 'ar' ? { direction: 'rtl' } : { cjkLineBreak: id == 'ja' ? 'strict' : 'gb' };
      const [normal, bold] = [400, 700].map((w) => w + ' 16px "Probe-' + id + '"');
      const modes = {
        left: {},
        justify,
        inset: { ...justify, firstLineIndentPx: 14 },
        ...(id == 'ar'
          ? { mixed: { direction: 'ltr' } }
          : { vertical: { writingMode: 'vertical-rl', textAlign: 'justify' } }),
      };
      for (const [mode, opts] of Object.entries(modes)) {
        for (const width of [112, 163, 246]) {
          const options = { ...base, ...opts };
          const key = [name, mode, width].join('/');
          cases.push(['plain/' + key, () => api.measureBlock(text, normal, width, 24, options)]);
          cases.push([
            'rich/' + key,
            () => api.measureRichBlock([span(text)], normal, bold, normal, bold, width, 24, options),
          ]);
        }
      }
    }
  }

  return cases;
}
