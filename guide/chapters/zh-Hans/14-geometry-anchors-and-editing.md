# 几何查询、锚点、批注与页内编辑 {#geometria-edicion lead="将Markdown的字符区间精准换算为书页像素，再把一次点击或按键逆向映射回源码——正因这条双向通道，划线批注、跨修订保留评语与页内直接打字改稿才成为现实。" summary="双向几何查询API、抗修订文本锚点、七种出版级批注与低延迟页内编辑"}

:index{term="应用集成!几何查询与锚点"}Postext最富想象力的架构设计，在于引擎从不遗忘任何一个字的来处。`VDTDocument`中的每一行文字，都牢牢记着它在原始Markdown里的UTF-16精确偏移。依托这份记忆，几何查询、文本锚点、批注布局与页内编辑这四个彼此解耦又自由组合的模块，令静止的出版书页跃升为可触摸、可批注、可直接书写的交互画布——无论依托`postext-viewer`还是你自己编写的渲染器皆可畅通无阻。

## 在Markdown源码与书页像素间自由往返

六大核心几何函数由`postext`与`postext/geometry`共同导出。它们全是纯净只读操作，绝不触发重排，且与Canvas、HTML及PDF渲染器共享同一套定位算法。因此无需任何特判代码，两端对齐、音节连字符、双向文字、传统竖排、首字下沉、旋转模板框架与漫画对白气泡统统精准命中，如:ref{id="dev-geometry-anchors"}所示。

### 由源码范围求书页几何：`rangeRects`与`caretRect`

`rangeRects()`为选区所覆盖的每一段连续行返回一枚`TextRect`，按页序及逻辑阅读顺次排列。哪怕选区横跨两页或在同行混排阿文与中文，返回的也只有真实可见的视觉片段，每枚包含：

- **`rect`：**与跨页坐标轴对齐的外接矩形，常规无旋转横排页直接够用。
- **`quad`：**紧贴字行走向的精确四顶点多边形。按`quad`绘制即可天生完美适配中文竖排、斜置框架与倾斜气泡。
- **`baseline`与`fontSize`：**该片段的精准基线线段（画下划线绝不偏位）以及像素字号。

要在两字之间画出输入光标，`caretRect()`直接返回已按框架或竖排方向旋转妥当的线段`CaretLine`（`from`至`to`）。在自动折行处或双向文字交界，同一个UTF-16索引对应两个不同视觉落点（上一行行尾与下一行行首）；`affinity`属性（`'upstream'`或`'downstream'`）一锤定音指明光标贴附哪一侧，持久化光标时连它一并保存即可彻底杜绝光标跳行。

### 由书页点击反查源码：`caretAt`、`wordAt`与`blockAt`

逆向从跨页像素坐标`(x, y)`反查源码时，三枚函数提供由细到粗的精准命中粒度：

- **`caretAt()`**锁定离点击最近的字间边界，附带`affinity`与`blockId`。点在页边距留白处返回`null`；若希望即使点出栏外也总是吸附到最近正文位置，改用`caretNear()`即可。
- **`wordAt()`**借助当前文档语种的`Intl.Segmenter`（原生精通中文与日文分词）将落点自然扩展至整词，自动止步于段落边界并剔除紧贴的`**`等Markdown语法定界符。
- **`blockAt()`**直接返回被点击段落或块的完整范围，哪怕该段跨栏或跨页断成两截也一并囊括，极适合针对整段发起评审讨论。

这些函数连细微排印边角都照料周全：点击首字下沉的左半或右半决定光标落前落后，中文行尾悬挂标点精准落回标点之后，重叠模板框则始终优先命中顶层。

:::callout{type="syntax" title="在自定义Canvas上高亮被点击的词语" placement="top"}
```js
import { wordAt, rangeRects }
  from 'postext';

const r = canvas.getBoundingClientRect();
const sx = doc.pages[0].width / r.width;
const sy = doc.pages[0].height / r.height;
const x = (e.clientX - r.left) * sx;
const y = (e.clientY - r.top) * sy;

const w = wordAt(doc, 0, x, y, markdown);
if (w) {
  const boxes = rangeRects(doc, w);
  paintBoxes(ctx, boxes);
}
```
:::

### 精细的光标停靠规则与跨章内容

全部查询共用一套严密的光标合法停靠点协议：逐字遵循真实字偶距（Kerning），紧贴首字下沉时铺满完整高度，可自由进出`:chip[…]`徽章内部、遍历练习题干与选项，并在旋转标题带和漫画气泡中自动转向；而表格单元格、振假名注音与自动题号则明确禁止光标落入。

若模板拼版页跨章引用了另一文件的正文，在选项中传入`ownChapter`与`chapter`即可准确分辨范围归属哪个Markdown文件。`postext/geometry`还开放了`moveCaret()`与`blockFrameMatrix()`等底层原语，助你轻松打造适配竖排与RTL方向键导航的自研光标。

## 历经多轮修订依然坚挺的文本锚点

赤裸裸的偏移范围`{ start, end }`极为脆弱：只要作者在章首添了两行引言，下文所有批注偏移便瞬间全部错位，指鹿为马。

`postext/annotate`用一组纯字符串函数彻底化解了这一难题——不依赖DOM、不依赖Canvas，在浏览器、Web Worker与Node服务端返回丝毫不差的结果。别再只存冷冰冰的起止数字，改存由`textAnchor()`生成的**文本锚点**：这枚轻巧JSON对象同时记录原始偏移、被选原文，以及前后各至多32个字符的上下文（`before`与`after`，且绝不拦腰劈开UTF-16代理对），也支持以零宽范围（`start === end`）精准锚定插入点或书签。

经历外部改稿后重开章节时，调用`resolveAnchor()`即可确定性地从严到宽逐级寻回原处：先核验原偏移是否仍完全吻合；若已移位，再以完整上下文全章定位；随后逐级将两侧上下文减半（16、8、4字符）尝试唯一命中；面对非空选区，最后一步再单独匹配原文。引擎绝不在平局时瞎猜：只要当前层级出现多个匹配，便立刻停步并返回至多64条`candidates`交由上层裁决。:ref{id="dev-anchor-states"}概括了四种返回状态及推荐业务处理方案。

### 内部可控修改：`applyEdits`与`mapOffset`

若是你的应用自身发起改稿（例如一键采纳校对修改建议），完全不必事后盲搜重定位。`applyEdits()`在单次扫描中批量施加多处不重叠修改，同步交出更新后的Markdown、全部已同步前移的锚点（正文被改到的锚点自动挂上`touched`标志），以及一份可JSON序列化的偏移映射表`OffsetMap`。

拿着这份映射表，`mapOffset()`就能瞬间把任何外部位置——协作者光标、当前选区或读者书签——无损搬移到新版本，并允许指定插入点贴附在新增文字之前（`'before'`）还是之后（`'after'`）。

数据库建模时，最清爽稳健的模式是建立章节修订表（存原样`markdown`与可选`edit_map`），每条批注绑定章节修订ID、锚点JSON以及自身状态（`placed`、`touched`、`ambiguous`或`detached`），令每一次改稿与评审轨迹皆有据可查。

## 七种开箱即绘的出版级批注标记

锚点在新版Markdown上落定之后，只需一步即可化作书页上的专业审校记号。`layoutAnnotations()`将批注清单排版为纯矢量形状集合，既可调用`paintAnnotations()`绘上Canvas，也可经`annotationsSvg()`导出叠加SVG，还能借`annotationAt()`一键查出鼠标点中了哪条批注。

:ref{id="dev-annotation-marks"}直观呈现了七种批注的真实书页观感，:ref{id="dev-mark-kinds"}列明了各自核心字段。所有线宽与高度均按所标文字字号等比缩放，放诸任何字号皆匀称和谐：删除线精准穿过字符视觉中线，下划线紧贴基线下方（中文竖排自动落于字行右侧），全套默认配色在白纸与暗底上均达3:1以上清晰对比度。

更省心的是，`layoutAnnotations()`在每页内部自动化解碰撞：同行紧挨的两枚替换或插入胶囊会自动顺推错开，外页边（`noteSide: 'nearest'`、`'start'`或`'end'`）的批注旗标自动整齐纵列堆叠，绝不互相遮挡也绝不飞出页外。

在阿拉伯文RTL与中文竖排书页上，全部标记无需额外配置即自动顺应行文方向：旗标移至对应页边，胶囊随框架旋转。你还可通过`fontFamily`、`highlightOpacity`（默认0.35）、`paper`（适配深色纸底）与`pages`精细微调。记住仅在文档或批注变更时重算`layoutAnnotations()`，切勿放进逐帧重绘循环。

自绘Canvas时先画书页再叠批注；若以SVG盖在静态页图上，每条批注都带有`data-annotation`与`data-kind`属性标记的`<g>`分组元素，配合`annotationAt()`轻松响应悬停与点击。

:::callout{type="syntax" title="计算并在Canvas或SVG上绘制批注" placement="top"}
```js
import {
  layoutAnnotations,
  paintAnnotations,
  annotationsSvg,
} from 'postext/annotate';

const shapes = layoutAnnotations(doc, [
  { id: 'r1', kind: 'highlight', range },
  { id: 'r2', kind: 'replace',
    range: r2, text: 'send' },
  { id: 'r3', kind: 'note',
    range: r3, label: '1' },
]);
paintAnnotations(ctx, shapes, {
  pageIndex: 0,
  scale: 2,
});
const svg = annotationsSvg(
  shapes, doc.pages[0], { pageIndex: 0 },
);
```
:::

## 直接在成品书页上流畅键字改稿

:index{term="应用集成!页内直接编辑"}浏览与批注覆盖了阅读审校全流程，但许多现代编审平台还渴望跨出终极一步：让作者直接点在排好的书页栏心里打字改稿，亲眼看着字行、分栏、脚注与练习题随指尖丝滑流动，自始至终留在最终书页语境中。

Postext针对不同数据架构提供了三档渐进接入方式：

1. **开箱即用整套编辑器：**若你的系统直接存Markdown，调用`createPageEditor()`或`<PageEditor>`一步到位，自动统筹可编辑阅读器、Worker、撤销历史与局部先行排版。
2. **自控Markdown编辑环：**若需接入自有Worker或历史栈，为阅读器打开`editable: true`并配合`applyEdit()`自行闭环。
3. **自研文档模型或协同树：**面对富文本节点树或CRDT协同引擎，阅读器将每次输入封装为标准`edit`事件，供你翻译为内部原子操作。

### 专为打字而生的编辑排版模式（`editing: true`）

付印排版与实时打字对“空白”的诉求截然不同。付印时，Postext会吞掉行尾多余空格并滤除无意义的空段落；但打字瞬间，敲下空格或回车必须令光标真切前进，并撑开可见的新行留待输入。

在`PostextContent`中开启`editing: true`完美化解了这一矛盾而不破坏原有版式：保留行首与词间连续空格、允许行尾空格轻盈悬挂（`hangingSpaces`）而不扰乱两端对齐，并为新建空段与空白练习槽提供真实光标停靠点。待导出终版PDF或EPUB时，关闭`editing: true`即可干干净净回归印刷规约。

### 页内编辑器与8.3毫秒先行排版快通道

:index{term="先行排版（Layout Ahead）"}:index{term="批注标记（layoutAnnotations）"}`postext-viewer/editor`把整套链路拧成如丝般顺滑的写作体验（见:ref{id="dev-editing-loop"}）。每次按键或中文IME上屏，`applyEdit()`会立刻更新源码并在纯文本模式（`syntax: 'text'`）下安全转义冲突语法，`createHistory()`则将连续输入聚合成自然撤销步。

:::callout{type="syntax" title="一行调用挂载完整页内编辑器" placement="top"}
```js
import { createPageEditor }
  from 'postext-viewer/editor';

const ed = await createPageEditor(el, {
  markdown,
  config,
  fonts: { resolve: fontFileUrl },
});
ed.on('change', ({ markdown }) => {
  store.save(markdown);
});
ed.on('layout', ({ document }) => {
  updatePageCounter(document);
});
```
:::

为了让每个字赶在下一个60Hz刷新帧前落屏而不必干等Web Worker排完几十页，编辑器默认开启`ahead: true`本地预排（由`createLayoutAhead`驱动）：在主线程瞬时预排当前活跃段落，中位响应仅**8.3毫秒**（200次按键命中194次）；与此同时，Worker在后台完整重排整章并交由`setDocument()`零闪烁无缝替换。

### 工具栏联动与不卡帧的保存节奏

对接格式工具栏直截了当：`apply()`可执行任意标准`inputType`（加粗、斜体或插入链接），`undo()`与`redo()`掌控历史栈，在`onEdit`中调用`preventDefault()`还能轻松锁定已定稿或只读区块。外部同步更新使用`setMarkdown()`、`setConfig()`与`settled()`；牢记在`change`事件保存文本、仅在`layout`事件刷新周边DOM界面。React用户可从`postext-viewer/editor/react`单独引入`<PageEditor>`（纯阅读场景绝不白背Worker体积）；自研文档模型下，打开`editable: true`即可将每次按键、粘贴与IME合成作为纯净`edit`事件接入协同状态。

### 启用页内编辑前的四条实践守则

:index{term="文本锚点（textAnchor）"}:index{term="编辑排版模式（editing）"}:index{term="偏移映射（OffsetMap）"}向真实用户开放书页直编前，不妨先核对这四处关键习惯：

- **清晰区分编辑态与印刷态：**仅在作者打字期间开启`editing: true`以保留悬挂空格与空行；导出PDF、EPUB或定稿校样时务必关闭该标志。
- **守住打字帧预算：**在同步`change`事件中触发带防抖的草稿持久化，而把页码统计、字数面板等DOM更新统一推迟至`layout`事件。
- **跨章复用同一Worker：**通过`worker`选项传入共享的`createLayoutWorker()`实例，避免切换章节时重复传输字体，并在视图卸载时务必调用`destroy()`。
- **用真实长章实测手感：**在自家最厚重、图文最密集的真实章节上狂敲汉字、回车与退格，确认交互延迟稳稳压在60Hz单帧红线之下。

浏览器里的几何映射、抗修订锚点、专业批注与实时页内直编均已打通，这一套模块化的前端积木既可整体引入，也能按需拆装进你既有的协同编辑器或知识库界面；无论横排、阿拉伯文RTL还是中文竖排，同一套代码皆能一致运转。全书最后一章将把同一套引擎搬上服务器与CI/CD流水线，并逐一拆解生产环境的性能、内存、安全CSP与排障锦囊。
