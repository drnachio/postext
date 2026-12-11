---
title: "Veleta"
---

# Veleta

Veleta é um programa pequeno que lê os sensores de uma estação meteorológica feita em casa e grava uma linha por minuto em um arquivo CSV. Roda em qualquer computador de placa única com barramento I²C e precisa de cerca de 40 MB de memória. Nós o escrevemos para a estação no telhado da nossa escola, que ele registra desde março de 2024; nesse tempo, perdeu onze horas de dados, todas em uma mesma queda de energia.

O [guia de montagem][guia] explica a fiação e a caixa. As versões e o rastreador de problemas ficam em <https://veleta.example.org>, e as dúvidas que não forem erros podem ir para <estacao@veleta.example.org>.

[guia]: https://veleta.example.org/montagem "Fiação e caixa"

## O que ele registra

Cada linha do arquivo traz a hora e as colunas da tabela. Uma leitura que o sensor não respondeu fica vazia e nunca é gravada como zero; assim, um buraco em um gráfico é um buraco nos dados.

| Coluna | Grandeza | Unidade | Lida a cada |
|---|---|:-:|--:|
| `time` | Hora da leitura, UTC | ISO 8601 | 60 s |
| `temp` | Temperatura do ar no abrigo | °C | 60 s |
| `rh` | Umidade relativa | % | 60 s |
| `pres` | Pressão no nível da estação | hPa | 60 s |
| `wind` | Velocidade média do vento no minuto | m/s | 3 s |
| `rain` | Chuva desde a meia-noite local | mm | a cada báscula |

`veleta plot` desenha qualquer coluna do arquivo de um dia. A @fig:day é a coluna `temp` de 14 de março de 2025, um dia claro depois de uma noite fria: a mínima veio logo depois do nascer do sol, e a máxima, no meio da tarde.

![Gráfico de linha da temperatura do ar em 24 horas, um ponto a cada dez minutos: a leitura mais baixa é 6,1 °C às 06:40 e a mais alta 17,8 °C às 15:20](day-log.svg "Temperatura do ar no telhado da escola, 14 de março de 2025, da coluna temp") {#fig:day}

## Primeiros passos

```sh
veleta init --site "telhado da escola" --lat 41.65 --lon -0.88
veleta run --every 60 --out data/   # um arquivo CSV por dia
```

`veleta init` grava `veleta.toml` com os sensores que encontra no barramento. Edite esse arquivo para renomear uma coluna ou desligar um sensor; `veleta run` volta a lê-lo no minuto seguinte.

## Energia

A estação funciona com uma bateria de 20 Ah carregada por um painel de 30 W. A @tbl:power mostra quanto custa cada parte do dia: sem sol, a bateria dura pouco mais de quatro dias.

| Modo | Corrente | Horas por dia | Carga por dia |
|---|--:|--:|--:|
| Registro | 180 mA | 23,6 | 4.248 mAh |
| Envio por 4G | 650 mA | 0,4 | 260 mAh |
| **Total** | | **24,0** | **4.508 mAh** |

Table: Consumo da estação em 5 V, medido durante uma semana de fevereiro {#tbl:power}

## Calibração

Todo sensor deriva com o tempo, e por isso o Veleta guarda uma correção por coluna em `veleta.toml` e a soma a cada leitura antes de gravá-la; as leituras brutas vão também para `data/raw/`, de modo que uma correção errada pode ser desfeita depois. Comparamos o termômetro com um de referência todo mês de outubro: no ano passado, a correção foi de +0,3 °C, e o sensor de umidade precisou de −2 %.

## Licença

Veleta é software livre sob a licença MIT. *Pull requests* são bem-vindos; para qualquer coisa maior que uma correção, abra antes uma *issue* para combinarmos a abordagem.

---

*Composto em Source Serif 4, Source Sans 3 e Source Code Pro (SIL OFL). Texto: Receitas do Postext, CC BY 4.0.*
