# Plano: o Xylem num tap do Homebrew

Pedido do autor em 2026-12-12, depois de preparar a 0.11.0: instalar pelo Homebrew no
macOS e no Linux, além do que já existe (os tarballs musl, o `.deb`, o `.rpm`, o zip do
Windows e o crates.io). O AUR ficou fora deste plano, por decisão do autor
(2026-12-12).

## O que existe hoje

O `release.yml`, no push de uma tag `v*`:

- confere que a tag é a versão do `Cargo.toml`;
- compila `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` (estáticos) e
  `x86_64-pc-windows-msvc`;
- publica no release os tarballs, o `.deb`, o `.rpm`, o zip do Windows e um
  `.sha256` de cada;
- publica no crates.io (o crate se chama `xylem-fm`) quando há o secret, e refaz o
  site.

Não há binário de macOS no release: o CI compila e testa no macOS, mas não publica.

## O tap

- **Um repositório `andrelnfernandes/homebrew-xylem`** com `Formula/xylem.rb`.
  Instala com `brew install andrelnfernandes/xylem/xylem`; `brew upgrade` acompanha
  as versões.
- **A fórmula compila da fonte** (decisão 2), no macOS e no Linux:
  - `url` o tarball da fonte da tag (`archive/refs/tags/vX.Y.Z.tar.gz`) e o `sha256`
    dele;
  - `depends_on "rust" => :build`; o compilador C (o SQLite e o zstd são C) vem do
    Xcode Command Line Tools no macOS e do `gcc` do Homebrew no Linux;
  - `system "cargo", "install", *std_cargo_args`;
  - a página de manual gerada pelo próprio binário: `man1/"xy.1"` com a saída de
    `xy --man`;
  - `test do`: `xy --version` diz a versão.
- **O modelo** fica em `packaging/homebrew/xylem.rb.in`, e um script
  (`packaging/homebrew/render.sh VERSÃO`) baixa o tarball da fonte da tag, calcula o
  `sha256` e preenche a fórmula.

## A atualização a cada versão

Um job `homebrew` no `release.yml`, depois do `publish`:

1. preenche a fórmula da versão (`render.sh`);
2. clona o tap com o secret `HOMEBREW_TAP_TOKEN`, um token de acesso fino só com
   `contents: write` no repositório do tap, troca a fórmula, faz o commit e o push;
3. sem o secret, pula, como o crates.io sem o `CARGO_REGISTRY_TOKEN`.

Só `git` e `curl`, nada de action de terceiros com o token (decisão 3).

## Depois

- **Binários de macOS no release** (`aarch64-apple-darwin` e `x86_64-apple-darwin`),
  e a fórmula passa a baixá-los no macOS, sem compilar. Um plano próprio: um binário
  de macOS sem assinatura e sem notarização esbarra no Gatekeeper.
- **O `homebrew-core`** quando o projeto cumprir as regras de entrada (estrelas,
  forks, tempo); aí os robôs do Homebrew passam a atualizar a fórmula.

## A documentação

- O README (inglês e português) e o manual (`start.md`, nas seis línguas) ganham a
  linha `brew install andrelnfernandes/xylem/xylem`, dizendo que compila da fonte.
- O comentário do topo do `release.yml` diz o que ele publica no tap.

## O que só o autor pode fazer

- Criar o repositório `homebrew-xylem` (público, com um `README` dizendo como
  instalar).
- Criar o token fino e pô-lo no secret `HOMEBREW_TAP_TOKEN` do repositório do Xylem.

## Testes

- `render.sh` sobre uma versão já publicada (a 0.10.0): a fórmula resultante tem a
  versão, a URL e o `sha256` certos, e passa no `ruby -c`.
- Um job no macOS, só nos PRs que mexem em `packaging/homebrew/`:
  `brew install --build-from-source` da fórmula num tap local, `brew test xylem` e
  `brew audit --strict` da fórmula.
- Na primeira versão depois disso, conferido à mão: o `brew install` num Mac.

## Para o autor decidir

**Decidido pelo autor:** aprovado em 2026-12-12, como recomendado. Depois, o AUR saiu
do plano (2026-12-12).

1. *(Era o AUR.)*
2. **A fórmula compila da fonte agora** (recomendado), contra esperar os binários de
   macOS.
3. **Scripts nossos no `release.yml`** (recomendado), contra actions de terceiros que
   publicam no Homebrew: cada action de terceiros é mais um código que vê o token.

## Implementação (2026-12-12, branch `homebrew-tap`)

- **`packaging/homebrew/xylem.rb.in`:** a fórmula, que compila da fonte da tag com
  `cargo install` e escreve a página de manual com `xy --man`; o teste confere a
  versão em `xy --version`.
- **`packaging/homebrew/render.sh VERSÃO`:** baixa o tarball da fonte da tag para um
  arquivo (num pipe, um download que falha daria o hash de nada: achado ao testar uma
  versão que não existe), calcula o `sha256` e preenche o modelo. Recusa o que não é
  um número de versão. Conferido com a 0.10.0: a fórmula passa no `ruby -c`.
- **`release.yml`:** o job `homebrew`, depois do `publish`, preenche a fórmula e faz
  o push no tap com `HOMEBREW_TAP_TOKEN`; sem o secret, pula; se a fórmula já diz a
  versão, não faz commit.
- **`ci.yml`:** o job `homebrew`, no macOS, só nos PRs que mexem em
  `packaging/homebrew/`: preenche a fórmula com a última tag, `brew install
  --build-from-source` num tap local, `brew test` e `brew audit --strict`. Aqui não há
  `brew`: este próprio PR é o primeiro a rodá-lo.
  Desde 2026-12-24 quem lê o diff é o job `homebrew-changed`, em Ubuntu, e o `homebrew`
  só pede um Mac quando a fórmula mudou: lido no Mac, todo PR esperava uma máquina
  macOS para saber que não havia o que construir, e os que não a recebiam em 15
  minutos apareciam como falha (PRs 221, 222 e 223).
- **A documentação:** o README (inglês e português) e o `start.md` (seis línguas)
  dizem como instalar pelo Homebrew e, a pedido do autor, citam o `xylem-bin` do AUR,
  mantido por Amir Husayn Panahifar desde a 0.8.0, com um agradecimento.
- **Antes do merge**, o autor cria o repositório `homebrew-xylem` e o secret
  `HOMEBREW_TAP_TOKEN`; senão a documentação mandaria instalar de um tap que ainda não
  existe. A primeira fórmula entra no tap com a próxima tag; para a versão já
  publicada, o autor pode rodar o `render.sh` e pôr a fórmula no tap à mão.
