# Nova home do site — plano de implementação

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a entrada do site deixa de ser uma página do mdBook e vira uma home própria, em molduras no azul clássico, com instalação, demo em abas e cinco faixas de recursos; o manual ganha a barra azul; as telas são regravadas na v0.10.0 com ícones Nerd Fonts.

**Architecture:** `site/home.py` monta a home de cada língua a partir de um template (`site/home/template.html`) e de um arquivo de textos por língua (`site/home/text/LANG.toml`), e o `build.sh` a grava por cima do `index.html` que o mdBook gerou. O CSS e o JS da home ficam em `site/home/`, copiados para `/assets/home/`. O gerador de telas (`docs/screenshots/tools/`) ganha a fonte Nerd Font, os ícones e as capas dos vídeos.

**Tech Stack:** Python 3.11+ só com a biblioteca padrão (`tomllib`, `html`, `unittest`); mdBook 0.5.4; HTML/CSS/JS sem dependências; pyte + Pillow para as telas.

**Spec:** [site-home.md](site-home.md)

**Estado:** concluído em 2026-12-04 (Tasks 1–8), na branch `site-home`.

## Global Constraints

- Branch `site-home`, criada de `site-polish` (PR #160 aberto). As mudanças ainda sem commit em `docs/screenshots/tools/` e `docs/plans/site-home.md` vão para ela.
- Antes de cada commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (com `XDG_CACHE_HOME=$HOME/.cache`, por causa do Ghostty). E, a partir da Task 3: `python3 -I -m unittest discover -s site/tests`.
- Temporários só em `~/.cache/xt-dev/`, nunca em `/tmp`. Os testes em Python criam suas pastas com `tempfile.TemporaryDirectory(dir=Path.home() / ".cache" / "xt-dev")`.
- Commits com o e-mail `16240275+andrelnfernandes@users.noreply.github.com`, **sem** `Co-Authored-By`. Push e PR só com autorização do autor; o PR sem "Generated with Claude Code".
- Texto do repositório (HTML, CSS, comentários, textos en) em inglês; textos pt em português; `docs/plans` em português.
- Nada de terceiros na página: nenhuma fonte, script, CSS ou imagem de outro domínio; nenhum analytics.
- Sem JS a home funciona: abas viram uma lista de capas que são links para os GIFs; o botão Copiar some (atributo `hidden`, que o JS tira).
- Endereços que continuam valendo: `/index.html`, `/LANG/index.html`, `/in-action.html` e `/LANG/in-action.html` (redirecionam para a home), as imagens `docs/screenshots/*.png|gif` usadas pelo README (mesmos nomes).
- Paleta (pontos de partida, ajustáveis só para contraste AA): fundo `#13235c`, painel `#182b6e`, código `#0f1c4a`, texto `#d9e2ff`, títulos `#ffffff`, títulos de moldura e números `#5fd7d7`, molduras `#5f7fd9`, linhas finas `#2e4396`, destaque `#f5c542` com texto `#13235c` sobre ele.
- Telas: tema `dark`, fonte JetBrains Mono Nerd Font Mono, `icons = "nerd-fonts"` em todas as configurações de teste, ícones desenhados em duas células.
- Línguas: `en` e `pt` têm textos próprios; `es`, `fr`, `de`, `zh` recebem os textos em inglês, com os links apontando para o manual da sua língua.

## Review Focus

1. Texto de um arquivo `.toml` com `<`, `&` ou aspas: aparece como texto, nunca vira HTML — Task 3 (`test_inline_escapes_html`).
2. Link num texto para algo que não é tópico do manual nem `https://` (`javascript:`, `//outro`, `../x`): o build para com erro — Task 3 (`test_inline_rejects_other_links`).
3. Página aberta sem JavaScript: instalação legível, as quatro demos alcançáveis por link, nenhum botão morto — Task 3 (`test_page_works_without_js`) e Task 4 (verificação no navegador com JS desligado).
4. Link ou âncora quebrada em qualquer língua depois do build (incluindo `in-action.html` antigo): o build falha dizendo qual — Task 5 (`check_links.py` e seus testes).
5. Celular (largura 390 px): molduras empilham, nada transborda na horizontal, o comando de instalação quebra ou rola dentro da moldura — Task 4 (verificação no navegador).

---

### Task 1: gerador de telas com Nerd Font, ícones e capas

**Files:**
- Modify: `docs/screenshots/tools/run.sh`, `docs/screenshots/tools/shot.py`, `docs/screenshots/tools/fixture.sh` (as correções já feitas sem commit entram aqui)

**Interfaces:**
- Produces: `run.sh` acha a fonte sozinho (`SHOT_FONT`/`SHOT_FONT_BOLD`, senão `fc-match -f '%{file}' 'JetBrainsMono Nerd Font Mono:style=Regular'` e `…:style=Bold`) e para com a mensagem `run.sh: needs JetBrainsMono Nerd Font Mono (https://www.nerdfonts.com/font-downloads), or SHOT_FONT and SHOT_FONT_BOLD` se não achar ou se o arquivo achado não tiver `Nerd Font Mono` no nome. Nova etapa do `shot.py`: `cover` — grava a tela daquele momento em `<nome>-cover.png` ao lado do GIF (só em animações).

- [ ] **Step 1:** Conferir as correções já feitas (`git diff docs/screenshots/tools`): Xylem roda como o usuário (`unshare --map-user`), `check_updates = false`, resposta à consulta do protocolo de teclado, ícones em duas células.
- [ ] **Step 2:** Tirar a variável `SHOT_ICONS`: o fixture sempre escreve `icons = "nerd-fonts"`. Acrescentar a busca da fonte acima, passando os caminhos pela função `inside` como hoje.
- [ ] **Step 3:** Implementar a etapa `cover` no laço do `shot.py` (`render().save(out[:-4] + "-cover.png")`), sem gerar quadro.
- [ ] **Step 4:** Atualizar o comentário do topo do `run.sh` (fonte e ícones, em vez de DejaVu) e a linha do README sobre `docs/screenshots/tools/`, se mencionar a fonte.
- [ ] **Step 5:** Rodar `XDG_CACHE_HOME=$HOME/.cache PYTHON=~/.cache/xylem-screenshots/venv/bin/python docs/screenshots/tools/run.sh tree split` e conferir as duas PNGs (sem selo ROOT, árvore lida, ícones). Rodar com `SHOT_FONT=/nao/existe` e ver a mensagem de erro. Descartar as PNGs (`git checkout -- docs/screenshots/*.png`).
- [ ] **Step 6:** Commit: `Screenshots: JetBrains Mono Nerd Font with icons, and the tools work on 0.10.0`.

### Task 2: cenas novas e regravação de todas as telas

**Files:**
- Modify: `docs/screenshots/tools/run.sh`, `docs/screenshots/*.png`, `docs/screenshots/*.gif`
- Create: `docs/screenshots/demo-branch.gif`, `demo-remote.gif`, `table-sql.png` e as capas `demo-branch-cover.png`, `demo-remote-cover.png`, `demo-formats-cover.png`, `demo-sqlite-cover.png`

**Interfaces:**
- Produces (usados pela Task 3, nomes exatos): abas `demo-branch.gif`, `demo-remote.gif`, `demo-formats.gif`, `demo-sqlite.gif`, cada uma com `-cover.png`; faixas `branch-tagged.png`, `remote.png`, `viewer.png`, `table-sql.png`, `terminal-tagged.png`.

- [ ] **Step 1:** Cena `demo-branch` (tema `dark`, raiz `/home/user/projects`): `*`, Branch (`b`), filespec `*.jpg`, `Ctrl+T` marca todos, mostra o rodapé com os marcados. `cover` no quadro com a lista de JPGs de várias pastas já marcados.
- [ ] **Step 2:** Cena `demo-remote` (raiz `deploy@webserver:`, com o `fake_ssh.py`): árvore do servidor, `F8`, marcar três backups, `Ctrl+C` para a pasta local, depois `Alt+X` e `cd logs`. `cover` na janela dividida com os backups marcados.
- [ ] **Step 3:** Etapa `cover` em `demo-formats` (no quadro da planilha com abas) e `demo-sqlite` (no resultado do `SELECT … JOIN`).
- [ ] **Step 4:** Cena estática `table-sql` (raiz `/home/user/showcase`): `customers.csv` no visualizador filtrado com `plan = 'team' OR balance > 1000`, como em `howto-table-sql`.
- [ ] **Step 5:** Rodar o `run.sh` inteiro. Onde um `expect:` falhar por causa dos ícones (ex.: `■ IMG_20240201.jpg`), ajustar o texto esperado ao que a tela mostra agora, sem mudar o que a cena faz.
- [ ] **Step 6:** Olhar cada PNG e um quadro de cada GIF: tema `dark`, v0.10.0, `F4 menus` no rodapé, ícones, nada de ROOT. Conferir os tamanhos dos GIFs (`ls -l`); se algum passar de 1,5 MB, encurtar as pausas daquela cena.
- [ ] **Step 7:** Commit: `Screenshots: recorded again on 0.10.0, with two new videos and their covers`.

### Task 3: o gerador da home e os textos en/pt

**Files:**
- Create: `site/home.py`, `site/home/template.html`, `site/home/text/en.toml`, `site/home/text/pt.toml`, `site/tests/test_home.py`

**Interfaces:**
- Consumes: os nomes de imagem da Task 2.
- Produces:
  - `inline(text: str, base: str) -> str` — escapa tudo (`html.escape`) e só então reconhece três marcas: `` `código` `` → `<code>`, `*ênfase*` → `<em>`, `[texto](alvo)` → `<a>`. Alvo `nome.md` (nome de tópico do manual, `[a-z0-9-]+`) → `{base}nome.html`; `nome.md#ancora` mantém a âncora; `https://…` fica como está; qualquer outro alvo → `ValueError(f"link not allowed: {alvo}")`.
  - `render(texts: dict, template: str, lang: str) -> str` — a página de uma língua. Os links para o manual são relativos à raiz do livro da língua (a home fica nela), então `base` é sempre `""`; `assets` é `"assets/"` para `en` e `"../assets/"` para as outras.
  - `main(argv: list[str]) -> None` — `python3 -I site/home.py SITE` grava `SITE/index.html` e `SITE/LANG/index.html` para `en pt es fr de zh` e copia `site/home/home.css` e `home.js` para `SITE/assets/home/`.
  - Estrutura dos `.toml` (mesmas chaves nos dois; testada): `title` (com `*…*` no trecho em amarelo), `lead`, `platforms`, `install_more` (link para `start.md`), `[nav]` (`manual`, `screenshots`, `github`, `language`, `copy`, `copied`), `[[tab]]` (`id`, `label`, `gif`, `alt`), `[[band]]` (`title`, `points` = 3 itens, `shot`, `alt`, `howto`), `[more]` (`title`, `items`), `[[install]]` (`name`, `text`), `footer`.
  - Conteúdo: o da seção "Conteúdo da home" do spec. Os textos partem dos nove cards do `site/pages/LANG/index.md` atual e das legendas de `in-action.md`; nenhuma comparação com outros programas. Título: `Your whole disk, *one tree*` / `O disco inteiro, *uma só árvore*`. Comando: `cargo install xylem-fm`. Faixas na ordem: branch, remoto, visualizador, tabelas e SQL, terminal, alternando o lado da tela (`band` par: tela à direita).
  - HTML: cada seção é `<section class="frame"><h2 class="frame-title">…</h2>…</section>` (o título interrompe a borda, Task 4). Abas: `<div class="tabs">` com `<a class="tab" href="{assets}screenshots/X.gif" data-gif=…><img src="{assets}screenshots/X-cover.png" alt=…></a>` por aba e os rótulos em `<button role="tab" hidden>` (o JS mostra). Faixas com `<img loading="lazy" width="1104" height="772">`. Seletor de língua: uma lista de `<a hreflang=… lang=…>` para a home das outras línguas (en → `index.html`/`pt/index.html`; pt → `../index.html`/`../es/index.html`…), a atual com `aria-current="page"`. Só um `<link rel="stylesheet">` (`{assets}home/home.css`) e um `<script defer>` (`{assets}home/home.js`). `<html lang>` é o da língua dos textos; nos livros es/fr/de/zh é `en`. Metas `description`/`og:*` como no `head.hbs` do `book.py` (reaproveitar `DESCRIPTION` e `URL` importando `book`).

- [ ] **Step 1: Testes que falham** (`site/tests/test_home.py`, importando `site/home.py` por `sys.path`)

```python
def test_inline_escapes_html(self):
    self.assertEqual(home.inline('<b> & "x"', ""), "&lt;b&gt; &amp; &quot;x&quot;")

def test_inline_marks(self):
    out = home.inline("`xy` *one* [How](howto-ssh-copy.md#tags)", "")
    self.assertIn("<code>xy</code>", out)
    self.assertIn("<em>one</em>", out)
    self.assertIn('href="howto-ssh-copy.html#tags"', out)

def test_inline_rejects_other_links(self):
    for target in ("javascript:alert(1)", "//evil.example", "../x.md", "http://x"):
        with self.assertRaises(ValueError):
            home.inline(f"[x]({target})", "")

def test_texts_have_the_same_keys(self):
    self.assertEqual(shape(load("en")), shape(load("pt")))  # shape: chaves e tamanhos das listas

def test_page_works_without_js(self):
    page = home.render(load("en"), TEMPLATE, "en")
    self.assertIn("<code>cargo install xylem-fm</code>", page)
    for gif in ("demo-branch", "demo-remote", "demo-formats", "demo-sqlite"):
        self.assertIn(f'href="assets/screenshots/{gif}.gif"', page)
    self.assertRegex(page, r"<button[^>]*class=\"copy\"[^>]*hidden")

def test_nothing_from_other_sites(self):
    page = home.render(load("pt"), TEMPLATE, "pt")
    self.assertNotRegex(page, r'(src|href)="(https?:)?//(?!github\.com/andrelnfernandes/)')
    self.assertEqual(re.findall(r"<script[^>]*src=\"([^\"]+)", page), ["../assets/home/home.js"])

def test_language_links(self):
    pt = home.render(load("pt"), TEMPLATE, "pt")
    self.assertIn('hreflang="en" lang="en" href="../index.html"', pt)
    self.assertRegex(pt, r'aria-current="page"[^>]*>Português')

def test_other_languages_get_english_text_and_their_manual(self):
    es = home.render(load("en"), TEMPLATE, "es")
    self.assertIn('<html lang="en"', es)
    self.assertIn('href="manual.html"', es)
    self.assertRegex(es, r'aria-current="page"[^>]*>Español')

def test_main_writes_every_language(self):
    with tempdir() as d:
        home.main([str(d)])
        for p in ("index.html", "pt/index.html", "zh/index.html", "assets/home/home.css", "assets/home/home.js"):
            self.assertTrue((d / p).is_file(), p)
```

(`main` cria as pastas que faltarem: no teste não há livros do mdBook. `home.css`/`home.js` podem estar vazios até a Task 4.)

- [ ] **Step 2:** `python3 -I -m unittest discover -s site/tests` — falha (`home` não existe).
- [ ] **Step 3:** Implementar `site/home.py`, o template e os dois `.toml` conforme as Interfaces. O template usa `{{nome}}` para cada pedaço; os pedaços repetidos (abas, faixas, itens) são montados em Python.
- [ ] **Step 4:** Rodar os testes — passam.
- [ ] **Step 5:** Commit: `Site: the home page generator and its English and Portuguese texts`.

### Task 4: o visual da home (CSS e JS)

**Files:**
- Create/Modify: `site/home/home.css`, `site/home/home.js`

**Interfaces:**
- Consumes: as classes e atributos do HTML da Task 3 (`frame`, `frame-title`, `tabs`, `tab`, `data-gif`, `button[role=tab][hidden]`, `button.copy[hidden]`).
- Produces: `home.js` sem dependências, num IIFE com `"use strict"`, como `site/theme/site.js`.

- [ ] **Step 1:** CSS: paleta das Global Constraints em variáveis; molduras com borda fina `#5f7fd9` e o `h2.frame-title` sobre a borda superior, no canto esquerdo, com o fundo do painel atrás (como "Tree" e "Files" no Xylem); títulos em `ui-monospace, "Cascadia Mono", "DejaVu Sans Mono", monospace` e texto corrido em `system-ui, sans-serif` (nenhuma fonte baixada); topo em duas colunas (instalação | demo) que empilham abaixo de 860 px; faixas alternando lados com `:nth-of-type(even)`; números 01–03 em ciano; botão Copiar e aba ativa em amarelo com texto `#13235c`; foco visível em links e botões.
- [ ] **Step 2:** JS: mostra os botões das abas e o Copiar (tira `hidden`); a aba ativa troca a capa pelo GIF (`img.src = link.dataset.gif`), as outras voltam à capa; a primeira aba carrega o GIF depois do `load`; setas esquerda/direita mudam de aba (`role="tablist"`, `aria-selected`); Copiar usa `navigator.clipboard.writeText` e mostra o texto `copied` por 2 s (texto vindo de `data-copied`, não fixo no JS).
- [ ] **Step 3:** Ver no navegador: `python3 site/home.py ~/.cache/xt-dev/home-preview` copiando antes `docs/screenshots` para `~/.cache/xt-dev/home-preview/assets/screenshots`, servir com `python3 -m http.server -d ~/.cache/xt-dev/home-preview` e conferir com o Playwright, em 1280 px e 390 px, com e sem JS (`javaScriptEnabled: false`): nada transborda na horizontal (`document.documentElement.scrollWidth <= innerWidth`), abas trocam o GIF, Copiar copia, sem JS as capas são links. Contraste dos pares de cor ≥ 4,5:1 (calcular; ajustar só os tons se faltar).
- [ ] **Step 4:** Mostrar ao autor as capturas (1280 e 390 px) e esperar o ok antes do commit.
- [ ] **Step 5:** Commit: `Site: the home in frames on classic blue, with tabs and the copy button`.

### Task 5: a home no build, o In action como redirecionamento e a conferência dos links

**Files:**
- Modify: `site/build.sh`, `site/book.py`, `site/pages/en/index.md`, `site/pages/pt/index.md`, `.github/workflows/ci.yml`, `.github/workflows/pages.yml`
- Delete: `site/pages/en/in-action.md`, `site/pages/pt/in-action.md`
- Create: `site/check_links.py`, `site/tests/test_check_links.py`

**Interfaces:**
- Produces: `check(site: Path) -> list[str]` — para cada `.html` em `site`, cada `href`/`src` relativo (sem esquema, não começando com `//`, `#` sozinho ignorado, `mailto:` ignorado) tem que apontar para um arquivo existente (pasta → `index.html`), e cada `#ancora` tem que existir como `id="…"` no arquivo de destino. Erro: `"{página}: {link}: no such file"` ou `"{página}: {link}: no such anchor"`. `python3 -I site/check_links.py SITE` imprime os erros e sai com 1 se houver algum.

- [ ] **Step 1: Testes que falham** (`site/tests/test_check_links.py`, com páginas mínimas escritas numa pasta temporária)

```python
def test_good_links_pass(self):      # a.html → b.html#x, b.html tem id="x", pasta/ com index.html
    self.assertEqual(check_links.check(d), [])

def test_missing_file(self):
    self.assertEqual(check_links.check(d), ["a.html: c.html: no such file"])

def test_missing_anchor(self):
    self.assertEqual(check_links.check(d), ["a.html: b.html#y: no such anchor"])

def test_external_links_are_not_followed(self):  # https://…, //cdn…, mailto:
    self.assertEqual(check_links.check(d), [])
```

- [ ] **Step 2:** Rodar — falham. Implementar `site/check_links.py` com `html.parser` da biblioteca padrão. Rodar — passam.
- [ ] **Step 3:** `book.py`: tirar `in-action.md` de `PAGES`; acrescentar `"/in-action.html": "index.html"` aos redirecionamentos de todos os livros (no inglês, junto de `redirects()`; nos outros, junto de `MOVED`). `index.md` (en e pt) passa a ter só o título `# Xylem File Manager` e um parágrafo com o `lead` (a página existe para o menu "Home" e para a busca; o HTML dela é substituído).
- [ ] **Step 4:** `build.sh`: depois de copiar as imagens, `python3 -I site/home.py "$out"` e por último `python3 -I site/check_links.py "$out"`. Atualizar o comentário do topo.
- [ ] **Step 5:** `ci.yml`: um job `site` (ubuntu-latest, Python do sistema) que roda `python3 -I -m unittest discover -s site/tests`. `pages.yml`: nada a mudar nos `paths` (`site/**` cobre `site/home/`); conferir.
- [ ] **Step 6:** `sh site/build.sh ~/.cache/xt-dev/site` — termina sem erro (se o `check_links` achar links quebrados que já existiam no manual, corrigir na origem e anotar no commit). Conferir: `~/.cache/xt-dev/site/index.html` e `pt/index.html` são a home nova; `in-action.html` e `pt/in-action.html` redirecionam para `index.html`; o menu lateral do manual não tem mais "In action" e "Home" leva à home nova.
- [ ] **Step 7:** Commit: `Site: the new home replaces the book's, In action redirects to it, and the build checks every link`.

### Task 6: Screenshots ganha "Videos"; sobras do CSS antigo

**Files:**
- Modify: `site/pages/en/screenshots.md`, `site/pages/pt/screenshots.md`, `site/theme/xylem.css`, `site/theme/site.js`

- [ ] **Step 1:** Seção `## Videos` / `## Vídeos` no fim de Screenshots, com `demo-batch`, `demo-menus`, `demo-duplicates` e `demo-markdown`, no mesmo HTML de figura (`figure.shot` com `.window`) e com as legendas que estavam em `in-action.md` (en e pt).
- [ ] **Step 2:** Tirar do `xylem.css` as regras que só a home antiga usava (`.xylem-hero*`, `.features`, `.feature`, `.demo`, `.content main:has(.xylem-hero)`, `h1:has(+ .xylem-hero)`), conferindo com `grep` que nenhuma página as usa mais.
- [ ] **Step 3:** Build e `check_links` passam; a seção Vídeos abre os GIFs grandes no lightbox.
- [ ] **Step 4:** Commit: `Site: the videos In action had that the home does not show go to Screenshots`.

### Task 7: o manual com a barra azul

**Files:**
- Modify: `site/theme/xylem.css`

- [ ] **Step 1:** Só no tema claro (`.light`): barra do topo (`.menu-bar`) `#13235c` com ícones e botões claros; título do livro (`.menu-title`) em amarelo `#f5c542`, monoespaçado; `h1`–`h3` do conteúdo monoespaçados em `#13235c`; cabeçalho das tabelas (`.content th`) fundo `#13235c` e texto branco; item ativo do menu lateral (`.chapter li a.active`) com marca amarela à esquerda. `navy`, `coal`, `ayu` e `rust` não mudam.
- [ ] **Step 2:** Build; no navegador, conferir uma página do manual no tema claro e no navy (sem mudança), e o seletor de língua legível na barra azul.
- [ ] **Step 3:** Mostrar a captura ao autor; commit: `Site: the manual's top bar in classic blue, in the light theme`.

### Task 8: fechamento

- [ ] **Step 1:** README e README.pt-BR: conferir que as imagens continuam com os mesmos nomes e que os textos alternativos ainda descrevem as telas regravadas.
- [ ] **Step 2:** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `python3 -I -m unittest discover -s site/tests`, `sh site/build.sh ~/.cache/xt-dev/site`.
- [ ] **Step 3:** Atualizar a seção "Onde paramos" do `site-home.md` (feito) e marcar este plano como concluído.
- [ ] **Step 4:** Pedir ao autor autorização para push e PR (base `site-polish` enquanto o #160 não entrar; depois `main`).
