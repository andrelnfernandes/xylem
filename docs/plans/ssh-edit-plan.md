# Editar na máquina remota: plano de implementação

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `E` num arquivo de uma janela remota (ssh ou `docker://`) baixa uma cópia,
abre o editor e, quando ele fecha, regrava o próprio arquivo do servidor, conferido.

**Architecture:** O trabalho com o servidor fica em `src/remote/edit.rs` (submódulo de
`remote`, que vê o `sftp()` privado): buscar, reler e regravar, com o limite de 1 MiB.
O fluxo na tela fica em `src/app/remote_edit.rs`: uma edição pendente por arquivo
(endereço + caminho real), um trabalho em thread por vez, sondado no `tick`, e o gancho
na volta do editor (`after_external` e `editor_tick`).

**Tech Stack:** Rust, o cliente SFTP próprio (`src/remote/sftp.rs`), testes contra o
`sftp-server` do OpenSSH (`remote::for_tests`), sem dependência nova.

**Spec:** [ssh-edit.md](ssh-edit.md) (aprovado pelo autor em 2026-12-02).

**Branch:** `ssh-edit`, a partir de `origin/main` (o JFC, PR #155, é independente).

## Global Constraints

- Antes de cada commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test` (AGENTS.md).
- Arquivos temporários de desenvolvimento só em `~/.cache/xt-dev/`, nunca em `/tmp`.
- Texto do repositório (código, mensagens, manual) em inglês; `docs/plans` em português.
- Commits com `16240275+andrelnfernandes@users.noreply.github.com`.
- Limite: **1 MiB** (`EDIT_LIMIT: u64 = 1 << 20`), fixo, sem opção no F12.
- Regravar o próprio arquivo: `OPEN` com `WRITE|TRUNC`, **sem `CREAT`**; nunca
  temporário + rename. Dono, grupo, modo, rótulo do SELinux, hard links e links
  simbólicos ficam como estavam.
- Comparações pelos bytes (guardados na memória, até 1 MiB), nunca por data nem hash.
- Toda leitura do servidor tem teto: `EDIT_LIMIT + 1` bytes.
- A cópia local fica em `platform::run_dir()/edit-<n>/<nome>`, pasta 0700, arquivo
  0600; é apagada quando o envio é conferido ou quando não há o que enviar.
- O servidor é hostil (ssh-write.md, "Modelo de ameaça"): nada que ele diga escolhe
  um caminho local.

## Review Focus

1. **Um link simbólico** (`sites-enabled/x` → `../sites-available/x`): o link continua
   link e o alvo muda. Teste na Task 1.
2. **Um arquivo `0600` de outro dono, editado como root:** modo e inode iguais depois.
   Teste na Task 1 (modo e inode; o dono só dá para conferir sendo root).
3. **O editor que volta sem esperar** (`code` sem `--wait`): nada é enviado, e a
   mensagem diz por quê. Teste na Task 2.
4. **Uma conexão que caiu enquanto o editor estava aberto:** o envio reconecta ao
   mesmo endereço; se não der, a cópia fica e a tela diz onde. Teste na Task 4.
5. **Uma cópia que ficou menor que o original** (linhas apagadas): o arquivo do
   servidor fica exatamente com os bytes novos, sem sobra no fim. Teste na Task 1.

---

### Task 1: Buscar, reler e regravar no servidor

**Files:**
- Create: `src/remote/edit.rs`
- Modify: `src/remote/sftp.rs` (abrir para regravar), `src/remote/mod.rs`
  (`pub mod edit;`, `Remote::alive`)

**Interfaces:**
- Produces:
  - `pub const EDIT_LIMIT: u64 = 1 << 20;`
  - `pub struct Fetched { pub real: Vec<u8>, pub data: Vec<u8> }`
  - `pub fn fetch(remote: &Remote, path: &Path) -> io::Result<Fetched>`: `path` é do
    tree da janela. `REALPATH` dele; `LSTAT` do real tem de ser arquivo comum
    (senão `"not a regular file"`); lê até `EDIT_LIMIT + 1`; passou de `EDIT_LIMIT`:
    erro `TooLarge`.
  - `pub fn read_real(remote: &Remote, real: &[u8]) -> io::Result<Vec<u8>>`: até
    `EDIT_LIMIT + 1` bytes do caminho real.
  - `pub fn rewrite(remote: &Remote, real: &[u8], data: &[u8]) -> io::Result<()>`:
    `LSTAT` (arquivo comum, senão erro), `Sftp::open_rewrite`, `write_all`, `close`,
    depois `read_real` e compara com `data`; diferente:
    `io::Error::other("the server has other bytes than those sent")`.
  - `pub fn is_too_large(e: &io::Error) -> bool` (o erro `TooLarge` é um tipo próprio
    dentro de `io::Error::other`).
  - `Sftp::open_rewrite(&mut self, path: &[u8]) -> io::Result<Handle>`: `OPEN` com
    `OPEN_WRITE | OPEN_TRUNC` (`const OPEN_TRUNC: u32 = 0x10;`), sem atributos.
  - `Remote::alive(&self) -> bool`: o `ssh`/`docker` ainda roda (`try_wait` do
    `child` é `Ok(None)`).
  - `#[cfg(all(test, unix))] Remote::kill_for_tests(&self)`: mata o `child`, para
    simular a queda.
  - Arquivos sem `remote.read` próprio: `fetch` e `read_real` leem por `Sftp::open` +
    `read` em laço, como `RemoteFile`.

- [ ] **Step 1: Testes que falham, em `src/remote/edit.rs` (`#[cfg(all(test, unix))]`,
  com `remote::for_tests`; sem `sftp-server`, o teste retorna cedo como os outros)**

  - `fetch_follows_a_link_to_its_file`: `sites-available/x` com `"a\n"`, link
    `sites-enabled/x` → `../sites-available/x`; `fetch` do link: `data == b"a\n"`,
    `real` termina em `b"/sites-available/x"`.
  - `fetch_refuses_a_dangling_link_and_a_directory`: os dois dão erro; nenhum é
    `is_too_large`.
  - `fetch_refuses_over_the_limit`: arquivo de `EDIT_LIMIT + 1` bytes → erro com
    `is_too_large`; de `EDIT_LIMIT` bytes → `Ok`.
  - `rewrite_keeps_the_file_itself`: arquivo `0600` com `"one\ntwo\nthree\n"`; guarda
    o `ino`; `rewrite(real, b"one\n")`; o conteúdo é exatamente `"one\n"`, o modo
    continua `0o600` e o `ino` é o mesmo.
  - `rewrite_through_a_link_keeps_the_link`: `rewrite` do `real` vindo de `fetch` do
    link; `symlink_metadata` do link continua `is_symlink()`, o alvo tem os bytes
    novos.
  - `rewrite_never_creates_a_file`: `rewrite` de um caminho que não existe dá erro e
    nada é criado.
  - `read_real_stops_past_the_limit`: arquivo de `EDIT_LIMIT + 10` bytes → `read_real`
    devolve `EDIT_LIMIT + 1` bytes.
  - `alive_until_killed`: `alive()` é `true`; depois de `kill_for_tests`, `false`.

- [ ] **Step 2:** `cargo test --lib remote::edit` → falha (módulo não existe).
- [ ] **Step 3:** Implementar o que o bloco Interfaces diz.
- [ ] **Step 4:** `cargo test --lib remote::edit` → passa.
- [ ] **Step 5:** Commit: `Remote edit: fetch, reread and rewrite a file in place`.

### Task 2: `E` numa janela remota: baixar, editar, enviar

**Files:**
- Create: `src/app/remote_edit.rs`
- Modify: `src/app/mod.rs` (campos, `mod remote_edit;`, sondagem no `tick`),
  `src/app/commands.rs` (tirar `Command::Edit` de `remote_writes`; `Command::Edit`
  numa janela remota chama `edit_remote`), `src/app/terminal.rs` (`after_external` e
  `editor_tick` chamam `after_remote_edit`), `src/app/tests.rs` (o trecho "Edit on the
  remote machine is not there yet" passa a esperar o download)

**Interfaces:**
- Consumes: Task 1 (`fetch`, `read_real`, `rewrite`, `is_too_large`, `EDIT_LIMIT`).
- Produces:
  - `pub(crate) struct RemoteEdit { remote: Arc<Remote>, real: Vec<u8>, name: String,
    copy: PathBuf, original: Vec<u8> }` — `name` é o nome mostrado (o último
    componente do real, `String::from_utf8_lossy`).
  - Em `App`: `pub(crate) remote_edits: Vec<RemoteEdit>` (as pendentes),
    `pub(crate) editing_remote: Option<usize>` (índice da edição cujo editor está
    aberto), `remote_edit_job: Option<EditJob>` (thread + `mpsc::Receiver` do
    resultado; um por vez), `edit_copies: usize` (numera `edit-<n>`).
  - `pub(crate) fn edit_remote(&mut self, path: PathBuf)`: chamado pelo `E` da janela e
    (Task 3) do visualizador; `path` é do tree da janela ativa.
  - `pub(crate) fn after_remote_edit(&mut self)`: chamado na volta do editor, só faz
    algo se `editing_remote` é `Some`.
  - `pub(crate) fn poll_remote_edit(&mut self)`: chamado no `tick`.
  - A identidade de uma edição: `remote.address.same_machine(&other.address) && real
    == other.real`.

Mensagens (texto exato; `<dest>` é `address.destination()`):

| Quando | Mensagem |
|---|---|
| baixando | `Downloading <name> from <dest>...` |
| mais de 1 MiB | `Too large to edit on the remote machine (over 1 MiB): Copy it here, edit, Copy it back` |
| outro erro ao baixar | `Cannot edit on <dest>: <erro>` |
| real ≠ caminho clicado | `Editing <real> on <dest>` (no lugar da mensagem vazia de quando o editor abre) |
| cópia igual | `No changes; nothing sent (if the editor did not wait, set it to wait, e.g. code --wait)` |
| cópia apagada | `The copy was deleted; nothing sent to <dest>` |
| cópia > 1 MiB | `The copy is over 1 MiB; not sent. It stays at <copy>` |
| cópia vazia, original não | pergunta `The copy of <name> is empty. Empty it on <dest>?` (`Yes`/`No`; `No` mantém a cópia) |
| enviando | `Sending <name> to <dest>...` |
| conferido | `Saved <name> on <dest>` |
| qualquer falha | `Not saved on <dest>: <erro>. Your copy stays at <copy>` |

Fluxo:
1. `edit_remote`: se já há edição pendente desse arquivo, Task 4. Senão, se já há um
   `remote_edit_job`: `"Wait for the remote edit in progress"`. Senão, thread com
   `fetch`; no resultado, cria a pasta `edit-<n>` (0700) e a cópia (0600, `create_new`),
   guarda o `RemoteEdit`, põe `editing_remote` e `self.external =
   editor_for(&copy, &pasta)` (a regra de binário/editor do `E` local vale igual).
2. `after_remote_edit` (lê a cópia com teto `EDIT_LIMIT + 1`): na ordem da tabela —
   apagada, maior, igual, vazia; senão thread com `read_real` + comparação com
   `original` (diferente: Task 4) + `rewrite`. Sucesso: apaga cópia e pasta e tira a
   edição de `remote_edits`; falha: mantém tudo.
3. O envio não tem Esc: parar no meio cortaria o arquivo de propósito, e 1 MiB vai em
   menos de um segundo (decisão do plano sobre o "Esc para parar" do spec; o download
   aceita Esc, que descarta o resultado).

- [ ] **Step 1: Testes que falham, em `src/app/tests.rs` (`#[cfg(unix)]`, sobre
  `remote_sample()`; um helper `finish_remote_edit(&mut app)` roda `tick` até
  `remote_edit_job` ser `None`)**

  - `e_on_a_remote_machine_edits_the_file_there`: `E` em `b.txt`, `finish_remote_edit`;
    `app.external` aponta para a cópia (dentro de `run_dir`, não o original); a cópia
    tem modo `0o600`; escreve `"new\n"` na cópia; `after_external(Ok(sucesso))`;
    `finish_remote_edit`; `b.txt` no "servidor" (o `tmp`) é `"new\n"`; mensagem
    `Saved b.txt on test@testhost`; a cópia não existe mais.
  - `an_unchanged_copy_sends_nothing`: sem mexer na cópia → mensagem começa com
    `No changes; nothing sent`; o arquivo do servidor tem o mesmo `mtime`.
  - `a_deleted_copy_sends_nothing`: apaga a cópia → `The copy was deleted; nothing sent
    to test@testhost`; o servidor intacto.
  - `an_empty_copy_asks_first`: esvazia a cópia → `app.confirm` com a pergunta da
    tabela; `No` → servidor intacto e a cópia existe; de novo com `Yes` → servidor
    vazio.
  - `a_copy_over_the_limit_is_kept`: cópia com `EDIT_LIMIT + 1` bytes → mensagem `The
    copy is over 1 MiB; not sent. It stays at <copy>` e a cópia existe.
  - `a_file_over_the_limit_is_not_downloaded`: arquivo de `EDIT_LIMIT + 1` bytes → a
    mensagem da tabela e `app.external` é `None`.
  - `the_framed_editor_returns_the_same_way`: `options.editor_in_frame = true` não muda
    nada no teste (o gancho é `after_remote_edit`); chamar `after_remote_edit`
    diretamente depois de escrever na cópia envia igual.

- [ ] **Step 2:** `cargo test --lib remote_machine` (e os nomes acima) → falham.
- [ ] **Step 3:** Implementar.
- [ ] **Step 4:** `cargo test` → passa (inclusive o teste antigo ajustado).
- [ ] **Step 5:** Commit: `Remote edit: E downloads, edits and rewrites the file`.

### Task 3: O `E` do visualizador e o aviso do `O`

**Files:**
- Modify: `src/app/view.rs` (`ViewerAction::Edit`), `src/app/mod.rs` (mensagem do
  `open_after` na janela remota), `src/app/terminal.rs` (`reload_after_edit` não relê
  o visualizador de um arquivo remoto; quem relê é o sucesso do envio)

**Interfaces:**
- Consumes: `edit_remote(path)` (Task 2).
- Produces: `App::reload_remote_view(&mut self, real: &[u8])`, chamado no sucesso do
  envio: se o visualizador mostra esse arquivo, relê-o pelo caminho de leitura remota
  de hoje (`load_viewer_in` com a janela).

Regras:
- `ViewerAction::Edit` num arquivo que não é `on_disk` e a janela ativa é remota:
  `edit_remote(v.path.clone())`. Arquivo de compactado continua `"Only files on disk
  can be edited"`.
- `O` remoto, ao abrir: `Opened a copy; changes stay here (use E to edit on <dest>)`
  para um arquivo; `Opened <n> copies; changes stay here (use E to edit on <dest>)`
  para vários; com erro, o `Error: ...` de hoje no fim.

- [ ] **Step 1: Testes que falham**
  - `e_in_the_viewer_of_a_remote_file_edits_it`: `V` em `b.txt` remoto, `e` →
    `app.external` aponta para a cópia; escreve na cópia, volta, envia; o visualizador
    mostra o texto novo.
  - `o_on_a_remote_machine_says_it_opened_a_copy`: ajustar
    `o_on_a_remote_machine_downloads_first` para a mensagem nova.
- [ ] **Step 2:** rodar → falham.
- [ ] **Step 3:** Implementar.
- [ ] **Step 4:** `cargo test` → passa.
- [ ] **Step 5:** Commit: `Remote edit: E in the viewer; O says it opened a copy`.

### Task 4: Conflito, reenviar e reconectar

**Files:**
- Modify: `src/app/remote_edit.rs`, `src/app/prompts.rs` (`ConfirmKind` novos e as
  respostas), `src/app/remote_cmd.rs` (conectar para uma edição), `src/app/mod.rs`
  (`connecting` ganha o propósito)

**Interfaces:**
- Consumes: Tasks 1 e 2; `Remote::alive`, `Remote::kill_for_tests`.
- Produces:
  - `ConfirmKind::RemoteChanged { edit: usize, resend: bool }`, opções
    `&["Overwrite", "Do not send"]`.
  - `ConfirmKind::UnsentCopy { edit: usize }`, opções
    `&["Send it", "Download again", "Cancel"]`.
  - `pub enum ConnectFor { Pane(usize), Edit(usize) }`; `App::connecting:
    Option<(ConnectFor, Connecting)>`. `poll_connection` com `Edit(i)`: no sucesso,
    troca o `remote` da edição `i` pelo novo `Arc` e segue o envio; na falha, a
    mensagem de falha da Task 2 com o erro de conexão.

Textos:
- Mudou no servidor durante a edição: `<name> changed on <dest> while you edited it.
  Overwrite it?`
- Mudou desde a edição, num reenvio: `<name> changed on <dest> since you opened it (a
  send that failed, or someone else). Overwrite it?`
- `E` com cópia pendente: `<name> has a copy not sent to <dest>. Send it, or download
  again?`
- Reconectando: `Connecting to <dest> to send <name>... (Esc cancels)`.

Regras:
- A comparação é sempre contra `original` (os bytes do primeiro download), também no
  reenvio. `Do not send` mantém a cópia e diz `Not sent. Your copy stays at <copy>`.
- `Download again` apaga a cópia e faz o fluxo da Task 2 do começo.
- `Send it` faz o passo 2 da Task 2 (com as mesmas checagens da cópia).
- Antes de qualquer envio: `remote.alive()` falso → conectar ao mesmo endereço
  (`Connecting::start(remote.address.clone(), ...)`, com o `askpass` de hoje), e o
  envio segue com a conexão nova. Com outra conexão já em curso (`connecting` é
  `Some`): falha com `another connection is being made`.
- Esc durante essa conexão: falha da Task 2 (`Not saved on <dest>: cancelled. Your
  copy stays at <copy>`).

- [ ] **Step 1: Testes que falham**
  - `a_file_changed_on_the_server_asks_before_overwriting`: depois do download, o teste
    escreve `"other\n"` no arquivo do servidor e `"mine\n"` na cópia; a volta pergunta
    (texto acima); `Do not send` → servidor `"other\n"`, cópia existe; `E` de novo →
    pergunta `UnsentCopy`; `Send it` → pergunta `RemoteChanged` com `resend: true`;
    `Overwrite` → servidor `"mine\n"`.
  - `download_again_drops_the_copy`: com cópia pendente, `E` → `Download again` → a
    cópia antiga não existe e a nova tem o conteúdo do servidor.
  - `a_dead_connection_reconnects_to_send`: depois do download, `kill_for_tests`;
    escreve na cópia e volta → `app.connecting` é `Some((ConnectFor::Edit(_), _))` e a
    mensagem é a de reconexão (o `ssh` de verdade não conecta no teste: Esc →
    `Not saved on test@testhost: cancelled. Your copy stays at ...`).
  - `the_window_can_go_elsewhere_while_editing`: depois do download, a janela vai para
    outro lugar (`app.panes[0] = Pane::new(...)` local); a volta envia mesmo assim pela
    conexão que a edição guardou.
- [ ] **Step 2:** rodar → falham.
- [ ] **Step 3:** Implementar; ajustar os usos de `connecting` (`ConnectFor::Pane`).
- [ ] **Step 4:** `cargo test` → passa.
- [ ] **Step 5:** Commit: `Remote edit: changed on the server, unsent copies, reconnecting`.

### Task 5: Manual detalhado, notas e registros

O autor pediu documentação bem detalhada: o manual é também o F1 (`help.rs` inclui
`remote.md`).

**Files:**
- Modify: `docs/manual/remote.md` (seção nova `## Editing a file on the remote
  machine`; tirar "Edit ... not there yet"), `docs/manual/commands.md` (linha
  "Remote machine": só Oops e eXecute), `docs/manual/execute.md` (o `E` remoto, com
  link), `docs/manual/releases.md` (entrada em "0.11.0 (in development)"; se a seção
  não existir no `main`, criá-la como no PR #155), `docs/manual/index.md` (o how-to),
  `BACKLOG.md` (fase 4: Edit feito; Open com volta não), `docs/plans/roadmap.md`,
  `docs/plans/ssh-edit.md` (Estado), `README.md` ("For later", se citar Edit remoto)
- Create: `docs/manual/howto-ssh-edit.md`

A seção de `remote.md` cobre, cada item com o que a tela diz:
1. O que acontece, passo a passo (cópia, editor, volta, regravação, conferência).
2. Por que regravar o próprio arquivo: dono, grupo, modo, SELinux, hard links e links
   ficam; o que isso custa (não é atômico) e por que o limite de 1 MiB existe.
3. Links simbólicos: edita-se o alvo; a linha de estado diz o caminho real.
4. O editor precisa esperar: `code --wait`, `subl -w`, `gedit -s`; o que acontece se
   não esperar.
5. Mudou no servidor enquanto você editava: a pergunta e as duas escolhas.
6. Quando o envio falha: onde fica a cópia, `E` de novo (Send it / Download again /
   Cancel), o que acontece ao sair do Xylem (a cópia vai embora com o `run_dir`).
7. Conexão que caiu: a reconexão e a senha.
8. Permissões: o login grava, sem `sudo`; como root funciona em tudo, com outro login
   o erro aparece no envio.
9. A cópia e segredos: `0600`, pasta privada, apagada quando o envio é conferido.
10. O `O`: abre uma cópia, nada volta.
11. Contêineres: igual, pelo `sftp-server` do contêiner.
12. Tabela das mensagens (a da Task 2 e a da Task 4) com o que cada uma quer dizer.

`howto-ssh-edit.md`: "Edit a config file on a server" — conectar com `L`
(`root@host:/etc/nginx`), `E`, editar, sair, ler `Saved`, testar a config
(`nginx -t` no shell remoto, Alt+X), e o que fazer se
aparecer `Not saved`.

- [ ] **Step 1:** Escrever as páginas e conferir cada mensagem citada contra o código
  (`grep` de cada texto em `src/app/remote_edit.rs`).
- [ ] **Step 2:** `cargo test` (o help embute o manual; os testes do help passam).
- [ ] **Step 3:** Commit: `Remote edit: manual, how-to and release notes`.

### Task 6: Aviso ao sair com cópia não enviada (decisão do autor, 2026-12-02)

**Files:**
- Modify: `src/app/commands.rs` e `src/app/prompts.rs` (Quit, QuitChangeDir e o
  "Quit?" confirmado), `src/app/remote_edit.rs` (contagem e a pasta `edit-<n>`),
  `src/app/tests.rs`, `docs/manual/remote.md`, `docs/manual/howto-ssh-edit.md` (se
  citar a saída), `docs/plans/ssh-edit.md`

**Interfaces:**
- Produces: `App::unsent_copies(&self) -> usize`: edições em `remote_edits` cuja cópia
  existe e não foram conferidas no servidor, mais a de uma reconexão para enviar em
  curso (contada uma vez).
- `ConfirmKind::QuitUnsent { change_dir: Option<PathBuf> }`, opções `YES_NO`.

Regras:
- Envio em curso: continua recusado como hoje (`Sending <name> to <dest>; quit when it
  is saved`), antes de qualquer pergunta.
- Senão, com `unsent_copies() > 0`, Quit e QuitChangeDir perguntam, no lugar da
  pergunta "Quit?" de hoje (uma pergunta só, mesmo com `confirm_quit` ligado):
  `1 edited copy was not sent to the remote machine and will be lost. Quit anyway?` /
  `<n> edited copies were not sent to the remote machine and will be lost. Quit
  anyway?`. `Yes` sai (QuitChangeDir com o diretório), `No` não faz nada.
- Um "Quit?" respondido Yes depois que surgiu uma cópia não enviada (pergunta feita
  antes) também passa por essa pergunta.
- A pasta da cópia: `edit-<n>` criada com `create_dir` (falha se existir) e `n`
  aumentado até dar certo, para nunca reaproveitar a pasta de outra edição (os testes
  rodam em paralelo no mesmo `run_dir`; o teste `download_again_drops_the_copy` falhava
  às vezes por isso).

- [ ] **Step 1: Testes que falham**
  - `quitting_with_an_unsent_copy_asks_first`: uma edição cuja cópia ficou (envio
    recusado por "Do not send" ou falha); `q` → `app.confirm` com o texto de 1 cópia;
    `n` → não sai e a cópia existe; `q`, `y` → `should_quit`.
  - `quitting_with_two_unsent_copies_says_two`: texto com `2 edited copies`.
  - `quitting_without_unsent_copies_is_as_before`: sem edições, o comportamento de hoje
    (com e sem `confirm_quit`).
  - `copy_folders_never_collide`: duas `App` no mesmo processo baixam ao mesmo tempo;
    as pastas das cópias são diferentes.
- [ ] **Step 2:** rodar → falham.
- [ ] **Step 3:** Implementar; manual (`remote.md`, seção de edição: o que acontece ao
  sair) e `ssh-edit.md`.
- [ ] **Step 4:** `cargo test` três vezes seguidas sem falha.
- [ ] **Step 5:** Commit: `Remote edit: warn before quitting with unsent copies`.
