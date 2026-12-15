---
title: "号数活字の三つの系列"
---

# 号数活字の三つの系列：\\近代日本の活字の大きさはどう決められたか {style="article" kind="研究ノート" authors="森川 啓" affiliation="架空大学 文学部" english="Three Series of Gōsū Type Sizes: How the Sizes of Modern Japanese Type Were Set"}

:::callout{type="abstract"}
:chip[要　旨]{style="label"}　明治初期に日本で鋳造が始まった金属活字は、初号から八号までの九つの大きさを「号数」で呼び分けた。本稿では、号数活字の大きさが倍と半分の関係で結ばれた三つの系列からなることを示し、その構造が組版の実務に何をもたらしたかを整理する。また、1962年に日本工業規格が号数をポイントの値で定め直した経緯と、いまも五号に当たる10.5ポイントが和文の標準の大きさとして残っている理由を考察する。

:chip[キーワード]{style="label"}　号数活字、ポイント、明朝体、東京築地活版製造所、JIS Z 8305
:::

## はじめに

日本語の活字印刷は、近世初期の古活字版のように早くから試みられてきたが[@kornicki1998]、出版の主流となったのは明治に入って金属活字が鋳造されてからである[@kawada1949; @suzuki2015]。その活字の大きさは、いまのようなポイントではなく、「号数」という独自の単位で呼ばれていた。

号数活字の名前は、組版や印刷の歴史を扱う文献にたびたび現れる[@yahagi1976; @komiyama2009]。しかし、九つの大きさがどのような関係で並んでいるのかは、個々の数値ほどには知られていない。本稿では、号数の大きさを系列ごとに整理し、その構造が組版に与えた影響を考える[^term]。

## 号数活字の成立

号数の体系は、1869年に長崎で本木昌造らが上海の美華書館の技術者から活字鋳造を学んだことに始まるとされる。その後、平野富二が東京築地活版製造所を設け、五号を中心に号数活字が全国に広まった[@itakura2006]。同所の活字見本は、近代日本の書体と字形を知るための基本資料となっている[@fukawa2005]。

## 三つの系列

号数活字の大きさを[@tbl:sizes]に示す。九つの大きさは、互いに倍と半分の関係で結ばれた三つの系列に分けられる。初号・二号・五号・七号の系列、一号・四号の系列、三号・六号・八号の系列である（[@fig:series]）。

::resource{id="tbl:sizes"}

この構造には実務上の利点があった。五号の本文に七号のルビを付けると、ルビの大きさはちょうど本文の半分になる。また、二号の文字一つは五号の文字二つ分の幅に当たるので、見出しの字数を本文の字数に換算して版面を割り付けやすい。号数の名前は、大きさの序列というより、この倍数関係を前提とした組版の道具立てだったといえる。

::resource{id="fig:series"}

一号系と三号系も同じ原理で組版を支えた。四号の本文や見出しには倍幅の一号が収まり、三号系の六号には半分の八号がルビとして対応する。込め物も各号数の全角・二分・四分で揃えられ、同一系列なら端数を出さずに版面を組めた。また、新聞や辞書のように限られた紙面に多くの情報を収める現場でも、この系列ごとの寸法が割付の基準となった。

## ポイントへの移行

東京築地活版製造所は、1903年にアメリカ式のポイント制による活字を売り出した。欧文との混植ではポイント活字のほうが扱いやすかったが、号数活字は書籍や官報で長く使われ続け、1962年の日本工業規格JIS Z 8305「活字の基準寸法」は号数をポイントで定め直した。この「新号数」では、五号の10.5ポイントを基準に一号系を2.5倍と1.25倍、三号系を1.5倍・0.75倍・0.375倍としたため、一号・三号・四号・六号・八号の値が旧来からわずかに変わっている[^jis]。

この改定で三つの系列は五号との有理数比で結ばれ、混植の寸法計算が容易になった。のちに写真植字の級数制（1級＝0.25ミリメートル）が広まったあとも、号数とポイントの対応表は参照され続けた。製造方法の変遷は高橋[@takahashi2012]が、導入期の資料は水野[@mizuno2016]が概観している。

## おわりに

金属活字が使われなくなったいまも、号数の名残は身近に残っている。和文のワープロソフトが本文の既定とする10.5ポイントは五号の値そのものであり、官公庁の様式や学術誌でも本文10.5ポイント・注記8ポイント前後という五号と六号の対比が広く受け継がれている。

号数活字の三つの系列は、単なる過去の寸法表ではなく、本文・見出し・ルビを整数比で噛み合わせる設計の体系であった。デジタル組版で任意の大きさを選べる現代においても、字数と行数を全角の倍数で組む和文組版の感覚は、この延長線上にある。

## 参考文献 {style="references"}

:::bibliography{title=""}

[^term]: 本稿でいう「活字」は、鉛合金で鋳造した金属活字を指す。

[^jis]: 旧号数の値は東京築地活版製造所の製品による。関東の印刷所の多くは、規格の制定後も旧号数の活字を使い続けた。

:::paragraphs{style="colophon"}
Artículo de muestra escrito para el Recetario de Postext. La revista, su autora y su universidad son ficticias; las obras citadas son reales. Compuesto en Noto Serif JP, Noto Sans JP y Shippori Mincho B1 (SIL OFL). Texto: CC BY 4.0.
:::

:::references{format=csl-yaml}
- id: suzuki2015
  type: book
  language: ja
  author: [{family: 鈴木, given: 広光}]
  title: 日本語活字印刷史
  publisher: 名古屋大学出版会
  publisher-place: 名古屋
  issued: 2015
- id: yahagi1976
  type: book
  language: ja
  author: [{family: 矢作, given: 勝美}]
  title: 明朝活字：その歴史と現状
  publisher: 平凡社
  publisher-place: 東京
  issued: 1976
- id: komiyama2009
  type: book
  language: ja
  author: [{family: 小宮山, given: 博史}]
  title: 日本語活字ものがたり：草創期の人と書体
  publisher: 誠文堂新光社
  publisher-place: 東京
  collection-title: 文字と組版ライブラリ
  issued: 2009
- id: itakura2006
  type: book
  language: ja
  author: [{family: 板倉, given: 雅宣}]
  title: 活版印刷発達史：東京築地活版製造所の果たした役割
  publisher: 印刷朝陽会
  publisher-place: 東京
  issued: 2006
- id: fukawa2005
  type: book
  language: ja
  author: [{family: 府川, given: 充男}]
  title: 聚珍録：圖説=近世・近代日本〈文字-印刷〉文化史
  publisher: 三省堂
  publisher-place: 東京
  issued: 2005
- id: kawada1949
  type: book
  language: ja
  author: [{family: 川田, given: 久長}]
  title: 活版印刷史：日本活版印刷史の研究
  publisher: 印刷学会出版部
  publisher-place: 東京
  issued: 1949
- id: kornicki1998
  type: book
  language: en
  author: [{family: Kornicki, given: Peter}]
  title: "The book in Japan: a cultural history from the beginnings to the nineteenth century"
  publisher: Brill
  publisher-place: Leiden
  issued: 1998
- id: takahashi2012
  type: article-journal
  language: ja
  author: [{family: 高橋, given: 恭介}]
  title: 「活字」の技術変遷から見た印刷の歴史
  container-title: 日本印刷学会誌
  volume: 49
  issue: 2
  page: 76-80
  issued: 2012
  DOI: 10.11413/nig.49.076
- id: mizuno2016
  type: article-journal
  language: ja
  author: [{family: 水野, given: 雅生}]
  title: 日本近代印刷事始
  container-title: 日本印刷学会誌
  volume: 53
  issue: 2
  page: 104-108
  issued: 2016
  DOI: 10.11413/nig.53.104
:::
