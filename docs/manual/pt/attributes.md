# Permissões e datas

## Permissões (A)

`A` altera as permissões do arquivo sob o cursor (Ctrl+A: dos arquivos
marcados), em octal (`644`, `755`) ou como o `chmod` as recebe (`u+x`,
`go-w`, `a=r`), com várias mudanças separadas por vírgulas: `u=rwx,go=rx`.

- **Quem:** `u` o dono, `g` o grupo, `o` os outros, `a` os três.
- **O quê:** `+` acrescenta, `-` tira, `=` define exatamente. `r`, `w` e `x`; `X` é
  `x` só para um diretório ou para um arquivo que alguém já pode executar; `s`
  é o set-user-id ou o set-group-id, e `t` o sticky bit. `g=u` dá ao grupo o
  que o dono tem.
- **Ninguém nomeado** (`+x`) vale para os três, menos o que o seu umask
  segura, como no `chmod`: com um umask de 022, `+w` deixa só o dono escrever.
- **Cada arquivo parte das suas próprias permissões:** `u+x` nos arquivos
  marcados acrescenta esse bit a cada um e deixa o resto de cada um como
  estava.
- **Um texto errado é recusado inteiro**, antes de qualquer arquivo mudar. Os
  links simbólicos são pulados.

As respostas foram conferidas contra o `chmod` do GNU no Linux. Como lá, `=`
num diretório mantém os bits set-id, a menos que sejam nomeados.

No Windows, `A` edita os atributos R, H, S e A: `RA` define
exatamente esses, `+H -A` ativa ou desativa alguns. A lista de arquivos os
exibe como `r-sa`. Veja [Windows](windows.md).

## Nova data (N)

`N` altera a data de modificação do arquivo ou diretório (Ctrl+N: dos arquivos
marcados). O prompt já vem preenchido com a data atual no seu formato; também
aceita `now` e `today`. Com apenas a data (sem `HH:MM`), cada arquivo mantém
seu próprio horário. Links simbólicos são ignorados (a data alteraria a do
arquivo para o qual apontam).

A data oferecida é a do relógio, mostrada como selecionada: o que você digita
a substitui e Backspace a apaga, e uma seta, Home ou End deixa editá-la.

O formato de data é definido na página 1 da [configuração](configuration.md).
