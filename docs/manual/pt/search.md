# Busca nos arquivos marcados

## Ctrl+S

Busca em todos os arquivos marcados da lista e **desmarca os que não
combinam**, com barra de progresso e `Esc` para interromper. Também funciona
dentro de [arquivos compactados](archives.md).

**Ctrl+S ou seeK?** O Ctrl+K (seeK nos marcados) com
`content LIKE '%texto%'` acha os mesmos arquivos, mas faz deles a lista e
deixa as marcas como estavam. O Ctrl+S mantém a lista e estreita as marcas,
para que o próximo Ctrl+C ou Ctrl+M aja só nos arquivos com o texto, e o
Ctrl+V depois percorre as ocorrências. Ele também procura bytes (hex), o que
o seeK não faz.

No prompt, **F2** alterna a diferenciação de maiúsculas e minúsculas (ao
ignorar maiúsculas/minúsculas, isso vale também para letras acentuadas: `AÇÃO`
encontra `ação`) e **F4** percorre três modos:

- **text+Unicode** (o padrão): cada termo é procurado ao mesmo tempo em UTF-8,
  UTF-16 (little e big endian, com ou sem BOM) e Windows-1252, numa única
  leitura de cada arquivo. Um arquivo salvo pelo Bloco de Notas em UTF-16 é
  encontrado digitando a palavra normalmente.
- **text**: só UTF-8, linha a linha, como o `contains()` do seeK lê.
- **hex**: pares de bytes como `4d 5a`.

### Termos, AND, OR e NOT

Vários termos podem ser combinados, como no `contains()` do [seeK](sql.md):

| Digitado | Mantém os arquivos que têm |
|---|---|
| `fatura AND 2026` | os dois |
| `jpg OR png` | qualquer um |
| `fatura AND NOT rascunho` | o primeiro e não o segundo |
| `(jpg OR png) AND NOT thumb` | parênteses agrupam |
| `"nota fiscal"` | o texto entre aspas, com os espaços |
| `x'4D5A' AND x'504B'` | esses bytes, como os literais binários do SQL |

`fatura AND 2026` aqui mantém os mesmos arquivos que
`contains('fatura') AND contains('2026')` no seeK. NOT vem antes de AND, e AND
antes de OR. Os operadores são escritos em maiúsculas: `sal and pimenta` é um
termo só, as três palavras como digitadas, então uma busca de antes mantém o
seu sentido. Palavras sem nada entre elas são um termo só; um termo com
parênteses ou uma `"` vai entre aspas (`""` dentro de aspas é uma aspa). Até
16 termos. A busca para de ler um arquivo assim que ele está decidido: um AND
que já falhou, um OR que já achou o seu termo.

### O que o text+Unicode deixa para o text

- Um `*` no meio de um termo corresponde a qualquer trecho na mesma linha
  (`error*disk`), e esse termo nunca atravessa uma quebra de linha. No
  text+Unicode, um termo com `*` é procurado só como texto (UTF-8), e a
  mensagem no final diz isso.
- Ao ignorar maiúsculas e minúsculas, letras com uma forma maiúscula e uma
  minúscula são encontradas em qualquer das duas em todas as codificações
  (latinas, gregas, cirílicas). Uma letra como `ß`, cuja maiúscula são duas
  letras, é procurada como digitada, e a mensagem diz isso.
- Uma ocorrência em UTF-16 só conta num deslocamento par do arquivo, e uma em
  Windows-1252 só quando não é um pedaço de uma letra UTF-8 (`Ã` é o primeiro
  byte de `é` em UTF-8), para que um termo não seja encontrado por acaso. Um
  termo numa escrita cujos bytes UTF-16 parecem ASCII (chinês, por exemplo)
  ainda pode combinar com texto ASCII simples: nesse caso, **F4** para text,
  só UTF-8.

## Ctrl+V

Abre os arquivos marcados no [visualizador](viewer.md), um após o outro:
**N**ext e **P**rev alternam de arquivo (Alt+Home e Alt+End: primeiro e último)
e **U** desmarca o arquivo atual. O termo é compartilhado com o Ctrl+S: após um
Ctrl+S, **Space** no Ctrl+V vai direto para a próxima ocorrência, passando para
o próximo arquivo marcado quando o arquivo atual termina.

Um fluxo comum: marque arquivos (`T`, ou Ctrl+T em um Branch), use Ctrl+S com
um termo, abra com Ctrl+V e pressione Space para percorrer as ocorrências entre
os arquivos.
