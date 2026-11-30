# Pacotes Linux no viewer: plano de implementação

> **Para agentes:** SUB-SKILL OBRIGATÓRIA: use superpowers:subagent-driven-development
> (recomendado) ou superpowers:executing-plans para executar este plano tarefa por
> tarefa. Os passos usam caixas (`- [ ]`) para acompanhamento.

**Objetivo:** V e Autoview num `.deb`, num `.rpm` ou num pacote do Arch mostram um
relatório (resumo, avisos, scripts, dependências, arquivos), e o Scan (Alt+V) ganha
a categoria **Packages**.

**Arquitetura:** um módulo `src/viewer/linux_pkg/` lê cada formato para um modelo
comum (`Package`), e as regras de aviso e o relatório trabalham sobre esse modelo. A
leitura tem duas fases. A primeira, síncrona, lê o que vem no início do arquivo. A
segunda roda numa thread com sinal de parada, só no V e só para `.deb` e Arch: lê os
cabeçalhos do tar de dados. O viewer mostra o relatório da primeira fase na hora e
o refaz quando a segunda termina.

**Tecnologia:** Rust; crates já presentes: `tar`, `flate2`, `lzma-rust2`, `ruzstd`,
`bzip2`; `DocEvents` e `markdown::from_events` para o relatório; `scan::mode_problem` e
`scan::hidden_chars` para as regras que o Scan já usa.

**Spec:** [viewer-linux-packages.md](viewer-linux-packages.md) (aprovado em 2026-11-30).
Leia o spec antes de qualquer tarefa: este plano não repete o que ele já diz.

## Restrições globais

- Nenhuma dependência nova em C, e nenhuma crate nova em `[dependencies]`.
  Encoders só em `[dev-dependencies]` e só se a crate já for usada no projeto.
- Nada é extraído para o disco nem executado. Arquivos temporários de teste ficam só
  em `tempfile` (no teste), nunca em `/tmp` de forma explícita; os manuais ficam em
  `~/.cache/xt-dev/`.
- Todo tamanho lido do arquivo é conferido contra o que resta e contra um teto
  **antes** de alocar.
- Os textos do programa e os comentários são em inglês; os nomes de avisos seguem o
  estilo dos outros relatórios ("anyone can write in it", "setuid").
- Sem aviso: "Nothing flagged". Nunca "safe".
- Tetos iniciais, num lugar só (`linux_pkg/limits.rs`): `TAIL_BYTES = 256 << 20`
  (bytes descomprimidos do tar de dados), `MAX_FILES = 1_000_000` (entradas lidas),
  `FILES_SHOWN = 10_000` (linhas da lista no relatório, o resto contado),
  `SCRIPT_MAX = 1 << 20` (cada script mostrado), `CONTROL_MAX = 16 << 20` (o
  `control.tar` e o `.MTREE` descomprimidos), `RPM_HEADER_MAX = 256 << 20`,
  `RPM_INDEX_MAX = 100_000` (entradas do índice), `MAX_EVENTS = 1_000_000`.
- Todas as validações do `AGENTS.md` antes de cada commit: `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`, `cargo test`.
- Commit e push só com autorização do autor. O executor pode commitar na branch de
  trabalho, mas push e PR esperam por ele.
- Branch nova `linux-packages`, a partir do `origin/main` atualizado.

## Foco da revisão

Casos que o spec implica, que nenhum teste "natural" das tarefas exercita e que mais
provavelmente vão incomodar alguém; cada um ganhou um teste na tarefa dona do código:

1. **Pacote enorme e real** (um `.deb` de centenas de MB, como `linux-image`): o V abre na hora e
   a segunda fase para no teto ou no tempo com a mensagem, sem travar a tela. Teste
   em T7 (`tail_stops_at_the_byte_cap`), e medição manual em T7.
2. **RPM cujo cabeçalho passa do que o Autoview leu** (1 MiB; pacotes com muitos
   arquivos têm cabeçalhos maiores): o relatório diz que o cabeçalho está cortado e
   sugere V, em vez de mostrar uma lista vazia como se fosse a verdade. Teste em T4.
3. **`.deb` sem `md5sums`** (é opcional): o Autoview diz que não há lista e sugere V,
   em vez de "0 files". Teste em T3.
4. **Nomes que não são UTF-8 ou com caracteres de controle** em todo lugar onde um
   nome aparece (lista, aviso, linha do Scan): escapados, nunca descartados. Teste
   em T2 (`escape_keeps_every_byte`) e em T3.
5. **Esc no meio da segunda fase, e fechar o viewer antes dela terminar:** a thread
   para (o `StopOnDrop`) e o relatório fica com a primeira fase e a nota "stopped".
   Teste em T8.

---

### Task 1: Módulo, modelo e teto

**Arquivos:**
- Criar: `src/viewer/linux_pkg.rs` (raiz do módulo: `pub use`, `Format`, `detect`)
- Criar: `src/viewer/linux_pkg/model.rs`, `src/viewer/linux_pkg/limits.rs`
- Modificar: `src/viewer.rs:4-27` (`pub mod linux_pkg;`)

**Interfaces produzidas:**

```rust
pub enum Format { Deb, Rpm, Arch }

pub enum FilesFrom { Md5sums, RpmHeader, Mtree, Tar, None }

pub struct FileEntry {
    pub path: String,          // "/usr/bin/x", já escapado (ver escape_bytes)
    pub mode: Option<u32>,     // com os bits de tipo (S_IFDIR etc.) quando conhecidos
    pub user: Option<String>,  // nome, ou o uid em decimal quando só ele existe
    pub group: Option<String>,
    pub size: Option<u64>,
    pub link: Option<String>,  // destino de um link simbólico, escapado
    pub config: bool,
    pub not_utf8: bool,        // o nome original não era UTF-8 (vira aviso forte em T2)
}

pub struct Script { pub name: String, pub interpreter: Option<String>, pub body: String, pub cut: bool }

pub struct Package {
    pub format: Format,
    pub summary: Vec<(String, String)>,         // na ordem em que aparecem
    pub relations: Vec<(String, Vec<String>)>,  // "Depends" -> ["libc6 (>= 2.36)", ...]
    pub scripts: Vec<Script>,
    pub triggers: Vec<String>,                  // RPM: nomes dos gatilhos; deb: linhas de `triggers`
    pub files: Vec<FileEntry>,
    pub files_from: FilesFrom,
    pub declared: Option<Vec<FileEntry>>,       // Arch: o .MTREE, guardado para comparar com o tar
    pub signature: Option<String>,              // RPM: "RSA/SHA256, key ID 0123456789abcdef"
    pub changelog: Vec<String>,                 // RPM: as últimas 10 entradas
    pub reading: Vec<String>,                   // linhas de "Reading" (o que foi e o que não foi lido)
}

pub fn escape_bytes(b: &[u8]) -> String;        // UTF-8 válido passa; o resto vira \xNN
pub fn package_path(raw: &[u8]) -> String;      // tira "./" e "/" do começo, põe "/" único na frente
```

- [ ] **Passo 1: testes que falham**, em `model.rs`:

```rust
#[test] fn escape_keeps_every_byte() {
    assert_eq!(escape_bytes(b"a\xffb"), "a\\xffb");
    assert_eq!(escape_bytes("ção".as_bytes()), "ção");
}
#[test] fn package_paths_are_absolute_once() {
    assert_eq!(package_path(b"./usr/bin/x"), "/usr/bin/x");
    assert_eq!(package_path(b"usr/bin/x"), "/usr/bin/x");
    assert_eq!(package_path(b"//usr//bin/x"), "/usr/bin/x");
    assert_eq!(package_path(b"./"), "/");
}
```

- [ ] **Passo 2:** `cargo test linux_pkg::model` falha (não compila).
- [ ] **Passo 3:** escrever o módulo, o modelo, `escape_bytes`, `package_path` e as
  constantes de `limits.rs` (os valores das restrições globais). Caracteres de controle
  **não** são escapados aqui: a limpeza do viewer cuida deles na tela, e o Scan os acha
  por `scan::hidden_chars`.
- [ ] **Passo 4:** `cargo test linux_pkg::model` passa; `cargo clippy --all-targets -- -D warnings` limpo.
- [ ] **Passo 5: commit** `Linux packages: the model of a package`.

### Task 2: Regras de aviso

**Arquivos:**
- Criar: `src/viewer/linux_pkg/checks.rs`

**Interfaces:**
- Consome: `Package`, `FileEntry`, `Format` (T1); `crate::scan::mode_problem(mode, dir)`
  e `crate::scan::hidden_chars(&OsStr)`.
- Produz:

```rust
pub struct Warning { pub text: String, pub strong: bool }
pub fn warnings(pkg: &Package) -> Vec<Warning>;
/// A linha do Scan: Some quando há script ou aviso forte; None quando não.
pub fn scan_summary(pkg: &Package, warns: &[Warning]) -> Option<String>;
```

Regras (o texto é o que vai para a tela; `{p}` é o caminho):

| Regra | Texto | Forte |
|---|---|---|
| um aviso por script | `install script: postinst` (`%post` etc.) | conta para o Scan, `strong: false` |
| interpretador fora de `/bin/sh`, `/bin/bash`, `/usr/bin/sh`, `/usr/bin/bash` | `script %post runs in /usr/bin/lua` | não |
| `mode_problem(mode, dir)` dá `Some(why)`, para arquivo regular ou pasta (nunca link); ele já cobre setuid, setgid e escrita por qualquer um | `{why}: {p}` | sim |
| `not_utf8` | `not valid UTF-8: {p}` | sim |
| componente `..` no caminho | `name with "..": {p}` | sim |
| `hidden_chars` dá `Some(why)` | `{why}: {p}` | sim |
| link relativo que sobe acima de `/` | `link leaves the package: {p} -> {link}` | sim |
| em `/etc/sudoers.d`, `/etc/ld.so.preload`, `/etc/pam.d`, `/etc/apt/sources.list.d`, `/etc/yum.repos.d`, `/etc/pacman.d` | `in a sensitive place: {p}` | sim |
| nos outros lugares sensíveis do spec | `in a sensitive place: {p}` | não |
| dono ou grupo conhecido e diferente de `root`/`0` | `owned by {user}:{group}: {p}` | não |
| `triggers` não vazio (RPM) | `triggers: {nome}, ...` | sim |
| `declared` e `files` divergem em modo, dono ou existência (Arch, depois do tar) | `.MTREE says {x}, the package has {y}: {p}` | sim |

- `mode_problem` decide sozinho o caso da pasta com sticky bit. Não repetir a regra.
- Um lugar sensível vale para a própria pasta e para tudo abaixo dela
  (`/etc/cron.d/x` casa com `/etc/cron*`, que é prefixo de nome, não de pasta).
- Ordem: os fortes primeiro, na ordem da tabela; depois os outros. No máximo 1.000
  avisos; passou, o último diz `and N more`.
- `scan_summary`: os nomes dos scripts e depois os textos fortes, separados por `, `,
  cortados em 200 caracteres.

- [ ] **Passo 1: testes que falham**, um por linha da tabela, com `Package` montado à mão
  (um helper `fn pkg(files: Vec<FileEntry>) -> Package` no `mod tests`), mais:

```rust
#[test] fn absolute_links_are_not_flagged() { /* /usr/bin/x -> /etc/alternatives/x: nenhum aviso */ }
#[test] fn a_relative_link_inside_is_fine() { /* /usr/lib/a/b -> ../c: nenhum aviso */ }
#[test] fn a_sticky_dir_anyone_can_write_is_fine() { /* mode 0o41777: nenhum aviso */ }
#[test] fn systemd_alone_does_not_reach_the_scan() {
    // /usr/lib/systemd/system/x.service, sem script: warnings não vazio, scan_summary None
}
#[test] fn a_script_alone_reaches_the_scan() {
    // só postinst: scan_summary == Some("postinst")
}
#[test] fn nothing_flagged_is_empty() { /* /usr/bin/x 0o100755 root:root */ }
```

- [ ] **Passo 2:** `cargo test linux_pkg::checks`: falha.
- [ ] **Passo 3:** implementar `warnings` e `scan_summary`.
- [ ] **Passo 4:** passa.
- [ ] **Passo 5: commit** `Linux packages: what deserves a warning`.

### Task 3: `.deb`, a primeira fase

**Arquivos:**
- Criar: `src/viewer/linux_pkg/ar.rs`, `src/viewer/linux_pkg/deb.rs`,
  `src/viewer/linux_pkg/decode.rs`, `src/viewer/linux_pkg/testpkg.rs` (`#[cfg(test)]`)
- Modificar: `src/viewer/linux_pkg.rs` (`detect`, `read_head`)

**Interfaces:**
- Produz:

```rust
// ar.rs
pub struct Member<'a> { pub name: &'a [u8], pub offset: usize, pub data: &'a [u8], pub cut: bool }
pub fn members(data: &[u8]) -> impl Iterator<Item = Result<Member<'_>, String>>;

// decode.rs: a compressão de um membro, pelo sufixo do nome
pub enum Codec { None, Gzip, Xz, Zstd, Bzip2, Lzma }
pub fn codec_of(name: &[u8]) -> Option<Codec>;       // "data.tar.xz" -> Xz; "control.tar" -> None
pub fn reader<'r, R: Read + 'r>(r: R, codec: Codec, dict: u32) -> io::Result<Box<dyn Read + 'r>>;
pub fn read_capped(r: &mut dyn Read, cap: usize) -> io::Result<(Vec<u8>, bool)>; // (bytes, cortado)

// linux_pkg.rs
pub fn detect(data: &[u8]) -> Option<Format>;   // Deb aqui; Rpm em T4; Arch em T5
pub fn read_head(format: Format, data: &[u8], cut: bool) -> Result<Package, String>;

// testpkg.rs (só testes)
pub struct Item { pub path: &'static str, pub mode: u32, pub user: &'static str, pub link: Option<&'static str>, pub body: &'static [u8] }
pub fn deb(control: &[(&str, &[u8])], data: &[Item], control_codec: Codec, data_codec: Codec) -> Vec<u8>;
```

- `decode::reader` usa `crate::decompress::xz_reader` e `zstd_reader` (que já recusam
  dicionário grande), `flate2::read::GzDecoder`, `bzip2::read::MultiBzDecoder`, e para
  `Lzma` o leitor de `.lzma` do `lzma-rust2`. Se ele pedir uma feature nova da crate,
  ligar só essa; se não houver, `Lzma` vira `reading: "data.tar.lzma: compression not read"`.
- `ar`: cabeçalho global `!<arch>\n`; cada membro tem cabeçalho de 60 bytes (nome 16,
  tamanho decimal em 48..58, `` `\n `` em 58..60), e os dados têm padding até tamanho par.
  Nomes com `/` no fim (GNU) são aceitos. Tamanho maior que o resto: `cut: true` e
  `data` com o que existe.
- `detect` dá `Deb` quando começa com `!<arch>\n` **e** o primeiro membro se chama
  `debian-binary`.
- `read_head(Deb)`: lê `control.tar*` em memória até `CONTROL_MAX`; tira dele `control`
  (o resumo: Package, Version, Architecture, Maintainer, Installed-Size em KiB, Section,
  Homepage, a primeira linha de Description; e as relações Pre-Depends, Depends,
  Recommends, Suggests, Enhances, Conflicts, Breaks, Replaces, Provides, partidas por
  `,`), os scripts `preinst`, `postinst`, `prerm`, `postrm`, `config` (a linha `#!` dá
  o interpretador), `triggers` (cada linha não vazia em `Package::triggers`), `conffiles`
  (marca `config`) e `md5sums` (a lista, `files_from: Md5sums`). Os campos de `control`
  com continuação (linhas que começam com espaço) entram na linha anterior.
- Sem `md5sums`: `files_from: None`, e `reading` diz
  `no file list in the control part: V reads it from the data`.
- `control.tar` fora do que foi lido (`cut`): `reading` diz que o cabeçalho foi cortado
  e sugere V.

- [ ] **Passo 1: testes que falham**, com `testpkg::deb`:

```rust
#[test] fn a_deb_is_detected_and_an_ar_is_not() { /* .deb -> Some(Deb); "!<arch>\n" com "foo.o" -> None */ }
#[test] fn control_fields_relations_and_scripts() {
    // Package: demo, Depends: "libc6 (>= 2.36), foo | bar", postinst "#!/bin/sh\necho hi\n"
    // summary contém ("Package","demo"); relations Depends == ["libc6 (>= 2.36)", "foo | bar"]
    // scripts[0].name == "postinst", interpreter == Some("/bin/sh")
}
#[test] fn md5sums_gives_the_names() { /* files == ["/usr/bin/demo"], files_from == Md5sums, mode == None */ }
#[test] fn without_md5sums_it_says_so() { /* files vazio, files_from == None, reading contém "V reads it" */ }
#[test] fn conffiles_are_marked() { }
#[test] fn every_control_codec() { /* None, Gzip, Xz, Zstd: o mesmo resumo */ }
#[test] fn ar_sizes_that_lie_are_cut_not_trusted() { /* tamanho 9999999999 no cabeçalho: sem pânico, cut == true */ }
#[test] fn a_name_that_is_not_utf8_is_escaped() { /* md5sums com b"usr/bin/a\xff": "/usr/bin/a\\xff" */ }
```

  Para construir zstd nos testes: `ruzstd::encoding::compress_to_vec` se a versão em
  uso tiver; se não, só gz e xz (o xz pelo encoder que já está em `[dev-dependencies]`).
- [ ] **Passo 2:** falham.
- [ ] **Passo 3:** implementar.
- [ ] **Passo 4:** passam.
- [ ] **Passo 5: commit** `Linux packages: Debian packages, from the control part`.

### Task 4: RPM

**Arquivos:**
- Criar: `src/viewer/linux_pkg/rpm.rs`
- Modificar: `src/viewer/linux_pkg.rs`, `src/viewer/linux_pkg/testpkg.rs`

**Interfaces:**
- Consome: `Package` e os demais (T1).
- Produz: `detect` dá `Rpm` para `ed ab ee db`; `read_head(Rpm, ...)`;
  `testpkg::rpm(tags: &[(u32, Value)], signed: bool) -> Vec<u8>` com
  `enum Value { Str(&'static str), Strs(Vec<&'static str>), I16s(Vec<u16>), I32s(Vec<u32>), Bin(Vec<u8>) }`.

Formato: lead de 96 bytes (byte 4 é a versão principal: 3 ou 4; outra versão → erro
`RPM format version N is not read`); depois o cabeçalho de assinatura e o cabeçalho
principal, cada um com mágica `8e ad e8 01`, 4 bytes reservados, `nindex` e `hsize`
(u32 big-endian), `nindex` entradas de 16 bytes (`tag`, `type`, `offset`, `count`) e o
bloco de dados de `hsize` bytes. O de assinatura tem padding até múltiplo de 8. Tipos:
3 INT16, 4 INT32, 6 STRING, 7 BIN, 8 STRING_ARRAY, 9 I18NSTRING (o primeiro).

Tags lidas (conferir os números com o `rpmtag.h` do rpm 4.19 antes de implementar):

| O quê | Tags |
|---|---|
| resumo | NAME 1000, VERSION 1001, RELEASE 1002, EPOCH 1003, SUMMARY 1004, SIZE 1009, VENDOR 1011, LICENSE 1014, PACKAGER 1015, URL 1020, ARCH 1022 |
| scripts | PREIN 1023, POSTIN 1024, PREUN 1025, POSTUN 1026, PRETRANS 1151, POSTTRANS 1152; interpretadores PREINPROG 1085, POSTINPROG 1086, PREUNPROG 1087, POSTUNPROG 1088, PRETRANSPROG 1153, POSTTRANSPROG 1154 |
| gatilhos | TRIGGERNAME 1066, FILETRIGGERNAME 5069, TRANSFILETRIGGERNAME 5079 |
| arquivos | BASENAMES 1117, DIRNAMES 1118, DIRINDEXES 1116, FILEMODES 1030, FILEUSERNAME 1039, FILEGROUPNAME 1040, FILESIZES 1028 / LONGFILESIZES 5008, FILELINKTOS 1036, FILEFLAGS 1037 (bit 1 = config) |
| relações | REQUIRENAME 1049, PROVIDENAME 1047, CONFLICTNAME 1054, OBSOLETENAME 1090, RECOMMENDNAME 5046, SUGGESTNAME 5049, SUPPLEMENTNAME 5052, ENHANCENAME 5055 |
| changelog | CHANGELOGTIME 1080, CHANGELOGNAME 1081, CHANGELOGTEXT 1082 (as 10 primeiras) |
| assinatura (cabeçalho de assinatura) | RSAHEADER 268, DSAHEADER 267, PGP 1002, GPG 1005 |

- Assinatura: o pacote OpenPGP v4 dentro do BIN; algoritmo de chave e de hash pelos
  bytes do pacote; o key ID pelo subpacote 16 (issuer) ou os últimos 8 bytes do 33
  (fingerprint). Mostrar `"{alg}/{hash}, key ID {hex}, not verified"`. Ilegível:
  `"present, not read"`. Ausente: `signature: None`, e o relatório diz "not signed".
- Conferências, todas antes de alocar: `nindex <= RPM_INDEX_MAX`, `hsize <=
  RPM_HEADER_MAX` e `<=` o que resta; `offset < hsize`; `count` vezes o tamanho do tipo
  cabe no resto do bloco; strings sem `\0` até o fim do bloco são erro daquela tag (a
  tag é ignorada e `reading` diz qual); `DIRINDEXES` fora de `DIRNAMES` invalida a
  lista (`reading` diz). Arrays paralelos de tamanhos diferentes: usa o menor e diz.
- Cabeçalho maior que os bytes lidos (`cut`): o que deu para ler, e `reading` diz
  `the header goes past what was read: V reads more`.
- `files_from: RpmHeader`. O payload nunca é tocado.

- [ ] **Passo 1: testes que falham:**

```rust
#[test] fn rpm_summary_scripts_and_files() { /* NAME, POSTIN com POSTINPROG "/bin/sh", BASENAMES/DIRNAMES/DIRINDEXES, FILEMODES 0o104755 -> o aviso setuid sai em T2 */ }
#[test] fn rpm_triggers_are_listed() { }
#[test] fn rpm_signature_key_id_is_shown_not_verified() { }
#[test] fn rpm_without_signature_says_so() { }
#[test] fn rpm_header_past_what_was_read_says_so() { /* bytes cortados no meio do bloco: Ok, reading contém "V reads more" */ }
#[test] fn rpm_index_that_lies_does_not_allocate() { /* nindex = u32::MAX: Err, rápido */ }
#[test] fn rpm_offsets_out_of_the_block_are_ignored() { }
#[test] fn rpm_version_6_is_named() { /* lead com versão 6: Err("RPM format version 6 is not read") */ }
```

- [ ] **Passo 2:** falham.
- [ ] **Passo 3:** implementar.
- [ ] **Passo 4:** passam. Conferir à mão com um RPM real (o do Xylem, gerado por
  `packaging/linux/packages.sh` em `~/.cache/xt-dev/`): nome, versão e lista batem
  com `rpm -qip --list` quando houver `rpm`; se não houver, com `rpm2cpio | cpio -t`
  ou só a contagem.
- [ ] **Passo 5: commit** `Linux packages: RPM, from its header`.

### Task 5: Arch, a primeira fase

**Arquivos:**
- Criar: `src/viewer/linux_pkg/arch.rs`
- Modificar: `src/viewer/linux_pkg.rs`, `src/viewer/linux_pkg/testpkg.rs`

**Interfaces:**
- Produz: `detect` dá `Arch` para um tar (já descomprimido pelo viewer) cujas entradas
  regulares, antes de qualquer outra, são `.BUILDINFO`, `.MTREE` ou `.PKGINFO` em
  qualquer ordem, com `.PKGINFO` entre elas; `read_head(Arch, data, cut)`;
  `testpkg::arch(pkginfo: &str, install: Option<&str>, mtree: Option<&str>, data: &[Item]) -> Vec<u8>` (o tar sem compressão).
- `.PKGINFO`: linhas `chave = valor`, `#` é comentário. Resumo: pkgname, pkgver,
  pkgdesc, url, arch, packager, size (bytes), license, builddate (data UTC). Relações:
  depend, optdepend, conflict, provides, replaces. `backup` marca `config`.
- `.INSTALL`: um `Script { name: ".INSTALL", interpreter: Some("/bin/sh") }`; o
  relatório lista também as funções definidas (`pre_install`, `post_install`,
  `pre_upgrade`, `post_upgrade`, `pre_remove`, `post_remove`) que aparecem no texto.
- `.MTREE` (gzip, até `CONTROL_MAX` descomprimido): linhas `/set chave=valor ...`,
  `/unset`, e `./caminho chave=valor ...`; nomes com escapes octais `\040`; chaves
  `type`, `mode` (octal), `uid`, `gid`, `uname`, `gname`, `size`, `link`. Vai para
  `files` com `files_from: Mtree`, e uma cópia em `declared`. Entradas com `.`
  inicial no primeiro componente (os próprios metadados) ficam de fora.
- Sem `.MTREE`: `files_from: None`, `reading` sugere V.
- Os metadados podem não ter chegado inteiros nos bytes lidos (`cut`): `reading` diz.

- [ ] **Passo 1: testes que falham:**

```rust
#[test] fn arch_is_detected_by_pkginfo_and_a_plain_tar_is_not() { }
#[test] fn pkginfo_summary_relations_and_backup() { }
#[test] fn install_script_and_its_functions() { }
#[test] fn mtree_gives_modes_owners_and_links() { /* "./usr/bin/x mode=4755 uid=0 gid=0 type=file" -> mode 0o104755 */ }
#[test] fn mtree_octal_escapes() { /* "./a\\040b" -> "/a b" */ }
#[test] fn mtree_set_and_unset() { }
```

- [ ] **Passo 2:** falham.
- [ ] **Passo 3:** implementar.
- [ ] **Passo 4:** passam.
- [ ] **Passo 5: commit** `Linux packages: Arch packages, from their metadata`.

### Task 6: O relatório

**Arquivos:**
- Criar: `src/viewer/linux_pkg/report.rs`

**Interfaces:**
- Consome: `Package` (T1), `warnings` (T2), `DocEvents`, `markdown::from_events`,
  `Doc::mark_cut`, `Doc::layout` (como em `binaries::render_with`).
- Produz:

```rust
pub fn render(pkg: &Package, time: Duration, budget: usize, width: usize) -> Doc;
```

Seções, nesta ordem e com estes títulos: título `Debian package` / `RPM package` /
`Arch package`; os campos do resumo (`DocEvents::field`); `Warnings` (fortes em
`Look::Strong`; vazio → parágrafo `Nothing flagged.`); `Scripts` (um `heading(3)` com o
nome e, quando há, `runs in {interpreter}`; `code_block("sh", body)`; cortado →
parágrafo `Only the first 1 MiB is shown.`); `Triggers`; `Relations` (um `field` por
relação, valores com `, `); `Files` (`table` com colunas `Mode`, `Owner`, `Size`,
`Path`, `Link`, as linhas com aviso com `!` na frente do caminho; config marcado
`(config)`; até `FILES_SHOWN`, e um parágrafo `and N more files`); antes da tabela, de
onde a lista veio: `As declared by md5sums (names only).` / `As declared in the
header.` / `As declared by .MTREE.` / `Read from the package's data.`; `Signature`
(RPM); `Changelog` (RPM); `Reading` (cada linha de `pkg.reading`). O modo aparece como
`ls -l` (`-rwsr-xr-x`).

- [ ] **Passo 1: testes que falham**, sobre o texto do `Doc` (o mesmo jeito dos testes de
  `certs.rs`):

```rust
#[test] fn nothing_flagged_never_says_safe() { /* contém "Nothing flagged", não contém "safe" */ }
#[test] fn strong_warnings_come_first() { }
#[test] fn the_source_of_the_list_is_said() { /* uma por FilesFrom */ }
#[test] fn a_long_list_is_cut_and_counted() { /* FILES_SHOWN + 5 -> "and 5 more files" */ }
#[test] fn a_script_with_markdown_stays_text() { /* body "**x** [a](b)" aparece literal */ }
```

- [ ] **Passo 2:** falham.
- [ ] **Passo 3:** implementar.
- [ ] **Passo 4:** passam.
- [ ] **Passo 5: commit** `Linux packages: the report`.

### Task 7: A segunda fase (o tar de dados)

**Arquivos:**
- Criar: `src/viewer/linux_pkg/tail.rs`
- Modificar: `src/viewer/linux_pkg.rs`

**Interfaces:**
- Consome: `ar::members` e `decode` (T3), `FileEntry` (T1).
- Produz:

```rust
pub struct Tail { pub files: Vec<FileEntry>, pub note: Option<String> }
/// Lê do arquivo, em streaming, só os cabeçalhos do tar de dados (.deb: o membro
/// data.tar*; Arch: o arquivo todo). Para em TAIL_BYTES descomprimidos, MAX_FILES
/// entradas, `time`, ou quando `stop` fica true; `note` diz qual.
pub fn read_tail(path: &Path, format: Format, time: Duration, stop: &AtomicBool) -> Tail;
// Rpm: devolve Tail { files: vec![], note: None } (o RPM não tem segunda fase).
/// Junta a segunda fase ao pacote: troca `files` (preservando `config` por caminho),
/// `files_from = Tar`, e acrescenta `note` a `reading`.
pub fn apply_tail(pkg: &mut Package, tail: Tail);
```

- O `.deb` é lido do arquivo com `ar` em streaming (cabeçalhos de 60 bytes e `seek`
  sobre os membros) até o `data.tar*`, sem carregar o arquivo inteiro.
- O tar pela crate `tar`, com `entries()`; de cada entrada só o cabeçalho (o
  conteúdo é pulado pela própria crate). `path` pelo `path_bytes()` (inclui nomes
  longos GNU e PAX), modo, `username()`/`groupname()` ou uid/gid, tamanho,
  `link_name_bytes()` dos links simbólicos.
- Um leitor que conta os bytes descomprimidos e confere `stop` e o tempo a cada
  `read`, como o `Watched` de `src/archive.rs:320-345`.
- Notas: `data.tar read up to 256 MiB: the rest of the list is missing`,
  `stopped after N files`, `stopped (Esc)`, `took more than {time}: the list may be
  incomplete`, `the data part could not be read: {erro}`.
- Arch: o `.MTREE` já está em `declared`; `apply_tail` mantém `declared`, e `warnings`
  (T2) compara.

- [ ] **Passo 1: testes que falham**, com arquivos de `testpkg` gravados num `tempfile`:

```rust
#[test] fn tail_gives_modes_owners_and_links_of_a_deb() { }
#[test] fn tail_of_every_data_codec() { /* None, Gzip, Xz, Zstd, Bzip2 */ }
#[test] fn tail_stops_at_the_byte_cap() { /* teto de teste pequeno via um parâmetro interno (cfg(test)) */ }
#[test] fn tail_stops_when_asked() { /* stop = true antes: note == "stopped (Esc)" */ }
#[test] fn tail_of_a_truncated_tar_keeps_what_it_read() { }
#[test] fn arch_tail_against_mtree() { /* .MTREE diz 0o755, o tar tem 0o4755: aviso forte de T2 */ }
#[test] fn tail_keeps_config_marks() { }
```

- [ ] **Passo 2:** falham.
- [ ] **Passo 3:** implementar.
- [ ] **Passo 4:** passam.
- [ ] **Passo 5: medir.** Com o maior `.deb` de `/var/cache/apt/archives` (e um
  `.pkg.tar.zst` grande, se houver um à mão em `~/.cache/xt-dev/`): o tempo de
  `read_tail` num teste `#[ignore]` ou num exemplo. Se o tempo do V (`VIEW_TIME`, 3 s)
  cortar um pacote comum, **parar e levar os números ao autor** antes de mudar o
  teto (o spec fixa "o `limits.time` do V").
- [ ] **Passo 6: commit** `Linux packages: modes and owners from the data part`.

### Task 8: No viewer

**Arquivos:**
- Modificar: `src/viewer.rs`: campos perto de `exe`/`cert` (`:389-393`), a
  cópia em `:1110`, a detecção em `:1578-1579`, a nota do tar em `:1552-1554`,
  `render_markdown` (`:1868`), `no_source` (`:2033`), `poll_table` (`:1237`),
  `table_busy` (`:1290`), `reading_table`, `stop_reading_table` (`:1303`), Esc (`:3840`).

**Interfaces:**
- Consome: `linux_pkg::{detect, read_head, read_tail, apply_tail, render, Format, Package}`.
- Produz (privado ao viewer):

```rust
linux_pkg: Option<linux_pkg::Format>,
pkg: Option<linux_pkg::Package>,               // a primeira fase, guardada para refazer o Doc
pkg_task: Option<PkgTask>,                     // struct PkgTask { rx: Receiver<Tail>, stop: StopOnDrop }
fn render_linux_pkg(&mut self) -> bool;
```

- Detecção: `v.linux_pkg = (!failed && !v.exe).then(|| linux_pkg::detect(&v.data)).flatten()`,
  antes de `cert`. Para o Arch, `v.data` já é o tar descomprimido; com ele detectado, a
  nota `TAR archive: Alt+F5 opens it as a folder` não é posta.
- `render_linux_pkg`: `read_head` dentro de `panic_guard::catch`; erro → a nota e o hex,
  como em `render_binary`. Com V (`self.load.c_parsers`), em disco, sem
  `self.compression` para `.deb`, e `Format` Deb ou Arch: inicia a thread de
  `read_tail` (`RunningReader`, `StopOnDrop`), põe a nota `Reading the package's
  files… (Esc stops)`. Arch: a thread lê do caminho original e descomprime ela mesma.
- `poll_table` também olha `pkg_task`: chegou o `Tail` → `apply_tail`, `render`, troca
  `self.md`, mantendo a posição de rolagem; a nota some.
- `reading_table()` passa a ser verdade também com `pkg_task` (o laço do `main.rs:499`
  e o Esc de `:3840` já funcionam por ele); `stop_reading_table` também para o
  `pkg_task` e espera `TABLE_STOP_WAIT` pelo resultado parcial.
- `no_source`: verdade para `.deb` e RPM (o Arch tem o tar como texto, mas `T` mostrar
  um tar não ajuda: verdade também).
- Autoview: só a primeira fase, nunca a thread.

- [ ] **Passo 1: testes que falham**, em `src/viewer.rs` `mod tests`, com pacotes de
  `testpkg` gravados num `tempfile`:

```rust
#[test] fn v_on_a_deb_shows_the_report_then_the_modes() {
    // Viewer::open(path, LoadOptions::view(..)); md contém "postinst"; poll_table até !reading_table();
    // md contém "-rwsr-xr-x" e "setuid"
}
#[test] fn autoview_on_a_deb_never_reads_the_data() { /* nenhuma thread; md contém "V reads it" */ }
#[test] fn v_on_an_rpm_has_no_second_phase() { }
#[test] fn v_on_an_arch_package_is_a_report_not_a_tar() { /* .pkg.tar.zst: sem a nota do Alt+F5 */ }
#[test] fn esc_during_the_second_phase_keeps_the_first() { /* Esc: md com o resumo, nota "stopped" */ }
#[test] fn closing_the_viewer_stops_the_thread() { /* drop(v): o stop fica true */ }
#[test] fn a_broken_package_falls_back_to_hex() { /* "!<arch>\ndebian-binary" cortado */ }
```

- [ ] **Passo 2:** falham.
- [ ] **Passo 3:** implementar.
- [ ] **Passo 4:** passam; `cargo test` inteiro passa.
- [ ] **Passo 5: ver na tela.** Com a skill `run`: V e Autoview num `.deb` de
  `/var/cache/apt/archives`, no RPM e no `.deb` do Xylem, e num `.pkg.tar.zst` feito por
  `testpkg` e gravado em `~/.cache/xt-dev/`.
- [ ] **Passo 6: commit** `Linux packages in the viewer`.

### Task 9: No Scan

**Arquivos:**
- Modificar: `src/scan.rs` (`Category`, `ALL`, `title`, `short`, `Kind`, `kind`, `look`),
  e o desenho da Varredura se ele enumerar categorias à mão (procurar `Category::Patches`).
- Modificar: `src/viewer/linux_pkg.rs`

**Interfaces:**
- Produz:

```rust
// linux_pkg.rs
/// O que o Scan diz de um pacote: Ok(Some(linha)) quando há script ou aviso forte.
/// Lê como o V (as duas fases, síncronas), com `time` por pacote.
pub fn scan_file(path: &Path, limit: u64, time: Duration) -> Result<Option<String>, String>;
/// O mesmo, de um pacote já em memória (dentro de um arquivo compactado); para
/// o Arch, `data` é o arquivo como está, e a função descomprime.
pub fn scan_bytes(data: &[u8], time: Duration) -> Result<Option<String>, String>;

// scan.rs
Category::Packages  // entre Executables e Office
// title: "Packages: install scripts, setuid, sensitive places"; short: "packages"
Kind::Package
```

- `kind`: um pacote por `linux_pkg::detect` sobre os primeiros bytes (`SNIFF` sobe para
  o que o `ar` e o lead pedem, 512); o Arch pelo nome terminado em `.pkg.tar`,
  `.pkg.tar.zst`, `.pkg.tar.xz` ou `.pkg.tar.gz`, confirmado por `scan_*`.
- Erro ou tempo estourado → `Category::NotAnalysed` com o motivo, como os outros.
- Dentro de um arquivo compactado: `self.bytes(path, self.limits.member)` e `scan_bytes`.

- [ ] **Passo 1: testes que falham**, no `mod tests` de `scan.rs`:

```rust
#[test] fn a_package_with_a_script_is_in_packages() { }
#[test] fn a_package_with_only_systemd_files_is_not() { }
#[test] fn a_package_too_slow_is_not_analysed() { }
```

- [ ] **Passo 2:** falham.
- [ ] **Passo 3:** implementar.
- [ ] **Passo 4:** passam.
- [ ] **Passo 5: commit** `Scan: packages with install scripts or strong warnings`.

### Task 10: Pacotes hostis

**Arquivos:**
- Modificar: `src/viewer/linux_pkg.rs` (`mod tests`)

- [ ] **Passo 1: testes**, com `proptest` (já em `[dev-dependencies]`):

```rust
proptest! {
    #[test] fn any_bytes_after_a_deb_magic(rest in vec(any::<u8>(), 0..4096)) { /* read_head(Deb, ...) não entra em pânico */ }
    #[test] fn any_bytes_after_an_rpm_lead(rest in vec(any::<u8>(), 0..4096)) { }
    #[test] fn any_bytes_in_mtree_and_pkginfo(...) { }
    #[test] fn any_cut_of_a_valid_package(cut in 0usize..N) { /* cada formato: read_head(&pkg[..cut], true) sem pânico */ }
}
#[test] fn a_gzip_bomb_in_control_stops_at_the_cap() { /* 1 GiB de zeros em gzip: cut, memória sob CONTROL_MAX */ }
#[test] fn an_xz_with_a_huge_dictionary_is_refused() { }
```

- [ ] **Passo 2:** rodar. Cada falha é um bug do leitor: corrigir na tarefa dona, com
  um teste próprio que reproduz o caso.
- [ ] **Passo 3: commit** `Linux packages: hostile packages`.

### Task 11: Documentação

**Arquivos:**
- Modificar: `docs/manual/viewer.md` e `docs/manual/{pt,es,fr,de,zh}/viewer.md` (o
  formato novo, com o que o relatório mostra e o que não promete);
  o capítulo das Views do manual nas 6 línguas (a categoria Packages, a partir de
  `grep -l "Patches" docs/manual -r`);
  `docs/manual/releases.md` e as 5 traduções: uma seção `## 0.11.0 (in development)`
  acima da 0.10.0, se a 0.10.0 já tiver saído; se ainda não, a mesma seção, e o PR
  fica para depois do release;
  `BACKLOG.md` ("New formats": `.deb`, `.rpm` e Arch feitos);
  `README.md` e o site, se listarem os formatos do viewer (`grep -rn "Norton Guides" README* site`);
  `docs/plans/views.md` (a linha "Scripts de instalação em pacotes" aponta para este plano);
  `docs/plans/viewer-linux-packages.md` (Estado: feito, com o PR).

- [ ] **Passo 1:** escrever o inglês; traduzir nas 5 línguas, com o mesmo tom das
  outras entradas.
- [ ] **Passo 2:** `mdbook build` do site, se o projeto o usar localmente
  (`site/build.sh`), sem erro.
- [ ] **Passo 3: commit** `Linux packages: manual, release notes and backlog`.

### Task 12: Fechamento

- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo clippy --all-targets --target x86_64-pc-windows-gnu -- -D warnings` (há
  `cfg` de modo Unix nas regras), `cargo test`: tudo verde.
- [ ] Revisão do branch inteiro (superpowers:requesting-code-review), com o spec e este
  plano.
- [ ] Mostrar ao autor; push e PR só com a autorização dele.
