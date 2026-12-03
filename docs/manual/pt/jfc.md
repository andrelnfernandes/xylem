# JFC: comparar dois arquivos

`J` na janela de arquivos mostra dois arquivos lado a lado, a versão mais
antiga à esquerda e a mais nova à direita, rolando juntas. As linhas que só
existem à esquerda ficam em vermelho, as que só existem à direita em verde, e
numa linha que mudou a parte que mudou fica destacada. Ele só mostra: nada é
mesclado, editado ou salvo. Para pastas, use [Comparar](compare.md) (`C`).

É o `j` minúsculo. Uma letra maiúscula na janela de arquivos salta para o nome
que começa com ela, como em todos os outros comandos de letra.

## Quais arquivos

O `J` escolhe os dois arquivos pela primeira destas regras que se aplicar:

1. **Dois arquivos marcados.** Com um, ou mais de dois, marcados, o `J` diz
   "Tag two files to compare them, or use J on one" e segue com as regras 2 e
   3 para o arquivo sob o cursor. Com exatamente dois, eles são comparados, o
   de data de modificação mais antiga à esquerda. Podem estar em diretórios
   diferentes (Branch, Showall). Os dois precisam ser arquivos comuns (ou,
   neste disco, links para um): um FIFO ou um dispositivo é recusado com
   "NAME is not a file", assim como um sob o cursor.
2. **Tela dividida** ([F8](split.md)). O arquivo sob o cursor é comparado com
   o arquivo de mesmo nome no diretório da outra janela, o atual à esquerda.
   Se a outra janela mostra o mesmo diretório no mesmo disco, esse seria o
   próprio arquivo, então esta regra é pulada.
3. **Senão**, um prompt pede o outro arquivo, preenchido com o diretório
   atual. **F2** abre o [seletor](picker.md), que aqui aceita arquivos. O
   prompt aceita só um caminho deste disco: quando a janela mostra uma
   máquina remota ou o interior de um arquivo compactado, o caminho que você
   digita é um arquivo deste disco, e o prompt diz isso. Um caminho que não
   existe, ou que não é um arquivo, é informado e o prompt continua.

Cada lado é lido do jeito que o **V** o lê: a codificação de texto detectada,
arquivos `.gz`, `.xz`, `.zst` e `.bz2` descomprimidos, arquivos dentro de um
arquivo compactado, arquivos numa máquina remota. Os dois arquivos são lidos
inteiros, até o limite de tamanho do visualizador (abaixo), antes de a
comparação abrir: numa rede lenta isso leva um momento, e o Esc não
interrompe essa leitura.

## A tela

Um cabeçalho para cada lado com seu nome, tamanho e data (e a codificação,
quando não é UTF-8), as linhas com os números de cada arquivo (um lado sem
linha ali mostra um preenchimento), e uma linha de status: quantas diferenças,
e quantas linhas foram removidas (`−`), adicionadas (`+`) e alteradas (`~`).

Enquanto o diff é calculado, o que acontece em segundo plano, os dois textos
aparecem sem alinhamento e o status diz `Comparing…`.

O mouse não faz nada na comparação, a roda incluída: role com as teclas.

## Teclas

| Tecla | O que faz |
|---|---|
| Up, Down, PgUp, PgDn, Home, End | rolam os dois lados juntos |
| Left, Right | deslocam para os lados (não com a quebra de linha ligada) |
| `}` | próxima diferença |
| `{` | diferença anterior |
| Tab | passa o foco para o outro lado |
| `S` | troca os lados |
| `O` | tenta a próxima codificação de texto no lado com o foco |
| `W` | quebra as linhas longas (as colunas continuam alinhadas linha a linha; Up, Down, PgUp e PgDn passam a andar por linha da tela, para que uma linha mais alta que a tela possa ser lida inteira) |
| `F`, `B` | busca para a frente ou para trás, nos dois lados, a partir do lado com o foco |
| Space | próxima ocorrência, na mesma direção da última busca |
| `+`, `-` | próxima ocorrência, para a frente ou para trás |
| Esc | interrompe uma comparação que ainda está rodando; Esc de novo fecha a visão |

A busca funciona como no [visualizador](viewer.md#busca) e olha os dois lados.
Dentro do prompt da busca, F3 inverte a direção, como lá.

## O que o status diz

- **Comparing…**: o diff ainda está sendo calculado.
- **Files are identical (N lines)**: os dois lados foram lidos inteiros e seus
  bytes conferem: os bytes como lidos, então um lado `.gz` é conferido
  descomprimido.
- **Same text; the bytes differ (BOM, final newline or encoding)**: as linhas
  conferem, mas os arquivos não: um tem uma marca de ordem de bytes (BOM), ou
  uma quebra de linha no final que falta no outro, ou o mesmo texto em outra
  codificação (UTF-8 e CP1252, por exemplo). Nada é marcado, já que todas as
  linhas são iguais.
- **Identical except line ends (CRLF/LF)** ou **Identical except trailing
  spaces**: as únicas diferenças são essas, e elas continuam marcadas. Os
  espaços no final de uma linha que mudou continuam visíveis.
- **(approximate: took too long)**: o diff atingiu seu limite de tempo. O que
  ele mostra está correto, mas os blocos alterados podem ser maiores do que
  precisariam. Nesse caso ele nunca diz "identical".
- **(compared up to line N: a side was cut)**: um lado era maior que o limite
  (abaixo) e só o seu começo foi lido. A comparação para na última linha lida
  do lado cortado; o resto do outro lado não aparece como adicionado, e os
  arquivos nunca são chamados de idênticos. **(compared up to lines N and M: a
  side was cut)** é o mesmo quando os dois lados param em linhas diferentes e
  não está claro qual foi cortado (os dois foram, por exemplo). Um lado lido
  exatamente até o limite conta como cortado, já que o arquivo pode
  continuar.
- **Binary files are identical (N bytes)** ou **Binary files differ at byte N
  (sizes A and B)**: se algum dos lados abre em hexadecimal, os arquivos são
  comparados byte a byte, sem linhas, como estão gravados: um arquivo
  comprimido não é descomprimido aqui. O Esc interrompe
  (`Comparison stopped (at byte N)`).
- **Comparison stopped**: o Esc interrompeu um diff antes que ele terminasse;
  Esc de novo fecha a visão.
- **Cannot compare: …**: um lado não pôde ser lido (o motivo vem em seguida).
- **Not found**: a busca não encontrou nada.
- **Nothing to search in a byte comparison**: `F` e `B` não têm o que procurar
  ali.
- **Search stopped (took too long): Space continues**: uma busca que levou
  mais de 300 ms numa etapa para, e o Space continua dali.

Caracteres de controle e de direção do texto aparecem como `·`, como no
visualizador, para que uma alteração que se esconderia neles continue
aparecendo. Pelo mesmo motivo, arquivos de log são comparados pelo texto
cru: seus escapes aparecem como `·`, e dois logs que diferem só nas cores são
diferentes. Tabelas (CSV, SQLite e afins) são comparadas como texto, ou como
bytes se abrirem em hexadecimal, nunca como tabelas.

## Limites

Os arquivos são tratados como hostis, então tudo tem limite.

- **Tamanho:** cada lado é lido até `viewer_max_size` (**L** na página 2 da
  [configuração](configuration.md)); um arquivo remoto até o limite do
  visualizador para esses. Um arquivo maior é comparado só no seu começo, e o
  cabeçalho diz isso. A leitura janela a janela que o visualizador usa para
  arquivos de texto grandes não se aplica: o diff precisa de todas as linhas.
- **Tempo:** o diff tem 3 segundos. Depois disso ele termina com um resultado
  correto, mas menos justo, e diz `approximate`. O Esc o interrompe antes.
- **Linhas:** até 1.000.000 de linhas por lado; o resto não é comparado e o
  status diz onde parou.
- **Palavras:** o destaque do que mudou dentro de uma linha só é feito em
  linhas de até 10.000 caracteres; uma linha mais longa é marcada inteira.
- **Busca:** cada etapa de uma busca tem 300 ms.

## O que ele não faz

- Mesclar, editar, aplicar alterações ou salvar um patch.
- Comparar pastas: isso é o [Comparar](compare.md) (`C`).
- Comparar três arquivos.
- Ignorar espaços em branco como opção: ele só avisa quando essa é a única
  diferença.
