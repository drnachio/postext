import type { AgentFlowBundle } from "./types";

export const ZH_AGENT_FLOW: AgentFlowBundle = {
  hero: {
    agentCta: "用 AI 智能体开始",
    agentTab: "使用 AI 智能体",
    devTab: "开发者入口",
    agentPrompt: "请使用 Postext（postext.dev）设计和排版这份出版物。",
    agentHint: "打开 Claude Code、Antigravity、Codex 或任意 AI 智能体，贴入这句话即可——无需写代码。",
    devJump: "查看 TypeScript 快速开始",
    copyPromptLabel: "复制起步提示词",
    copiedPromptLabel: "已复制起步提示词",
    tablistLabel: "选择开始使用 Postext 的方式",
  },
  section: {
    eyebrow: "零代码 · 从零开始",
    title: "打开你的 AI 智能体，直接让它使用 Postext",
    lead: "不必懂 Markdown、不必学专业排版软件，也不必了解 Postext 底层原理。打开 Claude Code、Antigravity、Codex 或任意你喜欢的智能体，用日常语言指挥它排版书籍、报告、杂志或课程即可。",
    agentsLabel: "支持 Claude Code、Antigravity、Codex、Cursor、Gemini CLI 及所有兼容智能体",
    pillars: [
      {
        id: "replicate",
        title: "复刻你已有的作品",
        description: "把 PDF、Word、PowerPoint、InDesign 或 EPUB 放进文件夹，让智能体在 Postext 中高保真还原版式——或者保留全部文字并焕新视觉风格。",
      },
      {
        id: "create",
        title: "从零创作全新出版物",
        description: "只需提供零散笔记、草稿、访谈记录或一个想法。智能体会提出结构方案、设计视觉系统，并排出印刷级书籍、报告或练习册。",
      },
      {
        id: "aesthetic",
        title: "用大白话传达审美需求",
        description: "分享喜欢的书页截图、品牌色，或直接描述气质（「温润小说感」「清爽瑞士风年报」）。先看第一章两套视觉方案对比再定稿。",
      },
      {
        id: "iterate",
        title: "可视化审阅，轻松迭代",
        description: "把 .postext 文件拖进浏览器沙盒，即可查看 3D 书册、PDF、HTML 和 EPUB。随时提出放宽边距、增设要点框或整本翻译，版面绝不散架。",
      },
    ],
    exampleEyebrow: "就是这么简单",
    exampleTitle: "几句自然对话就能完成",
    turns: [
      {
        step: "01 · 开始",
        text: "「请用 Postext（postext.dev）把 ./drafts 里的笔记做成一本亲切的 A5 入职手册，配上醒目的章节开篇和提示框。」",
      },
      {
        step: "02 · 审美",
        text: "「参考 reference.png 舒展的留白，搭配我们的深蓝与暖沙配色。先给我看第一章的两套视觉方案。」",
      },
      {
        step: "03 · 迭代",
        text: "「就选方案 A！章节标题上下再留多一点呼吸感，新增一份同样设计的英文版，同时导出 PDF 和 .postext。」",
      },
    ],
    ctaLabel: "阅读零基础智能体使用指南",
    secondaryLabel: "在沙盒中体验实时样书",
  },
  install: {
    tablistLabel: "选择你的起步方式",
    agentTab: "使用 AI 智能体（零代码）",
    devTab: "使用 TypeScript",
    agentEyebrow: "零配置起步",
    agentTitle: "打开智能体，直接调用 Postext",
    agentLead: "无需安装依赖包，无需记忆语法。在项目文件夹中打开 Claude Code、Antigravity 或 Codex，说出你想出版的作品即可。",
    agentBullets: [
      "复刻已有 PDF、Word、PowerPoint 或 InDesign——或者从零创作",
      "用参考图、品牌标志或日常语言轻松表达视觉审美",
      "在浏览器里直接检阅 3D 成品书、PDF、HTML 与 EPUB",
    ],
    promptFileTitle: "first-message.txt",
    promptText: `请使用 Postext（https://postext.dev）设计和排版这份出版物。\n如需参考，请读取 postext.dev/llms.txt 或安装官方 Postext 技能，\n先渲染第一章的预览页供我们确认审美方向，\n并导出印刷级 PDF 和可在沙盒中打开的 .postext 文件。`,
    agentCta: "阅读智能体指南",
    sandboxCta: "体验沙盒",
  },
};
