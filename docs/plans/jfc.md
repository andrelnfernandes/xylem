# JFC: comparar o conteúdo de dois arquivos, lado a lado

Estado: implementado na branch `jfc` (2026-12-02), PR pendente.

## Objetivo

Ver **o que mudou entre duas versões de um arquivo**, lado a lado, dentro do
Xylem: um `.conf` antes e depois, duas versões de um script, o `.env` de duas
máquinas. Hoje o manual manda marcar os dois e rodar `diff %t` no eXecute, o
que depende de um programa externo (o Windows não tem) e mostra a saída crua.
É o JFC do ZTreeWin, item 1 da Parte 2 do [roadmap](roadmap.md).

## Metas

- `J` na janela de arquivos abre a comparação, em colunas: a versão velha à
  esquerda, a nova à direita, rolando juntas.
- Linhas tiradas em vermelho à esquerda, linhas novas em verde à direita; numa
  linha alterada, a parte que mudou destacada dentro dela.
- Ir de uma diferença à outra; ver quantas são.
- Dizer com clareza quando os arquivos são iguais.

## Fora do escopo

- Juntar, editar ou aplicar mudanças (merge). Só se olha.
- Comparar pastas: isso é o Compare (`C`), que já existe.
- Comparação de três vias.
- Diff de binários byte a byte. Um binário só diz se é igual e, se não for, em
  que byte começa a diferença.
- Gerar ou salvar um patch.

## O que seria um fracasso

- Travar a tela ou estourar a memória com um arquivo hostil (um par de arquivos
  feito para deixar o diff quadrático, linhas enormes, milhões de linhas).
- Dizer "iguais" sem ter lido os dois arquivos inteiros.
- Mostrar o texto de um jeito que esconda uma mudança: caracteres de controle,
  direção de texto (bidi) ou espaços no fim da linha que mudam e não aparecem.

## Qual arquivo entra (decisão do autor)

1. Com **exatamente dois arquivos marcados**, `J` compara os dois. O mais
   antigo (data de modificação) fica à esquerda.
2. Senão, com a **tela dividida** (F8), compara o arquivo atual com o de mesmo
   nome no diretório da outra janela. O atual fica à esquerda.
3. Senão, pede o outro arquivo num prompt com o caminho, já preenchido com o
   diretório atual; F2 abre o seletor (que hoje escolhe pasta: precisa aceitar
   arquivo aqui).

`J` também funciona na Branch e no Showall (são listas de arquivos). Na
comparação, `S` troca os lados e `Tab` muda o lado em foco.

## A tela

```
 a/nginx.conf  (12 KiB, 2026-11-30)        │ b/nginx.conf  (12 KiB, 2026-12-01)
  40  server {                             │  40  server {
  41      listen 80;                       │  41      listen 443 ssl;
  42      server_name exemplo.com;         │  42      server_name exemplo.com;
  43      root /var/www;                   │      ┄
                                           │  43      ssl_certificate /etc/...;
 ─────────────────────────────────────────────────────────────────────────────
 3 diferenças: −1 +2 ~1    } próxima  { anterior   Tab lado   S troca   Esc
```

- Cada lado com o número da linha do seu arquivo; onde um lado não tem a linha,
  um preenchimento.
- Cabeçalho com nome, tamanho e data de cada um; a codificação, quando não é
  UTF-8.
- Rolagem e busca (`F`, `B`) do visualizador; `}` e `{` vão à próxima e à
  anterior diferença, como os trechos de um patch; `W` quebra as linhas.
- Iguais: uma linha só, "Os arquivos são iguais (N linhas)". Iguais a menos de
  fim de linha (CRLF × LF) ou de espaços no fim: diz isso.

## Como (abordagem A, escolhida pelo autor)

Um **modo novo do visualizador** (`ViewMode` ou uma estrutura irmã do
`Viewer`, à escolha do plano). Cada lado é lido como o visualizador já lê um
arquivo: codificação detectada (`O` troca), arquivos compactados, entrada de
compactado, arquivo remoto, com os mesmos limites de tamanho e tempo. O diff é
calculado pelo crate **`similar`** (Rust puro, sem dependências), por linhas, e
dentro de cada par de linhas alteradas por palavras.

Abordagens descartadas:

- **B, uma tela própria** (como Duplicados ou Uso): refaria rolagem, busca,
  codificação e leitura de compactados; mais código para o mesmo resultado.
- **C, chamar o `diff` do sistema e arrumar em colunas:** é a dependência que o
  roadmap quer tirar, e o Windows não tem `diff`.

## Segurança e limites

Os dois arquivos são hostis.

- **Leitura:** cada lado segue o limite do visualizador (`viewer_max_size`); um
  arquivo maior é comparado só no começo lido, e a tela diz isso no cabeçalho e
  nunca diz "iguais". O texto em janelas (arquivo > 16 MiB lido conforme a tela
  anda) **não** vale aqui: o diff precisa das linhas todas.
- **Tempo:** o `similar` recebe um prazo (3 s). Passado o prazo ele
  devolve um diff correto mas menos enxuto (trechos maiores); a tela diz
  "comparação aproximada". O cálculo roda fora da tela (thread, como a segunda
  fase dos pacotes), com Esc para parar.
- **Tamanho:** no máximo 1.000.000 de linhas por lado; acima disso,
  compara o começo e diz.
- **Linhas longas:** a comparação por palavras dentro da linha só para linhas de
  até 10.000 caracteres; acima disso, a linha inteira é marcada como
  alterada.
- **O que não se vê:** caracteres de controle e de direção aparecem como o
  visualizador já mostra (`·`), espaço no fim de uma linha alterada fica visível,
  e uma linha que só mudou nisso é marcada como alterada.
- **Binários:** se um dos lados abre em hex, não há diff de linhas: a tela diz
  se são iguais e, se não, o primeiro byte diferente e os tamanhos. Lê em blocos,
  sem limite de tamanho, com Esc.
- **Medidas (Task 9, `cargo test --release compare_measure -- --ignored
  --nocapture`, Xeon Gold 6530):** só o diff de linhas, linhas de ~50 caracteres;
  "pico" é o quanto a memória residente subiu durante o diff (as linhas de
  entrada já estavam na memória).

  | Linhas por lado | Iguais | 1.000 linhas alteradas | 4 valores embaralhados (pior caso) |
  |---|---|---|---|
  | 100.000 | 3,5 ms, +4 MiB | 22 ms, +13 MiB | 0,78 s, +6 MiB, exato |
  | 1.000.000 | 28 ms, +44 MiB | 0,34 s, +169 MiB | 3,03 s, +74 MiB, aproximado |

  O prazo de 3 s se sustenta: o pior caso para em 3,03 s (em debug, 200.000
  linhas param em ~3,1 s) e o resultado aproximado é correto. 1.000.000 de
  linhas também: arquivos reais (iguais ou com mudanças esparsas) ficam bem
  abaixo de 1 s e de 200 MiB além das linhas. O prazo de 3 s limita a parte
  quadrática do diff; o trabalho linear sobre linhas muito longas (hash,
  prefixo e sufixo comuns, decodificação) soma-se a ele e não é contado.
  A memória do próprio diff cresce com o número de linhas (limitado por
  `MAX_LINES`; ~170 MiB no máximo nos formatos medidos), enquanto as linhas em
  si ocupam até `viewer_max_size` por lado, mais uma cópia transitória dos
  bytes enquanto o texto é dividido em linhas. Uma linha de 10 MiB nos dois
  lados compara em milissegundos, sem diff por palavras.

## Decisões minhas

- O crate `similar` é dependência nova (Rust puro, sem C; com as features
  `text` e `inline`, sem dependências próprias). Alternativa seria o `imara-diff`, mais rápido, mas sem prazo de
  tempo embutido nem diff por palavras.
- O lado esquerdo é o mais antigo, com dois marcados; o atual, nos outros casos.
- Prazo de 3 s, 1.000.000 de linhas, 10.000 caracteres: medidos na Task 9
  (seção "Medidas").
- Sem opção de ignorar espaços nesta primeira versão; a tela só avisa quando a
  diferença é só de espaços ou de fim de linha.
- Manual só em inglês durante o desenvolvimento (regra do projeto), com a
  tecla `J` em `commands-keys.md`, `comparison.md` (tirar o "until it is built
  in") e uma página `jfc.md` ou uma seção em `viewer.md`.

## Detalhes (decisões minhas, depois da revisão do desenho)

- **De onde vêm os lados:** qualquer arquivo que a janela de arquivos mostra e o
  visualizador abre: disco, máquina remota, entrada de compactado. Os dois
  marcados podem estar em diretórios diferentes (Branch, Showall). Cada lado é
  uma referência ao que o `V` abriria, não um caminho de disco.
- **O prompt da regra 3** aceita caminho local ou o formato que o Log já aceita;
  o F2 ganha um modo "arquivo" no seletor, só em disco e nas duas janelas.
- **Leitura:** pelo caminho que o visualizador já usa para compactados e
  remotos (lê inteiro até o limite), também para arquivos grandes em disco. Não
  usa o texto em janelas.
- **Cortes diferentes:** se um lado foi cortado, a comparação vai só até a
  última linha lida do lado cortado; o resto do outro lado não aparece como
  inserido. O cabeçalho diz até onde se comparou.
- **Texto e binário:** se qualquer lado abre em hex, vale a comparação de
  bytes. Cada lado tem a sua codificação detectada; `O` troca a do lado em foco
  e refaz o diff.
- **"Iguais a menos de espaços ou fim de linha":** uma segunda passada linear,
  só quando há diferença e as contagens de linhas batem; não entra no prazo do
  diff.
- **Enquanto calcula:** os dois textos aparecem sem alinhamento, com a nota
  "Comparando…". Esc para o cálculo e mostra o que já se sabe ("comparação
  interrompida"); Esc de novo fecha.
- **`W` e busca:** com quebra de linha, as colunas continuam alinhadas por linha
  (o lado mais curto ganha preenchimento). A busca olha os dois lados, a partir
  do lado em foco.
- **`similar`:** só as features `text` e `inline`, sem `unicode`, para não
  trazer dependências. O diff por palavras usa a divisão sem Unicode.

## O que fica para quem constrói

O nome do módulo, como o modo convive com o `Viewer` atual, a tecla de trocar os
lados, as cores exatas (seguir as do patch), e o texto das notas.

## Depois

O **Zlist** (salvar e recarregar o log da árvore) é o projeto seguinte, com
desenho próprio.
