# サーバー実行と本番運用 {#servidor-produccion lead="ブラウザーでページを組む同じエンジンが、Node・Bun・DenoやCI/CDパイプラインでも一切の変更なく動く。本番環境へ送り出す前に、サーバー実行の要領と、速度・メモリ・セキュリティ・診断の五つの関門を押さえよう。" summary="Node＋Skia実行、注釈付き画像、CI/CD、速度予算、メモリ管理、CSP、診断"}

:index{term="組み込み!サーバーとCSP" yomi="さーばーとしーえすぴー"}本格的な出版プラットフォームはブラウザー画面の中だけでは完結しない。メール通知用の赤字入り校正サムネイル生成、深夜バッチによる全カタログのPDF自動組版、コントラスト違反や枠あふれを検知してデプロイを止めるCI品質ゲート、そしてメモリに余裕のない端末で何百ページもの書籍を快適に読ませる運用設計が不可欠である。

この最終章で技術的な輪を閉じる。前半でブラウザーと寸分違わぬ結果を得るサーバー実行とCI/CDを学び、後半で本番リリース前に確認すべき速度・メモリ・CSP・アクセシビリティ・診断の実践チェックリストを総括する。

## ブラウザーの外で動かす：NodeとCLI

:ref{id="dev-server-prod"}が示すとおり、サーバー自動化には補完し合う二つの経路があり、どちらもWebビューアーと1文字単位で同じ行分割とノンブルを再現する。

- **Node・Bun・Denoからのライブラリ実行。**互換`OffscreenCanvas`を用意するだけで、主要パッケージ（`postext`、`postext/annotate`、`postext-pdf`、`postext-epub`、`postext/word`、`postext-idml`）がそのままサーバー上で動く。自社DBからコメントを引き出して赤字入り校正画像を生成する処理に最適である。
- **CLIバイナリ（`postext`）と公式SDK。**単体実行ファイルにエンジン、全エクスポーター、Skia、既定書体を内蔵している。構造化出力`--json`を備え、Python（`pip install postext`）とRust（`cargo add postext`）の公式ラッパーも提供されている。

### `@napi-rs/canvas`によるNode環境の初期化

ブラウザー外でグリフ幅を測るには、最初の`buildDocument()`を呼ぶ前にCLIと同じSkia基盤の`@napi-rs/canvas`を登録する。ブラウザーと完全一致させる要点は次の四つである。

1. **OSフォントを遮断する。**モジュール読み込み時に`DISABLE_SYSTEM_FONTS_LOAD=1`を環境変数へ設定しておく。これで`GlobalFonts.register()`で登録した書体だけが計測に使われ、サーバー機種ごとの差異が消える。
2. **WOFF2をSFNTへ展開する。**SkiaはTrueTypeとOpenTypeを読む。パッケージ内の`.woff2`書体は、`postext-pdf`が提供する`decompressWoff2()`で事前展開してから登録する。
3. **OpenType数字機能を焼き込む。**Skiaは動的フィーチャー切替を行わないため、オールドスタイル数字などを使う場合は`freezeFontFeatures()`で派生書体を作って仮想名で登録する。
4. **画像登録と明示Canvas描画。**`loadImage()`で画像をデコードし`registerResourceImage()`で登録したうえで、`renderPageToCanvas()`へ自前のCanvasを渡す。

:::callout{type="syntax" title="SkiaによるNode環境の再現性セットアップ"}
```js
import {
  createCanvas, Path2D,
  DOMMatrix, ImageData,
} from '@napi-rs/canvas';

globalThis.OffscreenCanvas = class {
  constructor(w, h) {
    return createCanvas(
      Math.max(1, Math.ceil(w)),
      Math.max(1, Math.ceil(h)),
    );
  }
};
globalThis.Path2D ??= Path2D;
globalThis.DOMMatrix ??= DOMMatrix;
globalThis.ImageData ??= ImageData;
```
:::

### 注釈付き画像・レポート・CI/CD品質ゲート

Node側で書籍を読み込めば、校正刷り生成の手順はブラウザーと同一である。`resolveAnchor()`で各アンカーを解決し、`layoutAnnotations()`で形状を計算し、`renderPageToCanvas()`と`paintAnnotations()`を重ねてPNG保存する。素のページ画像をキャッシュ済みなら`annotationsSvg()`を重ねたHTMLレポートや、`pdf-lib`で束ねた校正PDFも即座に作れる。

CI/CDでは`postext check --strict --json`を品質ゲートに据える。コントラスト不足・枠あふれ・枠重なりがあれば非ゼロ終了コードとページ・文字範囲を返すため、問題を本番前へ確実に堰き止められる。分担執筆の統合には`postext join`（または`joinBundleFiles()`）を使う。

## 速度予算と軽快なアーキテクチャ設計

Apple M4上のChromeで計測したリポジトリ公式ベンチマーク（:ref{id="dev-perf-budgets"}）が設計の確かな物差しになる。27ページの章で変更1ページの再描画は**1.1ms**、`setDocument()`の差分適用は**0.7ms**、Worker全体組版は章長に比例する（5ページで20ms、39ページで83〜110ms）。

この実測値から、本番で効く五つの設計則が導かれる。

- **編集中の章だけを組む。**`continuation`と`outline`を渡してノンブルと参照を保ち、1打鍵ごとに全章や索引を再構築しない。
- **組版はWeb Workerへ逃がす。**章ごとに安定した`tapesKey`を渡し、`config`のオブジェクト参照を再利用して設定再解決を省く。
- **執筆中の常時アニメーションを避ける。**毎フレーム走る`requestAnimationFrame`ループや無限CSSアニメーションがあるとChromeがWorker応答を次フレームまで遅らせ、Enter応答が約4倍悪化する。
- **周辺DOMの更新は`change`ではなく`layout`で行う。**`change`内でDOMを触ると1打鍵あたり5〜10ms奪われるが、`layout`に寄せれば描画フレームと同期して負荷が消える。
- **CSPでWebAssemblyを許可する。**`'wasm-unsafe-eval'`がない環境でもTypeScript版Knuth–Plassが同一結果で動作するが、処理時間は約15%増える。

## あらゆる端末でメモリを一定に保つ

ビューアーは表示中ページと前後`2 * overscan`ページだけをCanvas化する。1ページあたり物理ピクセル解像度（`devicePixelRatio`）で2枚のCanvas（本文＋注釈、1pxあたり4バイト）を使うため、800×1130pxの2倍Retina画面では1頁約29MB、6頁分（`overscan: 2`）で約170MBとなり、ズーム倍率の二乗で増える。つまり600ページの本でも6ページ分の枠内へ収まる。メモリ制約の厳しい端末では四つの習慣を守ろう。

1. **`overscan`と`maxZoom`を抑える。**`overscan`を`1`や`0`へ下げ（`setOptions()`で動的変更可）、`maxZoom`（既定`8`）へ上限を設けて拡大時のメモリ急増を防ぐ。
2. **本の切替時に画像を解放する。**共有画像キャッシュ（上限256MB）を`clearResourceImages()`や`unregisterResourceImage()`で空にし、`bundleImageUrl()`で作ったURLもrevokeする。
3. **画面離脱時に必ず破棄する。**アンマウント時に`viewer.destroy()`と`worker.dispose()`を漏れなく呼ぶ。
4. **低RAMサーバーでは分割処理する。**Nodeで極めて長大な書籍を扱う場合はCLIを使うか、章単位で順次処理する。

## セキュリティ・外部Markdown・CSP設定

第三者がMarkdownを投稿・編集するサービスでも、Postextは標準で四重の防御を備える。埋め込みHTML（`<script>`や`<img onerror>`）は実行されず文字のまま出力される。外部URLのMarkdown画像は無視され、登録済み`fileId`のリソースしか描かれない。リンクは相対パスと安全スキーム（`http:`・`https:`・`mailto:`・`tel:`・`ftp:`）のみ許可し`javascript:`を遮断する。さらに`openBundle()`はZIP外のパストラバーサルを拒否する。

アプリ側でも外部入力に対するCPU上限を設けるべきである。`config`の許可プロパティを検証し、章サイズの上限を決め、必ずWorker内で組版し、`signal`へ`AbortSignal`を渡して長時間処理を中断できるようにする。

**コンテンツセキュリティポリシー（CSP）**については、ビューアーは初期化時に`<style>`を1個挿入し、アクセシビリティ文字列は`textContent`のみで設定する。インラインスタイル禁止の厳格なCSPでは`nonce`を渡すか、`injectStyles: false`を指定して静的CSS`postext-viewer/styles.css`を配信すればよい。必要なディレクティブ一覧を:ref{id="dev-csp-rules"}にまとめた。

## アクセシビリティ・バージョン固定・迅速診断

ビューアーは最初からスクリーンリーダーとキーボード操作を前提に設計されている。各ページのノンブルと各注釈がタブ順のフォーカス可能ボタンとして読み上げられ、矢印キーはRTLと縦組みへ自動適応し、全ラベルが`labels`でローカライズできる。アプリ側では独自ブランド色のコントラスト確保と、曖昧・孤立アンカーの丁寧な案内を添えれば盤石である。

**バージョン管理**では、`postext`と`postext-viewer`を同じセマンティックバージョンで揃え、旧設定は`CONFIG_VERSION`に基づく`migrateConfig()`で引き継ぐ。既刊カタログのページ割りを一切変えたくない場合は両パッケージのバージョンを厳密固定し、Chrome上のE2E試験（`e2e/keys.mjs`）と参照スクリーンショット比較をCIへ組み込んでおけば、本番リリースや大型更新のたびにサイレントな組版・性能退行を未然に防げる。

:::callout{type="concept" title="よくあるトラブルの即席診断"}
- **ビューアーが高さゼロの空白になる：**親コンテナに明示的な高さ（Flex／Grid内なら`min-height: 0`）が欠けている。
- **画像が灰色の枠になる：**描画前の`registerResourceImage()`漏れ、またはバンドル内に`postext`が二重存在している。
- **再読み込みやNode実行で行切れが変わる：**計測前の`prepareFonts`やWorker側の書体準備が漏れているか、Node起動時の環境変数`DISABLE_SYSTEM_FONTS_LOAD=1`が未設定である。
- **保存後にアンカーがずれる：**バックエンドが保存時に改行コードやUnicode正規化を書き換えている。
:::

## 開発者のための対話型クックブック

**postext.dev/ja/cookbook**には、書籍ビューアー、独自Canvas、UTF-16選択変換、RTL・縦組み校正マーク、SVG注釈、アンカー解決、読書ノート、1〜2カーソル同時編集を単体で試せるCodePenレシピ集が揃う。詳細リファレンスは**postext.dev/ja/docs/integration**にある。

### 本番ローンチ前の最終チェック

公開直前に四点――単一の`postext`インスタンス共有、全環境（Nodeは`DISABLE_SYSTEM_FONTS_LOAD=1`）での事前書体準備、CSP適合、最小メモリ端末での実測安定――を確認しよう。この第V部をもって、伝統組版からアプリ組み込み・サーバー自動化までPostextの全貌を一巡した。全エコシステムはMITライセンスのもと**postext.dev**と**github.com/drnachio/postext**に開かれている。

:::paragraphs{style="signature"}
Postextプロジェクト・postext.dev・MITライセンス
:::
