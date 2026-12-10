# 服务端渲染、流水线与上线生产 {#servidor-produccion lead="在浏览器里优雅排版的同一套内核，一字不改即可跑在Node、Bun、Deno与持续集成流水线中。正式面向万千用户上线之前，务必吃透服务端出图以及性能、内存与安全的五大生产防线。" summary="Node/Skia服务端渲染、批注样图与CI/CD、性能预算、内存管控、CSP安全与故障速查"}

:index{term="应用集成!服务端与CSP"}一套成熟的出版集成方案很少只止步于浏览器。迟早有一天，你的平台需要定时渲染带审校批注的缩略图发进邮件日报，半夜批量重编全社书目PDF，在持续集成中拦截对比度不达标的章节提交，或是让低配手机也能稳稳翻阅六百页精装大书而不闪退。

作为全书收官之章，我们将把工程闭环焊得严丝合缝：先掌握如何让服务端与CI/CD排出与前端阅读器逐像素一致的成品，再逐条过一遍覆盖速度、内存、内容安全策略（CSP）与高频故障排雷的上线终检清单。

## 走出浏览器：Node服务端与CLI流水线

如:ref{id="dev-server-prod"}左侧所勾勒，服务端自动化有两条互补路径，两者产出的断行与页码均与浏览器阅读器丝毫不差：

- **Node、Bun或Deno原生库：**核心模块（`postext`、`postext/annotate`、`postext-pdf`、`postext-epub`、`postext/word`与`postext-idml`）只需挂载一个兼容的`OffscreenCanvas`实现即可在服务端原生飞奔，极适合直接查询业务数据库批注、按需合成校样PNG或定制导出。
- **独立命令行（`postext`）与多语言SDK：**单文件可执行程序内置完整引擎、全套导出器、Skia画布与默认字体，支持结构化`--json`输出，并提供Python（`pip install postext`）与Rust（`cargo add postext`）官方绑定。

### 用`@napi-rs/canvas`搭建可复现的Node环境

脱离浏览器测量字形，只需在首次调用`buildDocument()`之前注册基于Skia的`@napi-rs/canvas`（与CLI同源）。守好以下四处细节，即可令服务端与浏览器断行逐字吻合：

1. **彻底隔离宿主机系统字体：**启动进程时务必先置环境变量`DISABLE_SYSTEM_FONTS_LOAD=1`，再导入画布模块，迫使Skia仅认`GlobalFonts.register()`显式注册的字体，根除跨机器排版漂移。
2. **将WOFF2解压为SFNT：**Skia直接读取TrueType与OpenType；若`.postext`包内附带`.woff2`字体，先借`postext-pdf`的`decompressWoff2()`解压后再注册。
3. **固化OpenType数字特性：**Skia不支持动态开关字形特性，涉及旧式数字或等宽数字时，先用`freezeFontFeatures()`生成固化变体并以虚拟族名注册。
4. **显式注册插图与画布：**用`loadImage()`解码每张图片经`registerResourceImage()`入表，再用`renderPageToCanvas()`绘至自建画布。

:::callout{type="syntax" title="基于Skia的可复现Node引导代码" placement="top"}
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

### 服务端批注样图、校对报告与CI/CD门禁

在Node里备妥文档后，合成带审校批注的样图与前端如出一辙：以`resolveAnchor()`找回各条批注位置，经`layoutAnnotations()`算出矢量几何，用`renderPageToCanvas()`绘出书页底图，再叠调`paintAnnotations()`落笔导出PNG。若服务器已缓存干净页图，直接叠加`annotationsSvg()`便可瞬间拼出轻量HTML评审报告——或用`pdf-lib`把批注PNG合装成审稿意见PDF。

进入CI/CD流水线，`postext check --strict --json`充当铁面无私的质量守门员：一旦发现对比度失格、框架溢出或文字遮挡，立即输出精确页码与源码偏移并以非零退出码阻断发布。多人分头定稿后，`postext join`（或`joinBundleFiles()`）一键合书归档。

## 真实性能预算与丝滑交互架构

代码库在Apple M4设备Chrome上的自动化基准实测（27页长章）为架构容量规划提供了扎实标尺，详见:ref{id="dev-perf-budgets"}：重绘单个变动页仅需**1.1ms**，`setDocument()`纯比对仅**0.7ms**，Web Worker全章排版则随篇幅线性扩展（5页约20ms，39页约83～110ms）。

这些硬核数据直接沉淀为生产环境的五条架构准则：

- **只重排当前编辑章：**向单章传入前序`continuation`与全书`outline`即可保住页码与引用，避免每次敲字都把整本书与索引重算一遍。
- **排版全权下沉Web Worker：**使用带稳定`tapesKey`的`createLayoutWorker()`，并在连续渲染间复用同一份`config`对象引用以省去重复配置解析。
- **打字期间禁用无谓常驻动画：**持续空转的`requestAnimationFrame`或CSS无限动画会导致Chrome把Worker回传消息积压至下一帧，令回车响应延迟暴涨四倍。
- **在`layout`而非`change`里改DOM：**在`change`中操作页面节点会给每次按键白添5～10ms开销；移至`layout`则顺搭重绘顺风车，几乎零损耗。
- **在CSP中放行WebAssembly：**若缺少`'wasm-unsafe-eval'`，Knuth–Plass会静默回退至TypeScript实现——排出的书页分毫不差，但耗时大约增加15%。

## 跨终端稳控内存：从旗舰桌面到低配手机

阅读器始终只为视口可见页及上下各`overscan`页保留绘制画布（见:ref{id="dev-server-prod"}右侧）。每个活跃页按物理像素密度（`devicePixelRatio`）持有两张画布（正文与批注），每像素占4字节：在2×高清屏上，一张800×1130px的书页约占29MB，默认`overscan: 2`的六页窗口合计约170MB（且随缩放倍率平方增长）。正因这一滑动窗口机制，600页巨著的内存占用与6页短章毫无二致。面向内存吃紧的移动或轻量终端，守好四招：

1. **按需收紧`overscan`与`maxZoom`：**将`overscan`降至`1`或`0`（支持`setOptions()`热调整）并合理限制`maxZoom`（默认`8`），彻底杜绝高倍放大引发的内存尖峰。
2. **切书时及时清退图像缓存：**切换书目时调用`clearResourceImages()`或`unregisterResourceImage()`释放共享图像缓存（默认上限256MB），并逐一吊销`bundleImageUrl()`生成的对象URL。
3. **卸载组件不忘彻底销毁：**离开视图务必调用`viewer.destroy()`与`worker.dispose()`释放底层画布与线程。
4. **低配服务器化整为零：**在内存受限的Node容器里排长书，优先调用独立CLI或按章逐段处理。

## 纵深防御：外部Markdown与严格CSP策略

面对用户自由上传或协作编辑的外部Markdown，Postext出厂即构筑四道安全防线：内联HTML（`<script>`、`<img onerror>`等）一律按纯文本原样印出绝不执行；Markdown里的远程外链图片一概忽略，引擎仅绘制经`fileId`显式注册的受控资源；超链接白名单仅放行相对路径与安全协议（`http:`、`https:`、`mailto:`、`tel:`、`ftp:`），彻底封杀`javascript:`；而`openBundle()`在解压ZIP时严查路径穿越（Path Traversal）。

宿主应用则应补齐算力防护：对外部传入的`config`字段做白名单校验，限定单章体积上限，始终将排版隔离在Worker中执行，并传入`AbortSignal`（`signal`选项）随时熔断超时构建。

面对严格的**内容安全策略（CSP）**，阅读器默认仅注入一枚基础`<style>`，且所有无障碍文本均以`textContent`安全写入。若站点禁用内联样式，只需传入`nonce`，或设`injectStyles: false`改为引入静态样式表`postext-viewer/styles.css`。完整指令清单见:ref{id="dev-csp-rules"}。

## 无障碍、版本锁定与高频故障速查

阅读器生来即照顾读屏用户与全键盘操作：每个页码与每条批注均为可按Tab聚焦的语义按钮，方向键自动顺应阿拉伯文RTL与中文竖排走向，全部界面播报文案经`labels`一键本地化。宿主应用只需补足自定义品牌色的对比度校验，并为歧义或失联批注提供清晰交互提示即可。

**版本管理**方面，`postext`与`postext-viewer`遵循语义化版本同步演进，`migrateConfig()`依`CONFIG_VERSION`自动升级历史配置。若已出版书目要求重排时页码历久弥坚、绝不随依赖小幅变动，请锁定两者精确版本号，并将Chrome端到端实测（`e2e/keys.mjs`）接入持续集成——定期核对真实章节的按键延迟与基准截图，就能在每次发版前把隐蔽的性能或分页回退拒之门外。

:::callout{type="concept" title="上线前高频故障四步速查"}
- **阅读器一片空白、高度为零：**宿主容器缺少明确高度（Flex或Grid子项忘了加`min-height: 0`）。
- **插图全显示为灰色占位框：**绘制前漏调`registerResourceImage()`，或打包产物里混进了两份`postext`副本。
- **刷新后或Node服务端断行飘移：**排版前未等字体就绪（漏调`prepareFonts` / `worker.prepareFonts`），或Node少了`DISABLE_SYSTEM_FONTS_LOAD=1`。
- **保存重开后批注集体偏位：**后端存储时暗中改写了换行符或Unicode正规化形式。
:::

## 开发者互动实战食谱（Cookbook）

:index{term="服务端渲染（Node/Skia）"}:index{term="内存窗口（overscan）"}:index{term="性能基准与灰度发布"}:index{term="配置迁移（migrateConfig）"}:index{term="端到端性能测试"}:index{term="字体隔离（DISABLE_SYSTEM_FONTS）"}:index{term="WOFF2解压（decompressWoff2）"}:index{term="中断信号（AbortSignal）"}访问**postext.dev/zh-Hans/cookbook**，即可在CodePen里直接运行一系列短小精悍的在线实验：完整多页阅读器、自绘Canvas、鼠标选区映射UTF-16、拉丁/RTL/竖排书页七种批注、静态图叠加SVG批注层、改稿后锚点重定位以及支持单双光标的实时页内编辑器。每份食谱均提供零隐藏依赖的完整源码，**postext.dev/zh-Hans/docs**则完整收录了全部集成接口参考。

### 迈向生产上线的最后四道确认

:index{term="内容安全策略（CSP）"}:index{term="语义化版本锁定"}正式开放前再核对四项：共享唯一`postext`实例；浏览器、Worker与Node（配合`DISABLE_SYSTEM_FONTS_LOAD=1`）测量前备齐字体；生产CSP配妥`nonce`或静态CSS；在团队最旧机型上实测内存峰值。

至此，你已走遍Postext从排印美学到服务端流水线的完整版图。整套MIT开源生态静候在**postext.dev**与**github.com/drnachio/postext**，期待与你共排下一部精彩作品。

:::paragraphs{style="signature"}
Postext项目组 · postext.dev · MIT许可证
:::
