# JFC: plano de implementação

> **Para agentes:** SUB-SKILL OBRIGATÓRIA: superpowers:subagent-driven-development (recomendada) ou superpowers:executing-plans, tarefa por tarefa. Os passos usam caixas (`- [ ]`).

**Objetivo:** `J` na janela de arquivos compara o conteúdo de dois arquivos, lado a lado, mostrando o que mudou entre as duas versões.

**Arquitetura:** um módulo puro `src/compare.rs` calcula o diff (linhas pelo crate `similar`, palavras e bytes por código próprio), com limites e prazo. Cada lado é lido por um `Viewer`, como o `V` leria, sem o texto em janelas. Um estado novo do `App`, `compare: Option<CompareView>`, guarda os dois lados e o resultado; o cálculo roda numa thread, e `ui.rs` desenha as duas colunas.

**Tecnologia:** Rust 2024, ratatui 0.30, `similar` 3.2 (só a feature `std`).

**Spec:** [docs/plans/jfc.md](jfc.md) (aprovada em 2026-12-01). A spec manda; este plano argumenta a partir dela.

## Restrições globais

- Os dois arquivos são hostis: nenhum tamanho, contagem ou linha do arquivo reserva memória sem teto; nada de `panic`, `unwrap` em dado de fora, nem trabalho quadrático sem prazo.
- Dependência nova só o `similar = { version = "3.2", default-features = false, features = ["std"] }`. **Desvio consciente da spec:** ela citava as features `text` e `inline`; o plano usa só `capture_diff_slices_deadline` sobre fatias de linhas e de palavras, que não precisam delas. Sem C, sem outras dependências.
- Prazo do diff de linhas: `DIFF_TIME = 3 s`. Linhas por lado: `MAX_LINES = 1_000_000`. Diff por palavras só em linhas de até `INLINE_MAX_CHARS = 10_000` caracteres, com prazo `INLINE_TIME = 50 ms` por linha e `INLINE_BUDGET = 500 ms` no total.
- Cada lado segue o limite do visualizador (`viewer_max_size`; remoto até `viewer::MAX_BYTES`). Nunca o texto em janelas.
- Nunca dizer "iguais" sem os dois lados lidos inteiros e sem diff aproximado.
- Caracteres de controle e de direção aparecem como o visualizador já mostra (`·`).
- Texto do programa e comentários em inglês, no estilo dos relatórios existentes; testes em `#[cfg(test)] mod tests` no mesmo arquivo.
- Temporários de teste com `tempfile`; nada em `/tmp` à mão.
- Antes de cada commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (se um teste de UI falhar por caminho longo, `XDG_CACHE_HOME=$HOME/.cache cargo test`).
- Manual: só o inglês durante o desenvolvimento.

## Foco da revisão

1. Par de arquivos feito para o pior caso do diff (muitas linhas iguais repetidas, ordem embaralhada): a tela não trava, o resultado sai em até ~3 s marcado como aproximado. Teste na Tarefa 1.
2. Um lado cortado pelo limite de leitura: nada depois do corte aparece como inserido, e nunca "iguais". Teste na Tarefa 1.
3. Linha de vários MiB, ou milhões de linhas curtas: sem diff por palavras na linha longa, corte em `MAX_LINES` com aviso. Teste na Tarefa 2 e na Tarefa 1.
4. Diferença só invisível (espaço no fim, CRLF × LF, caractere bidi): a linha aparece alterada e o aviso certo sai. Teste na Tarefa 1 e na Tarefa 6.
5. Esc no meio do cálculo e reabrir em seguida: a thread antiga não escreve no estado novo. Teste na Tarefa 5.

---

### Tarefa 1: o diff de linhas

**Arquivos:**
- Modificar: `Cargo.toml` (dependência), `src/main.rs` (`mod compare;`)
- Criar: `src/compare.rs`

**Interfaces:**
- Produz:
  - `pub const DIFF_TIME: Duration`, `MAX_LINES: usize`, `INLINE_MAX_CHARS: usize`, `INLINE_TIME: Duration`, `INLINE_BUDGET: Duration`.
  - `pub enum Kind { Same, Removed, Added, Changed }`
  - `pub struct Row { pub left: Option<usize>, pub right: Option<usize>, pub kind: Kind }` (índices de linha de cada lado; `None` = preenchimento).
  - `pub struct Diff { pub rows: Vec<Row>, pub approximate: bool, pub removed: usize, pub added: usize, pub changed: usize, pub hunks: Vec<usize> /* índice em rows de cada trecho */, pub only: Option<Only>, pub horizon: Option<(usize, usize)> /* até onde se comparou, quando um lado foi cortado */ }`
  - `pub enum Only { LineEnds, TrailingSpace }`
  - `pub struct SideText<'a> { pub lines: &'a [String], pub cut: bool }`
  - `pub fn diff_lines(left: SideText<'_>, right: SideText<'_>, deadline: Instant) -> Diff`
  - `impl Diff { pub fn identical(&self) -> bool }`: verdadeiro só se não há mudança, não é aproximado, nenhum lado cortado.

- [ ] **Passo 1: testes que falham** (em `src/compare.rs`)

```rust
fn s(v: &[&str]) -> Vec<String> { v.iter().map(|x| x.to_string()).collect() }
fn far() -> Instant { Instant::now() + Duration::from_secs(60) }
fn side(l: &[String]) -> SideText<'_> { SideText { lines: l, cut: false } }

#[test]
fn equal_files_are_identical() {
    let a = s(&["x", "y"]);
    let d = diff_lines(side(&a), side(&a), far());
    assert!(d.identical());
    assert_eq!((d.removed, d.added, d.changed), (0, 0, 0));
}

#[test]
fn a_changed_line_pairs_left_and_right() {
    let (a, b) = (s(&["a", "b", "c"]), s(&["a", "B", "c", "d"]));
    let d = diff_lines(side(&a), side(&b), far());
    assert_eq!(d.rows[1], Row { left: Some(1), right: Some(1), kind: Kind::Changed });
    assert_eq!(d.rows[3], Row { left: None, right: Some(3), kind: Kind::Added });
    assert_eq!((d.changed, d.added, d.removed), (1, 1, 0));
    assert_eq!(d.hunks, vec![1, 3]); // separados pela linha "c"
}

#[test]
fn a_cut_side_is_compared_only_to_its_horizon() {
    let a = s(&["1", "2"]);
    let b = s(&["1", "2", "3", "4"]);
    let d = diff_lines(SideText { lines: &a, cut: true }, side(&b), far());
    assert_eq!(d.added, 0, "nothing past the cut shows as inserted");
    assert_eq!(d.horizon, Some((2, 2)));
    assert!(!d.identical());
}

#[test]
fn only_line_ends_or_trailing_space_is_said() {
    let (a, b) = (s(&["x\r", "y"]), s(&["x", "y"]));
    assert_eq!(diff_lines(side(&a), side(&b), far()).only, Some(Only::LineEnds));
    let (a, b) = (s(&["x  ", "y"]), s(&["x", "y"]));
    assert_eq!(diff_lines(side(&a), side(&b), far()).only, Some(Only::TrailingSpace));
}

#[test]
fn past_the_deadline_the_diff_is_approximate_and_still_correct() {
    // 20.000 linhas embaralhadas de um lado, outra ordem do outro
    let a: Vec<String> = (0..20_000).map(|i| format!("{}", (i * 7919) % 20_000)).collect();
    let b: Vec<String> = (0..20_000).map(|i| format!("{}", (i * 104_729) % 20_000)).collect();
    let t = Instant::now();
    let d = diff_lines(side(&a), side(&b), Instant::now() + Duration::from_millis(50));
    assert!(t.elapsed() < Duration::from_secs(2));
    assert!(d.approximate);
    // correto: refazer b a partir de a e das linhas
    let rebuilt: Vec<&str> = d.rows.iter().filter_map(|r| r.right.map(|i| b[i].as_str())).collect();
    assert_eq!(rebuilt.len(), b.len());
}

#[test]
fn more_than_max_lines_is_cut_and_said() {
    let a: Vec<String> = vec!["x".into(); MAX_LINES + 5];
    let d = diff_lines(side(&a), side(&a), far());
    assert!(d.horizon.is_some());
    assert!(!d.identical());
}
```

- [ ] **Passo 2:** `cargo test compare::` falha (módulo não existe).

- [ ] **Passo 3: implementar** `diff_lines` com `similar::capture_diff_slices_deadline(Algorithm::Myers, &left[..h], &right[..h2], Some(deadline))`.
  - Horizonte: lado cortado → o outro lado vai só até o mesmo número de linhas; acima de `MAX_LINES` os dois são cortados ali.
  - `DiffOp::Replace` pareia linha a linha como `Changed`; as que sobram viram `Removed`/`Added`.
  - `approximate = Instant::now() >= deadline` ao fim do cálculo.
  - `hunks`: o índice em `rows` da primeira linha de cada sequência contínua de linhas não `Same`.
  - `only`: só quando há diferença, as contagens batem e todo par difere só em `\r` final (`LineEnds`) ou em espaço/tab no fim (`TrailingSpace`). Uma passada linear.

- [ ] **Passo 4:** `cargo test compare::` passa.

- [ ] **Passo 5: commit** `Compare: the line diff, bounded`.

### Tarefa 2: as palavras que mudaram dentro da linha

**Arquivos:** `src/compare.rs`

**Interfaces:**
- Consome: as constantes da Tarefa 1.
- Produz: `pub struct Inline { pub left: Vec<Range<usize>>, pub right: Vec<Range<usize>> }` (intervalos em bytes, sempre em fronteira de `char`), e `pub fn inline(old: &str, new: &str, deadline: Instant) -> Option<Inline>` (`None` quando uma das linhas passa de `INLINE_MAX_CHARS` ou o prazo acabou: a linha inteira fica marcada).

- [ ] **Passo 1: testes**

```rust
#[test]
fn inline_marks_only_the_changed_word() {
    let i = inline("listen 80;", "listen 443 ssl;", far()).unwrap();
    assert_eq!(&"listen 80;"[i.left[0].clone()], "80");
    assert!(i.right.iter().any(|r| &"listen 443 ssl;"[r.clone()] == "443"));
}

#[test]
fn inline_respects_char_boundaries() {
    let i = inline("ação", "acão", far()).unwrap();
    for r in i.left.iter().chain(&i.right) { let _ = &"ação"[..].get(r.clone()); }
    assert!(i.left.iter().all(|r| "ação".is_char_boundary(r.start) && "ação".is_char_boundary(r.end)));
}

#[test]
fn a_huge_line_gets_no_inline_diff() {
    let long = "a ".repeat(INLINE_MAX_CHARS);
    assert!(inline(&long, "b", far()).is_none());
}
```

- [ ] **Passo 2:** falha.
- [ ] **Passo 3:** tokens = sequências de alfanuméricos/`_`, de espaço, ou um caractere de pontuação cada (sem Unicode segmentation); `capture_diff_slices_deadline` sobre os tokens; juntar intervalos vizinhos.
- [ ] **Passo 4:** passa.
- [ ] **Passo 5: commit** `Compare: the words that changed within a line`.

### Tarefa 3: binários

**Arquivos:** `src/compare.rs`

**Interfaces:**
- Produz: `pub enum Bytes { Equal { size: u64 }, Differ { at: u64, left: u64, right: u64 }, Stopped { at: u64 } }` e `pub fn compare_bytes(a: &mut dyn Read, b: &mut dyn Read, stop: &AtomicBool) -> io::Result<Bytes>` (blocos de 64 KiB, sem limite de tamanho, olha `stop` a cada bloco; `left`/`right` são os tamanhos se conhecidos ao fim da leitura, lendo o resto só para contar).

- [ ] **Passo 1: testes** `equal_bytes`, `differs_at_first_byte_changed` (`at == 70_000` num par de 100.000 bytes), `one_is_a_prefix_of_the_other` (`at == len do menor`), `stop_flag_stops` (`Stopped`).
- [ ] **Passo 2–4:** falha, implementa, passa.
- [ ] **Passo 5: commit** `Compare: binary files, the first byte that differs`.

### Tarefa 4: ler um lado como o V leria

**Arquivos:** `src/app/view.rs`, `src/viewer.rs`

**Interfaces:**
- Produz:
  - `App::load_side(&self, pane: usize, path: PathBuf, size: u64) -> io::Result<Viewer>`: como `load_viewer`, mas com o `remote`/`archive` da janela `pane` (não da ativa) e `load.in_background = false` (lê inteiro até o limite; sem janela, sem espiar tabela).
  - `Viewer::text_lines(&self) -> Option<&[String]>` (ou o tipo de linhas que `Text` guarda; `None` quando o arquivo abre em hex ou não tem texto próprio, como Office).
  - `Viewer::was_cut(&self) -> bool` (leu menos que o arquivo, incluindo a descompressão cortada).
  - `Viewer::next_charset(&mut self)` já existente por `O` (usar o mesmo método).

- [ ] **Passo 1: testes** em `src/app/tests.rs`:
  - `load_side_reads_a_big_file_whole_up_to_the_limit`: arquivo de 20 MiB em disco (acima de `text_window::window_over()`), limite 32 MiB → `text_lines()` tem todas as linhas, `was_cut()` falso.
  - `load_side_reads_from_the_other_window_archive`: janela 1 dentro de um ZIP de teste, janela 0 em disco → lê a entrada do ZIP.
  - `a_binary_side_has_no_text_lines`.
- [ ] **Passo 2–4:** falha, implementa (refatorar `load_viewer_with` para receber a `&Pane`), passa.
- [ ] **Passo 5: commit** `Compare: read each side as V would, from its own window`.

### Tarefa 5: o estado da comparação e o cálculo em segundo plano

**Arquivos:**
- Criar: `src/app/compare_cmd.rs` (registrar em `src/app/mod.rs`)
- Modificar: `src/app/mod.rs` (campo `pub compare: Option<CompareView>`; o tick chama `poll_compare`)

**Interfaces:**
- Consome: Tarefas 1–4.
- Produz:
  - `pub struct CompareView { pub sides: [Viewer; 2], pub focus: usize, pub result: CompareState, pub top: usize, pub sub_top: usize, pub left: usize, pub wrap: bool, pub note: Option<String>, job: Option<CompareJob> }`
  - `pub enum CompareState { Working, Lines(Diff), Bytes(compare::Bytes), Stopped }`
  - `App::open_compare(&mut self, left: (usize, PathBuf, u64), right: (usize, PathBuf, u64))` (janela, caminho, tamanho).
  - `App::poll_compare(&mut self) -> bool` (algo novo para mostrar).
  - `App::compare_key(&mut self, key: KeyEvent)`.
- Teclas (decisões da spec e minhas):
  - `}` `{` próxima e anterior diferença (`Diff::hunks`); setas, PgUp/PgDn, Home/End rolam os dois lados juntos.
  - `Tab` muda o foco (para `O` e para onde a busca começa); `S` troca os lados e refaz o diff.
  - `O` troca a codificação do lado em foco e refaz o diff.
  - `W` quebra as linhas.
  - Esc com `Working`: abandona o cálculo (`Stopped`, nota "Comparison stopped"); Esc com qualquer outro estado fecha.
- O cálculo: uma thread recebe cópias das linhas (`Vec<String>`) e devolve por `mpsc`; o `CompareJob` leva um número de geração, e um resultado de geração antiga é descartado. O prazo `DIFF_TIME` garante que a thread termina; o `AtomicBool` de parada vale para a comparação de bytes.

- [ ] **Passo 1: testes** em `src/app/compare_cmd.rs`:
  - `opens_and_finishes`: dois arquivos pequenos, `poll_compare` até `Lines`, `changed == 1`.
  - `esc_while_working_stops_and_a_new_compare_ignores_the_old_thread`: abre, Esc (estado `Stopped`), reabre outro par; o resultado que chega da primeira thread não muda o segundo.
  - `swap_sides_recomputes`: `S` → `removed` e `added` trocados.
  - `braces_go_to_the_next_hunk`.
  - `a_binary_pair_compares_bytes`.
- [ ] **Passo 2–4:** falha, implementa, passa.
- [ ] **Passo 5: commit** `Compare: the view's state and its background diff`.

### Tarefa 6: a tela

**Arquivos:** `src/ui.rs` (`fn draw_compare`, chamada como `draw_viewer` é quando `app.compare` existe)

**Interfaces:**
- Consome: `CompareView`, `Diff`, `compare::inline`.
- Layout (spec, seção "A tela"): duas colunas iguais separadas por `│`; cabeçalho de cada uma com nome, tamanho, data e codificação (quando não UTF-8); número da linha de cada lado; preenchimento `┄` onde um lado não tem linha; rodapé com `N differences: −R +A ~C`, `} next  { previous  Tab side  S swap  Esc`.
- Cores: as do patch (`Color::Red` tirado, `Color::Green` inserido); dentro de linha `Changed`, os intervalos de `inline` em vermelho/verde com fundo, o resto na cor do texto; `inline` calculado só para as linhas visíveis, com `INLINE_BUDGET` por quadro.
- Notas e cabeçalho: `Comparing…` (Working), `Comparison stopped`, `(approximate: took too long)`, `(compared up to line N: a side was cut)`, `Files are identical (N lines)`, `Identical except line ends (CRLF/LF)`, `Identical except trailing spaces`, e para binários `Binary files are identical (N bytes)` / `Binary files differ at byte N (sizes L and R)`.
- Texto limpo como no visualizador (`·` para controles e bidi); espaço no fim de uma linha alterada mostrado como `·` em cor de diferença.

- [ ] **Passo 1: testes** com o `TestBackend` como os de `draw_viewer` em `src/ui.rs`: `draws_two_columns_with_padding`, `identical_says_so`, `trailing_space_on_a_changed_line_is_visible`, `bidi_control_shows_as_dot`, `wrap_keeps_rows_aligned` (uma linha longa à esquerda: a direita ganha preenchimento até a mesma altura).
- [ ] **Passo 2–4:** falha, implementa, passa.
- [ ] **Passo 5: commit** `Compare: two columns on screen`.

### Tarefa 7: `J` e a escolha dos arquivos

**Arquivos:** `src/input.rs` (`Command::Jfc`), `src/keymap.rs` (`J` em `Focus::Files`), `src/app/commands.rs`, `src/app/compare_cmd.rs`, `src/app/prompts.rs` (`PromptKind::CompareWith { left: (usize, PathBuf, u64) }`), `src/picker.rs` (modo arquivo), `src/help.rs` ou onde a ajuda de teclas lista os comandos.

**Interfaces:**
- Regras (spec, "Qual arquivo entra"):
  1. Exatamente dois marcados na lista (`tagged_items`, que já cobre Branch e Showall): o de data de modificação mais antiga à esquerda.
  2. Senão, tela dividida: o atual à esquerda, e na direita o de mesmo nome no diretório atual da outra janela, se existir.
  3. Senão (ou se o de mesmo nome não existe): `PromptKind::CompareWith` com o diretório atual preenchido; F2 abre o `Picker` em modo arquivo (`Picker::for_file(...)`: Enter num arquivo escolhe o arquivo; só disco, nas duas janelas).
  - Marcados 1 ou 3+: mensagem `Tag two files to compare them, or use J on one` e segue a regra 2/3 com o atual.
- [ ] **Passo 1: testes** em `src/app/tests.rs`: `j_with_two_tagged_puts_the_older_left`, `j_split_compares_with_the_same_name`, `j_split_without_the_name_asks`, `j_alone_asks_and_compares_with_the_typed_path`, `picker_in_file_mode_chooses_a_file`, `keymap_maps_j_in_files_only`.
- [ ] **Passo 2–4:** falha, implementa, passa.
- [ ] **Passo 5: commit** `Compare: J and the choice of the two files`.

### Tarefa 8: busca

**Arquivos:** `src/app/compare_cmd.rs`, reuso do `PromptKind::ViewerSearch` ou um irmão `CompareSearch`

**Interfaces:**
- `F` (do começo, para a frente) e `B` (do fim, para trás), `F3` troca a direção, como no visualizador; procura nos dois lados, começando pelo lado em foco em cada linha; o achado fica marcado e a tela rola até ele; `Not found` na nota.
- [ ] **Passo 1: testes** `search_finds_in_the_other_side`, `search_backwards`, `not_found_note`.
- [ ] **Passo 2–4:** falha, implementa, passa.
- [ ] **Passo 5: commit** `Compare: search both sides`.

### Tarefa 9: arquivos hostis e medidas

**Arquivos:** `src/compare.rs` (testes `#[ignore]` de medida e testes normais), `src/app/compare_cmd.rs`

- [ ] **Passo 1: testes**
  - `worst_case_pair_finishes_within_the_deadline` (200.000 linhas de poucos valores repetidos, embaralhadas; prazo real `DIFF_TIME`; termina em < 4 s, `approximate`).
  - `million_short_lines_each_side` (`MAX_LINES` exato: não corta; `MAX_LINES + 1`: corta e diz).
  - `a_10_mib_line_on_both_sides` (sem inline, sem pânico, em < 1 s).
  - `crlf_vs_lf_whole_file` (`Only::LineEnds`).
  - `compare_measure` `#[ignore]`: tempo e memória de pares de 100k/1M linhas, impressos com `--nocapture`, para fixar os números na spec.
- [ ] **Passo 2:** rodar `cargo test --release compare_measure -- --ignored --nocapture` e anotar os números na seção "Segurança e limites" da spec; se `MAX_LINES` ou `DIFF_TIME` não se sustentarem, ajustar e registrar.
- [ ] **Passo 3: commit** `Compare: hostile pairs and measures`.

### Tarefa 10: documentação e validação final

**Arquivos:** `docs/manual/compare.md` ou página nova `docs/manual/jfc.md` (e o índice), `docs/manual/commands-keys.md` (`J`), `docs/manual/comparison.md` (JFC deixa de ser "until it is built in"; tabela de teclas), `docs/manual/releases.md` (seção da próxima versão "in development"), `README.md` ("For later" perde o JFC), `BACKLOG.md` (tirar o JFC de "From ZTreeWin, next" e do item "To evaluate"), `docs/plans/roadmap.md` (Parte 2, item 1 feito), `docs/plans/jfc.md` (Estado: implementado).

- [ ] **Passo 1:** escrever o manual em inglês: como abrir (as três regras), a tela, as teclas, as notas, os limites (`viewer_max_size`, 3 s, 1.000.000 de linhas, 10.000 caracteres) e o que não faz (merge, pastas, três vias).
- [ ] **Passo 2:** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` — todos passam.
- [ ] **Passo 3:** conferir à mão no terminal: dois `.conf` marcados, tela dividida, prompt com F2, um par binário, Esc durante um par grande.
- [ ] **Passo 4: commit** `Compare: manual, release notes and backlog`.
