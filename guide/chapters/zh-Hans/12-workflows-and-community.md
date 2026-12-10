# 专业工作流、自动化与开源社区 {#tools lead="Sandbox仅仅是一扇优雅的入口。环绕Postext内核，还生长着开放的打包格式、疾速命令行工具、Word与InDesign双向桥梁、AI智能体协同协议，以及MIT协议下开放共创的全球社区。" summary=".postext开放格式、CLI与监听模式、Word/InDesign互通、WebMCP、postext-port与开源路线"}

:index{term="WebMCP协议"}当一家出版社或技术文档团队把Postext真正投入日常生产，它必须顺畅融入既有工程脉络：Git版本控制、习惯用Word交稿的签约作者、偏好在InDesign里做终版微调的资深美编、每次代码提交便自动出PDF的持续集成流水线，以及能帮团队批量迁移历史书目而不破版规的AI智能体。

## 一整本书，装进一个开放文件：`.postext`

维系整套生态互联互通的枢纽，是开放透明的**`.postext`归档包**:index{term=".postext文件格式"}，其内部结构与四大下游通路详见:ref{id="bundle-ecosystem"}。撕开后缀，它其实是一个结构清晰的标准ZIP压缩包，井井有条地安放着四类资产：

- **`preset.json`：**核心清单文件，统筹书籍元数据、公共基础配置、多语种覆盖层、结构化表格以及按序排列的章节、资源与字体索引。
- **`chapters/<语言>/*.md`：**按语种分目录存放的纯文本Markdown章节，天生适配`git diff`逐行审阅与多人并行改稿。
- **`resources/`：**全书SVG矢量示意图、摄影配图、视频封帧与印厂矢量PDF母版。
- **`fonts/`与`cover.md`：**内嵌的字族文件（`.woff2`、`.ttf`或`.otf`），以及驱动印刷封面与Folio 3D书脊封底的纯文本封面文案。

同一份`.postext`包，双击即可拖进网页Sandbox精修，丢进终端即可一键出印厂PDF，也能在代码里经`openBundle()`程序化加载，邮件或网盘传给同事绝不会出现丢图漏字的窘境。

## 疾速命令行（`postext`）与实时监听模式

:index{term="命令行工具（postext）"}偏爱在VS Code、Neovim、Cursor或Antigravity里码字，或需要把出书编进CI脚本？Postext提供了**跨平台独立可执行程序**`postext`（亦可通过`npx postext-cli`免装运行）。它彻底摆脱浏览器依赖，内置完整排版引擎与Skia光栅器，数秒内直出高清页图、PDF/X、EPUB 3、HTML、DOCX与IDML。

:index{term="监听编译（--watch）"}:ref{id="cli-commands"}汇总了高频核心指令。其中最令作者爱不释手的是**`--watch`监听模式**：引擎与字体常驻内存，每次按下保存键或更新`preset.json`，不到一秒便完成增量重排，只输出你盯看的几页JPEG样图并同步打印全部`check`告警，免去切窗烦恼，思路丝滑不断。

:::callout{type="syntax" title="终端里的三步极速工作流"}
```bash
# 1. Audit the whole book
postext check my-book/ --locale zh-Hans

# 2. Live watch pages 6 to 9
postext build my-book/ --pages 6-9 \
  --images /tmp/p --watch

# 3. Export press PDF/X and EPUB 3
postext pdf my-book/ --pdfx -o press.pdf
postext epub my-book/ --reflow -o bk.epub
```
:::

## 与Word（`.docx`）和InDesign（`.idml`）双向互通

没有任何出版机构能在一夜之间彻底告别旧工具。为此，Postext架起了与出版业两大主流格式的双向高速桥：

- :index{term="Word（.docx）"}**Microsoft Word（`.docx`）：**直接导入作者发来的Word初稿，完整保留标题层级、强调、脚注、列表、插图与表格语义。反过来，`postext docx`导出样式严谨干净的Word文档，方便文字编辑开启修订模式润色批注后再无缝回流。
- :index{term="InDesign（.idml）"}**Adobe InDesign（`.idml`）：**`postext idml`将全书主页、网格、段落与字符样式、串联文本框、图片与字体原汁原味导出为IDML——既可选`--lines keep`死守Postext断行位置，也可选`--lines reflow`交由InDesign重排。逆向迁移时，`postext import-idml`深入剖析既有InDesign打包文件，列出完整样式、文字流、专色与资源清单，助你干净迁入Postext而不带入凌乱手工文本框。

双向互通让你不必在两个世界间做非此即彼的抉择：团队尽可在Markdown或Word里舒心写作，由Postext高效自动排版，唯有客户提出极个别手工特效时再导出`.idml`交给工作室精修。

## 面向AI智能体时代：WebMCP与`postext-port`技能

:index{term="postext-port技能"}Postext从架构诞生之初，便为与AI智能体并肩协作铺好了两条清晰轨道：

1. **Sandbox内的WebMCP协议：**在支持WebMCP的浏览器中打开Sandbox，编辑器自动向AI助手暴露结构化工具接口——智能体可读取章节、逐条化解**检查**面板告警、微调设计参数或核验模板拼版页，且每次操作均纳入撤销栈并在敏感改动前请求人工确认。
2. **开源迁移技能`postext-port`：**一套面向出版迁移的完整指南、像素度量脚本与自动化巡检工具集（`lint_project.py`、`composed_check.py`、`port_audit.py`），手把手教会智能体把既有PDF、Word或InDesign书目干净重构为Postext工程，逐页比对渲染成图并严防正文混入配置。:ref{id="skill-tutorial"}直观记录了智能体迁移真实图书的全过程。

## 项目路线图、价值观与MIT开源承诺

Postext沿四大里程碑稳步前行，进展一览详见:ref{id="development-phases"}。排版内核、扩展Markdown、五大文字体系、模板拼版页、漫画、乐谱、互动练习、PDF/X印前与Folio 3D均已投入实战生产；接下来将陆续落地的居中图两侧绕排、同步边栏旁注与多人实时协作，全部在**github.com/drnachio/postext**公开探讨与演进。

整个项目恪守三条清晰信条：**忠于排印技艺本身**而非贪图捷径，**格式与代码长久可读**以确保今天排出的书二十年后依然顺畅打开，以及**彻底遵循MIT开源协议**，任由个人作者、商业出版社与教育平台自由商用、改造与二次集成。欢迎随时提交棘手排版案例、分享原创书籍预设或完善本指南。

## 十分钟上手：开启你第一本Postext图书的五步清单

想把读到的知识立刻变成掌中实书？按这五步走，十分钟内即可收获第一对出版级跨页：

1. **打开postext.dev进入Sandbox：**新建空白项目，或直接在本指南上大胆改字试手（随时一键还原原版）。
2. **选定起步设计基调：**从**小说**、**手册**或**杂志**预设出发，先敲定开本、分栏数与两三种品牌色这三根支柱。
3. **写下或导入第一章：**用扩展Markdown起草几节内容（或直接拖入一份`.docx`），配上层级标题、一处`:ref`插图引用与一枚`:::callout`卡片。
4. **在Canvas与Folio 3D里逐页巡检：**切换双页跨页视图权衡整体轻重，盯着**检查**面板把告警清零，顺手核验对比度与图片精度。
5. **导出成品并归档`.postext`：**一键下载印刷级PDF、EPUB 3电子书，以及满载字体资源的开放`.postext`包纳入Git仓库。

## 社区最珍视的三类贡献者

Postext的日臻完善离不开多元角色携手共创，贡献绝非程序员的专利：

- **字体排印师与书籍设计师：**分享各国本土排印规约、实书测试样张、系列丛书预设，助力打磨跨页平衡与表格美学。
- **出版编辑与一线教师：**反馈教材、漫画、乐谱与SCORM课堂中的真实痛点，或参与界面与文档的多语种润色。
- **工程开发者：**认领`good first issue`，强化Word与InDesign转换器、补充视觉回归测试，或打造面向各类内容平台的插件集成。

排印之美尽在毫厘之间：一个特殊标点、一种全新文字或一套严苛丛书体例，往往就能促成惠及千百本图书的底层精进。哪怕只是在社区提交一小段复现边界缺陷的Markdown样本，也能让全网视觉回归测试网越织越密。

:::callout{type="concept" title="为跨越数十年而生的开放格式"}
Postext图书的本质是人类可读的纯文本、开放JSON与标准图像打包而成的无加密ZIP。无论二十年后软件格局如何变迁，你的书稿永远牢牢掌握在自己手中，随时可打开、可检索、可纳入Git并重新排印。
:::

## 官方学习与进阶资源

:index{term="Git协作出版"}:index{term="视觉回归测试"}:index{term="丛书母版设计（--design）"}:index{term="CI/CD出版流水线"}:index{term="Python与Rust绑定"}:index{term="开源社区贡献"}:index{term="预设示例库"}- **完整文档：**访问**postext.dev/zh-Hans/docs**查阅配置参考、模板拼版与中日阿排印指南。
- **源码与绑定：**在**github.com/drnachio/postext**获取MIT源码、CLI及Python/Rust绑定。
- **示例与迁移：**Sandbox内置多语种样书，`postext import-idml`与`postext-port`附带完整迁移范例。

至此你已配齐多渠道出书的全部兵器；若想将活书页、批注与直编嵌入自有应用或服务端，第五篇将详解`postext-viewer`、UTF-16几何查询与生产部署。
