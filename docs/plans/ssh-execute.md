# eXecute na máquina remota (`X` por SSH e `docker://`)

Estado: implementado em 2026-12-02 (branch `ssh-execute`; manual em `remote.md`). Aprovado pelo autor em 2026-12-02; plano em [ssh-execute-plan.md](ssh-execute-plan.md). O passo "valide com X" do `howto-ssh-edit.md` entra com o merge da branch `ssh-edit` (o arquivo não existe nesta branch). Parte da fase 4 do SSH
([ssh-write.md](ssh-write.md); BACKLOG, "Remote machines, phases 3 and 4"), depois do
`E` remoto ([ssh-edit.md](ssh-edit.md)). Git por ssh e refresh periódico ficam para
depois, com desenho próprio.

## Objetivo

O uso do autor: **arquivos de configuração em servidores Linux, entrando como root.**
Depois de editar com `E`, rodar ali mesmo o que valida e aplica a mudança, sem sair
do Xylem nem abrir outro terminal:

```
X  nginx -t && systemctl reload nginx
X  sshd -t
X  systemctl restart %f        (com o cursor num .service)
X  chmod 640 %t
```

O autor confirmou (2026-12-02) que o `X` comum, digitando a linha a cada vez, resolve:
nada de comando automático depois do `E`.

## Como é hoje

- `X` local (`Command::Execute` → `PromptKind::Execute`, `src/app/prompts.rs`): pede
  uma linha, troca `%f`, `%t`, `%d` e `%%` (`shell::expand`, com aspas), roda com
  `sh -c` (`cmd /C` no Windows) na pasta atual, com o terminal inteiro, e espera
  Enter (`External { wait: true }`, `src/main.rs`). Na volta, `after_external` põe na
  barra o código de saída se não foi zero e relê as pastas vigiadas.
- Numa janela remota, `refusal` (`src/app/commands.rs`) recusa `X` com "Not yet on a
  remote machine: eXecute, archives and Batch come later".
- Alt+X remoto já existe (`Remote::terminal_command`, `src/remote/mod.rs`): `ssh -t`
  com `ServerAlive*`, a porta, o socket de controle (`ControlMaster=no`,
  `ControlPath=...`) para não pedir senha de novo no Linux e no macOS, e
  `cd '<pasta>'` antes do shell; no `docker://`, `docker exec -it ... sh -c
  DOCKER_SHELL sh <pasta>`.

## Abordagens

1. **`ssh -t` com a linha, como o Alt+X, no terminal inteiro (escolhida).** Mesmo
   caminho do terminal remoto, que já funciona e reaproveita o login; mesma
   experiência do `X` local (saída na tela, Enter para voltar). Programas
   interativos (`apt upgrade` perguntando, `less`) funcionam porque há TTY.
2. **Rodar no terminal embutido (o quadro do Alt+X).** Deixaria a saída visível ao
   lado da árvore, mas o `X` local não faz assim, e o Xylem não digita em shell
   remoto (não sabe se há um programa rodando lá). Descartada: seria outro `X`.
3. **Canal de exec próprio pela conexão SFTP.** O SFTP não executa comandos; seria
   preciso falar o protocolo SSH, que o Xylem deixa para o `ssh` do usuário.
   Descartada.

## Desenho

- **`X` numa janela remota** (ssh ou `docker://`) abre o mesmo prompt, com o mesmo
  histórico e o `@` que não guarda; o rótulo já diz onde roda, porque o caminho da
  janela remota traz a máquina: `EXECUTE in root@srv:/etc/nginx: `.
- **Onde roda:** no servidor, na pasta da janela, como o usuário do login (root no
  uso do autor; no `docker://`, o usuário do `exec`, `-u` se houver).
- **`%f`, `%t`, `%d`** viram os caminhos **do servidor** (`remote_path`), sempre com
  as aspas do `sh` (aspas simples, `'\''` para a aspa), qualquer que seja o sistema
  local — o `quote` de hoje usa as do `cmd` no Windows e não serve para o servidor.
  `%t` são os marcados da janela remota (todos na mesma máquina). `%%` é `%`.
- **Ssh:** `ssh` com as mesmas opções do `terminal_command` (ServerAlive, porta,
  socket de controle) e `-t`, destino, e **um só argumento** com o script
  `cd '<pasta>' || exit 1; <linha>`, codificado como em Segurança. Se a pasta sumiu, o comando não roda em outro
  lugar (diferente do terminal, que cai no `$HOME`): melhor falhar que rodar
  `rm %t` na pasta errada.
- **`docker://`:** `docker exec -it [-u usuário] -- <container> sh -c
  'cd "$1" || exit 1; eval "$2"' sh <pasta> <linha>`: a pasta e a linha vão como
  argumentos, sem passar por um shell local.
- **Na volta:** "Press Enter to return to Xylem", como no local; a barra mostra o
  código de saída se não foi zero (`255` é também o do próprio ssh: a mensagem avisa
  que a conexão pode ter falhado). As pastas abertas da janela remota (as duas
  janelas, se mostram a mesma máquina) são relidas pelo SFTP, porque o inotify
  não vê o servidor.
- **Senha:** no Linux e no macOS a conexão aberta é reaproveitada e não se pede
  nada; no Windows (sem socket de controle) o ssh pede no terminal, como no Alt+X.
- **Servidor Windows** (`is_windows`): `X` continua recusado, com "eXecute needs a
  Unix shell on the remote machine". (Escolha do Claude: não há `cmd` com as mesmas
  regras de aspas, e não é o uso do autor.)
- **A recusa de hoje** passa a valer só para o que falta: "Not yet on a remote
  machine: archives and Batch come later". Batch, `TerminalTagged` (Alt+O) e
  CreateArchive continuam recusados.

## Segurança

O servidor é tratado como hostil (os nomes que ele lista também).

- Um nome de arquivo nunca vira código: `%f`, `%t` e `%d` são sempre uma única
  palavra entre aspas simples. Um nome com byte NUL (que um servidor hostil pode
  mandar) recusa o comando inteiro, com a razão, em vez de ser cortado.
- O script vai em um argumento só para o `ssh`; nenhum pedaço dele é montado por um
  shell local. Nada de `-o` vindo do nome do host (o `Address` já valida).
- A linha é a que o usuário digitou: o Xylem não a altera além das trocas de `%`.
- O shell de login do servidor interpreta o que o `ssh` manda (é assim que o `ssh`
  funciona), e pode ser `bash`, `zsh`, `fish` ou `csh`, cada um com suas aspas. Por
  isso o script (`cd ... || exit 1; <linha>`) vai **codificado em octal**:
  `exec sh -c 'eval "$(printf "%b" "\0143\0144...")"'`. O shell de login só vê
  ASCII sem nada a interpretar dentro das aspas simples; quem decodifica e roda é o
  `sh`, com o `printf` embutido (POSIX, sem depender de `base64`). Assim nenhum nome
  do servidor, nem a linha digitada, passa pelas regras de aspas do shell de login.
  A linha roda com `sh`, como o `X` local.

## Documentação

- `docs/manual/remote.md`: seção nova "Running a command on the remote machine",
  com os exemplos acima, onde roda, como root, o que `%f`/`%t`/`%d` viram, a pasta
  que sumiu, o código 255, a releitura, a senha no Windows e o servidor Windows; a
  frase "eXecute is not there yet" sai.
- `docs/manual/execute.md`: parágrafo "On a remote machine" com link para a seção.
- `docs/manual/howto-ssh-edit.md`: o passo final "valide e recarregue com X".
- `commands.md`, `releases.md`, ajuda de contexto (`context_help.rs`), BACKLOG,
  roadmap e README ("Next").

## Testes

- `%f`, `%t`, `%d` remotos com espaço, aspa simples, `$`, `;`, crase, quebra de
  linha e bytes não UTF-8 saem como uma palavra; NUL recusa.
- O comando montado: opções do ssh, `-t`, destino, script com `cd ... || exit 1`;
  no `docker://`, pasta e linha como argumentos.
- Ponta a ponta com o `sftp-server` de teste (`remote::for_tests`) e um `ssh` falso
  que roda o script com `sh`: `X touch novo` cria o arquivo e a janela o mostra
  depois de voltar; `X false` mostra o código; pasta apagada não roda o comando.
- Servidor Windows recusa; Batch e Alt+O continuam recusados.

## Para quem implementar decidir

- Onde fica o código (sugestão: `Remote::execute_command(dir, line)` ao lado de
  `terminal_command`, e o resto em `src/app/remote_cmd.rs`).
- Como `External` passa a carregar programa e argumentos além da linha de shell.
