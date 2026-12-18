# Os leitores do Autoview num processo à parte

Etapa 5 do roteiro de hardening. Imagens, Office, EPUB como texto, certificados,
executáveis e pacotes são decodificados no processo principal só de o cursor passar
por eles. O `catch_unwind` (`panic_guard`) cobre o pânico; um estouro de pilha ou
de memória derruba o programa.

A etapa move esses leitores, um formato por vez, para processos como os do PDF, do
livro e das tabelas (`src/viewer/worker/`). Esta primeira entrega é a das imagens.

## Decisões

- **Um processo por arquivo.** Cada processo lê uma imagem e termina. Iniciar um
  custa 5 a 7 ms (medido na etapa 2), e um processo que serve vários arquivos
  precisaria poder abrir qualquer um deles, o que enfraquece o fechamento; uma imagem
  que o corrompesse afetaria as seguintes.
- **V e Autoview.** Nenhuma imagem é decodificada no processo principal: `image::read`
  é o único caminho, e ele passa pelo processo.
- **Sem volta para o processo principal.** Se o processo não inicia ou morre, a nota
  do viewer diz por quê e os bytes são mostrados, como já acontece com uma imagem
  que o decodificador recusa.

## Imagens: `xy --image-worker`

`src/viewer/image_worker/`: `protocol`, `worker` e `client`.

1. O cliente lê os bytes da imagem (do arquivo, até `Limits::file`, ou os que já tem:
   a página de um gibi, a capa, a figura de um livro) e inicia
   `xy --image-worker MEMÓRIA -`.
2. O processo põe o teto na própria memória (`limits::apply`), se fecha
   (`sandbox::shut_in(None, Calls::Stream)`: Landlock sem nenhum arquivo e o filtro
   seccomp dos processos que leem em sequência) e só então lê o pedido da entrada padrão. Não abre arquivo.
3. O pedido é um quadro: `pixels` (u64), `alloc` (u64), `keep` (u32) e os bytes da
   imagem. O processo limita os três aos do V, venha o que vier.
4. A resposta é um quadro: o que o cabeçalho diz (`Info`), o tamanho da figura
   guardada, o da imagem em pé e os pixels em RGBA; ou o texto da recusa (ASCII
   imprimível, até 512 bytes).
5. O cliente confere a resposta contra os limites que pediu: lados de 1 a 65.535,
   `largura x altura` dentro de `pixels`, figura com lados até `keep`, e exatamente
   quatro bytes por pixel. Fora disso a resposta não é uma resposta.

O teto de memória do processo é `128 MiB + bytes da imagem + alloc + 8 x pixels`:
269 MiB no Autoview com um arquivo de 16 MiB, cerca de 1,35 GiB no V com um de
256 MiB. O maior quadro de resposta é `min(keep², pixels) x 4` bytes mais o
cabeçalho.

Esc e o cursor em outro arquivo ligam o `stop` que as threads já tinham; a espera
olha para ele a cada 20 ms e mata o processo. Antes, uma decodificação abandonada
seguia até o fim, segurando a vez das seguintes (`DECODING`). Não há prazo próprio.

Todos os que chamavam `image::read` passam pelo processo sem mudar: a imagem do
viewer e do Autoview, a página e a capa de um gibi, e as figuras de um livro lido
como texto (uma por processo; `DECODING` continua deixando uma de cada vez).
O processo do livro em páginas decodifica as suas figuras dentro dele mesmo, como
antes. `image::size_of`, que só lê o cabeçalho, continua no processo principal.

Num alvo de fuzz o programa em execução não é o `xy`: ali `image::read` decodifica
no próprio processo.

### Custo medido

Build de debug, mediana de 7 rodadas, imagem de ruído (a pior para o PNG):

| Imagem | Aqui | Pelo processo |
|---|---|---|
| PNG 64 x 64 (9 KiB), Autoview | 0,4 ms | 5,3 ms |
| PNG 1920 x 1080 (4,5 MiB), Autoview | 47 ms | 61 ms |
| JPEG 4000 x 2000 (7,2 MiB), Autoview | 180 ms | 205 ms |
| JPEG 8000 x 6000 (43 MiB), V | 1.085 ms | 1.159 ms |
| O mesmo, figura de 4.096 de lado (gráficos do terminal) | 1.291 ms | 1.444 ms |

O processo custa 5 ms numa imagem pequena, 14 ms num PNG de 1080p e 7 a 14% numa
foto grande, onde pesam os bytes que vão e os pixels que voltam pelo pipe. Falta medir num build de release.

### Testes

- `protocol`: ida e volta; o pedido limitado aos tetos do V; respostas fora dos
  limites pedidos recusadas; a recusa só com texto simples.
- `worker`: o pedido respondido com a figura ou com o porquê.
- `client`: os cinco formatos dão pelo processo a mesma figura que aqui; a recusa do
  decodificador chega com as palavras dele; com 24 MiB de teto o processo morre
  sozinho e a nota diz que faltou memória; `stop` mata um processo que espera.
- `sandbox`: o processo das imagens entra na sonda que tenta abrir, criar, conectar
  e iniciar outro programa.
- Fuzz: alvo `image_protocol` (o pedido e a resposta).

## Relatórios: `xy --report-worker`

Segunda entrega: certificados e chaves (`certs`) e executáveis (`binaries`).

Os leitores de relatório montam uma lista de eventos (`DocEvents`) e só então o
documento (`markdown::from_events`), que é refeito a cada largura com `Doc::layout`.
O processo devolve os eventos, e o viewer monta e dispõe o documento. Assim o
documento não atravessa o pipe e o processo não precisa ficar vivo: a mudança de
largura não fala com ele.

`src/viewer/report_worker/`: `protocol`, `worker` e `client`. `doc_events::Report` é a
lista de eventos mais o sinal de cortado; `certs::report`, `binaries::report_bytes` e
`binaries::report_file` são o que o processo roda.

- **Pedido:** `Certs` (o nome do arquivo, a hora atual e os bytes), `Binary` (os bytes e
  se o arquivo continua depois deles) ou `BinaryFile` (o limite de leitura; o arquivo é
  o do argumento do processo, aberto antes de ele se fechar, com `Calls::Seeks`; sem arquivo, o processo se fecha com
  `Calls::Stream`, como o das imagens). O
  processo não olha o relógio: a hora vem no pedido. Até 64 MiB de bytes por pedido;
  um executável maior é relatado pelo começo, ou lido do arquivo com V.
- **Resposta:** os eventos, numa codificação própria com só os tipos de que um
  relatório é feito (texto, código, quebras, régua, parágrafo, títulos, negrito,
  itálico, riscado, listas, bloco de código, tabela), ou o texto da recusa. Até
  64 MiB e um milhão de eventos; acima disso o relatório chega cortado. Um evento de
  outro tipo vira recusa.
- **Conferência:** cada texto em UTF-8 e dentro do quadro, cada contagem dentro do que
  o quadro tem. O conteúdo dos textos é limpo quando o documento é montado, como o de
  qualquer texto (controles como `·`, bidi marcado).
- **Tempo:** a leitura é síncrona, como era. O processo tem o tempo da leitura (3 s
  com V, 100 ms no Autoview) mais 2 s para iniciar e se fechar, e é morto depois. Antes
  não havia prazo para o leitor em si, só para montar o documento.
- **Memória:** 384 MiB mais duas vezes o que lê.

Custo medido (debug, mediana de 9, com outras compilações rodando na máquina): um
certificado, 0,2 ms aqui e 4,7 ms pelo processo; um executável de 1 GiB lido do
arquivo, 1.663 ms aqui e 1.735 ms pelo processo.

Testes: o protocolo (ida e volta de todo tipo de evento, corte, recusas); o processo dá
o mesmo relatório que a leitura aqui, para um certificado e para um executável pelos
bytes e pelo arquivo; a recusa do leitor chega com as palavras dele; o prazo mata o
processo; o processo entra na sonda do sandbox. Fuzz: alvo `report_protocol`, que
decodifica a resposta e monta o documento.

Fica no processo principal: o Scan (Alt+V), que chama `binaries::warnings` em cada
arquivo da lista.

## Os próximos formatos

Pacotes do Linux, Office e EPUB como texto também montam eventos, e podem entrar no
mesmo processo de relatórios. O pacote tem uma segunda fase que lê o arquivo numa
thread; o Office e o EPUB leem um ZIP, dos bytes ou do arquivo; o EPUB devolve, além
do documento, as figuras e os lugares do livro. A capa de um gibi ainda lê o ZIP, o
RAR ou o 7z no processo principal antes de mandar a imagem ao processo.
