:::part{number="V" title="集成与开发" palette="band=#4a3b7c"}
13. 在你的应用中集成Postext
14. 几何查询、锚点、批注与页内编辑
15. 服务端渲染、流水线与上线生产
:::

# 在你的应用中集成Postext {#integracion lead="Postext既不只是可视化编辑器，也不止于命令行工具：它是一套模块化TypeScript核心库，生来便可将真实出版书页无缝嵌入内容管理系统、数字阅读器、在线教学平台与自动化出版管线。" summary="Markdown与UTF-16数据模型、包入口清单、书籍与字体加载、Web Worker及postext-viewer"}

:index{term="应用集成!架构与阅读器"}此前十二章，我们站在作者、书籍设计师与印前工程师的视角驾驭Postext。然而越来越多团队希望在Postext之上构建自己的软件产品：让编辑与校对在真实书页上批注签样的在线编审CMS、让读者划重点并跨版次保留笔记的数字图书馆，或是直接从数据库动态排课的互动学习平台。

第五篇正是为构建这些系统的工程团队所写。接下来的三章将逐一拆解官方包体系如何咬合协作、如何在绝不卡顿界面的前提下加载书籍与字体、如何把鼠标点击精确换算成源码位置，以及如何在生产环境严守性能、内存与安全底线，让产品从上线首日起便稳健扩展。

## 两类典型产品与一条清晰的职责边界

基于Postext搭建的应用形态千差万别，归根结底大多落入两大场景：

- **编审出版系统：**面向采编、审校与定稿流程的CMS或校样平台。团队成员需要直视真实排印书页，划选任意文句批注或行间建议改字，并在作者大改章节后依然找得回每一条意见。
- **数字阅读与学习应用：**面向终版读物的电子书客户端、知识库或课堂门户。读者自由切换单页与双页跨页、多色高亮重点、维护侧边笔记栏，并在下次打开时精准续读。

这两类产品复用的恰恰是同一套官方包，只因Postext刻意划下了一条极度清晰的职责红线，详见:ref{id="dev-integration-arch"}。**Postext只专注排印计算、几何查询与画布绘制；你的应用全权掌控一切业务逻辑。**

你在任何官方包里都不会见到用户账号、权限角色、审批状态机或评论回复表。宿主系统把业务数据存在自家数据库里，只需把需求翻译成引擎听得懂的四类纯粹原语：指向Markdown的**偏移范围**、携带上下文的**文本锚点**、待绘的**批注标记**以及**文本编辑指令**。

:::callout{type="concept" title="集成数据模型的两条黄金铁律"}
**1. Markdown永远是单一事实源。**各章纯文本与配置、字体、资源一道存于你的存储层，引擎返回的任何结果最终都回指这份原文。

**2. 全部范围皆为分章UTF-16偏移量。**范围写作左闭右开的`{ start, end }`，从零计起且含YAML前置头，因此`markdown.slice(start, end)`总能截取精准原文。持久化时务必连同章节标识一并入库。
:::

## 官方包矩阵、入口划分与防重复安装

核心引擎（`postext`）与交互阅读器（`postext-viewer`）同步发布于npm与JSR（`@postext/postext`与`@postext/viewer`）。由于阅读器将`postext`声明为对等依赖，务必一同安装并确保整份前端打包产物中只存在**唯一一份引擎实例**。

这一点切莫掉以轻心：`postext`在模块实例内部维护已解码图像表、字体状态与测量缓存。倘若包管理器把引擎重复装了两份，你向A实例注册的插图，B实例的阅读器根本看不见。使用npm或Bun时直接安装npm包；Deno与pnpm从JSR可自然收敛为单实例；若借esm.sh免构建引入，请为阅读器链接添上`?deps=postext@<版本号>`。

各子入口按需拆分以利摇树优化，完整清单见:ref{id="dev-entrypoints"}。

:::callout{type="syntax" title="加载字体并挂载阅读器的最简代码" placement="top"}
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

## 加载图书包、字体预热与图像注册

:index{term="虚拟文档树（VDT）"}所有几何查询、批注布局与渲染绘制均以`buildDocument()`返回的`VDTDocument`为起点。这是一个同步且宽容的函数：即便碰到断链引用或缺失字体，也会优雅启用兜底方案，并把详尽告警（含类型、页码与源码偏移）记录在`doc.contentWarnings`中。

若项目采用`.postext`包，`postext/bundle`包揽了全部解包脏活：`openBundle()`解压ZIP并自动执行`migrateConfig()`兼容旧版配置，返回章节、配置、资源、文件与语种；随后调用`loadBundleFonts()`与`registerBundleImages()`备齐字体与插图，再由`buildBundle()`顺序排完各章；逆向保存则直接调用`createBundle()`打回标准`.postext`包。

### 先备齐字体再测距，图像按需注册

排版瞬间，引擎以当下已就绪的字形测量每词宽度；若网络字体仍在传输，测量会落到系统回退字体上导致断行失真。请使用带`resolve`回调的`prepareFonts()`（仅精准下载实际用到的字族、字重与`unicode-range`子集），或直接调用`buildDocumentWithFonts()`——它会在发现遗漏字重时自动补载并重排；另可订阅`onFontsChanged()`响应迟到字体。

至于插图，排版阶段只需清单里的声明尺寸即可占位，真正绘到Canvas前再用`registerResourceImage()`或`registerSvgImage()`注册实图；若某张大图在首帧绘制后才下完，补调一次`viewer.repaint()`即可瞬间补绘。

### 跨章续排与Web Worker后台排版

:index{term="Web Worker"}面对数十章的长书，切忌改一个字就把全书重排一遍：只需向当前活跃章节传入前序章节留下的`continuation`状态（已占页数、奇偶性与计数器）以及全书`outline`（目录与索引骨架），即可在保住准确页码与交叉引用的同时只付单章算力。

为了彻底消除长章排版对主线程的微卡顿，`postext/worker`提供开箱即用的`createLayoutWorker()`，内置两项面向大部头书稿的利器：

- **`cacheKey`章级缓存：**常驻最近排过的八个章节，来回切换目录瞬间秒开。
- **`tapesKey`段落磁带缓存：**按段留存测量记录，未受波及的书页直接沿用原对象引用，让阅读器跳过冗余重绘。

务必牢记，Web Worker看不到主页面里加载的字体：请通过Worker自身的`prepareFonts()`或`registerFonts()`传入字体数据；而插图仅在主线程绘制画布时才用到，绝无需传给Worker。

:::callout{type="note" title="切勿在存储层暗中规范化Markdown"}
引擎全部索引皆严格按送入字符串的原始UTF-16码元计数（包括`\r`回车符及占两码元的辅助平面字符）。倘若后端入库时悄悄替换换行符或改写Unicode正规化形式，已存锚点便会集体错位：请务必仅在首次导入时统一规范化一次。
:::

## 书页交互阅读器（`postext-viewer`）

:index{term="postext-viewer阅读器"}`postext-viewer`可在任意具备明确高度的HTML容器（如`height: 80vh`，或Flex/Grid布局下的`flex: 1; min-height: 0`）中挂载流畅的无障碍书页视图。为了让600页巨著与6页短章占用同样克制的内存，阅读器只保留视口可见页及上下各`overscan`页（默认2页）的活跃Canvas，滑出窗口的画布立即回收。

常用阅读选项均可通过`setOptions()`热切换而无需重建实例：`zoom`（`'fit-width'`、`'fit-page'`或具体倍率）、`trim: true`（隐去出血与裁切线但坐标丝毫不乱）、`spread: 'facing'`（依装订方向双页摊开）以及本地化无障碍文案`labels`。每当新版面送达，`setDocument()`会逐页比对新旧差异：纹丝未动的书页不闪烁、不卸载附加图层；确有变动的页面则在离屏画布画妥后无缝切换，滚动位置稳如泰山。

### 丰富事件、自定义图层与主流框架适配

通过`viewer.on()`订阅交互事件，所有鼠标与触控动作均已自动换算为Markdown偏移范围。选区事件细分为两种：`selectionchange`在拖拽过程中实时触发（适合更新工具栏状态），`select`则在松开指针或双击词句时触发一次（适合弹出高亮菜单或批注框）。借助受控选区开关或在`selectionrequest`事件中阻止默认行为还能精细拦截选区。此外还提供点击（`click`）、悬停（`hover`）、批注点击（`annotationclick`）以及翻页缩放与文档变更事件。

:index{term="自定义画布图层（addLayer）"}调用`addLayer()`可在每页上叠加自有Canvas绘制（`paint`）或DOM节点（`mount`与`update`），其生命周期自动与滑动绘制窗口同步。React项目直接选用`postext-viewer/react`的`<PostextViewer>`无缝同步属性与事件；Vue、Svelte与Angular则挂载在DOM引用上，组件销毁时调用`destroy()`即可。

## 数字阅读器与学习平台的三大常用模式

:index{term="UTF-16偏移范围"}打造阅读或学习产品时，只需把上述原语串成三条简洁模式即可落地：

1. **按整词自动吸附选区：**收到`select`事件后调用`wordRangeAt()`将选区规整至完整词语（原生支持中文与日文分词），并过滤`source === 'api'`避免程序回设选区引发死循环。
2. **悬浮高亮条与笔记侧栏：**结合`rangeRects()`与`pageToClient()`把配色浮条精准贴在选区上方，并在`scroll`与`zoomchange`时随动定位；点击侧边笔记调用`revealAnnotation()`居中滚入视野，`pageLabel`则提供真实印制页码（含罗马数字与汉字页码）。
3. **跨修订稳固阅读进度：**定版电子书直接存`scrollPosition`（`pageIndex`加滚动比例）；若书稿还会勘误更新，则用`caretNear()`生成零宽文本锚点，下次打开借`revealOffset()`精准找回原句。

阅读器就位之后，你的应用便已具备清晰稳定的呈现底座：单实例引擎、异步Worker排版与虚拟化滑动窗口各司其职，即使面对六百页图文大书也能保持轻盈流畅，而且业务数据、用户权限与文档版本依然牢牢掌握在你自己手里。第14章将进一步深入引擎最精妙的四大核心模块：UTF-16与像素双向几何映射、抗修订文本锚点、七种出版级批注标记，以及直接在成品书页上流畅键字的完整页内编辑闭环。
