# Plano: mover para dentro de um arquivo compactado, e acrescentar a um que existe

Origem: conversa de 2026-12-28. Ao comparar as betas do ZTree de 12/11 e de 24/12/2026, o
autor perguntou o que valia trazer. Destes dois itens a beta de 24/12 trouxe a versão
dela: no Ctrl-F5, *Move* apaga os originais só depois de reler e testar o arquivo novo, e
*Update* acrescenta a um arquivo existente em vez de recriá-lo.

**Estado: etapas 1 a 5 feitas; 6 (traduções) por fazer.** As marcas **(?)** são decisões em
aberto, cada uma com a recomendação.

## O que existe hoje

- **F5 / Ctrl+F5** cria `.zip`, `.tar`, `.tar.gz` ou `.tgz` com o arquivo do cursor ou os
  marcados (`docs/manual/archives.md`). O prompt é `PromptKind::CreateArchive` em
  `src/app/prompts.rs`. Um destino que já existe é recusado com `<caminho> already
  exists`.
- **`ArchiveJob`** (`src/archive.rs`) grava um arquivo por vez, dentro de um orçamento
  de tempo por quadro, num temporário (`platform::create_tmp`) que só ganha o nome em
  `finish`. Esc chama `cancel`, que apaga o temporário. Os erros por arquivo ficam em
  `errors`, e o arquivo segue sem eles.
- **O Graft para outro disco** (`src/app/graft_cmd.rs`, `docs/plans/graft.md`) já
  implementa "copia, confere, só então apaga": relê a origem e compara com a lista do
  começo, e apaga pelo motor do Prune só o que estava na lista.
- **`Operation::delete(sources, to_trash)`** (`src/ops/mod.rs`) apaga uma lista de
  arquivos com progresso e Esc. A opção `delete_to_trash` (F12, padrão `false`) manda
  para a lixeira em vez de apagar.
- O plano `create-7z-xz.md` (proposta) deixa expressamente de fora "acrescentar arquivos
  a um arquivo que já existe". Este plano cobre essa parte, e serve aos formatos novos
  se aquele for aprovado.

## Parte 1: mover para dentro do arquivo compactado

### O que muda para quem usa

- No prompt do F5, **F4 alterna entre copiar e mover**, como o F4 já alterna modos nos
  prompts de busca. O rótulo mostra o modo: `ARCHIVE 12 files to (.zip, .tar, .tar.gz):`
  vira `ARCHIVE and DELETE 12 files to …:`. O padrão é copiar, e o modo não fica lembrado
  de uma vez para a outra **(?)**. Recomendação: não lembrar, porque um modo que apaga
  não deve aparecer ligado por conta de uma escolha antiga.
- Com o modo mover, o Enter abre uma pergunta antes de começar: `Archive 12 files (3.4 MB)
  into backup.zip, check it, and delete the originals?`. Mostra o número de arquivos e o
  tamanho, como a pergunta do Graft entre discos.
- Ao fim, a mensagem diz quantos arquivos entraram, quantos foram apagados e quantos
  ficaram, e por quê: `Archived 12 files into backup.zip; deleted 11, kept 1 (changed
  while archiving: notes.txt)`.

### Tudo ou nada até o apagar

1. **Lista e retrato.** Antes de gravar, guarda de cada arquivo o tamanho, a data de
   modificação e, no Unix, o par dispositivo/inode, lidos com `symlink_metadata`.
2. **Gravação** pelo `ArchiveJob` de hoje, com uma diferença: o conteúdo de cada arquivo
   passa por um SHA-256 (`sha2` já é dependência) no caminho até o gravador. Um link
   simbólico não tem conteúdo e guarda o alvo. Um arquivo com erro de leitura entra em
   `errors`, como hoje, e sai da lista do que pode ser apagado.
3. **Conferência do arquivo novo**, ainda com o nome temporário. É lido pelo `Reader` do
   próprio Xylem, o mesmo do Alt+F5:
   - a lista de entradas tem exatamente os nomes gravados, sem faltar nem sobrar;
   - cada entrada é extraída para um SHA-256, e o hash e o tamanho batem com os do passo 2;
   - cada link volta como link, com o mesmo alvo.
   Qualquer diferença apaga o temporário, não apaga nenhum original, e a mensagem diz
   qual entrada não bateu.
4. **Os originais estão como estavam?** Cada arquivo é olhado de novo e comparado com o
   retrato do passo 1: tamanho, data e inode. Um arquivo que mudou é mantido e listado na
   mensagem, e o arquivo compactado guarda a versão que foi lida. Isso não aborta o
   resto: o arquivo compactado está correto para o que contém.
5. **O nome final.** O temporário é renomeado, conferindo de novo que o nome está livre,
   como hoje.
6. **Apagar**, pelo `Operation::delete`, só o que passou nos passos 3 e 4. Para a lixeira
   ou não, conforme `delete_to_trash` **(?)**. Recomendação: seguir a opção, como o
   Delete. O motor de hoje já mostra progresso, aceita Esc e relata erros por arquivo.

Do passo 1 ao 5, uma falha ou um Esc deixa os originais intactos e não deixa arquivo
compactado. No passo 6 o arquivo compactado já está completo: um Esc ou um erro deixa
parte dos originais, e a mensagem diz quantos.

### Decisões

1. **Pastas que ficam vazias (?)**. Num Branch ou Showall, os marcados podem vir de
   várias subpastas. Recomendação: não apagar pastas, como o Move de arquivos não apaga.
   Quem quiser limpa com o Prune. Alternativa: apagar as que ficaram vazias e que
   estavam vazias só dos arquivos movidos.
2. **Conferir pelo hash ou relendo a origem (?)**. Calcular o hash durante a gravação lê
   cada arquivo uma vez só. Comparar o arquivo compactado com a origem byte a byte leria
   a origem duas vezes, e a segunda leitura poderia ver um conteúdo que mudou entre as
   duas. Recomendação: o hash durante a gravação.
3. **O custo da conferência.** Ler de volta um `.tar.gz` é descomprimir tudo, o que
   dobra mais ou menos o tempo. É o preço de poder apagar. O progresso mostra as duas
   fases (`Archiving`, `Checking`), e Esc funciona em ambas.
4. **Arquivo em uso.** No Windows, apagar um arquivo aberto falha, e isso vira erro
   relatado. No Unix não há como saber que outro processo vai escrever nele depois do
   passo 4. Esse resto de janela fica escrito no manual, como no Graft.
5. **Máquina remota e dentro de um arquivo compactado.** O F5 de hoje já recusa os dois.
   Nada muda.

### Modelo de ameaça

- Os arquivos lidos são do usuário. O que é lido de fora é o próprio arquivo recém-criado,
  no passo 3, e ele é lido pelo `Reader` com os limites de hoje (`MAX_ENTRIES`, caminho
  seguro, Esc). Um processo que troque o temporário durante a gravação seria pego pela
  conferência, porque os hashes não bateriam.
- O temporário é aberto por nós com `create_tmp`. A conferência relê o mesmo caminho: no
  Unix vale reabrir pelo descritor que já temos, ou conferir o inode antes e depois **(a
  conferir no `create_tmp`)**.
- Nenhum link é seguido. Apagar um link apaga o link, nunca o alvo.
- Um arquivo com o mesmo nome que o destino fica de fora da lista, como hoje. Assim o
  arquivo compactado nunca apaga a si mesmo.
- Como root, o prompt e a pergunta avisam, como os outros comandos que apagam.

## Parte 2: acrescentar a um arquivo compactado que existe

### O que muda para quem usa

Hoje, Enter com um nome que já existe dá erro. Passa a ser uma pergunta:

`backup.zip exists (240 entries): [A]dd to it  [R]eplace it  Esc`

- **Add** grava um arquivo novo com as entradas antigas mais as novas. Uma entrada nova
  com o mesmo nome de uma antiga a substitui, e a pergunta conta isso: `Add 12 files
  (3 replace entries with the same name)?` **(?)**. Alternativa: perguntar arquivo a
  arquivo, como o Copy faz com conflitos. Recomendação: a contagem na pergunta, porque um
  arquivo compactado de milhares de entradas tornaria a pergunta por arquivo inviável.
- **Replace** cria um arquivo novo e só no fim troca o antigo por ele. O antigo some
  apenas quando o novo está completo.
- O F4 da Parte 1 vale nos dois casos: acrescentar e apagar os originais.

### Como: sempre num temporário

Em nenhum caso o arquivo antigo é alterado no lugar. O arquivo novo é montado num
temporário ao lado, com as entradas antigas copiadas e depois as novas, e só no fim
recebe o nome do antigo por `rename`. Uma falha ou um Esc deixa o antigo intacto.

Por formato:

- **`.zip`**: as entradas antigas são copiadas sem descomprimir e recomprimir, com
  `ZipArchive::by_index_raw` e `ZipWriter::raw_copy_file` do crate `zip` (conferido na
  etapa 1, abaixo). Preserva método, datas, permissões e até entradas cifradas, que o
  Xylem não sabe ler, mas copia como bytes. O comentário do arquivo não vai junto: é
  copiado à parte com `set_comment`. O `ZipWriter::new_append` escreveria só o fim do
  arquivo, mais rápido em arquivos grandes, porém altera o arquivo no lugar. Uma falha
  no meio estragaria o antigo, por isso fica de fora.
- **`.tar`**: cada registro antigo (cabeçalho, blocos de extensão e dados) é copiado
  como bytes até o fim marcado pelos dois blocos zerados, e as novas entradas vêm
  depois. A cópia é feita por um copiador de blocos do próprio Xylem, não pelo modo cru
  do crate `tar`, que a etapa 1 mostrou não servir (abaixo).
- **`.tar.gz` / `.tgz`**: descomprime e recomprime. Concatenar um segundo membro gzip
  seria mais rápido e é válido no formato, mas exige que o leitor ignore os blocos zerados
  do meio (`tar -i`), o que muita ferramenta não faz. Fica de fora.
- **`.7z`, `.tar.xz`, `.tar.bz2`**: só se o `create-7z-xz.md` for aprovado, com a mesma
  regra de copiar para um temporário. Até lá, o Add nesses formatos é recusado com o
  motivo, e o Replace funciona normalmente.
- **Formato pelo conteúdo, não pelo nome.** O formato do arquivo que existe é detectado
  como o Alt+F5 faz. Um `.zip` que na verdade é um tar é recusado, e nunca regravado com
  o formato errado.

### Decisões

1. **Entradas antigas com nome inseguro (`..`, caminho absoluto) (?)**. O Xylem não as
   lista nem extrai. Ao copiar o arquivo inteiro, elas iriam junto como bytes, sem efeito
   no disco. Recomendação: copiar como estão e avisar na mensagem (`kept 2 entries Xylem
   does not list`), porque o Add não deve mudar o que não lhe pediram para mudar.
   Alternativa: recusar o Add.
2. **Permissões e dono do arquivo regravado.** O temporário recebe o modo do antigo
   (`set_mode`). O dono não pode ser trocado sem ser root, e isso fica escrito no manual.
3. **O destino é um link simbólico ou tem vários hard links (?)**. O `rename` trocaria o
   link por um arquivo comum, ou separaria o nome dos outros hard links. Recomendação:
   recusar com o motivo nos dois casos.
4. **O arquivo compactado está aberto no Alt+F5, nesta janela ou na outra.** Ao fim, a
   janela que o mostra é relida, como o `rescan_everywhere` faz com pastas **(a conferir
   como uma árvore de arquivo compactado aberta é recarregada)**.
5. **Espaço.** O temporário ocupa o tamanho do arquivo antigo mais o das entradas novas.
   É conferido o espaço livre antes de começar, como no Graft entre discos.

### Modelo de ameaça

Aqui, ao contrário da Parte 1, o Xylem lê um arquivo que pode ter vindo de fora: o
arquivo compactado que já existe é **hostil**.

- **Leitura limitada**, pelo `Reader` de hoje: `MAX_ENTRIES`, limite da soma dos nomes,
  Esc. No `.tar.gz` a descompressão roda em segundo plano, como ao abrir, e o temporário
  não passa do espaço livre conferido: um arquivo pequeno que vira terabytes para no
  limite em vez de encher o disco **(?)**. Recomendação: um teto de bytes descomprimidos
  igual ao espaço livre menos uma folga.
- **Cópia como bytes**: as entradas antigas não são interpretadas nem extraídas para o
  disco. Um nome com `..` ou um link dentro do arquivo não tem efeito no sistema de
  arquivos.
- **Nada no lugar**: só o temporário é escrito, e o antigo só é trocado no fim, com
  `rename`.
- **O arquivo antigo muda durante o Add** (outro processo escrevendo nele): retrato do
  tamanho, da data e do inode antes e depois. Se mudou, o temporário é descartado.
- **O que se cria tem de abrir**: a conferência da Parte 1 (passo 3) roda também no Add,
  sobre as entradas novas e sobre a lista completa, mesmo sem o modo mover.
  Recomendação: sempre conferir no Add, porque o arquivo regravado substitui o antigo.

## Resultado da etapa 1 (2026-12-28)

Experimentos em `~/.cache/xt-dev/zipcopy` e `~/.cache/xt-dev/tarcopy`, com as versões do
`Cargo.lock` (`zip` 9.9.0 só com `deflate`, como o Xylem; `tar` 0.4.46). Cada arquivo
de teste foi copiado entrada a entrada para um arquivo novo, com uma entrada nova no
fim, e o resultado foi testado com ferramentas de fora (`7z t`, `unzip -t`, `tar -x`
com `diff -r` contra a origem).

### zip: a cópia crua serve

| Caso | Resultado |
|---|---|
| Arquivo comum: pasta vazia, link simbólico, arquivo vazio, nome com acentos | `7z t` ok; modos, datas e o link preservados |
| ZipCrypto (`zip -P`) | ok com a senha, em `7z` e `unzip`; a cópia não precisa da senha |
| AES-256 (`7z -mem=AES256`), que o Xylem não lê | ok com a senha |
| Método BZip2, que o Xylem não liga | ok: a cópia não descomprime |
| Descritor de dados (`zip` para um pipe), com e sem ZipCrypto | ok; no ZipCrypto o descritor é mantido, como a senha exige |
| zip64 forçado (`zip -fz`) | ok; o campo zip64 da origem é refeito pelo gravador |
| zip64 real: uma entrada de 4,3 GiB (4,4 MB comprimida) | `7z t` ok; a cópia leva menos de 0,01 s |
| Nomes `../evil.txt` e `/abs.txt` | copiados como estão (decisão 1 da Parte 2) |
| Substituir uma entrada pelo nome | ok, pulando a antiga antes de gravar a nova |

Dois achados para o desenho:

- **O comentário do arquivo** não é copiado pelo `raw_copy_file`: vai à parte, com
  `set_comment`.
- **Nome repetido**: o `ZipWriter` recusa gravar duas entradas de mesmo nome
  (`Duplicate filename`). Então a entrada antiga tem de ser pulada antes de a nova
  entrar. E um arquivo hostil que já traga dois nomes iguais faz o Add parar com erro,
  sem gravar nada errado. A mensagem tem de dizer isso com clareza.

### tar: o modo cru do crate não serve

`Archive::entries()?.raw(true)` com `Builder::append(header, dados)` copiou GNU e PAX
byte a byte idênticos até o fim do arquivo, com nome longo, link simbólico, hard link,
pasta vazia e um esparso simples. A contagem de entradas principais na leitura crua bate
com a da leitura normal, então daria para casar cada uma com seu nome. O `.tar.gz` com
`MultiGzDecoder` e `GzEncoder` também passou. **Mas dois casos legítimos quebram:**

- **Esparso GNU com mais de 4 trechos.** Os blocos de extensão vêm logo depois do
  cabeçalho e não entram no campo de tamanho. No modo cru, o crate não os lê
  (`parse_sparse_header` só roda fora do modo cru) e toma o primeiro bloco de extensão
  como dados. A cópia para com `numeric field was not a number`.
- **Tamanho dado pelo registro PAX**, que é como o tar grava um arquivo acima de 8 GiB
  no formato PAX. No modo cru, o crate ignora o PAX e usa o tamanho do cabeçalho. A
  cópia para do mesmo jeito. Foi simulado com um arquivo de 1000 bytes cujo campo de
  tamanho diz 0 e o PAX diz 1000, que o GNU tar lê certo.

Nos dois casos a cópia para com erro em vez de gravar algo errado, e o Add desfaria
tudo. Mas recusaria arquivos legítimos, e o de mais de 8 GiB é justamente o caso em que
regravar faz sentido.

A leitura normal (sem o modo cru) entende os dois casos, mas reconstruir as entradas por
ela expande o esparso: um esparso hostil que declara terabytes viraria terabytes no
disco. Também fica de fora.

**Recomendação: um copiador de blocos próprio em `src/archive.rs`**, de umas 200
linhas, que lê o tar em blocos de 512 bytes e copia cada registro como está:

- confere a soma de cada cabeçalho; uma soma errada para tudo;
- tamanho dos dados: o `size` de um registro PAX (`x`) anterior, se houver; senão o
  campo do cabeçalho, em octal ou em base 256 (GNU);
- esparso GNU (`S`) com a marca de extensão: copia os blocos de extensão enquanto a
  marca seguir, com um teto de blocos;
- registros `L`, `K`, `x` e `g`: copiados como os outros. Do `L` e do `x` lê só o nome
  (`path`) e o tamanho (`size`), com teto de tamanho do registro (1 MiB), para saber o
  nome final da entrada que vem depois e poder pulá-la quando uma nova tiver o mesmo
  nome;
- fim nos dois blocos zerados, ou no fim dos dados, como o `tar` aceita;
- leva alvo de fuzzing próprio, como os outros leitores de arquivos de fora.

### Um caso novo para a decisão do nome repetido no tar

Um tar pode ter **hard links**: a entrada `b` diz "sou um link para `a`". Se uma entrada
nova substituir `a`, pulando a antiga, o link `b` passa a apontar para um nome que só
aparece depois dele, e a extração falha (ou liga `b` ao conteúdo novo). Recomendação:
recusar substituir um nome que seja alvo de hard link, dizendo qual link depende dele.
O zip não tem hard links.

### De passagem, fora deste plano

Num tar PAX com esparso, o crate mostra o nome interno do GNU tar
(`./GNUSparseFile.2638293/sparse`) em vez do nome real (`./sparse`), porque não aplica a
chave `GNU.sparse.name`. O Alt+F5 do Xylem usa a leitura normal do crate, então deve
mostrar esse nome errado hoje. A conferir e, se for o caso, registrar no BACKLOG.

## Resultado da etapa 2 (2026-12-28)

### O que foi feito

- **`src/archive.rs`**
  - Cada arquivo regular passa por um SHA-256 a caminho do gravador. O `ArchiveJob`
    guarda, na ordem, o nome e o que a entrada tem de ser ao ler de volta (`Wrote`):
    arquivo com tamanho e hash, link com o alvo, ou outro tipo (FIFO num tar), em que
    só o nome conta.
  - Fechados os arquivos, o `ArchiveJob` passa à fase de conferência: fecha o
    gravador e lê o temporário de volta noutra thread (`check_archive`). A leitura é
    sequencial, uma passada só, também no `.tar.gz`. A lista tem de ter os mesmos
    nomes, na mesma ordem e sem sobra; cada arquivo, o mesmo tamanho e o mesmo hash;
    cada link, o mesmo alvo. O zip ainda confere o CRC por conta própria. Só com tudo
    certo o `finish` dá o nome final; senão, apaga o temporário e diz qual entrada não
    bateu.
  - Esc na conferência para a thread na leitura seguinte, espera por ela (no Windows
    um arquivo aberto não pode ser apagado) e apaga o temporário.
  - **Um defeito que existia antes, corrigido de passagem:** o `append` do crate `tar`
    copia o arquivo inteiro sem conferir o tamanho que o cabeçalho declarou. Um arquivo
    que crescia durante a compactação gravava dados a mais, e o tar saía ilegível
    dali em diante. Agora vai exatamente o tamanho do cabeçalho: o que cresceu é
    cortado, o que encolheu é completado com zeros. O arquivo entra na lista dos que
    mudaram durante a leitura (`changed`), e a mensagem final cita o primeiro.
  - No zip, um arquivo que muda durante a leitura também é marcado (tamanho ou data
    diferentes depois de lido). Um erro de leitura no meio de uma entrada a desfaz
    (`abort_file`) e o resto segue.
  - Num tar, um erro de leitura depois de o cabeçalho ter sido gravado perde o arquivo
    inteiro. O tar não tem como desfazer uma entrada, e o temporário é apagado.
  - **Outro defeito antigo:** um FIFO num zip travava a criação para sempre, porque
    abrir um FIFO espera alguém escrever nele. Agora fica de fora, com o erro "not a
    regular file". No tar continua entrando como FIFO, só o cabeçalho.
- **`src/ui.rs`**: na conferência o rodapé mostra `Checking the archive: <nome>` e os
  bytes lidos de volta.
- **`src/app/mod.rs`**: a mensagem final ganha `N changed while being read, first: …`.
- **Manual** (`archives.md`) e **notas da 0.12.0** (`releases.md`), só em inglês. As
  traduções ficam para o fim da tarefa.

### Testes novos

- Um byte trocado no meio do arquivo fechado, antes da conferência, em `.zip`, `.tar`
  e `.tar.gz`: o arquivo não é criado e não sobra temporário. Usa o campo só de teste
  `tamper`. O conteúdo de teste não comprime, para que o byte caia nos dados: num
  arquivo que comprime quase a nada, o meio é cabeçalho local do zip, que o leitor não
  usa, e a troca passava. Isso não importa na prática, porque o zip lido de volta é o
  que se abre.
- `check_archive` contra um arquivo correto, e contra listas erradas: outro conteúdo,
  outro tamanho, outro nome, outro alvo de link, uma entrada a menos e uma a mais.
- Um arquivo que cresce e outro que encolhe entre o `stat` e a leitura, num tar: os
  dois são marcados, o tar confere e se lê, e o conteúdo é o dos 5 bytes declarados
  (`12345`, e `12` seguido de três zeros).
- Um FIFO num zip: fica de fora com o erro, sem travar, e o outro arquivo entra.
- Esc durante a conferência de um `.tar.gz` de 4 MiB: não sobra arquivo nem temporário.

### Medição

O conjunto tinha 2.162 arquivos e 761 MB: 103 MB de código-fonte, 400 MB aleatórios e
um arquivo de 250 MB metade texto, metade aleatório. A medição foi feita no perfil de
testes, em que as dependências (`flate2`, `sha2`, `zip`) já compilam com `opt-level =
3`, e o código do Xylem não.

| Formato | Gravar (com hash) | Conferir | Acréscimo |
|---|---|---|---|
| `.zip` | 20,2 s | 1,1 s | 5% |
| `.tar` | 1,1 s | 0,7 s | 58% (0,7 s) |
| `.tar.gz` | 18,9 s | 0,9 s | 5% |

**Ressalva:** a conferência leu o arquivo recém-gravado, que ainda estava no cache de
páginas. Num arquivo maior que a memória, ou num disco lento, ela lê do disco e custa
mais. O `.tar` cru é o pior caso relativo, porque a gravação quase não faz trabalho
além de copiar. Mesmo assim, o acréscimo em tempo absoluto é pequeno. **Decisão
recomendada:** manter a conferência em toda criação, como está.

O custo do hash na gravação não foi medido à parte. Pelo SHA-256 com instruções da CPU,
deve ficar abaixo de 1 s nesses 761 MB, perto dos 19–20 s de compressão.

## Resultado da etapa 3 (2026-12-29)

Decisões tomadas pela recomendação de cada **(?)** da Parte 1: o modo não fica
lembrado; o apagar segue `delete_to_trash`; pastas que ficam vazias ficam; a
conferência é pelo hash da gravação (etapa 2).

- **`src/archive.rs`**: cada arquivo que entra guarda um retrato (`Snap`: tamanho,
  data de modificação, tipo e, no Unix, dispositivo e inode), tirado do
  `symlink_metadata` lido antes da leitura. `ArchiveJob::unchanged()`, depois da
  conferência, devolve os que ainda batem com o retrato e não mudaram durante a
  leitura (estes podem ser apagados) e os nomes dos outros. `ArchiveJob::check_name`
  valida a extensão antes da pergunta, para não criar temporário que a resposta
  "não" deixaria para trás.
- **`src/app/prompts.rs`**: `PromptKind::CreateArchive` ganhou o `bool` do modo;
  `ConfirmKind::ArchiveMove` pergunta `ARCHIVE 3 files (1.2 KiB) into x.zip, check
  it, and delete the originals?` (ou `move the originals to trash`). Como root, o
  prompt no modo mover e a pergunta levam o aviso.
- **`src/app/commands.rs`**: F4 no prompt alterna o modo e o rótulo (`ARCHIVE` /
  `ARCHIVE and DELETE`); o rodapé mostra `F4 copy/move`. Esc durante a gravação ou a
  conferência diz `…was not created, and nothing was deleted`.
- **`src/app/mod.rs`**: ao fim do `ArchiveJob`, com o modo mover, o que passou vai
  para `Operation::delete`, e a mensagem do arquivo compactado vem antes do resumo
  do apagar (`Archived 3 files into x.zip. Deleted 3 of 3 files`), por um campo
  novo, `op_note`. Uma conferência que falha diz `; nothing was deleted`.
- **Manual em inglês**: seção `Moving files into an archive (F4)` em `archives.md`,
  a linha do F5 em `commands-keys.md`, e uma entrada em **New** nas notas da 0.12.0.
  As traduções e `.github/release-notes/v0.12.0.md` ficam para o fim.

Testes novos: `only_files_as_they_were_read_may_be_deleted_by_a_move` (arquivo que
cresce, que muda de data, que some, e no Unix que é trocado por outro de mesmo
tamanho e data); no app, mover com link simbólico (o link some, o alvo fica), F4 que
não fica lembrado, "não" na pergunta, nome com extensão errada, lixeira com Oops,
conferência que falha e Esc.

## Resultado da etapa 4 (2026-12-29)

- Enter com um nome que já existe pergunta `old.zip exists: REPLACE it with an archive
  of 3 files (1.2 KiB), once checked?`, com as opções `Replace` / `No`. Com o F4, a
  mesma pergunta acrescenta `, and delete the originals`. A opção `Add` entra na
  etapa 5.
- Decisão 3 da Parte 2 pela recomendação: link simbólico, pasta ou arquivo com mais de
  um hard link são recusados antes da pergunta (`… already exists, and it is a symbolic
  link`).
- `ArchiveJob::replacing` dá ao temporário as permissões do antigo e guarda o retrato
  dele (`Snap`). No `finish`, o nome tem de estar como no começo: o antigo igual ao
  retrato, ou, sem Replace, ainda livre. Senão o temporário é apagado: `old.zip changed
  meanwhile, and was kept` ou `new.zip appeared meanwhile`. Isso fecha um buraco que
  existia: antes, um arquivo criado com o mesmo nome durante a compactação era
  sobrescrito pelo `rename`. Resta a janela entre essa conferência e o `rename`.
- A mensagem final diz `…, in place of the old one`.
- A conferência de formato pelo conteúdo não se aplica ao Replace: o antigo não é lido.
  Um `.jar` que existe vira um zip comum, como já acontecia ao criar um `.jar`.
- Não conferido: um arquivo compactado aberto no Alt+F5 que é substituído (decisão 4).

## Resultado da etapa 5 (2026-12-29)

- A pergunta, com um arquivo que existe, passou a ser `old.zip exists: ADD 3 files
  (1.2 MB) to it, or REPLACE it, once checked?`, com `Add` / `Replace` / `No`.
- **Decisão 1 da Parte 2, mudada no caminho:** a contagem das entradas substituídas vai
  na mensagem final, não na pergunta. Contar antes exigiria ler a lista do antigo antes
  de perguntar, e num `.tar.gz` isso é descomprimir tudo com a tela parada.
- **A ordem mudou:** as entradas novas vão primeiro e as antigas depois, não o
  contrário. Assim uma antiga só é pulada quando a nova de mesmo nome já entrou: um
  arquivo novo que não dá para ler não custa a entrada antiga. Para quem lê o arquivo
  compactado a ordem não importa, porque não há mais nomes repetidos.
- `ArchiveJob::adding`: confere que o destino é um arquivo comum de um nome só (o
  mesmo `replaceable` do Replace), que o conteúdo é o formato do nome (o `ZipArchive`
  abre, ou o primeiro registro do tar é lido), o espaço livre (antigo mais novos) e,
  no zip, os nomes repetidos.
- **Nome repetido no zip:** o crate não recusa ao abrir, guarda só uma das entradas.
  A cópia perderia a outra sem aviso. `has_duplicate_names()` recusa antes de começar.
- **zip:** `by_index_raw` e `raw_copy_file`, com o comentário por `set_raw_comment`. A
  conferência de uma entrada copiada compara nome, tamanho, CRC-32 e tamanho
  comprimido, e lê os bytes comprimidos até o fim. Não descomprime: uma entrada cifrada
  passa.
- **tar:** `src/archive/tar_records.rs`, o copiador de blocos da etapa 1 (cerca de 300
  linhas com os testes): confere a soma de cada cabeçalho, entende tamanho octal e base
  256, `L`, `K`, `x` (só `path`, `linkpath` e `size`), `g` como registro sem nome, e os
  blocos de extensão do esparso GNU. Tetos: 1 MiB por registro lido na memória, 16
  registros antes de um cabeçalho, 4096 blocos de extensão. O nome que ele dá a cada
  entrada é o mesmo do crate `tar` (PAX `path`, senão nome longo GNU, senão prefixo e
  nome).
- A conferência do Add num tar usa o mesmo leitor, não o crate: as entradas novas por
  nome, tamanho e SHA-256 dos dados, e as copiadas pelo SHA-256 de todos os bytes do
  registro. Criar um tar (sem Add) continua conferido pelo crate.
- Hard link no tar que aponta para um nome substituído: o Add para com `same in
  old.tar is a hard link to a.txt, which the new a.txt would change; nothing was
  added`.
- Alvo de fuzzing `tar_records`: lê, copia e exige que a cópia leia como os mesmos
  registros. Três sementes feitas com o GNU tar: GNU com esparso de 7 trechos (com bloco
  de extensão), nome longo, link e hard link; PAX; PAX esparso. Um teste confere que as
  três são copiadas byte a byte.
- Não feito: recarregar uma árvore do Alt+F5 que mostra o arquivo compactado alterado
  (decisão 4). O manual diz para sair e abrir de novo. O teto de bytes descomprimidos
  do `.tar.gz` também ficou de fora: a saída é recomprimida, então o temporário cresce
  com o tamanho comprimido, e o espaço livre é conferido antes; um `.tar.gz` que
  descomprime a terabytes de dados custa tempo, mas os dados de um registro são
  copiados (ou pulados) em fatias de 4 MiB dentro do orçamento de cada passo, e o Esc
  interrompe entre fatias.

## Desenho

- **`src/archive.rs`**
  - `ArchiveItem` ganha o retrato da origem (tamanho, data, inode).
  - `ArchiveJob` ganha um hasher por item, escrevendo num `Write` que repassa ao
    gravador e soma o SHA-256, e guarda `(nome, tamanho, hash | alvo do link)` de cada
    entrada gravada.
  - `ArchiveJob::new` ganha a origem opcional: as entradas antigas a copiar, lidas do
    arquivo existente, que vão antes das novas e são puladas quando uma nova tem o mesmo
    nome.
  - Uma fase nova, `Check`, depois da gravação e antes do `rename`: abre o temporário com
    o `Reader`, confere lista, hashes e links, em passos com orçamento de tempo, como o
    `step` de hoje.
  - `finish` passa a substituir o destino quando ele existia (Add e Replace),
    conferindo de novo que o antigo não mudou.
- **`src/app/prompts.rs`**
  - `PromptKind::CreateArchive` ganha `delete: bool`, alternado com F4, e o rótulo muda
    com ele.
  - Destino existente: em vez do erro, um `ConfirmKind` com as opções Add / Replace.
  - Modo mover: a pergunta com contagem e tamanho antes de começar.
- **`src/app/mod.rs`** (o tick do `archive_job`): ao fim, com o modo mover, cria o
  `Operation::delete` só com o que passou na conferência e no retrato, e a mensagem
  final junta as duas fases.
- **`src/app/context_help.rs`** e a ajuda do prompt: o F4 e a pergunta do Add.

## Etapas

1. **Feita em 2026-12-28** (resultado acima): no zip, a cópia crua do crate serve; no
   tar, é preciso um copiador de blocos próprio.
2. **Feita em 2026-12-28** (resultado abaixo): a conferência ligada em toda criação,
   com hash durante a gravação e releitura antes do `rename`.
3. **Feita em 2026-12-29** (resultado abaixo): F4, pergunta, retrato, apagar.
4. **Feita em 2026-12-29** (resultado abaixo): Replace, o caso simples da pergunta nova.
5. **Feita em 2026-12-29** (resultado acima): Add em `.zip`, `.tar` e `.tar.gz`, com o
   copiador de blocos do tar e seu alvo de fuzzing.
6. **Manual em inglês** (`archives.md`, `commands-keys.md`), a ajuda de contexto, o
   BACKLOG. As seis traduções só no fim, com o OK do autor.

## Testes

- **Mover**: os originais somem e o arquivo compactado tem os mesmos nomes e conteúdos;
  com subpastas, arquivo vazio, nome com acentos e link simbólico (o link é apagado, o
  alvo fica).
- **Mover, arquivo que muda durante a gravação**: um arquivo alterado entre o passo 1 e
  o 4 é mantido e citado na mensagem. Os outros são apagados.
- **Mover, conferência que falha**: com um campo só de teste que corrompe uma entrada
  depois de gravada, nenhum original é apagado e não sobra arquivo compactado nem
  temporário.
- **Mover, Esc**: em cada fase (gravação, conferência, apagar), o resultado bate com o que
  o plano diz.
- **Mover, arquivo que não dá para ler**: fica de fora do arquivo compactado e não é
  apagado.
- **`delete_to_trash`**: com a opção ligada, os originais vão para a lixeira. Nos testes,
  a lixeira de mentira que os testes já usam.
- **Add**: `.zip`, `.tar` e `.tar.gz` com entradas antigas mais novas, lidas de volta; um
  nome repetido é substituído e contado; Esc deixa o antigo byte a byte igual.
- **Add, entrada cifrada num `.zip`** passa intacta, se a etapa 1 confirmar a cópia
  crua.
- **Add, formato pelo conteúdo**: um tar chamado `.zip` é recusado.
- **Add, copiador de blocos do tar**: GNU e PAX copiados byte a byte idênticos até o fim,
  com nome longo, esparso de mais de 4 trechos e tamanho dado pelo PAX (os dois casos em
  que o modo cru do crate falha); soma de cabeçalho errada e registro PAX acima do teto
  são recusados.
- **Add, tar com hard link**: substituir o alvo de um hard link é recusado, citando o
  link.
- **Add, zip hostil com dois nomes iguais**: para com a mensagem, sem temporário.
- **Add, comentário do zip**: o comentário do arquivo antigo continua no novo.
- **Add, destino link simbólico ou com hard links**: recusado.
- **Add, arquivo hostil**: mais entradas que `MAX_ENTRIES`, e um `.tar.gz` que
  descomprime além do teto, são recusados sem deixar temporário.
- **Replace**: o antigo só some com o novo completo; Esc deixa o antigo intacto.

## Fica de fora

- Tirar entradas de um arquivo compactado (Delete dentro do Alt+F5). Usaria o mesmo
  motor de cópia para um temporário, mas fica para um plano próprio.
- Atualizar só as entradas mais antigas que o arquivo no disco (o `-u` do `zip`).
- Gravar no lugar (`new_append`, gzip concatenado), pelos motivos acima.
- Máquina remota e montagem de nuvem como destino.
- Senha.
