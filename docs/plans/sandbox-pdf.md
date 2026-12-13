# Plano: o leitor de PDF preso pelo kernel (Landlock e seccomp)

Pedido do autor em 2026-12-12, depois do leitor de PDF (etapas 1 a 7 de
[viewer-pdf.md](viewer-pdf.md)). Vem do item "The readers of hostile files shut in
by the system" do `BACKLOG.md`, pela parte mais barata: o leitor de PDF já roda num
processo à parte.

## Por quê

O processo `xy --pdf-worker` lê um arquivo hostil com a `hayro`. Hoje ele tem teto
de memória (`RLIMIT_AS`) e de tempo (o viewer o mata), mas pode fazer tudo o que o
usuário pode: abrir e escrever qualquer arquivo da home, abrir conexões, iniciar
programas. A `hayro` é Rust sem `unsafe` próprio (`forbid(unsafe_code)`), então um
PDF que tome conta do processo é improvável, mas não impossível: há `unsafe` nas
dependências (`fearless_simd`, o SIMD da `vello_cpu`; `bytemuck`; `smallvec`), e uma falha num
decodificador de imagem é o caminho clássico.

Preso, um processo dominado só consegue fazer o que o leitor faz: ler o PDF já
aberto, escrever a resposta no pipe e alocar memória dentro do teto. "Olhar não
executa nada" passa a ser garantido pelo kernel, não só pelo código.

E o mesmo caminho serve depois ao SQLite e ao zstd do Parquet (item 5 de Security
do backlog): rodando num processo preso, poderiam voltar ao Autoview antes de
existir um substituto em Rust.

## O que o processo precisa, e o que não

Conferido no código em 2026-12-12:

- **Arquivos:** só o PDF. A `hayro` não lê nada do disco: as 14 fontes padrão e os
  CMaps vêm embutidos (`embed-fonts`, `embed-cmaps`, os padrões). O processo abre o
  PDF em `worker::read_file`, quando chega o pedido `Open`.
- **Threads:** nenhuma no Linux. A `vello_cpu` desenha com `num_threads: 0`
  (`hayro::derive_settings`), e o worker atende os pedidos numa thread só. A thread
  que vigia a memória é só do macOS.
- **Rede, processos, sinais a outros:** nenhum.
- **O que o Rust e o alocador usam:** `read` no stdin e no arquivo, `write` no stdout
  e no stderr (o pânico escreve ali), `mmap`, `munmap`, `mremap`, `brk`, `madvise`
  (o alocador), `futex` (os `Mutex` da std, mesmo numa thread), `getrandom` (o
  `RandomState` dos `HashMap`), `clock_gettime` (o `Instant` do `FACTS_TIME`),
  `sigaltstack`, `rt_sigprocmask`, `rt_sigreturn`, `exit_group`. A lista exata sai
  de um `strace -f` do worker sobre os PDFs dos testes e os reais, e fica no código
  com o motivo de cada uma.

## O desenho

### A ordem no começo do processo

1. `limits::apply` (memória e core), como hoje.
2. **Abrir o PDF** (o caminho vem na linha de comando) e guardar o `File`. Hoje ele é
   aberto no pedido `Open`; passa a ser antes de prender. Se não abrir, o `Open`
   responde `Unreadable`, como hoje.
3. **Landlock:** um conjunto de regras que trata todos os direitos de arquivo que o
   kernel conhece (`AccessFs::from_all(abi)`) e não dá nenhum: nada pode ser aberto,
   criado, removido, renomeado ou executado depois daqui. Com a ABI 4 (Linux 6.7),
   também `bind` e `connect` de TCP; com a ABI 6 (Linux 6.12), os sockets Unix
   abstratos e os sinais a outros processos. Pelo crate `landlock`, em
   `CompatLevel::BestEffort`: aplica o que o kernel tiver.
4. **seccomp:** um filtro de lista permitida, pelo crate `seccompiler`. Antes,
   `prctl(PR_SET_NO_NEW_PRIVS)`, que o kernel exige. Uma chamada fora da lista mata
   o processo ([decisão 2](#para-o-autor-decidir)).
5. Atender os pedidos, como hoje. `read_file` lê do `File` já aberto.

As duas camadas se cobrem: o Landlock fecha o sistema de arquivos mesmo se o filtro
deixar passar um `openat`, e o seccomp fecha a rede, os processos e o resto num
kernel sem Landlock ou com uma ABI antiga.

### Os crates

- **`landlock`** (0.4.8, de Mickaël Salaün, o autor do Landlock no kernel): Rust,
  sobre o `libc` que o Xylem já tem; nenhuma biblioteca em C.
- **`seccompiler`** (0.5.0, do rust-vmm, o do Firecracker): monta o BPF em Rust e o
  carrega com `seccomp(2)`; nenhuma biblioteca em C (o `libseccomp` é que seria).
  Só gera filtros para x86_64 e aarch64. Em outra arquitetura fica só o Landlock.
- Os dois só no Linux (`[target.'cfg(target_os = "linux")'.dependencies]`).

### O que o viewer vê

- **O processo morto pelo seccomp** sai com `SIGSYS`. O cliente passa a reconhecê-lo
  (`ExitStatusExt::signal() == Some(SIGSYS)`) como uma falha nova,
  `Failure::Forbidden`: "the reader tried something it may not do, and was stopped".
  Conta como uma morte, como as outras, e três seguidas desistem do PDF.
- **O relatório (`I`)** diz como o leitor está preso, uma linha: `Landlock (ABI 6) and
  seccomp`, `seccomp only (no Landlock in this kernel)`, `not shut in (this
  system)`. O processo diz isso na resposta ao `Open` (um byte a mais no
  `Document`, conferido como o resto).
- **Nada muda para quem lê:** o mesmo tempo, as mesmas teclas.

### Os outros processos do PDF

O processo do texto (`pdf::texts`) e o do Autoview (`pdf::pages::cover`) são o mesmo
`xy --pdf-worker`: ficam presos do mesmo jeito, sem código a mais.

### Fora do Linux

- **Windows:** fica como está (o Job Object de memória). Um token restrito ou um
  AppContainer seria o equivalente, para um plano próprio, se o Windows virar
  prioridade.
- **macOS:** o `sandbox_init` é obsoleto e sem documentação. Fica como está.
- **BSDs:** o `pledge` e o `unveil` do OpenBSD e o Capsicum do FreeBSD fariam o mesmo
  em poucas linhas; fora daqui, sem máquina para testar.

## Testes

- **O processo preso não sai da prisão.** Um pedido a mais, `Probe`, compilado só
  com `debug_assertions` (os testes usam o binário de debug; o de release não o
  tem): o worker tenta abrir um arquivo da home, criar um, abrir um socket TCP,
  iniciar um processo, e responde o que conseguiu. O teste espera que tudo falhe ou
  que o processo morra com `SIGSYS`. Com o `Probe` antes da prisão (outro modo do
  mesmo teste), tudo funciona: o teste prova que é a prisão que barra.
- **Os testes do PDF continuam passando presos:** os de `client`, `worker`, `pages`,
  `texts`, os do viewer e o e2e, todos pelo processo real.
- **Um kernel sem Landlock:** o teste não falha; o relatório diz o que se aplicou.
  O CI (ubuntu-latest) tem Landlock; o teste anota a ABI que encontrou.
- **Os PDFs reais das medições** (o livro de 442 páginas, o manual de 389, os
  escaneados) abrem, desenham, dão o texto e os fatos presos, sem `SIGSYS`. Um
  `SIGSYS` ali é uma chamada que faltou na lista, achada antes do usuário.

## Riscos

- **Uma chamada que falta na lista** mata o processo num PDF que use um caminho
  raro (um decodificador de imagem que chame algo diferente, a std de uma versão
  nova do Rust). A defesa: o `strace` sobre muitos PDFs, a lista revista a cada
  atualização do Rust e da `hayro`, e a mensagem clara de `Failure::Forbidden`, que
  diz qual foi a chamada se o kernel a registrar (`dmesg`, com `audit`). Ver a
  [decisão 2](#para-o-autor-decidir).
- **A std pode mudar as chamadas** entre versões (por exemplo, `statx` no lugar de
  `fstat`). O CI pega, porque os testes rodam presos.
- **glibc e musl** chamam coisas diferentes. Os pacotes do Xylem são glibc; um build
  musl precisa da mesma conferência.

## Etapas

1. **A prisão:** abrir antes, Landlock, seccomp, `Failure::Forbidden`, o `Probe` e os
   testes. Medir o tempo de abrir e desenhar antes e depois (a lista do seccomp
   custa um filtro BPF por chamada).
2. **O relatório** diz como o leitor está preso; o manual nas seis línguas, por
   último.

## Para o autor decidir

**Decidido pelo autor:** aprovado em 2026-12-12, as quatro como recomendadas.

1. **Os dois (Landlock e seccomp)** (recomendado), contra só o Landlock. Só o
   Landlock é mais simples e não mata o processo por uma chamada esquecida, mas não
   fecha a rede antes do Linux 6.7, nem os processos.
2. **Uma chamada fora da lista mata o processo** (recomendado: `KILL_PROCESS`),
   contra responder `EPERM` e deixar o código seguir. Matar é claro e não deixa um
   processo dominado tentar outra coisa; o `EPERM` é mais tolerante com uma chamada
   esquecida, mas um código que não espera o erro pode seguir num estado estranho.
3. **Uma opção para desligar a prisão** (`pdf_sandbox = false` no arquivo de
   configuração, fora do F12), para quem esbarrar numa chamada esquecida antes de
   uma versão corrigida, contra nenhuma opção. Recomendo a opção, documentada como
   saída de emergência.
4. **O mesmo para o SQLite e o zstd do Parquet:** depois, num plano próprio, ou
   já incluído aqui como etapa 3. Recomendo depois: eles ainda rodam dentro do
   Xylem, e tirá-los para um processo é o trabalho grande.

## Implementação

### Etapa 1 (2026-12-12, branch `pdf-sandbox`): a prisão

- **`pdf::sandbox`:** `shut_in(pdf)` aplica o Landlock e depois o seccomp, e diz o
  que se aplicou (`Shut`: a ABI do Landlock, e se o filtro entrou). Fora do Linux,
  nada.
- **O worker** (`xy --pdf-worker MEMÓRIA CAMINHO [free]`) põe o teto de memória, troca
  o gancho de pânico por um que só escreve a mensagem (um backtrace abriria arquivos),
  abre o PDF e lê o tamanho dele (`open_file`), e só então se prende. O `Open` lê do
  arquivo já aberto, só com `read`. `free` é o argumento da opção desligada.
- **Landlock:** `AccessFs`, `AccessNet` e `Scope` de `ABI::V6`, sem regra nenhuma, em
  modo de melhor esforço. Neste kernel (7.0) a prisão vale inteira.
- **seccomp, a lista permitida**, tirada do `strace` do worker sobre sete PDFs reais,
  um PDF de bytes aleatórios e a falta de memória:
  - sem restrição: `brk`, `munmap`, `mremap`, `madvise`, `futex`, `getrandom`,
    `clock_gettime`, `rt_sigprocmask`, `rt_sigreturn`, `sigaltstack`, `getpid`,
    `gettid`, `close`, `exit`, `exit_group`;
  - `read` só do stdin e do PDF; `write` só no stdout e no stderr;
  - `mmap` só sem `PROT_EXEC` (e não há `mprotect`: nenhuma memória vira código);
  - `fcntl` só com `F_GETFD` (a std confere o arquivo ao fechá-lo; achado no
    primeiro teste preso);
  - `tgkill` (glibc) e `tkill` (musl) só para o próprio processo: o `abort` da falta
    de memória.

  Uma chamada fora da lista mata o processo (`KILL_PROCESS`, decisão 2).
- **O viewer** reconhece a morte por `SIGSYS` como `Failure::Forbidden` ("the reader
  tried something it may not do, and was stopped"), que conta como as outras mortes.
- **A opção `pdf_sandbox`** (decisão 3), só no arquivo de configuração, ligada por
  padrão; desligada, o processo recebe `free`. Aplicada, como o `rar_reader`, a cada
  arquivo aberto no viewer.
- **Testes:** a sondagem (`worker::probe`, só nos binários de debug) roda o `xy` de
  verdade, preso e solto, e tenta abrir e criar um arquivo, conectar e iniciar um
  programa: solto faz as quatro coisas; preso, morre por `SIGSYS` (ou, numa
  arquitetura sem o filtro, o Landlock recusa). Todos os testes de PDF, o do viewer e
  o e2e agora rodam com o processo preso.
- **Conferido também** no binário musl (os sete PDFs, os bytes aleatórios e a falta
  de memória): o `abort` do musl usa `tkill`, que entrou na lista por isso. O Windows
  compila (`cargo check --target x86_64-pc-windows-gnu`).
- **Medido** (o `xy` de debug, dependências otimizadas): abrir e, em 20 páginas,
  desenhar a 2x e ler o texto custa o mesmo preso e solto (224–231 ms num manual,
  298–312 ms num livro).
- **Para a etapa 2:** o relatório (`I`) dizer como o leitor está preso (um byte no
  `Document`), e o manual nas seis línguas, com a opção `pdf_sandbox`.

### Etapa 2 (2026-12-12): o relatório e o manual

- **O `Document`** (a resposta ao `Open`) leva como o processo está preso: a ABI do
  Landlock (0, nenhuma) e o filtro do seccomp, um byte cada, conferidos como o resto.
  O worker passa o `Shut` do começo do processo até o `Open`.
- **O relatório (`I`)** tem a linha `Reader`: `Shut in by the kernel: Landlock (ABI 6)
  and seccomp`, só o seccomp, só o Landlock, ou `Not shut in` e o porquê (fora do
  Linux, `pdf_sandbox` desligada, um kernel sem os dois).
- **O manual**, nas seis línguas: um item "preso, no Linux" nos limites do PDF, a
  linha do relatório, e `pdf_sandbox` entre as opções só do arquivo em
  `configuration.md`.
- **O backlog:** o item dos leitores presos diz que o do PDF está feito; ficam o
  SQLite e o Parquet (que antes precisam de um processo próprio), o Windows e o
  macOS.
