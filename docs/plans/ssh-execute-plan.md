# eXecute na máquina remota — plano de implementação

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `X` numa janela remota (ssh ou `docker://`) roda a linha digitada no servidor, na pasta da janela, como o `X` local.

**Architecture:** `shell.rs` ganha as aspas do `sh` para o servidor e a troca de `%f`/`%t`/`%d` com caminhos do servidor; `Remote::execute_command` monta `ssh -t ... '<script em octal>'` ou `docker exec -it ... sh -c ...`; `External` passa a poder rodar um programa com argumentos (sem shell local); o app tira a recusa, monta o `External` remoto e relê as janelas remotas na volta.

**Tech Stack:** Rust; o `ssh`/`docker` do usuário; testes com `remote::for_tests` (sftp-server local).

**Spec:** [ssh-execute.md](ssh-execute.md)

## Global Constraints

- Branch `ssh-execute`, criada de `origin/main`. A branch `ssh-edit` (PR #156) **não** está nela: não existem aqui `src/app/remote_edit.rs`, `after_remote_editor` nem `docs/manual/howto-ssh-edit.md`. Quem fizer o merge por último resolve os conflitos (`after_external`, `refusal`, `remote.md`, BACKLOG, README).
- Antes de cada commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (com `XDG_CACHE_HOME=$HOME/.cache` se um teste de UI falhar por caminho longo).
- Arquivos temporários só em `~/.cache/xt-dev/`, nunca em `/tmp`.
- Commits com o e-mail `16240275+andrelnfernandes@users.noreply.github.com`, **sem** linha `Co-Authored-By`. Push e PR só com autorização do autor.
- Texto do repositório (código, manual, mensagens) em inglês; `docs/plans` em português.
- O CI roda no Windows: nada só-Unix sem `#[cfg(unix)]`, e nenhum item `#[cfg(test)]` usado só por testes Unix sem `#[cfg(all(test, unix))]`.
- Mensagens fixadas pelo spec (texto exato):
  - recusa que sobra: `Not yet on a remote machine: archives and Batch come later`
  - servidor Windows: `eXecute needs a Unix shell on the remote machine`
  - nome com NUL: `A name with a NUL byte cannot go into a command`
  - código 255 remoto: `Command finished with exit status: 255 (also ssh's own code: the connection may have failed)`
- Script ssh: `cd '<pasta>' || exit 1; <linha>`, codificado como `exec sh -c 'eval "$(printf "%b" "<octal>")"'`, onde `<octal>` é cada byte do script como `\0` + três dígitos octais (`c` → `\0143`).
- Docker: `sh -c 'cd "$1" || exit 1; eval "$2"' sh <pasta> <linha>`, com `-it` e o `-u` da conexão (via `Address::docker`).

## Review Focus

1. Nome de arquivo do servidor com `'`, `$`, `;`, crase, `\`, quebra de linha ou bytes não UTF-8 em `%f`/`%t`/`%d`: chega ao comando como o mesmo nome, uma palavra — Task 1 e Task 2 (teste que roda o script).
2. Shell de login que não é `sh` (`bash`, `zsh`, `fish`): o argumento do ssh dá o mesmo resultado — Task 2 (teste por shell instalado).
3. A pasta da janela foi apagada por outro: o comando não roda — Task 2 e Task 3.
4. Janelas divididas, as duas na mesma máquina: as duas relidas na volta; uma janela local ao lado não é afetada — Task 3.
5. Rodar Xylem no Windows contra servidor Linux: as aspas são as do `sh`, não as do `cmd` — Task 1 (função sem `cfg`, testada em todo SO).

---

### Task 1: aspas do `sh` e troca de `%` com caminhos do servidor

**Files:**
- Modify: `src/shell.rs` (perto de `expand`, linha ~255)
- Test: `src/shell.rs` (módulo de testes que roda em todo SO; o atual é `#[cfg(all(test, unix))]` — crie `#[cfg(test)] mod remote_tests` se preciso)

**Interfaces:**
- Produces:
  - `pub fn sh_quote(s: &[u8]) -> Vec<u8>` — aspas simples do `sh` em qualquer SO (`it's` → `'it'\''s'`). O `quote` Unix atual passa a chamá-la.
  - `pub fn expand_remote(template: &str, file: Option<&[u8]>, tagged: &[Vec<u8>], dir: &[u8]) -> Result<Vec<u8>, String>` — mesmas regras de `%f`, `%t`, `%d`, `%%` (e `%` desconhecido) que `expand`, com `sh_quote`; `Err("A name with a NUL byte cannot go into a command")` se qualquer caminho usado tiver byte 0.

- [ ] **Step 1: Testes que falham**

```rust
#[test]
fn sh_quote_is_the_same_on_every_system() {
    assert_eq!(sh_quote(b"it's"), b"'it'\\''s'".to_vec());
    assert_eq!(sh_quote(b""), b"''".to_vec());
}

#[test]
fn remote_expansion_quotes_server_paths() {
    let line = expand_remote("ls %f %t %d 100%%", Some(b"/etc/a b"),
        &[b"/x/it's".to_vec(), b"/x/\xff$y".to_vec()], b"/etc").unwrap();
    assert_eq!(line, b"ls '/etc/a b' '/x/it'\\''s' '/x/\xff$y' '/etc' 100%".to_vec());
}

#[test]
fn a_nul_in_a_server_name_refuses_the_command() {
    let err = expand_remote("cat %f", Some(b"/etc/a\0b"), &[], b"/etc").unwrap_err();
    assert_eq!(err, "A name with a NUL byte cannot go into a command");
    // Not used by the line: no refusal.
    assert!(expand_remote("uptime", Some(b"/etc/a\0b"), &[], b"/etc").is_ok());
}
```

- [ ] **Step 2:** `cargo test --bin xy remote_expansion sh_quote a_nul_in` → falha (funções não existem).
- [ ] **Step 3:** implemente; compartilhe o laço de `expand` com `expand_remote` (um laço genérico que recebe a função de aspas) em vez de duplicá-lo.
- [ ] **Step 4:** os testes passam; `cargo test --bin xy shell::` inteiro passa.
- [ ] **Step 5:** commit `eXecute: shell quoting and % expansion for paths on a remote machine`.

### Task 2: `Remote::execute_command`

**Files:**
- Modify: `src/remote/mod.rs` (ao lado de `terminal_command`, linha ~674)
- Test: `src/remote/mod.rs` (testes existentes perto da linha 876)

**Interfaces:**
- Consumes: nada da Task 1 (recebe a linha já expandida).
- Produces:
  - `pub fn execute_command(&self, dir: &Path, line: &[u8]) -> Result<(OsString, Vec<OsString>), String>` — `dir` é um caminho da árvore da janela; `Err("eXecute needs a Unix shell on the remote machine")` se `is_windows()`; `Err` da mensagem de NUL se a pasta remota tiver byte 0.
  - `pub(crate) fn encoded_script(script: &[u8]) -> String` — `exec sh -c 'eval "$(printf "%b" "<octal>")"'`.
  - As opções de ssh comuns a `terminal_command` e `execute_command` (ServerAlive, `-p`, ControlMaster/ControlPath) saem para um `fn ssh_args(&self) -> Vec<String>` usado pelos dois.

- [ ] **Step 1: Testes que falham**

```rust
#[test]
fn execute_over_ssh_sends_one_encoded_argument() {
    // Same setup as the terminal test (~line 876).
    let (program, args) = remote.execute_command(&dir, b"nginx -t").unwrap();
    assert_eq!(program, ssh_program());
    assert!(args.iter().any(|a| a == "-t"));
    let last = args.last().unwrap().to_str().unwrap();
    assert!(last.starts_with("exec sh -c 'eval \"$(printf \"%b\" \"\\0"), "{last}");
    assert!(last.is_ascii() && !last.contains("nginx"));
}

#[cfg(unix)]
#[test]
fn the_encoded_script_runs_the_same_in_every_login_shell() {
    // In a folder under ~/.cache/xt-dev with a name holding ' $ ; ` \ and a newline.
    let script = /* b"cd '<that folder, sh_quote>' || exit 1; printf '%s\n' \"$PWD\" > out" */;
    for sh in ["sh", "bash", "dash", "zsh", "fish"] {
        // Skip a shell that is not installed.
        // Run `<sh> -c <encoded_script(script)>`; `out` holds the folder's path.
    }
}

#[cfg(unix)]
#[test]
fn a_folder_that_is_gone_runs_nothing() {
    // encoded_script(b"cd '<missing>' || exit 1; touch made") run with sh:
    // exit status 1 and no `made` anywhere.
}

#[test]
fn execute_is_refused_on_a_windows_server() { /* is_windows() root → the Err text */ }

#[test]
fn execute_in_a_container_passes_folder_and_line_as_arguments() {
    // via Docker: program == docker_program(); args end with
    // ["sh", "-c", "cd \"$1\" || exit 1; eval \"$2\"", "sh", "<folder>", "<line>"]
    // and contain "-it".
}
```

- [ ] **Step 2:** `cargo test --bin xy remote::tests::execute` e os outros → falham.
- [ ] **Step 3:** implemente; no Unix, os argumentos do docker vêm dos bytes (`OsStr::from_bytes`); no Windows, `String::from_utf8_lossy` como já faz o `terminal_command`.
- [ ] **Step 4:** passam; os testes do `terminal_command` continuam passando.
- [ ] **Step 5:** commit `eXecute: the command that runs a line on a remote machine or container`.

### Task 3: `X` nas janelas remotas

**Files:**
- Modify: `src/shell.rs` (`External`, `command_with_theme`, `program_name`), `src/app/commands.rs` (`refusal`, ~linha 500), `src/app/prompts.rs` (`PromptKind::Execute`, ~linha 887), `src/app/terminal.rs` (`after_external`, ~linha 211), e os outros lugares que constroem `External { .. }` (7 hoje: `grep -rn "External {" src`).
- Test: `src/app/tests.rs` (perto dos testes remotos `#[cfg(unix)]` que usam `remote::for_tests`)

**Interfaces:**
- Consumes: `expand_remote` (Task 1), `Remote::execute_command` (Task 2).
- Produces:
  - `External.program: Option<(OsString, Vec<OsString>)>` — quando `Some`, `command_with_theme` roda esse programa com esses argumentos (sem `sh -c`), no `cwd` (a pasta atual do processo Xylem, pois a pasta remota não existe aqui); `program_name` dá o nome do programa (`ssh`, `docker`).
  - `pub fn remote_command(program: OsString, args: Vec<OsString>) -> External` em `shell.rs`, com `wait: true`.

- [ ] **Step 1: Testes que falham**

```rust
#[cfg(unix)]
#[test]
fn execute_on_a_remote_window_builds_the_remote_command() {
    // App on remote::for_tests(dir); cursor on "a b"; X "cat %f" + Enter.
    // app.external is Some, with program == Some(("ssh"-ish, args)) and the
    // last argument decodes (octal) to:
    //   cd '<remote dir>' || exit 1; cat '<remote dir>/a b'
}

#[cfg(unix)]
#[test]
fn after_a_remote_execute_the_window_shows_what_it_made() {
    // Run the decoded script with `sh -c` locally (the test server serves a
    // local folder): "touch new" → after_external(Ok(status)) → "new" is listed.
}

#[cfg(unix)]
#[test]
fn a_split_screen_rereads_both_remote_windows_and_leaves_the_local_one() {}

#[cfg(unix)]
#[test]
fn exit_255_on_a_remote_window_says_ssh_failed() {
    // after_external with status 255 → the exact 255 message of Global Constraints.
}

#[test]
fn batch_and_alt_o_stay_refused_on_a_remote_window() {
    // refusal(Command::Batch / TerminalTagged / CreateArchive) ==
    // "Not yet on a remote machine: archives and Batch come later";
    // refusal(Command::Execute) == None.
}
```

  Para decodificar o octal nos testes, um helper de teste (`fn decode_script(arg: &str) -> Vec<u8>`) em `tests.rs`, `#[cfg(all(test, unix))]` se só testes Unix o usam.

- [ ] **Step 2:** os testes falham.
- [ ] **Step 3:** implemente:
  - `refusal`: tire `Command::Execute` de `remote_writes` e troque a mensagem.
  - `PromptKind::Execute`: com `self.remote` presente, os caminhos do servidor vêm de `remote.remote_path(..)`; `expand_remote` e `execute_command`; erro de qualquer um vira `Err(msg)` do prompt (mensagem na barra, nada roda). Sem remoto, nada muda.
  - `after_external`: se o `External` que voltou era remoto, mensagem de 255 como no spec e `rescan_everywhere` com a pasta atual de cada janela remota da mesma máquina (`watched_dirs` deixa as remotas de fora). Guarde num campo (`self.external_remote: bool` ou equivalente) o que `after_external` precisa saber.
- [ ] **Step 4:** testes passam; suíte inteira passa.
- [ ] **Step 5:** commit `eXecute on remote windows: the line runs on the server, in the window's folder`.

### Task 4: documentação e registros

**Files:**
- Modify: `docs/manual/remote.md` (tira "eXecute is not there yet", linha ~79; seção nova), `docs/manual/execute.md` (parágrafo "On a remote machine" na seção eXecute), `docs/manual/commands.md` (onde X aparece com restrição remota, se aparecer), `docs/manual/releases.md` (entrada da próxima versão, como as outras não lançadas), `src/app/context_help.rs` (se houver âncora para a seção nova), `BACKLOG.md` ("Still to do: eXecute over ssh"), `docs/plans/roadmap.md`, `README.md` ("Next"), `docs/plans/ssh-execute.md` (Estado: implementado).

- [ ] **Step 1:** seção `## Running a command on the remote machine` em `remote.md`, no tom do resto do manual: os exemplos do spec (`nginx -t && systemctl reload nginx`, `sshd -t`, `systemctl restart %f`, `chmod 640 %t`); roda no servidor, na pasta da janela, como o usuário do login (root se entrou como root); `%f`/`%t`/`%d` são caminhos do servidor, com aspas; a linha roda com `sh`; pasta apagada não roda nada; o 255; a releitura das janelas; senha (Linux/macOS reaproveitam a conexão; Windows pergunta no terminal); `docker://` (usuário do `exec`); servidor Windows recusado; Batch, Alt+O e arquivos compactados ainda não. Um parágrafo curto em `execute.md` com link para ela.
- [ ] **Step 2:** registros: BACKLOG ("Still to do: Git over ssh, periodic refresh instead of inotify"), roadmap, README, spec "Estado: implementado em <data> (branch `ssh-execute`)". O passo "valide com X" do `howto-ssh-edit.md` fica para o merge com a `ssh-edit` (o arquivo não existe nesta branch) — anote isso no spec.
- [ ] **Step 3:** `cargo test` (há testes que conferem links e âncoras do manual) passa.
- [ ] **Step 4:** commit `eXecute on remote machines: manual and records`.
