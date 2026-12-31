# 使用 seeK 找到的文件

本指南演示如何找出 `~/projects` 下大于 1 MB 的 JPG 文件，将它们打包为 zip，并写出一个记录每个文件名称和大小的 CSV 文件。

## 操作步骤

1. 在目录树中，将光标置于 `projects` 上并按 `K`。
2. 输入 `ext = 'jpg' AND size > 1000000` 并按 Enter。文件窗口列出找到的 12 个文件。
3. 按 Ctrl+T。这 12 个文件被标记。
4. 按 Ctrl+F5，输入 `big-photos.zip` 并按 Enter。底部一行显示 `Archived 12 files into /home/user/projects/big-photos.zip`。
5. 按 Ctrl+B，输入 `big-photos.csv` 并按 Enter。Xylem 询问为每个已标记文件写入的一行内容。
6. 输入 `%N;%S` 并按 Enter。底部一行显示 `Wrote 12 lines to /home/user/projects/big-photos.csv`。

![六个步骤：输入条件并按 Enter、Ctrl+T、Ctrl+F5 生成 big-photos.zip、Ctrl+B 命名 big-photos.csv、用 %N;%S 这一行写出该文件](../../screenshots/howto-seek-use.gif)

此后 `big-photos.csv` 每个文件占一行，例如 `DSC_01.jpg;1777400`。在这一行中，`%N` 是名称，`%S` 是大小；小写形式（`%n`、`%s`）输出时会按 shell 的要求加上引号。[批处理](execute.md#批处理-batch-ctrlb)列出了其他占位符：路径、文件夹、不含扩展名的名称。

## 其他用法

seeK 的列表与其他文件列表一样。文件标记后：

| 目的 | 按键 |
|---|---|
| 复制到某个文件夹 | Ctrl+C |
| 复制并保留其文件夹结构 | Alt+C（[方法](howto-copy-with-paths.md)） |
| 移动 | Ctrl+M |
| 删除，或移入回收站 | Ctrl+D |
| 用计数器重命名 | Ctrl+R（[方法](howto-rename-mask.md)） |
| 在 shell 命令中使用 | Alt+X，然后 Alt+O 输入它们（[方法](howto-terminal-tagged.md)） |
| 写出每个文件一条命令的脚本 | Ctrl+B，以 `.sh` 结尾的名称，以及 `convert %f %b.png` 这样的一行 |

按 Esc 回到该文件夹，不再显示查找结果；已有标记将继续保留。

另请参阅：[seeK](sql.md)、[标记](tagging.md)、[用 SQL 条件挑选文件](howto-sql-filter.md)。
