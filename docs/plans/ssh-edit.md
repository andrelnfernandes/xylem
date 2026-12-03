# Editar arquivos na máquina remota (`E` por SSH e `docker://`)

Estado: implementado em 2026-12-02 (branch `ssh-edit`; manual em `remote.md` e `howto-ssh-edit.md`); aprovado pelo autor em 2026-12-02; plano em [ssh-edit-plan.md](ssh-edit-plan.md). Parte da fase 4 do SSH ([ssh-write.md](ssh-write.md);
BACKLOG, "Remote machines, phase 4"). O resto da fase 4 (eXecute e Git por ssh,
refresh periódico) fica para depois, com desenho próprio.

## Objetivo

Editar **arquivos de configuração em servidores Linux, entrando como root** (o uso
do autor), sem sair do Xylem: `E` num arquivo remoto abre o editor de sempre e,
quando ele fecha, a versão nova volta para o servidor.

Hoje `E` numa janela remota é recusado ("Not yet on a remote machine",
`src/app/commands.rs`). O `O` remoto já funciona, mas só de ida: copia para
`platform::run_dir()` e abre no programa do sistema; o que se salvar ali não volta,
e nada avisa disso.

## Metas

- `E` num arquivo da janela remota (ssh ou `docker://`), e o `E` do visualizador
  de um arquivo remoto, editam o arquivo do servidor.
- O arquivo continua o mesmo arquivo: **dono, grupo, modo, rótulo do SELinux,
  hard links e o link simbólico que aponta para ele ficam como estavam.**
- Nada é enviado se o arquivo não mudou.
- Nada é sobrescrito sem aviso se o arquivo mudou no servidor durante a edição.
- Se o envio falhar, nenhuma edição se perde: a cópia local fica e a tela diz onde.

## Fora do escopo

- `O` com volta (programa gráfico: não se sabe quando ele fecha). O `O` remoto só
  passa a dizer que abriu uma cópia.
- Criar arquivo novo pelo `E`; editar vários marcados de uma vez.
- `sudo` ou troca de usuário no servidor: o login do ssh é quem grava.
- Arquivos dentro de compactados (continuam só leitura).

## O que seria um fracasso

- Um config que perde o dono (`postgres` → `root`), o modo (`0600` → `0644`) ou o
  rótulo do SELinux, e o serviço para de ler o arquivo.
- Um link simbólico (`sites-enabled/x`) trocado por um arquivo comum.
- Um arquivo cortado no servidor sem que a tela diga e sem como reenviar.
- Uma mudança feita no servidor por outra pessoa apagada em silêncio.

## Abordagens

- **A, temporário + troca no fim** (o que o Copy remoto faz): atômico, mas o
  arquivo novo nasce sem o rótulo do SELinux (o SFTP não tem como copiar) e, num
  link, a troca põe um arquivo no lugar do link.
- **B, regravar o próprio arquivo** (`OPEN` com `WRITE|TRUNC` no arquivo que
  existe, como o `vim scp://`): o arquivo é o mesmo, então dono, modo, rótulo e
  links ficam. Não é atômico: uma queda no meio deixa o arquivo cortado.
- **C, B com backup `arquivo~` no servidor:** espalha arquivos pelo `/etc`, e
  programas que leem todo o diretório (`conf.d/*`) passariam a ler o backup.

**Escolhida: B (decisão do autor),** com o tamanho limitado (pedido do autor) para
que a janela de risco de uma queda seja de milissegundos.

## Como funciona

1. **`E` num arquivo remoto:**
   - recusa se não for arquivo comum, ou se passar do limite (abaixo);
   - descobre o caminho real (`REALPATH`): se o nome é um link, edita-se o
     arquivo para onde ele aponta, e é esse que se regrava. Link quebrado, ou
     caminho real que não é arquivo comum: recusa. Quando o caminho real é outro,
     a linha de estado diz qual ("Editing /etc/nginx/sites-available/x on host");
   - baixa o arquivo para uma pasta própria dentro de `platform::run_dir()`
     (0700), com o mesmo nome, e guarda na memória os bytes que leu (no máximo
     1 MiB: é a base de toda comparação depois, byte a byte, sem hash);
   - abre o editor pelo mesmo caminho do `E` local (`editor_for`: editor por
     padrão de nome, editor de binários, F12), na pasta da cópia.
2. **Quando o editor fecha:**
   - se a cópia não mudou (mesmos bytes): "No changes; nothing sent", e a cópia
     é apagada;
   - se o editor apagou a cópia: nada é enviado (nunca se zera um config por
     isso), e a tela diz. Se a cópia ficou vazia e o original não era: pergunta
     antes de enviar;
   - se mudou, confere o servidor de novo: lê o arquivo outra vez (até 1 MiB + 1
     byte; passar disso conta como mudado) e compara com os bytes baixados. Se
     mudou lá, pergunta: sobrescrever, ou não enviar (a cópia fica e a tela diz o
     caminho);
   - regrava: `OPEN` do caminho real com `WRITE|TRUNC` (sem `CREAT`: se o arquivo
     sumiu, é erro, não arquivo novo), escreve tudo, fecha;
   - confere: relê e compara com a cópia local. Deu certo: "Saved <nome> on
     <host>", a cópia é apagada e o visualizador, se mostrava esse arquivo,
     relê. Falhou em qualquer passo: a tela diz o que falhou e o caminho da cópia
     local, que fica até o Xylem fechar.
3. **Reenviar:** uma edição pendente é identificada pelo endereço (máquina,
   login, porta ou contêiner) e pelo caminho real, não pela janela. `E` de novo
   nesse arquivo pergunta: reenviar a cópia, ou descartá-la e baixar de novo. O
   reenvio passa pela mesma conferência do servidor, contra os bytes do download
   original; se o arquivo de lá mudou, a pergunta diz que pode ser o envio que
   falhou (arquivo cortado) ou outra pessoa, e as escolhas são as mesmas.
4. **A conexão:** o envio usa a conexão da janela, se ela ainda é desse endereço
   e responde. Se caiu durante a edição (timeout do ssh, contêiner reiniciado) ou
   a janela foi para outro lugar, o Xylem abre uma conexão nova ao mesmo endereço,
   como o Log faria (pedindo a senha, se for o caso). Se não conseguir, a cópia
   fica, como numa falha de envio.
5. **Sair com cópia não enviada** (decisão do autor, 2026-12-02): as cópias são
   apagadas ao sair, então Quit e Alt+Q avisam antes: "1 edited copy was not sent
   to the remote machine and will be lost. Quit anyway?" (ou "<n> edited copies
   were ..."), Yes/No, no lugar da pergunta "Quit?" (uma só). Envio em curso
   é recusado na primeira vez; um segundo Quit ou Alt+Q no mesmo envio pergunta
   "The send of <name> to <dest> has not finished; quitting now may leave it cut
   on the server. Quit anyway?" (Yes/No), para que um servidor que não responde
   não prenda o Xylem (revisão final, 2026-12-02). Uma pergunta "Quit?" feita antes de a cópia
   surgir também passa por esse aviso. A pasta `edit-<n>` é numerada para o
   processo todo e criada com `create_dir`, nunca reaproveitando outra.
6. **O `O` remoto** passa a dizer "Opened a copy; changes stay here (use E to edit
   on <host>)".

## Limites e segurança

O servidor é tratado como hostil, como na fase 3 (respostas limitadas, nada de
caminho vindo dele usado para escrever aqui). Novo:

- **Tamanho: até 1 MiB.** Acima disso, `E` recusa: "Too large to edit on the remote
  machine (over 1 MiB): Copy it here, edit, Copy it back". Configs têm KiB; 1 MiB
  em SFTP vai em menos de um segundo numa rede comum.
- **A regra "nunca gravar através de um link" da fase 3 tem uma exceção, só
  aqui:** o link é resolvido no `E`, pelo usuário que escolheu o arquivo, e o que
  se regrava é o caminho real. Antes de regravar, o caminho real é conferido de
  novo (`LSTAT`: tem de ser arquivo comum, não link).
- **A cópia local** fica em `run_dir` (0700, do usuário, apagada ao sair). Pode
  conter segredos (`.env`, chaves): é apagada assim que o envio é conferido, e o
  modo da cópia é 0600.
- **O que o editor faz com a cópia** é com ele; o Xylem só lê a cópia de volta,
  com o mesmo limite de 1 MiB: se passou disso na edição, não envia e mantém a
  cópia, para não abrir uma janela de risco maior.
- O download e o envio rodam fora da tela, numa thread. Esc para o download (o
  resultado é descartado). O envio não tem Esc: parar no meio cortaria o arquivo de
  propósito, e 1 MiB vai em menos de um segundo (decisão do plano, 2026-12-02).

## Decisões minhas

- Limite de 1 MiB, fixo (sem opção no F12 nesta versão).
- Editor que volta na hora (gráfico sem `--wait`): a cópia não mudou, então nada é
  enviado; a mensagem lembra que o editor precisa esperar (`code --wait`).
- Conflito: duas escolhas (sobrescrever ou não enviar), sem diff; o JFC pode
  comparar depois a cópia com o arquivo.
- Comparação pelos bytes (guardados na memória, até 1 MiB), não por data nem
  hash: a data do servidor pode não mudar numa edição rápida e não é confiável
  num servidor hostil, e um hash traria dependência à toa.
- Sem conferir permissões antes de editar: como root não há o que conferir, e
  com outro login o erro aparece no envio, com a cópia guardada.
- A edição pendente é do endereço e do caminho, não da janela, e o envio
  reconecta se preciso.
- Manual em inglês: seção nova em `remote.md` (ou a página do SSH) e a linha do
  `E` em `commands.md`.

## O que fica para quem constrói

Onde o estado da edição pendente vive (`App` ou a operação), os nomes, o texto
exato das mensagens, como a pergunta do conflito aparece (o `ask` de hoje serve).
