# Nova home do site

Desenho aprovado pelo autor em 2026-12-03, na branch `site-polish` (depois do PR #160). Continua o
[site.md](site.md): o manual segue no mdBook; só a página de entrada muda.

## Por quê

A home de hoje é uma página do mdBook: quem chega para conhecer o Xylem vê primeiro o
índice do manual (mais de 50 itens no menu lateral), nove cards só de texto e um GIF que
abre num terminal vazio. As gravações mostram a v0.7.0 e a barra antiga (F9). Os vídeos de
"In action" abrem todos no mesmo quadro inicial e só mostram o recurso depois de alguns
segundos. Instalar exige ir a outra página.

Comparamos com Yazi, Zellij e Atuin. O autor gostou do Zellij: topo com instalação de um
lado e demo do outro, depois faixas alternadas, cada recurso com sua tela, num visual de
terminal. A home nova segue essa estrutura, com identidade própria.

## Objetivos

- Quem chega entende em segundos o que é o Xylem, vê o programa funcionando e copia o
  comando de instalação sem sair da página.
- Cada recurso forte aparece com a sua própria tela ou vídeo, na versão atual.
- Visual que remete às ferramentas clássicas de terminal, sem copiar o Zellij.

## Fora do escopo

- Trocar o gerador do manual (fica no mdBook) ou reescrever o texto do manual.
- Traduzir a home para es, fr, de e zh (continuam recebendo a home em inglês, como hoje).
- Comparações com outros programas na home (regra do PR #160: só na página de comparação).

## Anti-objetivos (seria fracasso mesmo funcionando)

- Parecer uma cópia do Zellij (mesma paleta de papel, mesmas setas na navegação).
- Carregar fontes, scripts ou qualquer coisa de terceiros (CDN, Google Fonts, analytics):
  o site é estático e não chama ninguém.
- Home que não funciona sem JavaScript: sem JS, as abas da demo viram uma lista de
  vídeos/imagens e o botão Copiar some, mas tudo continua legível e com links.
- Quebrar endereços antigos (`/in-action.html`, `/pt/in-action.html`, links do README).

## Abordagens consideradas

- **A. Home própria, fora do mdBook (escolhida).** Uma página HTML por língua, montada por
  script no `build.sh`, que substitui o `index.html` gerado pelo mdBook. Liberdade total de
  layout. Custo: um template fora do mdBook e textos por língua num lugar novo.
- **B. Continuar no mdBook**, escondendo o menu lateral só na home e pondo telas nos cards.
  Mais barato, mas o mdBook continua mandando no topo e na largura; não dá o lado a lado.
- **C. Trocar o gerador (Zola, Astro…).** Descartada: dependência nova para o que A resolve
  com uma página.

## Visual (decidido pelo autor, com modelos no navegador)

- **Estrutura "A, terminal":** cada seção numa moldura com título no canto superior
  esquerdo, como as janelas "Tree" e "Files" do Xylem (borda fina, título interrompendo a
  borda). Títulos em fonte monoespaçada; texto corrido em sans-serif.
- **Paleta "azul clássico"** (o fundo azul dos gerenciadores de arquivos de DOS):
  - fundo `#13235c`, painel das molduras `#182b6e`, faixas de código `#0f1c4a`
  - texto `#d9e2ff`, títulos `#ffffff`, títulos das molduras e números `#5fd7d7` (ciano)
  - molduras `#5f7fd9`, linhas finas `#2e4396`
  - destaque `#f5c542` (amarelo), com texto `#13235c` sobre ele (botão Copiar, aba ativa,
    "uma árvore" no título)
  - os valores são ponto de partida; o construtor pode ajustar para contraste AA.
- **Manual (decidido):** continua claro. Ganha a barra do topo no azul clássico com o logo
  em amarelo, títulos monoespaçados em azul `#13235c`, cabeçalho das tabelas em azul, item
  ativo do menu com marca amarela. O tema escuro do mdBook (pincel) continua disponível.
  Só CSS/JS do tema; o Markdown do manual não muda (o F1 e a man page o leem).

## Conteúdo da home (proposta do assistente, sem objeção do autor)

```
├ xylem              Manual  Screenshots  GitHub   [língua ▾]
┌ xylem ─────────────────┐ ┌ demo ──────────────────────────┐
│ O disco inteiro,       │ │   vídeo curto da aba ativa     │
│ uma árvore             │ │ Branch · Remoto · Viewer · SQL │
│ texto de 2 linhas      │ └────────────────────────────────┘
│ $ cargo install xylem-fm [Copiar]
│ Linux · macOS · Windows (experimental) · .deb · .rpm
└────────────────────────┘
5 faixas, alternando texto | tela e tela | texto:
  branch · remoto · visualizador · tabelas e SQL · terminal
┌ mais ──────────────────────────────────────────────────┐
│ espaço e duplicados · lê arquivos como hostis · Git ·   │
│ temas, teclas e línguas   (linhas curtas, com links)    │
└────────────────────────────────────────────────────────┘
instalação de novo (cargo, .deb, .rpm, binário estático) · rodapé
```

- **Topo:** título, duas linhas do que é, o comando `cargo install xylem-fm` com botão
  Copiar, as plataformas, e o link para a instalação completa (`start.md`).
- **Demo com abas:** Branch, Remoto, Visualizador e SQL; cada aba mostra um vídeo curto.
  Sem JS, as quatro aparecem em sequência.
- **Cinco faixas**, cada uma com título, três pontos numerados (01–03) e a tela/vídeo do
  recurso, alternando os lados; link "Como fazer" para o tópico do manual:
  1. listas de várias pastas (Branch, Showall, marcar e agir sobre todos)
  2. outras máquinas (SSH, `docker exec`, `E` e `X` lá, rclone)
  3. visualizador (formatos, nada é executado)
  4. tabelas e SQL (arquivos de dados como tabela; filtro SQL na lista de arquivos)
  5. terminal embutido (a árvore segue o `cd`, Alt+O digita os marcados)
- **Quadro "mais":** os recursos restantes dos nove cards de hoje, em linhas curtas.
- **Instalação no fim:** os quatro caminhos, cada um com uma linha e link.
- **Navegação:** Manual, Screenshots, GitHub e o seletor de língua (mesmo comportamento do
  `languages.js` de hoje: mesma página na outra língua).

## Páginas do site

- **In action sai do menu e vira redirecionamento para a home** (`/in-action.html` e
  `/LANG/in-action.html`); os vídeos dela vão para as faixas.
- **Screenshots, Coming next e About** continuam no mdBook, com o visual do manual.
- **Screenshots ganha a seção "Vídeos"** (decisão do autor) com os vídeos de In action
  que não cabem nas faixas: Batch, menus no Ctrl/Alt, Duplicates e Markdown, regravados
  na v0.10.0 e com capa, como os da home.
- No menu lateral do mdBook, "Home" continua no topo e leva à home nova.

## Gravações

- Regravar na v0.10.0 com `docs/screenshots/tools/run.sh` os vídeos usados na home (e, de
  quebra, os que mostram a barra antiga). Os do README são os mesmos arquivos: o README
  melhora junto.
- Cada vídeo da home precisa de uma **capa** que mostre o recurso (não o quadro inicial):
  ou o próprio vídeo começa já no recurso, ou o script gera um PNG de capa a partir de um
  quadro escolhido. Decisão do construtor.
- **Tema e fonte (decidido pelo autor, 2026-12-03):** tema `dark`, fonte JetBrains Mono
  Nerd Font Mono e ícones Nerd Fonts ligados (`icons = "nerd-fonts"`), com os ícones
  desenhados em duas células, como o Ghostty mostra. Comparações em
  `~/.cache/xt-dev/nerd-test/` (fora do Git). A galeria de temas também ganha os ícones.
- **O gerador de telas precisou de correções para a v0.10.0** (feitas, sem commit): o Xylem
  roda como o usuário dentro do namespace (sem o selo ROOT), `check_updates = false` nas
  configurações de teste (a pergunta de atualização engolia a primeira tecla), resposta à
  consulta de teclado (sem a espera de 2 s) e as variáveis `SHOT_FONT`, `SHOT_FONT_BOLD` e
  `SHOT_ICONS`. A fonte não é do sistema: o `run.sh` precisa dizer onde obtê-la.
- Peso: hoje os GIFs têm 150–950 KB. A home carrega só a capa e o vídeo da aba ativa;
  os das faixas com `loading="lazy"`.

## Decisões do assistente (depois da revisão do desenho; o autor pode corrigir)

- **GIF, não vídeo de verdade.** Os "vídeos" continuam GIFs feitos pelo `shot.py`: sem
  ffmpeg nem tipo de arquivo novo, e o README continua mostrando as mesmas animações. A
  capa é um PNG de um quadro escolhido, gerado junto com o GIF. Na página, a capa aparece
  primeiro e o JS troca pelo GIF quando a aba fica ativa ou a faixa entra na tela. Sem JS,
  a capa é um link para o GIF.
- **Gravações novas são permitidas:** cenas novas no `run.sh`, como `demo-branch` e
  `demo-remote`, além de regravar as que já existem. A faixa "outras máquinas" mostra só
  SSH (o `fake_ssh.py` já existe). Docker e rclone ficam no texto, sem gravação: não se
  criam fakes novos.
- **Manual no mesmo PR da home, em commits separados.** A barra azul vale só para o tema
  claro. Os temas escuros do mdBook (navy, coal, ayu) ficam como estão.
- **Seletor de língua da home:** é próprio e feito de links simples, que funcionam sem JS.
  Cada um leva à home na outra língua.
- **Busca:** a home não tem busca. A busca do mdBook continua em todas as páginas do
  manual, a um clique ("Manual").
- **Branch:** o PR #160 fica como está, pronto para merge. A home nova vai numa branch
  própria (`site-home`), criada a partir de `site-polish`.

## Restrições

- Arquivos externos tratados como hostis vale aqui para o build: o script da home lê só
  arquivos do repositório; nenhum HTML vindo de fora.
- Temporários só em `~/.cache/xt-dev/`.
- Publicação continua pelo `.github/workflows/pages.yml` (que já roda `site/build.sh`);
  se a home ganhar arquivos em pasta nova, incluir a pasta nos `paths` do workflow.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` e `cargo test` passam
  antes do PR, mesmo sendo mudança de site.
- Conferir os links e âncoras do site montado (como no PR #160).

## Deixado para o construtor

- Formato dos textos por língua (um template HTML único + um arquivo de textos por língua
  é o sugerido, para o layout não se repetir) e onde ficam (`site/home/` sugerido).
- Como a home entra no build: gerar depois do `mdbook build` e sobrescrever o `index.html`
  de cada livro, ou outro caminho equivalente. O `index.md` do mdBook pode continuar
  existindo para o menu e a busca.
- Tamanhos, espaçamentos e comportamento em tela estreita (no celular as molduras empilham).
- O mecanismo das capas dos vídeos.
- Ajustes finos de cor para contraste.

## Onde paramos (2026-12-04)

- Implementado na branch `site-home` (a partir de `site-polish`), seguindo
  [site-home-plan.md](site-home-plan.md): telas regravadas com ícones, home nova em
  `site/home/`, In action redirecionando para a home, vídeos em Telas, barra azul no
  manual (tema claro) e conferência de links no build.
- Falta: revisão final da branch, push e PR (base `site-polish` enquanto o #160 não
  entrar; depois `main`).
