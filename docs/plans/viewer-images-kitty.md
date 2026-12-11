# Plano: imagens com os gráficos do terminal (protocolo do Kitty)

Origem: conversa de 2026-12-06, depois da etapa 1 de [viewer-images.md](viewer-images.md).
O autor abriu um diagrama de 1541 × 372 pixels numa tela de 150 colunas: em meios blocos
cada letra fica com uns 2 pixels de largura, e o texto não se lê. Fotos sobrevivem a essa
redução; diagramas e capturas de tela, não. O autor usa o Ghostty, que fala o protocolo
gráfico do Kitty.

**Estado: aprovado pelo autor em 2026-12-06 ("Sim, aprovo"), com as seis recomendações
de "Decisões". Nada implementado.** As marcas **(?)** ficam como registro de onde havia
alternativa; vale a recomendação de cada uma.

Esta era a etapa 4 do plano das imagens. Passa à frente do Autoview e do zoom, porque sem
ela o viewer não serve para diagramas.

## Objetivo

Num terminal que fala o protocolo do Kitty, `V` numa imagem mostra a imagem com os pixels
reais da tela, no quadro do viewer, como um visualizador gráfico mostraria. Nos outros
terminais nada muda: continuam os meios blocos.

## O que se usa do protocolo

O protocolo tem muitas formas. O Xylem usa só estas, e nenhuma outra:

1. **Consulta de suporte** (`a=q`): envia uma imagem de 1 pixel e pede a resposta; o
   terminal que fala o protocolo responde `OK` com o número enviado.
2. **Transmissão direta** (`a=t`, `t=d`): os pixels vão dentro da própria sequência, em
   base64, em pedaços de até 4096 bytes. **Nunca** os modos em que o terminal lê um
   arquivo, um arquivo temporário ou memória compartilhada (`t=f`, `t=t`, `t=s`): o
   terminal não recebe caminho nenhum.
3. **Colocação virtual** (`a=p`, `U=1`): diz em quantas colunas e linhas a imagem se
   espalha, sem dizer onde.
4. **Células marcadoras:** cada célula da área da imagem recebe o caractere U+10EEEE,
   com dois sinais combinantes que dizem a linha e a coluna da imagem que aquela célula
   mostra, e a cor de frente que diz o número da imagem. O terminal desenha ali o
   pedaço correspondente.
5. **Apagar** (`a=d`): ao fechar o viewer, ao trocar de imagem e ao sair.

A forma exata de cada sequência é conferida na documentação do protocolo na hora de
escrever o código, e fica coberta por testes de bytes exatos.

### Por que células marcadoras, e não posição na tela

O `ratatui` redesenha por diferença de células. Com as células marcadoras a imagem é
texto como outro qualquer:

- um prompt, um menu ou o rodapé desenhados por cima escondem só aquelas células, e a
  imagem volta quando saem, sem código para isso;
- não há cursor para posicionar nem ordem entre a sequência gráfica e o desenho;
- é a forma que atravessa o tmux, se um dia isso for feito.

## Quais terminais

A consulta `a=q` diz que o terminal fala o protocolo, mas não diz se entende as células
marcadoras, e há terminais que falam o protocolo sem elas. Um terminal desses mostraria
uma grade de caracteres estranhos. Por isso valem as duas condições juntas:

- **o terminal é conhecido por entender as células marcadoras:** Kitty e Ghostty, pelo
  `TERM` (`xterm-kitty`, `xterm-ghostty`), que o ssh leva para a máquina remota; e
- **a consulta respondeu `OK`.**

Ficam nos meios blocos, sem consulta nenhuma:

- o terminal embutido do Xylem (`XY_TERMINAL`), que não desenha gráficos;
- tmux e screen (`TMUX`, `TERM` começando por `screen` ou `tmux`);
- quando a saída não é um terminal, e no Windows.

A lista de terminais cresce quando alguém testar outro.

## Detecção

Uma vez, na partida, depois de entrar no modo bruto e antes da primeira leitura de
teclas, só quando o `TERM` é de um terminal da lista:

1. Escreve a consulta e, logo depois, o pedido de atributos do dispositivo (`CSI c`),
   que todo terminal responde. A resposta dos atributos marca o fim da espera.
2. Lê a entrada até essa resposta, ou até 200 ms, ou até 256 bytes.
3. Se a resposta da consulta estava lá, com o número enviado e `OK`, há gráficos.

A resposta é entrada de fora. Só se procura a sequência exata esperada; qualquer outra
coisa quer dizer "sem gráficos". Teclas digitadas nesses 200 ms seriam perdidas: a ver
no PR se vale devolvê-las à fila.

## Opção (?)

Uma opção no F12 e no `config.toml`: `pictures = "auto"` (o padrão: gráficos quando o
terminal tem, meios blocos quando não) ou `"blocks"` (sempre meios blocos, sem consulta
na partida). **Recomendação:** esses dois valores, padrão `auto`. Quem tiver um terminal
que mente desliga ali.

## O que é enviado

- **Tamanho:** a imagem é reduzida para caber, em pixels, na área do viewer, mantendo a
  proporção. O tamanho da célula em pixels vem do sistema (`TIOCGWINSZ`, pelo
  `crossterm`). Se o sistema não disser (zero), não há como acertar a proporção:
  meios blocos.
- **Nunca ampliada:** uma imagem menor que a área vai no tamanho dela, e o terminal a
  coloca nas células que ela ocupa.
- **Formato (?):** RGB ou RGBA comprimido com zlib (`o=z`), pelo `flate2`, que já é
  dependência. Uma tela de 1500 × 900 são 4 MiB em RGB; comprimida, um diagrama fica em
  dezenas de KiB e uma foto em 1 a 2 MiB. **Recomendação:** essa. A alternativa, PNG
  (`f=100`), põe o decodificador de PNG do terminal para trabalhar com dados feitos pelo
  Xylem, sem ganho.
- **Uma imagem por vez no terminal:** um número fixo. Transmitir outra apaga a anterior.
- **De novo quando a área muda** (janela redimensionada, modo de foco): a imagem é
  reduzida para o tamanho novo e retransmitida. Entre uma mudança e outra, redesenhar a
  tela não reenvia nada.

### A figura guardada (?)

A etapa 1 guarda uma figura de no máximo 1024 pixels de lado, o que basta para meios
blocos e é pouco para uma tela de 2560 pixels. Com gráficos, guarda-se uma figura de até
4096 pixels de lado (64 MiB no pior caso, em RGBA), só enquanto o viewer está aberto.
**Recomendação:** 4096 com gráficos, 1024 sem. O zoom, na etapa seguinte, parte dela.

## Limpeza

A imagem fica na memória do terminal, não na do Xylem. Ela é apagada:

- ao fechar o viewer e ao passar para outro arquivo (`Ctrl+V`, Espaço);
- ao sair de `PICTURE` para hex ou dump;
- antes de rodar um programa de fora (`E`, `O`, `X`, o terminal embutido em tela cheia);
- ao sair do Xylem, inclusive pelo caminho do pânico que restaura o terminal.

## Segurança

- **O que vai ao terminal é feito pelo Xylem:** os pixels já decodificados e reduzidos,
  comprimidos e em base64, dentro de uma sequência de forma fixa. Nenhum byte do arquivo
  vai como veio, e nenhum texto do arquivo entra na sequência.
- **O terminal nunca recebe um caminho.** Só a transmissão direta.
- **Tamanho limitado:** a área do viewer em pixels, com teto de 4096 × 4096.
- **A resposta do terminal é hostil:** lida com limite de tempo e de bytes, comparada
  com o esperado, e nada dela é mostrado nem guardado.
- **Uma máquina remota não muda nada:** quem desenha é o terminal local; por ssh, as
  sequências só passam.
- **O decodificador continua o mesmo** da etapa 1, com os mesmos limites.

## O que o usuário vê

- `V` numa imagem, no Ghostty ou no Kitty: a imagem nítida, centrada, com a proporção
  certa. O cabeçalho e o rodapé são os da etapa 1.
- Enquanto decodifica, os bytes, como hoje.
- Em qualquer outro terminal: os meios blocos, como hoje.
- As capturas do site continuam em meios blocos: a ferramenta de capturas só registra
  células de texto e não responde à consulta.

## Etapas (um PR cada)

1. **Detecção e opção:** a consulta na partida, a lista de terminais, `pictures` no F12
   e no `config.toml`, a linha "Pictures" na página de informações (`?`), com testes do
   leitor da resposta contra respostas hostis.
2. **Transmissão e células marcadoras no `V`:** o escritor do protocolo, a figura de
   4096, a redução para a área, o redesenho e a limpeza. Testes de bytes exatos do
   escritor, das células no `Buffer` e de cada caminho de limpeza. Manual em inglês.

Depois, na ordem do plano das imagens: Autoview e `Ctrl+V`, e o zoom, que com gráficos
usa o recorte do próprio protocolo.

## Decisões (aprovadas em 2026-12-06, todas pela recomendação)

1. **Escritor próprio,** sem a crate `ratatui-image`. Recomendado: é pequeno, usa só as
   formas listadas acima, e não traz crates novas.
2. **Células marcadoras,** e não posição na tela. Recomendado.
3. **Só Kitty e Ghostty** no começo, pelo `TERM` e pela consulta juntos. Recomendado.
4. **Opção `pictures = "auto" | "blocks"`,** padrão `auto`. Recomendado.
5. **RGB/RGBA com zlib,** e não PNG. Recomendado.
6. **Figura de até 4096 pixels de lado** com gráficos. Recomendado.

## Questões abertas

- A versão mínima do Kitty para as células marcadoras, e se vale conferir a versão
  (pelo pedido de versão do terminal) ou só confiar no `TERM`.
- Teclas digitadas durante os 200 ms da consulta.
- Se o teto de 4096 pesa demais por ssh numa foto grande: medir, e talvez reduzir mais
  quando a sessão é remota.

## Para depois

- Sixel e iTerm2, se alguém pedir.
- tmux, com passagem direta (`allow-passthrough`).
- WezTerm e Konsole, quando alguém testar as células marcadoras neles.

## Implementação (2026-12-06, etapa 1: detecção e opção)

No branch `viewer-images`, ainda sem revisão do autor. O módulo é `src/graphics.rs`.

- **A consulta roda no laço principal,** entre duas leituras de teclas, uma vez: na
  partida e, se a opção estava em `blocks`, quando ela passa a `auto` no F12. Assim não
  é preciso reiniciar para ligar.
- **A resposta é lida direto do descritor da entrada,** com `poll` (recurso `poll` da
  crate `nix`, que já era dependência), até a resposta dos atributos, 200 ms ou 256
  bytes.
- **Conferido no Ghostty do autor:** a resposta foi
  `ESC _ G i=31;OK ESC \` seguida de `ESC [ ? 62;22;52 c`, com `TERM=xterm-ghostty`.
  Está nos testes, byte a byte.
- **Opção `pictures`** no `config.toml` e na página 2 do F12 (letra `S`).
- **Página de informações (`?`):** a linha "Pictures" diz como as figuras são
  desenhadas e por quê.
- **No Windows** a consulta não é feita.
- **O manual** ganha o texto da opção junto com a etapa 2, quando ela passa a mudar o
  que se vê.
- **Teclas digitadas durante a espera** são perdidas, como previsto nas questões
  abertas; não foi tratado.

## Implementação (2026-12-06, etapa 2: transmissão e células marcadoras)

No branch `viewer-images`, ainda sem revisão do autor. O escritor está em
`src/graphics.rs`; o desenho, em `draw_picture` (`src/ui.rs`).

- **Os pixels vão sem compressão, e não com zlib** (muda a decisão 5). O fluxo zlib
  feito pelo `flate2` (com o `zlib-rs`, nível rápido), válido e aberto sem erro pelo
  zlib do Python, derrubou o Ghostty 1.3.0-dev do autor com falha de segmentação assim
  que chegou, antes de qualquer célula marcadora. Os mesmos pixels comprimidos pelo
  zlib do Python, ou sem compressão, não derrubam. Um terminal que cai leva todas as
  janelas do usuário, então o Xylem não manda `o=z` para terminal nenhum. O fluxo que
  derruba ficou guardado em `~/.cache/xt-dev/ghostty-crash.zlib`, para relatar ao
  projeto do Ghostty. Custo: uma área de 1500 × 900 são 7 MiB em base64 por imagem;
  por ssh isso pesa, e fica nas questões abertas.
- **A imagem vai dentro de uma tela inteira de células:** a figura, no tamanho em que é
  mostrada, fica no meio de uma área transparente do tamanho exato das células que
  ocupa. Assim o terminal mostra cada pixel como um pixel seu, sem reescalar.
- **Cada célula marcadora diz a linha e a coluna,** e não só a primeira de cada linha:
  a que um menu descobre não depende da vizinha para saber o seu lugar. A tabela do
  protocolo tem 297 marcas, então a imagem ocupa no máximo 297 colunas e 297 linhas.
- **A sequência sai direto para a saída durante o desenho,** antes de o `ratatui`
  escrever as células daquele quadro: a imagem chega antes das marcadoras.
- **Enviada uma vez:** de novo só quando a figura ou o lugar dela muda (outra imagem,
  janela redimensionada).
- **Limpeza por quadro:** um quadro desenhado sem figura apaga a imagem do terminal
  (viewer fechado, outro arquivo, hex ou dump). Também na saída e no pânico. Ao rodar um
  programa de fora a imagem **não** é apagada: fica na memória do terminal, invisível,
  e reaparece na volta sem ser reenviada. Difere do spec, que pedia apagar antes.
- **Redução com o filtro Catmull-Rom** da crate `image`, uma vez por tamanho de área.
- **Figura guardada:** 4096 pixels de lado quando os gráficos estão ligados na hora em
  que a imagem é lida, 1024 se não. Ligar a opção com uma imagem já aberta mostra a de
  1024 até ela ser lida de novo.
- **O tamanho da célula** vem do sistema a cada desenho. Se ele não disser, meios
  blocos.
- **Conferido no Ghostty do autor** por uma sessão gravada: a consulta respondida, a
  transmissão, as 693 células de um diagrama de 1541 × 372 numa janela de 79 × 26, e o
  terminal de pé depois. Ver como a imagem ficou na tela cabe ao autor.

## O defeito do Ghostty, depois do relato (2026-12-06)

O autor relatou o defeito ao projeto do Ghostty no mesmo dia, com um reprodutor de 1,3
KB (uma imagem branca de 256 × 65 pixels). A resposta de um colaborador: já estava
corrigido na 1.4.0, pelo pull request 14422, que trocou o descompressor `std.compress.flate`
do Zig pelo do `wuffs`; o reprodutor vai entrar como teste de regressão (15516).

O Xylem continua sem comprimir: a série 1.3 ainda está em uso, e a consulta de suporte
não diz a versão do terminal. Para depois, se o peso por ssh incomodar: perguntar a
versão ao terminal (`XTVERSION`) e comprimir só no Kitty e no Ghostty 1.4.0 ou mais novo.

## A compressão de volta (2026-12-08)

Feito em [viewer-pictures-finish.md](viewer-pictures-finish.md): a consulta pede também
a versão (`XTVERSION`), e as imagens vão com `o=z` para o Kitty sempre e para o Ghostty
só de 1.4.0 em diante, pela versão semântica (`1.4.0-dev` fica sem). O Ghostty do autor
(pacote da distribuição `1.3.0~us1`) responde `ghostty 1.3.0-dev+0000000` e continua
sem compressão.
