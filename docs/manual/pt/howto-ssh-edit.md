# Editar um arquivo de configuração num servidor

Este procedimento edita `/etc/nginx/nginx.conf` em `root@webserver` a partir
desta máquina, no seu próprio editor, e confere o resultado no servidor.

## Passo a passo

1. Pressione `L`, digite `root@webserver:/etc/nginx` e pressione Enter. A
   janela exibe esse diretório do servidor. (Se o ssh pedir uma senha, a
   pergunta aparece no rodapé.)
2. Posicione o cursor sobre `nginx.conf` e pressione `E`. O rodapé exibe
   `Downloading nginx.conf from root@webserver...`.
3. O seu editor abre numa cópia do arquivo. Edite e salve, e depois saia do
   editor.
4. Leia o rodapé: `Saved nginx.conf on root@webserver`. O arquivo no servidor
   foi regravado e lido de volta, e contém exatamente o que você salvou.
5. Teste a nova configuração no servidor: pressione `X` e digite
   `nginx -t && systemctl reload nginx`. A linha roda no servidor, na pasta da
   janela, e o reload só acontece se o teste passar. (Alt+X abre um shell lá,
   para mais de uma linha; Alt+X de novo traz você de volta.)

O Xylem nunca recarrega ou reinicia nada: ele só grava o arquivo.

## Antes de começar

- O editor precisa **esperar** até você fechar o arquivo. Os editores de
  terminal esperam. Para um gráfico, defina `code --wait`, `subl -w` ou
  `gedit -s` na página 1 do **F12**. Se ele não esperar, o rodapé exibe
  `No changes; nothing sent (if the editor did not wait, set it to wait, e.g. code --wait)`.
- O login do endereço é o que grava. Use `root@` (ou um login que possa gravar
  o arquivo): o Xylem nunca usa `sudo`.
- O arquivo tem limite de 1 MiB.

## Quando não se comporta como esperado

- **`Not saved on root@webserver: ... Your copy stays at <copy>`.** A gravação
  falhou (uma permissão, um disco cheio, uma conexão que caiu) e o arquivo no
  servidor não foi alterado, ou pode estar incompleto se a mensagem diz que a
  releitura deu diferente: olhe para ele. A sua edição está na cópia. Corrija
  a causa e pressione `E` no mesmo arquivo: o Xylem pergunta
  `Send it, or download again?`. Escolha **Send it**. As cópias são apagadas
  quando o Xylem fecha, então sair pergunta antes (`1 edited copy was not sent
  ... Quit anyway?`): responda No e copie o arquivo para algum lugar, ou
  envie-o, antes de sair.
- **`nginx.conf changed on root@webserver while you edited it. Overwrite it?`**
  Alguém (ou um programa) alterou o arquivo nesse meio-tempo. **Do not send**
  guarda a sua cópia e deixa o arquivo do servidor como está; olhe o arquivo
  do servidor com `V` e junte as alterações à mão. **Overwrite** o substitui
  pelo seu.
- **`Too large to edit ...`.** O arquivo passa de 1 MiB. Copie-o para cá,
  edite e copie-o de volta.
- **`The editor exited with ...; nothing sent`.** O editor saiu com erro (o
  `:cq` do Vim), o que o Xylem entende como "não salvar", na moldura ou não.
- **`Sending ...; quit when it is saved`.** Sair espera o envio. Se o servidor
  parou de responder, saia de novo: o Xylem pergunta `The send of ... has not
  finished; quitting now may leave it cut on the server. Quit anyway?`, e Yes
  sai, deixando o arquivo no servidor talvez cortado: olhe para ele.
- **O arquivo é um link** (`sites-enabled/x` apontando para
  `sites-available/x`). O destino é editado, e o rodapé exibe
  `Editing <path> on root@webserver`.
- **A conexão caiu enquanto você editava.** O Xylem conecta de novo antes de
  enviar (Esc cancela, e a cópia fica).

Veja também: [máquinas remotas](remote.md#editar-um-arquivo-na-máquina-remota),
[Edit](execute.md), [executar um comando no servidor](remote.md#executar-um-comando-na-máquina-remota),
[copiar arquivos por SSH](howto-ssh-copy.md).
