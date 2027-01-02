# 命令行

```
xy [--cwd-file FILE] [WHERE]
xy --chooser-file FILE [--chooser-nul] [--chooser-one] [--chooser-dir] [WHERE]
xy [-F] [-s] [-tN] --view FILE... [+LINE | +/TEXT]
COMMAND | xy [-F] [-s] [-tN] --view - [+LINE | +/TEXT]
```

## 打开目标

| `WHERE` | 打开目标 |
|---|---|
| 留空 | 当前目录 |
| `DIRECTORY` | 指定目录，作为目录树的根节点 |
| `FILE` | 该文件所在的目录，作为根节点，光标位于文件窗口中的该文件上 |
| `user@host:` 或 `user@host:PATH` | 通过 SSH 访问的远程主机，定位到用户主目录或 `PATH` |
| `ssh://[user@]host[:port][/PATH]` | 同上，支持指定端口 |
| `docker://[user@]container[/PATH]` | 正在运行的容器，通过 `docker exec` 访问 |

在 Xylem 内部的 `L` (Log) 中支持相同的地址格式。参见[远程主机](remote.md)。

文件管理器的“打开方式”传递的正是一个文件：菜单项（`xylem.desktop`）运行 `xy %f`，并声明 Xylem 用于文件夹，因此 Thunar、Nautilus、Dolphin 等会在文件夹的“打开方式”中列出它；对于文件，在您把 Xylem 选为其他应用程序之后也会列出。隐藏文件不在列表中显示，此时光标停留在目录树中。

在 Windows 上，版本 zip 中的 `explorer-menu.ps1` 会在资源管理器的右键菜单中为文件夹、驱动器和文件添加 **Open with Xylem**：参见 [Windows](windows.md#资源管理器的右键菜单)。

## 为其他程序选择文件

`xy --chooser-file FILE` 让其他程序向您索取文件：编辑器、脚本，或图形程序的“打开文件”对话框。Xylem 照常打开，标题栏显示 `CHOOSING`，一切照常工作：Branch、Showall、Filespec、seeK（`K`）和模糊查找都可使用，因此文件可以来自多个文件夹。

| 按键 | 功能 |
|---|---|
| Enter，在文件窗口中 | 把列表中已标记的文件写入 `FILE`，没有已标记的文件时写入光标下的文件，然后退出 |
| Enter，在目录树中 | 照常进入文件列表（使用 `--chooser-dir` 时，选择该文件夹） |
| Q，或在目录树中按 Esc | 不选择任何内容并退出 |
| V | 查看文件，因为 Enter 不再用于查看 |

| 选项 | 功能 |
|---|---|
| `--chooser-nul` | 每个路径以 NUL 字节结尾，而不是换行符 |
| `--chooser-one` | 只选一个文件：Enter 选择光标下的文件，无论是否已标记 |
| `--chooser-dir` | 选择文件夹：在目录树中按 Enter 选择光标下的文件夹 |

- **写入的内容：** 每行一个绝对路径，每行以换行符结尾，每个名称的字节与磁盘上的完全相同。链接仍是链接。`FILE` 会先被清空，因此之前留下的内容不算数；新建的 `FILE` 只有您可以读取。
- **含换行符的名称**会被读成两个路径，因此会被拒绝并给出原因，不写入任何内容。使用 `--chooser-nul` 时可以选择它。名称中含 `\r` 时同样被拒绝。
- **被拒绝并给出原因的：** 归档内的文件和远程主机上的文件，因为发出请求的程序无法打开它们。
- **Q 的询问仍会出现：** 正在向远程主机发送、已编辑的副本尚未发送、内置终端中有程序在运行。`confirm_quit` 不会再次询问：按 Enter 已经表明了意图。
- **Alt+Q** 仍把目录写入 `--cwd-file`，并在不选择任何内容的情况下退出。

| 退出码 | 情况 |
|---|---|
| 0 | 路径已写入 |
| 1 | 没有选择任何内容（Q、Esc、Alt+Q） |
| 2 | 无法写入 `FILE`；原因输出到标准错误 |

[为编辑器、脚本或对话框挑选文件](howto-chooser.md)提供了 Neovim、shell 和桌面“打开文件”对话框的示例。

## 在查看器中打开单个文件

`xy --view FILE` 像 `V` 一样在[查看器](viewer.md)中显示本机磁盘上的一个文件，不显示程序的其他部分：查看器能读取的内容（文本、表格、电子书、图片、PDF、报告）都可以这样分页查看。

**它不是什么。** 它不是为取代 `less` 而写的分页器。它是 Xylem 已有的查看器，只是可以从 shell 调用；它给分页器增加的，是分页器读不了的内容：带过滤器的表格、PDF、电子书、图片、归档、十六进制的字节。对纯文本，`less` 在三件事上仍是更好的工具（用 188 MB 的文本测得）：

- **边读边显示。** Xylem 在第一屏之前把标准输入读到末尾，所以一点一点输出的命令在结束之前什么也不显示。`less` 立刻显示第一行。
- **跟随。** `less` 的 `F` 和 `tail -f` 会继续显示新到的内容。Xylem 跟随磁盘上不断增长的文件，但不跟随管道。
- **占用内存更少：** 约 3 MiB，对比 16 到 18 MiB。

要在日志写入时盯着它，或在小机器上作为所有命令的分页器，请继续用 `less`。另见 [Xylem 交给其他程序的部分](comparison.md#xylem-交给其他程序的部分)。

- **Q 或 Esc** 回到 shell，退出码为 0。
- **文本四周没有边框。** 各行从屏幕第一列开始，因此用终端的鼠标选择时只复制文本，两侧没有 `│`。标题栏显示按 `V` 之后边框上显示的内容（`TEXT`、`HEX`、`RENDERED`）。表格保留网格，图片保留边框。
- **多个文件：** `xy --view a.txt b.txt c.txt` 打开第一个，标题栏显示 `[file 1 of 3]`。**N** 到下一个，**P** 到上一个，与按 Ctrl+V 之后在已标记文件之间切换相同。在一个文件中再也找不到时，搜索会在它之后的文件中继续（向后搜索时在它之前的文件中继续）。所有文件名都在屏幕切换之前检查，`+120` 或 `+/text` 只用于第一个文件。第一个之后以 `-` 开头的文件名要单独加 `--view`：`xy --view a.txt --view -b`。
- **`-s`** 把连续的多个空行显示为一行，与 `most -s` 和 `less -s` 相同。此后行的计数不含被去掉的行，行号和 `+120` 都是如此。**`-t4`** 每 4 列设一个制表位（1 到 16；不加 `-t` 时为 8）。两者写在 `--view` 之前或第一个文件名之后，只对文本有效：表格、渲染显示的 Markdown 文档和电子书不变。超过 16 MiB 的文件通过窗口读取，其空行也不会合并。
- **`-F`** 把一屏能放下的文本直接写到终端然后结束，不打开查看器，也不用按键，与 `less -F` 相同：这正是 Git 对分页器的期望，比如只有一行的 `git log -1`。不加 `-F` 时查看器总会打开。它适用于单个文件或标准输入，且是不超过 1 MiB 的 UTF-8 纯文本：表格、PDF、图片、其他编码的文本、多个文件，以及比屏幕长的文本（留一行给 shell 提示符，比屏幕宽的行按它占用的行数计算）照常打开查看器。写出的内容经过与查看器的行相同的处理：只有颜色到达终端，粗体和下划线显示为查看器的两种颜色，其他转义序列一律去掉，控制字符显示为 `·`。它写在 `--view` 之前或第一个文件名之后，与 `-s` 相同。
- **空格**在搜索之前是下一屏；搜索之后跳到下一个匹配，与按 `V` 之后相同。
- **`+120`** 从第 120 行开始，**`+/text`** 从第一个包含该文本的行开始，不区分大小写；之后空格跳到下一个。它们写在 `--view` 之前或文件名之后：`xy --view notes.txt +/todo`。紧跟在 `--view` 后面时，它们就是文件名。
- **Ctrl+Z** 暂停程序并把终端交还给 shell，与任何分页器一样；`fg` 让它回到原来的位置。Windows 上不支持。在文件管理器中 Ctrl+Z 是 Oops。
- **V 和 Enter 不起作用。** 在文件管理器中它们会关闭查看器，因为查看器是由它们从列表打开的；这里没有哪个键打开过它。
- **查看器的按键**与按 `V` 之后相同：移动和 GOTO、搜索、十六进制与文本、自动换行和行号、编码、行过滤和表格过滤、电子书、漫画或 PDF 的翻页、阅读器选项、Git diff、帮助（F1）。
- **E** 用您的编辑器打开该文件，返回查看器时显示新内容。
- **会离开查看器的按键**被拒绝，查看器提示 `Not available with --view`：目前是记录的 Batch（Ctrl+B）。
- **`--view` 后面的就是文件名**，无论它看起来像什么：`xy --view -x` 显示文件 `-x`。
- **无法显示的文件名**会在屏幕切换之前报告，退出码为 1：`cannot view FILE` 及原因，或 `FILE is a directory`。`--view` 不能与目录、其他机器的地址或 `--cwd-file` 同用：`--view takes files and nothing else`。
- **之后读取失败的文件**（在慢速挂载上，文件在后台读取，Esc 可取消）会使程序结束，给出原因，退出码为 1。

文件经过与 `V` 相同的读取器和相同的独立进程，限制也相同（[安全](security.md)）。目前还不能这样读取：其他主机上的文件或归档内的文件。

### 标准输入

`COMMAND | xy --view -` 显示命令写出的内容，与 `less` 和 `most` 一样：`git log | xy --view -`、`journalctl -b | xy --view -`。名为 `-` 的文件写作 `./-`。

- **先读到末尾**，然后屏幕才切换，因此 Ctrl+C 仍能停止一个永不结束的命令。阅读期间新到的内容不会被跟随。因此它做不到 `tail -f` 或 `less` 的 `F` 所做的事：对持续输出的命令（`journalctl -f`），在命令结束之前什么也不显示。
- **它是什么**由字节判断，因为没有文件名：文本、表格、PDF、图片、归档的报告。哪些表格，见[管道中的例子](#管道中的例子)。
- **最多保留 512 MiB**，超出时标题栏显示 `(standard input, cut at 512 MiB)`。内容保存在 Xylem 自己的一个文件中，位于它的缓存文件夹，只有您可以读取，程序结束时删除。如果程序在此之前被杀死，文件会留到 Xylem 下次启动：启动时会删除已不存在的运行留下的内容（Windows 除外）。
- **E 和 `y`** 被拒绝（`Not available for the standard input`）：没有属于您的文件可编辑，也没有路径可复制。
- **手册页：** `MANPAGER="xy --view -" man ls` 显示手册页，粗体和下划线各用一种颜色（参见[程序为终端写出的内容](viewer.md#程序为终端写出的内容)）。
- **没有管道时**（单独输入 `xy --view -`）程序会说明这一点，并以退出码 1 结束。

按键来自终端，文本来自管道。在 Linux、macOS 和 FreeBSD 上试过。

### 输出到管道或文件

输出不是终端时（`xy --view notes.txt | head`、`man ls | xy --view - > ls.txt`、脚本中把 `PAGER` 设为 `xy --view -`），没有屏幕可以显示查看器，因此字节按原样通过，与 `most`、`less` 和 `more` 相同：

- **各个文件依次**（或标准输入）被复制到输出，退出码为 0。读取方提前离开（`| head`）不算错误。
- **查看器的功能都不生效：** `+120`、`-s` 和 `-t4` 被忽略，压缩文件按压缩后的内容输出，PDF 按其字节输出，标准输入没有大小限制。
- **所有文件名都先检查：** 文件名有误时给出说明，退出码为 1，不写出任何内容。

输出是终端而按键没有终端时（输出在终端上的 cron 任务），程序提示 `--view needs a terminal for its keys`，并以退出码 1 结束。

### 管道中的例子

在管道的末尾，输出是屏幕时，查看器打开命令写出的内容：

```bash
git log --stat | xy --view -            # 历史记录，需要时带 git 的颜色（--color）
git diff | xy --view -                  # 标题栏统计文件数和改动的行数
journalctl -b | xy --view - +/error     # 从第一个含 "error" 的行开始；空格跳到下一个
ps aux | xy --view - +/ssh
make 2>&1 | xy -s --view -              # 连续的多个空行显示为一行
```

作为其他程序的分页器：

```bash
PAGER="xy -F --view -" git log          # -F：较短的输出直接写出，xy 随即结束
git config --global core.pager "xy -F --view -"
MANPAGER="xy --view -" man ls
```

在管道的中间，或输出到文件时，它像 `cat` 一样原样复制字节：

```bash
xy --view notes.txt todo.txt | grep -n todo
man ls | xy --view - > ls.txt
```

表格经过管道也以表格打开，由字节识别：

```bash
curl -s https://example.org/data.csv | xy --view -
sqlite3 -csv -header app.db 'select * from users' | xy --view -
cat report.xlsx | xy --view -
```

- **SQLite、Parquet、XLSX、XLSB 和 ODS** 由文件签名识别，或由 ZIP 中列出的工作簿识别。
- **JSON Lines：** 每一行都是 `{` 和 `}` 之间的对象。
- **CSV 和 TSV：** 每一行的逗号、分号或制表符数量相同，且第一行是名称而没有数字。因此 `du`（输出大小、制表符和路径）仍是文本，带空行、带终端颜色或逗号后跟空格的文本也是。
- **不识别：** XLS 和 DBF，以及没有名称行的 CSV。请用文件名打开（`xy --view data.xls`）。

只查看前 64 KiB 之内的前 200 行。

## 选项

| 选项 | 功能说明 |
|---|---|
| `--view FILE...` | 只在查看器中显示 `FILE`；按 Q 或 Esc 退出。有多个文件时，N 和 P 在它们之间切换。`-` 表示标准输入，只能单独使用。参见[在查看器中打开单个文件](#在查看器中打开单个文件)。 |
| `+LINE`, `+/TEXT` | 与 `--view` 同用：从该行开始，或从第一个包含 `TEXT` 的行开始。 |
| `-F` | 与 `--view` 同用：一屏能放下的文本直接写到终端，`xy` 随即结束，不打开查看器。 |
| `-s` | 与 `--view` 同用：文本中连续的多个空行显示为一行。 |
| `-tN` | 与 `--view` 同用：文本中每 `N` 列一个制表位，1 到 16。在查看器中，`2`、`4` 和 `8` 更改它，`0` 恢复它。 |
| `--cwd-file FILE` | 按 Alt+Q 时将当前目录写入 `FILE`。shell 函数读取该文件并切换当前工作目录。[退出](quit.md)提供了该函数。 |
| `--chooser-file FILE` | 按 Enter 时把选择的文件写入 `FILE` 并退出，供其他程序读取。参见[为其他程序选择文件](#为其他程序选择文件)。 |
| `--chooser-nul`, `--chooser-one`, `--chooser-dir` | 与 `--chooser-file` 同用：每个路径后加 NUL；只选一个文件；选择文件夹。 |
| `--default-config` | 输出包含全部配置选项、默认值及注释说明的配置文件内容。 |
| `--man` | 以帮助的语言显示 man 手册页。重定向输出时输出手册页源码。见 [man 手册页](#man-手册页)。 |
| `--graphics` | 输出终端被询问图形能力时的回答，以及图片在其中如何绘制：用于报告图片显示不正常的终端。见[图片](viewer.md#图片)。 |
| `-h`, `--help` | 显示选项及配置文件路径。 |
| `-V`, `--version` | 显示版本信息。 |

## man 手册页

`xy --man` 显示 man 手册页，也就是合成一页的本手册。

- **语言**与帮助相同：[配置文件](configuration.md#配置文件)中的选项 `help_language`，`"auto"`（取自 `LC_ALL`、`LC_MESSAGES` 和 `LANG`）或 `"en"`、`"zh"` 这样的代码。某种语言还没有的内容以英文显示。
- **在终端中**通过 `man -l -` 显示。失败时通过 `groff -man -Tutf8` 和 `PAGER` 指定的程序，没有 `PAGER` 时用 `less -R`。
- **输出被重定向时**，或既没有 `man` 也没有 `groff` 时（Windows），输出手册页的 roff 源码。

`.deb` 和 `.rpm` 安装包会安装手册页，因此 `man xy` 可以显示它。若通过二进制文件或 Cargo 安装：

```bash
mkdir -p ~/.local/share/man/man1 && xy --man > ~/.local/share/man/man1/xy.1
```

## 生成带注释的配置文件

```bash
mkdir -p ~/.config/xylem && xy --default-config > ~/.config/xylem/config.toml
```

注意：这会覆盖已存在的 `config.toml`。

## 环境变量

| 变量 | 效果 |
|---|---|
| `XDG_CONFIG_HOME` | 从 `$XDG_CONFIG_HOME/xylem/` 读取配置，而非 `~/.config/xylem/`。 |
| `SHELL` | 内置终端使用的 shell。 |
| `VISUAL`, `EDITOR` | 未在配置中指定编辑器时，`E` 命令调用的编辑器。 |
| `PAGER` | `man` 无法显示手册页时，`xy --man` 使用的分页器。 |
| `LC_ALL`, `LC_MESSAGES`, `LANG` | `help_language = "auto"` 时，帮助和 `xy --man` 的语言。 |
| `XY_DOCKER` | 用于 `docker://` 地址的程序。设置 `XY_DOCKER=podman` 可使用 Podman。 |

在内置终端内部，Xylem 会设置 `XY_TERMINAL=1`，并在 bash、zsh 和 fish 中将已标记的文件存入 `XY_TAGGED`。参见[内置终端](terminal.md)。

另请参阅：[配置](configuration.md)。
