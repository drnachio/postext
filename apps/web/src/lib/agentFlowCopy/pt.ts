import type { AgentFlowBundle } from "./types";

export const PT_AGENT_FLOW: AgentFlowBundle = {
  hero: {
    agentCta: "Comece com um agente de IA",
    agentTab: "Com um agente de IA",
    devTab: "Para desenvolvedores",
    agentPrompt: "Use o Postext (postext.dev) para criar o design e diagramar esta publicação.",
    agentHint: "Abra o Claude Code, Antigravity, Codex ou qualquer agente de IA e cole isso — sem programar.",
    devJump: "Ver início rápido em TypeScript",
    copyPromptLabel: "Copiar prompt inicial",
    copiedPromptLabel: "Prompt inicial copiado",
    tablistLabel: "Escolha como começar com o Postext",
  },
  section: {
    eyebrow: "Sem código · Do zero",
    title: "Abra seu agente de IA e peça para usar o Postext",
    lead: "Você não precisa saber Markdown, dominar softwares de diagramação nem entender como o Postext funciona por dentro. Abra o Claude Code, Antigravity, Codex ou o agente que preferir e conduza seu livro, relatório, revista ou curso em linguagem natural.",
    agentsLabel: "Funciona com Claude Code, Antigravity, Codex, Cursor, Gemini CLI e qualquer agente compatível",
    pillars: [
      {
        id: "replicate",
        title: "Replique trabalhos que você já tem",
        description: "Coloque seu PDF, Word, PowerPoint, InDesign ou EPUB em uma pasta e peça ao agente para reconstruí-lo fielmente no Postext — ou renovar o visual mantendo cada palavra.",
      },
      {
        id: "create",
        title: "Crie uma publicação nova do zero",
        description: "Traga notas soltas, rascunhos, transcrições ou só uma ideia. Seu agente propõe a estrutura, cria o projeto gráfico e diagrama livros, relatórios ou apostilas prontos para gráfica.",
      },
      {
        id: "aesthetic",
        title: "Passe referências estéticas sem jargão",
        description: "Compartilhe capturas de livros que você admira, as cores da sua marca ou o clima desejado (“romance acolhedor”, “relatório suíço limpo”). Compare duas opções no capítulo 1 antes de seguir.",
      },
      {
        id: "iterate",
        title: "Revise e itere sem esforço",
        description: "Abra o arquivo .postext no Sandbox do navegador para conferir páginas em 3D, PDF, HTML e EPUB. Peça margens maiores, novos destaques ou traduções inteiras sem nunca quebrar o layout.",
      },
    ],
    exampleEyebrow: "Só isso basta",
    exampleTitle: "Uma conversa em linguagem natural",
    turns: [
      {
        step: "01 · Comece",
        text: "“Use o Postext (postext.dev) para transformar minhas notas em ./rascunhos em um manual A5 acolhedor, com aberturas de capítulo claras e caixas de dicas.”",
      },
      {
        step: "02 · Estética",
        text: "“Traga as margens generosas de referencia.png com nosso azul-marinho e areia quente. Mostre primeiro duas opções visuais para o capítulo 1.”",
      },
      {
        step: "03 · Itere",
        text: "“Amei a opção A! Dê um pouco mais de respiro aos títulos, adicione uma edição em inglês com o mesmo design e exporte PDF e .postext.”",
      },
    ],
    ctaLabel: "Ler o guia não técnico para agentes",
    secondaryLabel: "Testar um livro ao vivo no Sandbox",
  },
  install: {
    tablistLabel: "Escolha seu ponto de partida",
    agentTab: "Com um agente de IA (sem código)",
    devTab: "Com TypeScript",
    agentEyebrow: "Zero instalação",
    agentTitle: "Abra seu agente e peça o Postext",
    agentLead: "Sem pacotes para instalar nem sintaxe para decorar. Abra o Claude Code, Antigravity ou Codex na pasta do projeto e descreva a publicação que deseja.",
    agentBullets: [
      "Replique um PDF, Word, PowerPoint ou InDesign existente — ou comece do zero",
      "Compartilhe capturas, logotipos ou palavras do dia a dia para guiar a estética",
      "Confira o livro pronto em 3D, PDF, HTML e EPUB direto no seu navegador",
    ],
    promptFileTitle: "primeira-mensagem.txt",
    promptText: `Use o Postext (https://postext.dev) para criar o design e diagramar esta publicação.\nLeia postext.dev/llms.txt (ou instale a skill oficial do Postext se ajudar),\ngere páginas de amostra do capítulo 1 para alinharmos a estética\ne exporte um PDF pronto para gráfica e um arquivo .postext para o Sandbox.`,
    agentCta: "Ler o guia para agentes",
    sandboxCta: "Testar o Sandbox",
  },
};
