# 命令行

```
xy [--cwd-file FILE] [WHERE]
xy --view FILE [+LINE | +/TEXT]
COMMAND | xy --view - [+LINE | +/TEXT]
```

## 打开目标

| `WHERE` | 打开目标 |
|---|---|
| 留空 | 当前目录 |
| `DIRECTORY` | 指定目录，作为目录树的根节点 |
| `user@host:` 或 `user@host:PATH` | 通过 SSH 访问的远程主机，定位到用户主目录或 `PATH` |
| `ssh://[user@]host[:port][/PATH]` | 同上，支持指定端口 |
| `docker://[user@]container[/PATH]` | 正在运行的容器，通过 `docker exec` 访问 |

在 Xylem 内部的 `L` (Log) 中支持相同的地址格式。参见[远程主机](remote.md)。

## 在查看器中打开单个文件

`xy --view FILE` 像 `V` 一样在[查看器](viewer.md)中显示本机磁盘上的一个文件，不显示程序的其他部分：查看器能读取的内容（文本、表格、电子书、图片、PDF、报告）都可以这样分页查看。

- **Q 或 Esc** 回到 shell，退出码为 0。
- **文本四周没有边框。** 各行从屏幕第一列开始，因此用终端的鼠标选择时只复制文本，两侧没有 `│`。标题栏显示按 `V` 之后边框上显示的内容（`TEXT`、`HEX`、`RENDERED`）。表格保留网格，图片保留边框。
- **空格**在搜索之前是下一屏；搜索之后跳到下一个匹配，与按 `V` 之后相同。
- **`+120`** 从第 120 行开始，**`+/text`** 从第一个包含该文本的行开始，不区分大小写；之后空格跳到下一个。它们写在 `--view` 之前或文件名之后：`xy --view notes.txt +/todo`。紧跟在 `--view` 后面时，它们就是文件名。
- **Ctrl+Z** 暂停程序并把终端交还给 shell，与任何分页器一样；`fg` 让它回到原来的位置。Windows 上不支持。在文件管理器中 Ctrl+Z 是 Oops。
- **V 和 Enter 不起作用。** 在文件管理器中它们会关闭查看器，因为查看器是由它们从列表打开的；这里没有哪个键打开过它。
- **查看器的按键**与按 `V` 之后相同：移动和 GOTO、搜索、十六进制与文本、自动换行和行号、编码、行过滤和表格过滤、电子书、漫画或 PDF 的翻页、阅读器选项、Git diff、帮助（F1）。
- **E** 用您的编辑器打开该文件，返回查看器时显示新内容。
- **会离开查看器的按键**被拒绝，查看器提示 `Not available with --view`：目前是记录的 Batch（Ctrl+B）。
- **`--view` 后面的就是文件名**，无论它看起来像什么：`xy --view -x` 显示文件 `-x`。
- **无法显示的文件名**会在屏幕切换之前报告，退出码为 1：`cannot view FILE` 及原因，或 `FILE is a directory`。`--view` 只接受一个文件，不能与目录或 `--cwd-file` 同用。
- **之后读取失败的文件**（在慢速挂载上，文件在后台读取，Esc 可取消）会使程序结束，给出原因，退出码为 1。

文件经过与 `V` 相同的读取器和相同的独立进程，限制也相同（[安全](security.md)）。目前还不能这样读取：多个文件、其他主机上的文件或归档内的文件。

### 标准输入

`COMMAND | xy --view -` 显示命令写出的内容，与 `less` 和 `most` 一样：`git log | xy --view -`、`journalctl -b | xy --view -`。名为 `-` 的文件写作 `./-`。

- **先读到末尾**，然后屏幕才切换，因此 Ctrl+C 仍能停止一个永不结束的命令。阅读期间新到的内容不会被跟随。
- **它是什么**由字节判断，因为没有文件名：文本、表格、PDF、图片、归档的报告。
- **最多保留 512 MiB**，超出时标题栏显示 `(standard input, cut at 512 MiB)`。内容保存在 Xylem 自己的一个文件中，位于它的缓存文件夹，只有您可以读取，程序结束时删除。
- **E 和 `y`** 被拒绝（`Not available for the standard input`）：没有属于您的文件可编辑，也没有路径可复制。
- **手册页：** `MANPAGER="xy --view -" man ls` 显示手册页，粗体和下划线各用一种颜色（参见[程序为终端写出的内容](viewer.md#程序为终端写出的内容)）。
- **没有管道时**（单独输入 `xy --view -`）程序会说明这一点，并以退出码 1 结束。

按键来自终端，文本来自管道。只在 Linux 上试过。

## 选项

| 选项 | 功能说明 |
|---|---|
| `--view FILE` | 只在查看器中显示 `FILE`；按 Q 或 Esc 退出。`-` 表示标准输入。参见[在查看器中打开单个文件](#在查看器中打开单个文件)。 |
| `+LINE`, `+/TEXT` | 与 `--view` 同用：从该行开始，或从第一个包含 `TEXT` 的行开始。 |
| `--cwd-file FILE` | 按 Alt+Q 时将当前目录写入 `FILE`。shell 函数读取该文件并切换当前工作目录。[退出](quit.md)提供了该函数。 |
| `--default-config` | 输出包含全部配置选项、默认值及注释说明的配置文件内容。 |
| `--man` | 显示 man 手册页。重定向输出时输出手册页源码。 |
| `-h`, `--help` | 显示选项及配置文件路径。 |
| `-V`, `--version` | 显示版本信息。 |

## 安装 man 手册页

`.deb` 和 `.rpm` 安装包会自动安装它。若通过二进制文件或 Cargo 安装：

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
| `XY_DOCKER` | 用于 `docker://` 地址的程序。设置 `XY_DOCKER=podman` 可使用 Podman。 |

在内置终端内部，Xylem 会设置 `XY_TERMINAL=1`，并在 bash、zsh 和 fish 中将已标记的文件存入 `XY_TAGGED`。参见[内置终端](terminal.md)。

另请参阅：[配置](configuration.md)。
