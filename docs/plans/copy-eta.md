# Plano: o tempo que falta em Copy e Move

Pedido do autor em 2026-12-02 (BACKLOG, "Time left in Copy and Move"); feito em
2026-12-18, na branch `copy-eta`.

## O que havia

O rodapé de uma cópia mostra a barra, o percentual e os bytes (`op_lines`, em
`src/ui.rs`). Nada diz quanto falta nem a que velocidade vai. Numa cópia por SSH ou
numa montagem do rclone, que leva minutos, é o que mais se quer saber.

A operação (`Operation`, em `src/ops/mod.rs`) roda em passos na thread da interface:
cada quadro chama `step(budget)`, que copia blocos de 1 MiB até o tempo do quadro
acabar. `done_bytes` soma também os bytes de um arquivo pulado, com erro ou movido
por `rename`, que não foram copiados.

## O que se mostra

Depois dos bytes, a taxa e o tempo:

```
         ██████████░░░░░░░░░░░░░░░░░░░░  34%  1,234 of 5,678 bytes   12.0 MiB/s  1:25 left   Esc cancel
```

- **Só em Copy e Move.** Delete, Prune e Rename ficam como estão.
- **Nada nos dois primeiros segundos** de trabalho: os primeiros blocos dizem pouco.
- **O que se mostra muda uma vez por segundo**, não a cada quadro.
- **O tempo** em `M:SS`, com as horas quando há (`3:04:05`), arredondado para cima:
  `0:00` diria que acabou.
- **A taxa** na unidade das colunas (`usage::size`), e só quando houve bytes copiados
  nos últimos segundos. Um Move dentro do mesmo disco, que só renomeia, tem tempo e
  não tem taxa.
- **Em tela estreita** sai primeiro a taxa, depois o tempo, de modo que a linha nunca
  fica mais longa do que era sem eles. Se nem a linha antiga cabe, ela é cortada pela
  tela, como antes.

## A conta

Em `src/ops/pace.rs`. O tempo se divide em dois custos, medidos enquanto a operação
roda:

- **por byte copiado:** o tempo das voltas do laço que copiaram (ou esperaram) um
  bloco;
- **por arquivo:** o resto (abrir, criar o temporário, o fim do arquivo com o
  `rename`, uma ida e volta ao servidor, um `rename` de Move).

O que falta é `bytes a copiar × custo por byte + arquivos a fazer × custo por arquivo`.
Assim mil arquivos pequenos depois de um grande não são prometidos para já, e um Move
que não copia nada é contado só pelos arquivos.

- **Janela de 10 segundos.** Os dois custos vêm do trabalho dos últimos 10 s (uma
  amostra a cada 0,5 s), para a estimativa acompanhar um enlace que ficou mais lento.
  Quando a janela não tem um dos dois (10 s dentro de um arquivo grande não terminam
  arquivo nenhum), vale o da operação inteira.
- **O relógio é o da operação.** Conta o tempo dos passos e o intervalo entre eles
  (o desenho da tela faz parte do que a cópia leva), este limitado a 1 s para não
  contar o programa parado. Não conta a espera por uma resposta (o arquivo já existe):
  o passo que termina numa pergunta não deixa marca de tempo.
- **O tempo entre os passos** é repartido entre os dois custos na proporção do que o
  passo gastou em cada um.
- **Bytes a copiar.** Dos bytes que faltam, conta só a fração que até aqui foi copiada
  de fato (`copied_bytes / done_bytes`). Num Move que renomeia ela é zero.
- **Sem bytes copiados e com bytes a copiar** (três segundos só criando pastas) não há
  estimativa.

## Limites conhecidos

- **O fim de um arquivo local grande.** O sistema aceita os primeiros gigabytes na
  memória e os grava depois. A taxa começa alta e cai, e a estimativa do começo sai
  curta.
- **Medição em 2026-12-18** (`eta_measure`, arquivo esparso, compilação de testes,
  disco desta máquina): com 6 GiB, a cópia levou de 2,7 s a 12 s conforme a rodada; com
  16 GiB, 75 s e 84 s, com a taxa entre 2.000 MiB/s e 5 MiB/s dentro da mesma cópia.
  Aos 10 s a estimativa era de 13 s a 18 s e faltavam mais de 65 s. Janelas de 3 s e de
  5 s, calculadas sobre a mesma curva, erraram mais e oscilaram mais. Nenhuma janela
  acerta uma curva assim; ficou a de 10 s.
- **Não medido:** uma cópia por SSH e uma numa montagem do rclone, que são os casos
  para os quais o pedido foi feito e onde a taxa costuma ser regular.
- **Um arquivo só e muito pequeno** termina antes dos 2 s e nunca mostra nada.

## Testes

- `ops::pace::tests`: taxa constante, o tempo entre os passos, arquivos pequenos depois
  de um grande, um Move que não copia, bytes a copiar sem nenhum copiado, um enlace que
  ficou mais lento, a atualização uma vez por segundo, o formato do relógio.
- `ops::tests`: os bytes copiados contra os feitos, a espera por uma resposta fora do
  relógio, só Copy e Move.
- `ui::tests`: a linha com taxa e tempo, e o que sai em tela estreita.
- `eta_measure` (ignorado): uma cópia real, a estimativa a cada segundo contra o tempo
  que levou.

## Fica para depois

O mesmo em Duplicates e Usage, que têm contagem de bytes (o item do BACKLOG pergunta
"se couber").
