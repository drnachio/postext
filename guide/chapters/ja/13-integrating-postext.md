:::part{number="V" title="組み込みと開発" palette="band=#4a3b7c"}
13. アプリへのPostext組み込み
14. 幾何、アンカー、注釈、直接編集
15. サーバー実行と本番運用
:::

# アプリへのPostext組み込み {#integracion lead="Postextは単なるビジュアルエディターやCLIツールではない。出版CMS、電子読書アプリ、教育プラットフォーム、自動組版基盤の内部へ本物の書籍ページを組み込むためのモジュラーなTypeScriptコアである。" summary="MarkdownとUTF-16モデル、パッケージ構成、読み込み、Web Worker、postext-viewer"}

:index{term="組み込み" yomi="くみこみ"}:index{term="組み込み!アーキテクチャとビューアー" yomi="あーきてくちゃとびゅーあー"}ここまでは著者・デザイナー・プリプレス担当者の立場でPostextを活用してきた。しかし多くのチームはエンジンそのものを基盤に自社プロダクトを構築する。著者と校正者がライブの校正刷りを囲む出版CMS、読者が色分け蛍光マークと読書ノートを改訂後も引き継げる電子図書館、データベースから対話型テキストを動的生成する学習プラットフォームなどである。

この第V部はそうしたシステムを設計・実装するエンジニアのために書いた。続く3章で、公式パッケージの全体像、UIを止めない書籍・書体の読み込み、クリックや選択とMarkdownの相互座標変換、そして初日から本番スケールに耐える速度・メモリ・セキュリティ設計までを網羅する。

## 二つの製品像と明確な責務境界

Postext上に構築されるアプリケーションは多様だが、大半は次の二系統へ収斂する。

- **編集・校正プラットフォーム。**複数の関係者が執筆・赤字・承認を進めるCMSや校正システム。実ページを見ながら語句を選んでコメントや修正提案を付け、原稿を書き直したあとも該当箇所を見失わない仕組みが要る。
- **読書・学習アプリケーション。**完成した書籍を配信する電子リーダー、教材ポータル、図書館アプリ。単頁／見開き切替、色別ハイライト、側面の読書ノート、前回位置からの再開が主役になる。

両者が同じパッケージ群を共有できるのは、:ref{id="dev-integration-arch"}が示すとおりAPIの責務境界が極めて明快だからである。**Postextは組版計算・幾何座標・描画に徹し、業務ロジックはすべてホストアプリ側が握る。**

公式パッケージの内部にユーザー管理、権限、承認ステータス、コメントスレッドは一切存在しない。アプリ側は自社データベースで業務レコードを管理し、エンジンが理解する四つの基本プリミティブ――Markdownの**範囲**、文脈付き**アンカー**、視覚**注釈**、テキスト**編集**――へ変換して渡すだけである。

:::callout{type="concept" title="組み込みモデルの二つの鉄則"}
**1. Markdownを唯一の真実（Source of Truth）とする。**各章のテキストは設定・書体・リソースとともに自社ストレージで保管し、エンジンの返答は常にその原稿位置を指す。

**2. 範囲は章ごとのUTF-16インデックスで表す。**範囲は`end`を含まない半開区間`{ start, end }`（先頭フロントマターを含む0始まり）で、`markdown.slice(start, end)`が対象語句そのものを返す。各範囲には必ず章IDを添えて永続化する。
:::

## パッケージ構成・エントリーポイント・導入

コア（`postext`）とビューアー（`postext-viewer`）はnpmとJSR（`@postext/postext`・`@postext/viewer`）へ同期公開されている。ビューアーは`postext`をpeer dependencyとするため、両方まとめて導入し、アプリ全体でメモリ上のエンジンインスタンスを**必ず単一に保つ**ことが重要である。

なぜなら`postext`はデコード済み画像・書体・キャッシュをモジュール単位のレジストリに保持しているからである。パッケージマネージャーが2系統のコピーを重複バンドルすると、ホスト側で登録した画像をビューアーが参照できなくなる。npmやBunではnpmパッケージを使い、DenoやpnpmはJSRで単一解決し、esm.shではビューアーのインポートへ`?deps=postext@<version>`を明記する。

各パッケージは必要な機能だけを読み込める複数のエントリーポイントを備えており、:ref{id="dev-entrypoints"}に一覧化した。

:::callout{type="syntax" title="書体読み込みとビューアーの最小構成"}
```js
import { buildDocumentWithFonts }
  from 'postext';
import { createViewer }
  from 'postext-viewer';

const cfg = {
  page: {
    width: { value: 120, unit: 'mm' },
    height: { value: 170, unit: 'mm' },
  },
};
const doc = await buildDocumentWithFonts(
  { markdown },
  cfg,
);
const view = createViewer(el, {
  document: doc,
  markdown,
});
```
:::

## 書籍・書体・画像の読み込み

:index{term="仮想文書ツリー（VDT）" yomi="かそうぶんしょつりー"}幾何問い合わせ・注釈配置・描画のすべての起点は、`buildDocument()`が返す`VDTDocument`である。これは同期関数かつ異常に寛容であり、参照切れや書体不足があってもフォールバックで組版を完遂し、種別・ページ番号・Markdown位置付きの警告を`doc.contentWarnings`へ記録する。

`.postext`パッケージを扱うなら`postext/bundle`が一連の手順を簡潔にまとめる。`openBundle()`がZIPを展開して旧版設定へ`migrateConfig()`を自動適用し、章・設定・リソース・書体・言語を返す。続いて`loadBundleFonts()`と`registerBundleImages()`で準備し、`buildBundle()`で全章を順に組版する。逆に`createBundle()`で自社データから`.postext`を書き出せる。

### 計測前の書体準備と画像登録

組版時、Postextはその瞬間に読み込み済みの書体ウェイトで文字幅を測る。ダウンロード途中の書体があるとシステム代替書体で計測され、行分割が狂う原因になる。そこで必要なファミリー・ウェイト・`unicode-range`だけを取得する`resolve`関数付きの`prepareFonts()`か、不足ウェイト検出時に自動再組版まで行う`buildDocumentWithFonts()`を使う。遅延到着した書体は`onFontsChanged()`で検知できる。

画像は組版段階では宣言寸法だけで足りるが、Canvas描画前に`registerResourceImage()`または`registerSvgImage()`で登録しておく。初回描画後に画像読み込みが完了した場合は`viewer.repaint()`を呼ぶだけで反映される。

### 章の連結とWeb Workerによる非同期組版

:index{term="Web Worker" yomi="うぇぶわーかー"}長編書籍で1か所を直すたびに全章を組み直す必要はない。前章までのページ数・左右パリティ・図表カウンターを収めた`continuation`と、全章の見出し・索引情報をもつ`outline`を添えて編集中の章だけを組めば、ノンブルと相互参照を正確に保ったまま計算量を最小化できる。

大部の章でもUIスレッドを一切止めないため、`postext/worker`の`createLayoutWorker()`は次の二段の最適化を備える。

- **`cacheKey`キャッシュ：**直近8章の組版結果を保持し、章の往復を瞬時に描画する。
- **`tapesKey`計測テープ：**段落ごとの計測結果を保持し、未変更ページについて同一オブジェクト参照を返すことでビューアーの再描画を劇的に速める。

Web Workerはメインページの書体レジストリを共有しないため、Worker側の`prepareFonts()`または`registerFonts()`で書体を転送する。画像は描画時のみ必要なのでWorkerへ送る必要はない。

:::callout{type="note" title="保存時にMarkdownを勝手に正規化しない"}
すべてのインデックスはエンジンへ渡した生文字列のUTF-16コード単位で数えられ、`\r`やサロゲートペア（2単位）も含まれる。バックエンドが保存時に改行コードやUnicode正規化を書き換えると既存アンカーがずれるため、正規化は初回取り込み時に1回だけ行う。
:::

## ページビューアー（`postext-viewer`）

`postext-viewer`は明示的な高さをもつHTMLコンテナ（`height: 80vh`、またはFlex／Grid内の`flex: 1; min-height: 0`）へ仮想スクロール式のアクセシブルビューアーをマウントする。600ページの書籍でも短編と同じメモリ量で動かすため、表示中ページと前後`overscan`ページ（既定2）のみCanvasを保持し、範囲外へ出たページは即座に解放する。

ズーム（`'fit-width'`・`'fit-page'`・数値）、仕上がり線表示（`trim: true`、座標系は不変）、綴じ方向に応じた見開き表示（`spread: 'facing'`）、多言語アクセシビリティラベル（`labels`）は、`setOptions()`で再初期化なしに動的変更できる。

新しい組版結果が届くと`setDocument()`がページ単位で差分比較を行い、変化のないページはレイヤーごと無変更で保ち、変わったページだけ裏Canvasで描いてから位置を揺らさず差し替える。

### イベント・独自レイヤー・フレームワーク連携

`viewer.on()`で購読すれば、あらゆるユーザー操作がMarkdown範囲へ翻訳されて届く。選択イベントは用途別に二つに分かれる。ドラッグ中に連続発火する`selectionchange`（ツールバー状態更新向け）と、ポインター解放やダブルクリック時に1回だけ発火する`select`（注釈メニュー表示向け）である。`controlledSelection: true`や`selectionrequest`の`preventDefault()`で選択制御も自在であり、他に`click`・`hover`・`annotationclick`・`pagechange`・`zoomchange`・`documentchange`が揃う。

`addLayer()`を使えば各ページ上へ独自Canvas描画（`paint`）やDOM要素（`mount`／`update`）を仮想ウィンドウの寿命に同期して重ねられる。React向けには`<PostextViewer>`（`postext-viewer/react`）があり、Vue・Svelte・AngularでもDOMノードへマウントし破棄時に`destroy()`を呼ぶだけでよい。

## 読書・学習アプリでの定番三パターン

1. **単語境界スナップ。**`select`受領時に日本語・中国語対応の`wordRangeAt()`で語単位へ広げ、`source === 'api'`は無視してループを防ぐ。
2. **浮動ツールバーとノート。**`rangeRects()`と`pageToClient()`で配色バーを配置し、`revealAnnotation()`で注釈へ移動、`pageLabel`で実ノンブルを表示する。
3. **改訂に強い読書位置。**固定版は`scrollPosition`、改訂版は`caretNear()`の空アンカーと`revealOffset()`で復帰させる。

次章ではUTF-16とページ座標の双方向幾何API、改訂を生き抜くアンカー解決、七種の校正マーク、そしてページ上の直接編集を詳解する。
