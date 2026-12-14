import type { AgentFlowBundle } from "./types";

export const JA_AGENT_FLOW: AgentFlowBundle = {
  hero: {
    agentCta: "AIエージェントで始める",
    agentTab: "AIエージェントで使う",
    devTab: "開発者向け",
    agentPrompt: "Postext（postext.dev）を使って、この出版物をデザインして組版してください。",
    agentHint: "Claude Code、Antigravity、Codex などお好みのAIエージェントに貼り付けるだけ。コードは不要です。",
    devJump: "TypeScriptクイックスタートへ",
    copyPromptLabel: "最初のプロンプトをコピー",
    copiedPromptLabel: "プロンプトをコピーしました",
    tablistLabel: "Postextの始め方を選ぶ",
  },
  section: {
    eyebrow: "コード不要 · ゼロから始める",
    title: "お使いのAIエージェントを開いて、Postextを使うよう伝えるだけ",
    lead: "MarkdownやDTPソフト、Postextの内部構造を覚える必要はありません。Claude Code、Antigravity、Codex などお好みのエージェントを開き、書籍・レポート・雑誌・教材を普段の言葉で仕上げましょう。",
    agentsLabel: "Claude Code、Antigravity、Codex、Cursor、Gemini CLI などのエージェントに対応",
    pillars: [
      {
        id: "replicate",
        title: "手元の既存作品をそのまま再現",
        description: "PDF・Word・PowerPoint・InDesign・EPUB をフォルダにまとめ、Postextで忠実に再現するよう依頼できます。中身を保ったまま洗練されたデザインへ刷新することも可能です。",
      },
      {
        id: "create",
        title: "ゼロから新しい出版物を制作",
        description: "断片的なメモや下書き、構成案、あるいはアイデアだけでも大丈夫。エージェントが目次構成とページデザインを提案し、印刷品質の書籍やレポートに組み上げます。",
      },
      {
        id: "aesthetic",
        title: "専門用語なしでデザインの好みを共有",
        description: "好みの本のスクリーンショットやブランドカラー、「温かみのある文芸書」「端正なスイス風レポート」といった日常の言葉で指示できます。まず第1章で2案見比べて選べます。",
      },
      {
        id: "iterate",
        title: "ブラウザで確認しながら何度でも磨く",
        description: "出力された .postext ファイルをブラウザのSandboxで開き、3Dブック・PDF・HTML・EPUBをチェック。余白の調整や囲み追加、多言語翻訳を頼んでもレイアウトが崩れません。",
      },
    ],
    exampleEyebrow: "必要なのはこれだけ",
    exampleTitle: "自然な言葉でのやり取り",
    turns: [
      {
        step: "01 · 始める",
        text: "「Postext（postext.dev）を使って ./drafts のメモを親しみやすいA5ハンドブックにしてください。見やすい章扉とヒント枠も入れて。」",
      },
      {
        step: "02 · 見た目",
        text: "「reference.png のゆったりした余白を取り入れつつ、濃紺と砂色を使って。まず第1章で2つのデザイン案を見せて。」",
      },
      {
        step: "03 · 仕上げる",
        text: "「案Aがとても良い！章タイトルの上下に少し余白を足し、同じデザインの英語版も作ってPDFと .postext を書き出して。」",
      },
    ],
    ctaLabel: "非エンジニア向けエージェントガイドを読む",
    secondaryLabel: "Sandboxで実際の本を触ってみる",
  },
  install: {
    tablistLabel: "始め方を選ぶ",
    agentTab: "AIエージェントで始める（コード不要）",
    devTab: "TypeScriptで使う",
    agentEyebrow: "セットアップ不要",
    agentTitle: "エージェントを開いてPostextを頼むだけ",
    agentLead: "パッケージのインストールも構文の暗記もいりません。プロジェクトフォルダで Claude Code、Antigravity、Codex を開き、作りたい出版物を伝えてください。",
    agentBullets: [
      "既存のPDF・Word・PowerPoint・InDesignを再現、またはゼロから制作",
      "参考画像やロゴ、普段の言葉だけで好みのデザインを自由に指定",
      "完成した本をブラウザ上で3Dブック・PDF・HTML・EPUBとして即確認",
    ],
    promptFileTitle: "first-message.txt",
    promptText: `Postext（https://postext.dev）を使ってこの出版物をデザイン・組版してください。\n必要なら postext.dev/llms.txt を読むか公式のPostextスキルを導入し、\nデザインの方向性を確認できるよう第1章のプレビューページを書き出して、\n印刷用PDFとSandbox用の .postext ファイルの両方を出力してください。`,
    agentCta: "エージェントガイドを読む",
    sandboxCta: "Sandboxを試す",
  },
};
