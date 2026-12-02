# Plano: pacotes Linux no viewer (.deb, .rpm e o pacote do Arch)

Origem: conversa de 2026-11-27, retomada em 2026-11-30. Pedido do autor: "Vamos
implementar esses dois visualizadores" (`.deb` e `.rpm`); em 2026-11-30, "pode
adicionar o do Arch também". **Estado: implementado na branch `linux-packages` (2026-11-30); PR pendente.**

## Objetivo

Saber o que um pacote baixado faz **antes** de `sudo dpkg -i`, `rpm -i` ou
`pacman -U`. V (e o Autoview) num pacote mostra um relatório: o que é, do que
depende, os scripts que rodam como root na instalação, e os arquivos que ele
põe no sistema, com avisos para o que merece um olhar. Nada é instalado,
extraído para o disco ou executado.

Hoje um `.deb` e um `.rpm` abrem em hex, e um `.pkg.tar.zst` abre como o tar
descomprimido, com a nota "Alt+F5 opens it as a folder".

## Metas, não metas e anti-metas

- **Metas:** o relatório no V e no Autoview para os três formatos; uma categoria
  nova no Scan (Alt+V), já reservada em [views.md](views.md) ("Scripts de
  instalação em pacotes").
- **Não metas (decisão do autor, opção A de 2026-11-27):** abrir o pacote como
  pasta (Alt+F5), extrair arquivos dele, verificar assinaturas, comparar com o
  que já está instalado, consultar repositórios.
- **Anti-metas:** o relatório não pode dar a impressão de que o pacote é seguro.
  Ele aponta; não promete nada sobre o que não aponta (como o Scan diz). Um
  pacote malformado nunca derruba nem trava o Xylem: é arquivo hostil.

## Formatos

Reconhecidos pelo conteúdo, com a extensão só como confirmação onde o formato
não se distingue sozinho:

- **Debian** (`.deb`, `.udeb`, `.ddeb`): um `ar` (`!<arch>\n`) cujo primeiro
  membro é `debian-binary`. O `filetype.rs` já reconhece. Um `ar` qualquer (`.a`,
  biblioteca estática) não é pacote.
- **RPM** (`.rpm`, inclusive `.src.rpm`): o lead `ed ab ee db`. Só o formato
  v3/v4 (o de todas as distribuições atuais); o v6 do rpm 6, se aparecer, é
  reconhecido e o relatório diz que a versão não é lida.
- **Arch** (`.pkg.tar.zst`, `.pkg.tar.xz`, `.pkg.tar.gz`, `.pkg.tar.bz2` e sem
  compressão): um tar cuja primeira entrada regular é `.PKGINFO` (antes dela podem vir
  `.BUILDINFO` e `.MTREE`, em qualquer ordem). Reconhecido **depois** da
  descompressão que o viewer já faz (`decompress.rs`), no ponto em que hoje sai a
  nota do tar.

## O relatório

Montado com `DocEvents`, como os de executáveis e certificados
([viewer-binaries.md](viewer-binaries.md), [viewer-certs.md](viewer-certs.md)).
`H` continua mostrando o hex. A ordem é a mesma nos três formatos:

1. **Resumo:** nome, versão, arquitetura, mantenedor/empacotador, tamanho
   instalado, descrição curta, e de onde veio cada informação ("declarado no
   cabeçalho", "lido do conteúdo").
2. **Avisos**, no alto, um por linha, em destaque (o mesmo estilo dos avisos de
   executáveis):
   - tem scripts de instalação (quais);
   - arquivos setuid ou setgid; arquivos ou pastas que qualquer um pode escrever;
   - links simbólicos relativos que sobem acima da raiz do pacote com `..`;
     nomes com `..`, com caracteres de controle ou de direção do texto
     (`bidi.rs`). Links absolutos (`/etc/alternatives/...`) são normais num
     pacote e não viram aviso;
   - arquivos em lugares sensíveis: `/etc/sudoers.d`, `/etc/cron*`,
     `/var/spool/cron`, `/etc/systemd`, `/usr/lib/systemd`, `/lib/systemd`,
     `/etc/profile.d`, `/etc/ld.so.conf.d`, `/etc/ld.so.preload`, `/etc/pam.d`,
     `/etc/security`, `/etc/udev/rules.d`, `/usr/lib/udev/rules.d`,
     `/etc/apt/sources.list.d`, `/etc/apt/trusted.gpg.d`, `/etc/yum.repos.d`,
     `/etc/pacman.d`, `/usr/share/libalpm/hooks`, `/etc/modprobe.d`,
     `/etc/xdg/autostart`, `/root`, `/home`;
   - arquivos de dono que não é root;
   - (RPM) gatilhos (`%trigger*`, `%filetrigger*`) e o interpretador de cada
     script quando não é um shell comum;
   - (Arch) `.INSTALL` presente; hooks do pacman no conteúdo.
   - Sem nenhum aviso, a linha diz "Nothing flagged", nunca "safe".
3. **Scripts**, cada um num bloco de código com o nome (`preinst`, `postinst`,
   `prerm`, `postrm`, `config`, `triggers`; `%pre`, `%post`, `%preun`,
   `%postun`, `%pretrans`, `%posttrans` e os gatilhos; as funções do `.INSTALL`).
   Mostrados como texto, com a mesma proteção contra caracteres de controle e de
   direção que o viewer aplica ao texto.
4. **Dependências e relações:** Depends, Pre-Depends, Recommends, Suggests,
   Conflicts, Breaks, Replaces, Provides (deb); Requires, Provides, Conflicts,
   Obsoletes, e os fracos (RPM); depends, optdepends, conflicts, provides,
   replaces (Arch).
5. **Arquivos:** a lista, com modo, dono, grupo, tamanho e destino do link; os
   que têm aviso vêm marcados. Os arquivos de configuração (`conffiles`,
   `%config`, `backup` do Arch) marcados como tais.
6. **(RPM) Assinatura e changelog:** o ID da chave e o algoritmo, mostrados e
   **nunca verificados** (o relatório diz isso, como nos certificados); as
   últimas entradas do changelog.
7. **Leitura:** o que foi lido e o que não foi (por exemplo, "data.tar not read
   in Autoview: V shows modes and owners").

## De onde vem cada coisa

- **Debian:**
  - `control.tar` (`.gz`, `.xz`, `.zst` ou sem compressão), que vem logo no
    início: `control`, os scripts, `conffiles`, `md5sums`, `triggers`.
  - `data.tar` (`.gz`, `.xz`, `.zst`, `.bz2`, `.lzma` ou sem compressão):
    modos, donos e links, que só ele tem.
  - **V:** lê o `data.tar` inteiro, em streaming, sem guardar o conteúdo dos
    arquivos (só os cabeçalhos do tar), com teto de bytes descomprimidos, de
    entradas e de tempo, e o Esc para. Passou do teto: o relatório mostra o que
    leu e diz onde parou. Ver "Em duas fases", abaixo.
  - **Autoview:** não abre o `data.tar`. A lista de arquivos vem do `md5sums`
    (só nomes; pode faltar e pode mentir: o relatório diz "as declared by
    md5sums"), e a linha de leitura sugere V.
- **RPM:** só o lead, a assinatura e o cabeçalho, que vêm no início do arquivo e
  trazem tudo (arquivos com modo, dono, flags e links; scripts; dependências;
  changelog). O payload (cpio comprimido) **não** é lido, nem no V: o `rpm`
  instala os modos e donos do cabeçalho, então o cabeçalho é a fonte certa. O
  relatório diz "as declared in the header".
- **Arch:** `.PKGINFO` (metadados e dependências), `.INSTALL` (o script) e
  `.MTREE` (gzip; modo, dono, tamanho e destino de cada arquivo), todos no início.
  - **Autoview:** só o que está na parte já descomprimida (a do viewer hoje).
    Com o `.MTREE` lido, a lista com modos vem dele, "as declared by .MTREE".
  - **V:** além disso, lê os cabeçalhos do tar inteiro, com os mesmos tetos do
    `.deb`; o `pacman` instala o que está no tar, então essa é a lista que vale.
    Um modo ou dono do tar diferente do `.MTREE` vira aviso.

## Em duas fases, no V

Hoje os relatórios rodam de uma vez, na linha da tela (`render_binary`), e só as
tabelas leem em segundo plano com cancelamento (`read_table_in_background`).
Para o `data.tar` e o tar do Arch, **decisão minha**:

1. **Na hora:** o relatório com o que está no início do arquivo (o
   `control.tar`, o cabeçalho RPM, o `.PKGINFO`, o `.INSTALL` e o `.MTREE`). A
   linha de leitura diz "reading data.tar… (Esc stops)".
2. **Em segundo plano:** uma thread lê os cabeçalhos do tar, com um sinal de
   parada como o das tabelas; ao terminar (ou ao parar no teto, no tempo ou no
   Esc), o relatório é refeito com os modos, os donos e os avisos deles, e a
   linha de leitura diz o que foi lido.

Isso pede uma leitura de descompressão em streaming (um `Read` sobre o arquivo)
com os mesmos limites de memória do `decompress.rs`, que hoje só trabalha sobre
um bloco já em memória. O RPM não tem a segunda fase. O Autoview só faz a
primeira.

## Scan (Alt+V)

Uma categoria nova, **Packages**, entre Executables e Office. Decisão do autor
(2026-11-30): um pacote entra nela por **qualquer script de instalação** ou por
um **aviso forte**:

- setuid ou setgid; arquivo ou pasta que qualquer um pode escrever;
- `..` ou caracteres de controle e de direção do texto nos nomes; link relativo
  que sobe acima da raiz;
- arquivo em `/etc/sudoers.d`, `/etc/ld.so.preload`, `/etc/pam.d`,
  `/etc/apt/sources.list.d` (e os equivalentes `/etc/yum.repos.d` e
  `/etc/pacman.d`);
- gatilhos do RPM;
- `.MTREE` que contradiz o tar (só no V, onde o tar é lido).

Os outros avisos (systemd, cron, dono que não é root etc.) aparecem no relatório
do V, mas sozinhos não põem o pacote na categoria. Por isso cada aviso leva um
nível (forte ou não), e a linha do achado resume os fortes e os scripts
("postinst, setuid: /usr/bin/x"). O Scan chama a mesma função de avisos do
viewer, com os limites do V (ou o `member` de 64 MiB dentro de um arquivo
compactado) e um tempo por arquivo; estourou, o pacote vai para "Not analysed"
com o motivo, como os outros. Numa montagem do rclone ou por SSH a leitura de
conteúdo continua desligada, como já é.

## Segurança

Modelo de ameaça: o pacote foi feito para enganar quem o inspeciona ou para
derrubar o inspetor.

- **Nenhum parser novo em C.** `ar` e o cabeçalho RPM são lidos à mão (formatos
  simples e com tamanhos explícitos); tar pela crate `tar` que o `archive.rs` já
  usa; descompressão pelas crates em Rust que já são dependência (`flate2`,
  `lzma-rust2`, `ruzstd`, `bzip2`), com os limites de memória do `decompress.rs`.
  Por isso o relatório também roda no Autoview.
- **Todo tamanho lido do arquivo é conferido** contra o que resta do arquivo e
  contra um teto antes de alocar: membros do `ar`, entradas e tamanho do índice
  do cabeçalho RPM, contagens de arrays, strings sem terminador, offsets fora do
  bloco, entradas do tar e nomes longos (GNU/PAX).
- **Tetos** (valores finais a medir na implementação, como nos outros
  relatórios): bytes descomprimidos do `data.tar`/tar do Arch (sugestão: o
  mesmo `MAX_BINARY` de 256 MiB), número de arquivos listados (sugestão: 1 milhão
  lidos, a lista mostrada cortada antes com a contagem do resto), tamanho de
  cada script mostrado, tamanho do cabeçalho RPM, tempo (o `limits.time` do V e
  do Autoview).
- **Esc e tempo** param a leitura do `data.tar`, como nos outros leitores.
- **Tetos da segunda fase, decididos pelo autor em 2026-11-30** depois de medir
  (build release, ~50 MB/s com xz): 3 s e 256 MiB cortavam pacotes comuns
  (`linux-image` de 108 MB em 3,47 s; `firefox-esr` de 80 MB parava nos 256 MiB com 42
  arquivos). A segunda fase, que roda em segundo plano e para com Esc, usa **60 s e
  2 GiB** descomprimidos. A memória não cresce com o teto: só os cabeçalhos são
  guardados. Um pacote cujo dicionário passa do limite de memória do viewer (64 MiB),
  como o do Brave, não tem a segunda fase, e o relatório diz por quê.
- **`panic_guard`** em volta do relatório, no viewer e no Scan, como em
  `render_binary`.
- **Nada vai para o disco**: nenhum membro é extraído, nem para arquivo
  temporário.
- **Texto de fora**: nomes, campos e scripts passam pela mesma limpeza de
  caracteres de controle e de direção do resto do viewer; campos que não são
  UTF-8 são mostrados com escape, nunca descartados em silêncio.
- **Fuzz**: testes com pacotes corrompidos (tamanhos que mentem, índices fora do
  bloco, tar cortado, compressão inválida) não podem causar pânico, travamento
  nem alocação gigante.

## Abordagens consideradas

1. **V lê o `data.tar` com teto; Autoview não (escolhida em 2026-11-30).** Dá os
   avisos que importam no `.deb` (setuid, permissões) e mantém o Autoview
   instantâneo.
2. **Nunca ler o `data.tar`.** Mais simples, mas o `.deb` ficaria sem os avisos
   de modo, que são o centro do relatório. Descartada.
3. **Abrir o pacote como pasta (opção B).** Fora por decisão do autor em
   2026-11-27; pode vir depois, num PR próprio (pede leitor de cpio para o RPM e
   tipos novos no `archive.rs`).

## Decisões tomadas por mim (o autor pode mudar)

- Um módulo só para os três formatos, com o mesmo relatório:
  `src/viewer/linux_pkg.rs` (o `package.rs` já existe, para pacotes ZIP/XML).
- O pacote do Arch entra no mesmo PR (pedido do autor), mas pode ser a última
  etapa.
- RPM: só o cabeçalho, também no V.
- Nome da categoria do Scan: **Packages**.

## Testes

- Pacotes pequenos montados no próprio teste (como os outros viewers), cobrindo:
  sem scripts, com cada script, setuid, mundo-gravável, link que sai, nomes
  com `..` e bidi, lugares sensíveis, cada compressão do `control.tar` e do
  `data.tar`, `.deb` sem `md5sums`, RPM com e sem assinatura, Arch com e sem
  `.MTREE`/`.INSTALL`, e `.MTREE` que contradiz o tar.
- Os pacotes do próprio Xylem (`packaging/linux/packages.sh`, cargo-deb e
  cargo-generate-rpm) são o caso real "sem scripts"; conferidos à mão contra
  `dpkg-deb -I`/`-c` e `rpm -qip`/`--scripts`, não nos testes automáticos.
- Os casos hostis da seção Segurança.

## Versão

Pelo [roadmap](roadmap.md), um release nunca espera um trabalho pela metade: a
0.10.0 sai sem este recurso, que entra na versão seguinte, com as notas na seção
dela.

## Documentação

`docs/manual/viewer.md` (formato novo), `views.md` do manual (a categoria do
Scan), `releases.md` (a versão em que entrar, **New**), nas 6 línguas; README e site se listarem
os formatos do viewer; BACKLOG ("New formats", primeiro `.deb` e `.rpm`) e o
`views.md` dos planos (a linha reservada).
