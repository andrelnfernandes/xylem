# Máquinas remotas (SSH)

O Xylem pode exibir os arquivos de outra máquina, acessada via SSH, como uma
árvore: sozinha, ou com esta máquina ao lado na [tela dividida](split.md).

## Como abrir

Digite o endereço em `L` ([Log](treespec.md)), ou passe-o para `xy` na linha de
comando:

- `user@host:` — o diretório pessoal (*home*); `user@host:/srv/www` — aquele
  diretório;
- `ssh://[user@]host[:port][/path]` — com porta, ou sem usuário (como no seu
  `~/.ssh/config`).

O Xylem executa o seu próprio `ssh`, portanto tudo o que você usa no terminal
funciona da mesma forma: `~/.ssh/config` (apelidos de host, portas, ProxyJump),
chaves, o agente e `known_hosts`. Não é preciso instalar nada na outra máquina:
o Xylem fala SFTP, que todo servidor SSH já possui (Linux, BSD, macOS,
Windows).

Para voltar sem digitar o endereço de novo, salve a pasta como
[favorito](bookmarks.md) (Ctrl+F11) e dê um nome a ele.

## Senhas e perguntas

Quando o ssh pergunta algo, a pergunta aparece no rodapé:

- uma **senha** ou a **frase secreta** (*passphrase*) de uma chave: digitada de
  forma oculta; Enter envia, Esc desiste da conexão. O Xylem a repassa ao ssh e
  não guarda nada.
- um **host desconhecido**: o host e a impressão digital (*fingerprint*) de sua
  chave, para conferir antes de responder `yes` (o ssh então o memoriza em
  `known_hosts`, como de costume).

`Esc` durante a conexão cancela. Com chave e agente, nada é perguntado.

![O ssh pedindo a senha de deploy@webserver no rodapé do Xylem](../../screenshots/remote-password.png)

## O que funciona

A árvore, a janela de arquivos, [Filespec](filespec.md), Branch, Showall,
marcações, [o visualizador](viewer.md), [Ctrl+S e Ctrl+V](search.md), Autoview,
Info (Alt+I), os modos de exibição (owner mostra os IDs numéricos de usuário e
grupo, que é o que o SFTP envia), [Comparar](compare.md) e Abrir (`O` baixa uma
cópia e a abre aqui; as alterações nessa cópia ficam aqui).

**Copiar** traz os arquivos para cá, com suas permissões e datas (com precisão
de segundos, como o SFTP mantém), mas ninguém mais aqui pode gravá-los: o grupo
e os outros perdem a escrita. Um servidor Windows inventa os seus modos
(`-rw----rwx`), então os arquivos dele chegam como `644`. Com a tela dividida, sugere a janela desta
máquina como destino. Alt+C (com caminhos) também funciona, com os caminhos
começando na raiz da janela remota.

![Tela dividida: três backups marcados na máquina remota, à esquerda, prestes a serem copiados para uma pasta desta máquina, à direita](../../screenshots/remote.png)

**Renomear** (um arquivo, um diretório ou os arquivos marcados com uma
máscara) e **Criar diretório** funcionam na máquina remota como aqui. Renomear
nunca substitui um arquivo sem perguntar; depois de um sim, o servidor o
substitui de uma vez, se puder (o OpenSSH pode), e senão o Xylem avisa e deixa
os dois.

**Copiar para a máquina remota** também funciona: da janela desta máquina;
com a tela dividida, a janela remota é o destino sugerido; ou digite um
caminho da janela remota, ou o endereço dela (`usuário@host:/srv/www`, dentro
da pasta em que a janela foi aberta). Cada arquivo é gravado num temporário ao
lado do destino, tem o tamanho conferido, recebe as permissões (sem setuid e
setgid) e a data, e só então vai para o lugar; Esc apaga o temporário. Copiar
dentro da máquina remota funciona do mesmo jeito. Links simbólicos não são
recriados lá, e isso é avisado.

**Mover** funciona em todas as direções: daqui para a máquina remota e de
volta (o original só é apagado depois que a cópia está no lugar e conferida), e
dentro da máquina remota (um renomear lá). **Excluir**, **Prune** e as mesmas
ações na tela de Uso também funcionam. Numa máquina remota **não há lixeira**: a
pergunta diz isso, e o Oops não tem o que restaurar. Nada é apagado através de
um link simbólico: um link é apagado como ele mesmo. O Prune deixa de fora
outros discos montados dentro do ramo, distinguidos pela extensão `statvfs` do
OpenSSH; num servidor sem ela, o Prune é recusado.

**Atributos** recebe permissões em octal (`644`) ou como o `chmod` as recebe
(`u+x`), como uma máquina Unix, mesmo a partir do Windows. O umask daquela
máquina não é conhecido, então lá uma mudança tem de nomear alguém (`a+x`,
nunca `+x`); **Nova data** acerta a data, ao segundo. Nenhum dos dois
passa por um link simbólico. Os [Duplicados](duplicates.md) também funcionam
lá.

O **Edit** (`E`) também funciona: veja [Editar um arquivo na máquina
remota](#editar-um-arquivo-na-máquina-remota). O **eXecute** também: veja
[Executar um comando na máquina remota](#executar-um-comando-na-máquina-remota).
F3 relê um diretório; não há atualização automática.

**F8** em uma janela remota abre uma janela nesta máquina (na pasta em que o
Xylem começou), permitindo ter ambas lado a lado.

## Editar um arquivo na máquina remota

`E` sobre um arquivo de uma janela remota o abre no seu editor e, quando o
editor fecha, o arquivo no servidor é regravado com o que você salvou. O
[passo a passo](howto-ssh-edit.md) mostra isso com o arquivo de configuração
de um servidor.

### O que acontece

1. O Xylem baixa o arquivo. O rodapé diz `Downloading <name> from <dest>...`
   (`<dest>` é `usuário@host`, ou `docker:container` para um container).
   **Esc** interrompe o download e nada fica para trás:
   `Download of <name> cancelled`.
2. O arquivo abre no seu editor, a partir de uma cópia nesta máquina, assim
   como o `E` faz aqui: [o mesmo editor, moldura e tema](execute.md). Um
   arquivo binário precisa de um editor hexadecimal, como aqui.
3. Você edita e salva no editor, e depois sai dele. (Um editor na moldura,
   `editor_in_frame`, funciona do mesmo jeito. Se o download de outro arquivo
   terminar enquanto um editor na moldura está aberto, ele espera esse editor
   fechar.)
4. O Xylem lê a cópia de volta. Se ela mudou, o rodapé diz
   `Sending <name> to <dest>...` e o arquivo do servidor é regravado.
5. O Xylem lê o arquivo de volta do servidor e confere que ele tem exatamente
   os bytes enviados. Só então o rodapé diz `Saved <name> on <dest>`, a cópia
   é apagada e a janela mostra o novo tamanho e a nova data. Se o visualizador
   (`V`) estava mostrando esse arquivo, ele mostra o novo texto.

O editor precisa **esperar** até você fechar o arquivo. Editores de terminal
(`vim`, `nano`, `nvim`, `micro`) esperam. Os gráficos voltam na hora, a menos
que se diga o contrário: `code --wait`, `subl -w`, `gedit -s`. Defina isso na
página 1 do **F12** (ou em `$VISUAL`). Se o editor não esperar, o Xylem
encontra a cópia sem alteração e diz `No changes; nothing sent (if the editor
did not wait, set it to wait, e.g. code --wait)`. Nada se perde: a cópia foi
apagada, então pressione `E` de novo, agora com o editor configurado para
esperar.

### O próprio arquivo é regravado

O Xylem abre o arquivo existente no servidor para escrita, esvazia-o e grava o
novo conteúdo. Ele nunca grava um arquivo temporário para renomeá-lo por cima
do original, que é o que o Copy faz. Assim o arquivo mantém o que faz dele
aquele arquivo: dono, grupo, permissões, rótulo do SELinux e seus hard links.
É por isso que `/etc/nginx/nginx.conf`, um arquivo que só o root pode ler,
continua legível pelos mesmos usuários depois de uma edição.

O preço: a escrita não é atômica. Por um instante o arquivo fica vazio ou
gravado pela metade. Um programa que o leia nesse momento vê isso. É por isso
que o envio **não pode ser interrompido com Esc** (interromper deixaria o
arquivo cortado), e por isso sair do Xylem é recusado enquanto ele roda:
`Sending <name> to <dest>; quit when it is saved`. Um arquivo de até 1 MiB vai
em bem menos de um segundo. Um envio que não termina (um servidor que parou de
responder) não deve manter o Xylem aberto, então sair de novo durante o mesmo
envio pergunta: `The send of <name> to <dest> has not finished; quitting now
may leave it cut on the server. Quit anyway?` **Yes** sai (Alt+Q para o seu
diretório), e o arquivo no servidor pode ficar cortado; **No** fica.

### O limite de 1 MiB

Tanto o arquivo no servidor quanto a cópia editada têm limite de **1 MiB**
(1.048.576 bytes). Isso é para arquivos de configuração, scripts e anotações,
e limita o tempo durante o qual um arquivo fica aberto para regravação. É
fixo: não há opção para isso.

- Um arquivo maior no servidor não é baixado:
  `Too large to edit on the remote machine (over 1 MiB): Copy it here, edit, Copy it back`.
- Uma cópia que passou de 1 MiB no editor não é enviada:
  `The copy is over 1 MiB; not sent. It stays at <copy>`.

### Links simbólicos e outros arquivos

Um link simbólico é seguido: o arquivo para o qual ele aponta é editado, e o
rodapé diz qual: `Editing <path> on <dest>`. Outros nomes do mesmo arquivo (um
link em `sites-enabled` para um arquivo em `sites-available`) terminam no
mesmo lugar. O próprio link não é tocado.

Um link que não aponta para nada, um diretório e qualquer arquivo que não seja
um arquivo comum (um dispositivo, um socket) são recusados:
`Cannot edit on <dest>: <reason>`, onde o motivo pode ser `not a regular file`.

### Quando nada é enviado

O Xylem não envia nada, e diz por quê, quando:

- **A cópia não mudou**, ou você não salvou: `No changes; nothing sent ...`,
  como acima.
- **A cópia foi apagada** enquanto você editava: `The copy was deleted;
  nothing sent to <dest>`.
- **A cópia passa de 1 MiB**, como acima.
- **O editor saiu com erro**, como o `:cq` do Vim, que quer dizer "não
  salvar", na moldura ou não: `The editor exited with <status>; nothing sent.
  Your copy stays at <copy>`.
- **A cópia está vazia.** Um arquivo vazio pode ser o que você quer, ou um
  engano, então o Xylem pergunta: `The copy of <name> is empty. Empty it on
  <dest>?` Responder não (ou Esc) diz `Nothing sent to <dest>. Your copy stays
  at <copy>`.

### Mudou no servidor enquanto você editava

Antes de gravar, o Xylem compara o que o servidor tem com o que ele baixou
(pelos bytes, não pela data, que um servidor pode não atualizar). Se forem
diferentes, alguém ou alguma coisa alterou o arquivo nesse meio-tempo, e
gravar perderia essa alteração. A pergunta é `<name> changed on <dest> while
you edited it. Overwrite it?`, com duas opções:

| Opção | O que faz |
|---|---|
| Overwrite | grava a sua cópia por cima do que o servidor tem agora |
| Do not send | não envia nada: `Not sent. Your copy stays at <copy>` |

Esc é o mesmo que Do not send. Não há diff. Se você não sabe o que mudou,
escolha Do not send, olhe o arquivo do servidor (abra-o com `V`) e decida.

### Quando o envio falha: a cópia guardada

Se o envio não se completa, o rodapé diz
`Not saved on <dest>: <reason>. Your copy stays at <copy>`, e a cópia é
guardada, com o que você editou. O motivo é o que o servidor ou a conexão
disse: `Permission denied`, `No such file`, uma conexão que caiu. Também pode
ser `the server has other bytes than those sent`, quando a releitura não
confere; o arquivo no servidor fica então num estado desconhecido, então olhe
para ele antes de qualquer outra coisa.

Pressione `E` de novo no mesmo arquivo. O Xylem pergunta
`<name> has a copy not sent to <dest>. Send it, or download again?`:

| Opção | O que faz |
|---|---|
| Send it | envia a cópia de novo, sem abrir o editor |
| Download again | apaga a cópia e baixa o arquivo de novo |
| Cancel (ou Esc) | deixa tudo como está |

No "Send it", a comparação é com o **primeiro** download, então uma alteração
no servidor desde então é percebida: a pergunta passa a ser
`<name> changed on <dest> since you opened it (a send that failed, or someone
else). Overwrite it?`, com as mesmas duas opções. Enquanto a cópia está aberta
no editor, o `E` diz `<name> is open in the editor`. Enquanto outro download
ou envio roda, ele diz `Wait for the remote edit in progress`.

As cópias guardadas são apagadas quando o Xylem fecha, então sair avisa antes:
`1 edited copy was not sent to the remote machine and will be lost. Quit
anyway?` (`<n> edited copies were ...` para várias). **No** fica; copie a que
você precisa a partir do caminho dela, ou envie-a com `E`, e então saia. A
mesma pergunta substitui o `Quit?` (o Alt+Q também). Um envio em andamento não
é perguntado: o Xylem não sai até ele terminar, a menos que você saia duas
vezes (veja "O próprio arquivo é regravado", acima).

### Uma conexão que caiu

Se a conexão caiu enquanto o editor estava aberto (um notebook que dormiu, uma
VPN que reconectou), o Xylem abre uma nova para o mesmo endereço antes de
enviar: `Connecting to <dest> to send <name>... (Esc cancels)`. Se o ssh pedir
uma senha, a pergunta aparece como de costume. **Esc** cancela a conexão: o
rodapé diz `Not saved on <dest>: cancelled. Your copy stays at <copy>`, e o
`E` sobre o arquivo oferece enviá-la.

### Permissões

A escrita é feita pelo login com que você se conectou, como seria com o `ssh`.
O Xylem nunca usa `sudo` e nunca o pede. Como **root** tudo funciona. Com
outro login, um arquivo em que você não pode gravar é baixado e editado do
mesmo jeito, e a recusa aparece no envio, com a cópia guardada:
`Not saved on <dest>: Permission denied. Your copy stays at <copy>`. Para
editar arquivos do sistema, conecte-se com um login que possa gravá-los
(`root@host:/etc`).

### A cópia e os segredos

A cópia fica numa pasta privada desta execução do Xylem (`edit-<n>` no seu
diretório de execução, modo `0700`), e o arquivo da cópia tem modo `0600`,
então outros usuários desta máquina não podem lê-la, mesmo quando o arquivo no
servidor é um `.env` ou uma chave. Ela é apagada assim que o envio é
conferido, ou quando não há nada para enviar, e qualquer cópia guardada é
apagada quando o Xylem fecha. O nome da cópia é o nome real do arquivo, para
que o editor escolha a sintaxe certa; o servidor nunca decide onde nesta
máquina a cópia vai parar.

### Abrir (`O`) não é Edit

O `O` numa máquina remota abre uma **cópia** no programa que o seu sistema usa
para aquele tipo de arquivo. Nada volta, como quer que você salve: a mensagem
diz isso, `Opened a copy; changes stay here (use E to edit on <dest>)`
(`Opened <n> copies; ...` para vários arquivos). Use `E` para alterar o
arquivo no servidor.

### Containers

O `E` numa janela `docker://` funciona do mesmo jeito, pelo `sftp-server` do
container. Um arquivo que está numa pasta montada desta máquina (`-v`) é
regravado ali, e é um arquivo desta máquina.

### As mensagens

| Mensagem | O que diz |
|---|---|
| `Downloading <name> from <dest>...` | o arquivo está sendo trazido; Esc interrompe |
| `Download of <name> cancelled` | você pressionou Esc; nada foi guardado |
| `Wait for the remote edit in progress` | um download ou envio por vez |
| `<name> is open in the editor` | `E` de novo num arquivo sendo editado |
| `Editing <path> on <dest>` | o arquivo era um link: este é o caminho real |
| `Cannot edit on <dest>: <reason>` | não foi possível trazer o arquivo ou fazer a cópia |
| `Too large to edit on the remote machine (over 1 MiB): ...` | o arquivo no servidor passa de 1 MiB |
| `No changes; nothing sent (...)` | a cópia está como foi baixada |
| `The copy was deleted; nothing sent to <dest>` | a cópia sumiu |
| `The copy is over 1 MiB; not sent. It stays at <copy>` | a edição cresceu demais |
| `The editor exited with <status>; nothing sent. Your copy stays at <copy>` | o editor saiu com erro |
| `The copy of <name> is empty. Empty it on <dest>?` | uma cópia vazia é perguntada |
| `Nothing sent to <dest>. Your copy stays at <copy>` | você recusou esvaziar o arquivo |
| `Connecting to <dest> to send <name>... (Esc cancels)` | a conexão caiu e está sendo refeita |
| `Sending <name> to <dest>...` | o arquivo está sendo regravado; sem Esc |
| `Sending <name> to <dest>; quit when it is saved` | o Xylem não sai durante um envio |
| `The send of <name> to <dest> has not finished; quitting now may leave it cut on the server. Quit anyway?` | você saiu de novo durante o mesmo envio |
| `Saved <name> on <dest>` | regravado e relido: é o que você salvou |
| `Not saved on <dest>: <reason>. Your copy stays at <copy>` | o envio falhou; a cópia é guardada |
| `<name> changed on <dest> while you edited it. Overwrite it?` | o arquivo do servidor não é o que foi baixado |
| `<name> changed on <dest> since you opened it (...). Overwrite it?` | o mesmo, num reenvio |
| `Not sent. Your copy stays at <copy>` | você escolheu Do not send |
| `<name> has a copy not sent to <dest>. Send it, or download again?` | `E` num arquivo com uma cópia guardada |
| `Opened a copy; changes stay here (use E to edit on <dest>)` | `O` numa máquina remota |

## Executar um comando na máquina remota

**X** numa janela remota pede uma linha, como faz aqui, e a executa **na
máquina remota**, na pasta da janela, como o usuário com que você entrou
(root, se você entrou como root). Por exemplo:

```
nginx -t && systemctl reload nginx
sshd -t
systemctl restart %f        (com o cursor num arquivo .service)
chmod 640 %t
```

`%f`, `%t` e `%d` viram os caminhos da máquina, cada um entre aspas simples, e
`%%` um `%`. A linha roda com `sh`, não com o shell de login. Um nome com um
byte NUL faz o comando ser recusado: "A name with a NUL byte cannot go into a
command". Se a pasta da janela não existe mais, nada roda e o código de saída
é 1.

No final o Xylem diz "Press Enter to return to Xylem", como num `X` local. Uma
linha começando com `@` fica fora do histórico, e o histórico funciona como
antes. O código de saída 255 pelo ssh mostra "Command finished with exit
status: 255 (also ssh's own code: the connection may have failed)". Depois
disso, as janelas daquela máquina releem suas pastas.

Uma linha muito longa (por exemplo `%t` com muitas centenas de arquivos
marcados) pode ser recusada pelo sistema como "Argument list too long"; marque
menos arquivos, ou use um padrão no servidor.

No Linux e no macOS o comando reutiliza a conexão já aberta, de modo que a
senha não é pedida de novo; no Windows, o ssh a pede no terminal. Numa janela
`docker://` a linha roda no container, como o usuário do `exec` (o do
endereço, se houver).

Um servidor Windows é recusado: "eXecute needs a Unix shell on the remote
machine". Batch, Alt+O e os arquivos compactados ainda não estão lá: "Not yet
on a remote machine: archives and Batch come later".

## O terminal na máquina remota

**Alt+X** em uma janela remota abre um shell naquela máquina (`ssh -t`),
começando no diretório da janela; em uma janela local, abre o shell local, como
antes (cada um continua rodando enquanto o outro está na tela). No Linux e no
macOS, o shell remoto reutiliza a conexão já estabelecida, de modo que a senha
não é pedida novamente; no Windows, o ssh a pede no terminal.

![O shell da máquina remota sob a árvore dela, depois de cd logs: a árvore acompanhou até logs](../../screenshots/remote-terminal.png)

A árvore acompanha o `cd` do shell remoto quando o shell informa seu diretório
com a sequência OSC 7. Muitos sistemas já fazem isso; para o bash, adicione
isto ao `~/.bashrc` **na máquina remota**:

```bash
PROMPT_COMMAND='printf "\033]7;file://%s%s\007" "$HOSTNAME" "$PWD"'
```

O Xylem nunca digita comandos em um shell remoto (ele não consegue ver se há um
programa rodando lá), e Alt+O e `$XY_TAGGED` funcionam apenas em terminais
locais. Sair com um terminal remoto aberto pede confirmação antes.

## tmux ou screen iniciados no login

Algumas pessoas iniciam o tmux (ou o screen) automaticamente ao entrar via SSH,
a partir do `~/.bashrc` na máquina remota, para que uma queda de conexão (Wi-Fi
instável, VPN que reconecta) não encerre o que estava rodando: ao conectar
novamente, a mesma sessão é retomada. Por exemplo:

```bash
if [ -n "$SSH_CONNECTION" ] && [ -z "$TMUX" ]; then
    tmux attach-session -t remote 2>/dev/null || tmux new-session -s remote
fi
```

Nesse caso, o terminal remoto do Xylem também abre dentro do tmux. Tudo
funciona, exceto que **a árvore não acompanha o `cd` do shell**: o tmux fica
entre o shell e o Xylem, retém a sequência OSC 7 para si e não a repassa.

O shell remoto do Xylem inicia com `XY_TERMINAL=1` definido, assim como o
local, para que o login possa diferenciar os dois. Adicionar esse teste à
condição mantém o tmux para o seu `ssh` habitual e o deixa de fora quando o
Xylem se conecta:

```bash
if [ -n "$SSH_CONNECTION" ] && [ -z "$TMUX" ] && [ -z "$XY_TERMINAL" ]; then
    tmux attach-session -t remote 2>/dev/null || tmux new-session -s remote
fi
```

Dentro do Xylem, o shell não precisa do tmux para sobreviver: ele continua
rodando enquanto o Xylem está aberto e, se a conexão cair, a janela remota cai
junto de qualquer maneira.

## Containers (Docker, Podman)

Um container desta máquina abre do mesmo jeito, sem `sshd` dentro dele:

- `docker://container` — o diretório de trabalho dele; `docker://container/app` —
  esse diretório; `docker://usuário@container/app` — como esse usuário
  (`docker exec -u`).

O Xylem roda `docker exec` e, dentro do container, o `sftp-server` dele, o mesmo
programa que um servidor SSH usa. A maioria das imagens não o tem: instale-o no
container (`apk add openssh-sftp-server` no Alpine, `apt install
openssh-sftp-server` no Debian e no Ubuntu, `dnf install openssh-server` no
Fedora), ou o Xylem avisa que ele falta. A imagem precisa de `sh`, então imagens
distroless ficam de fora.

Tudo o que está acima funciona ali como numa máquina remota, e **Alt+X** abre um
shell no container, na pasta da janela. Com **Podman**, inicie o Xylem com
`XY_DOCKER=podman`. `DOCKER_HOST` e os contextos do docker valem como sempre.

O Xylem só roda `docker exec`: não inicia, não muda e não baixa container
nenhum. O que você escreve vai para o container, menos nas pastas montadas desta
máquina (`-v`): essas são arquivos desta máquina.

Para Google Drive, S3 e outros serviços de nuvem, veja
[Armazenamento na nuvem](cloud.md).
