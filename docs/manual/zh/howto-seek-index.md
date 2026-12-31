# 为文件夹建立索引，立即找到词

本指南演示如何为 `~/projects` 的单词建立索引，使 seeK 按单词查找时由索引回答，而不必读取文件。

## 操作步骤

1. 在目录树中，将光标置于 `projects` 上，按 `K` 并输入 `landlock`。`Text` 一行说明文件是从磁盘读取的：`○ 93 files read from the disk, no index here`。
2. 按 Alt+N。索引界面打开；底部一行写明 W 建立索引的文件夹：`W words of ~/projects`。
3. 按 `W`。Xylem 读取该文件夹及其子文件夹中的文本文件并保存其中的单词。底部一行说明所做的事：`Indexed /home/user/projects: 64 files indexed, 0 already up to date; left out: 29 binary`。
4. 按 Esc。输入框重新查找，`Text` 一行此时显示 `● the index of this folder answered for all 93 files`。

![四个步骤：从磁盘读取并查找 landlock、按 Alt+N、按 W 为文件夹建立索引、按 Esc 后由索引回答](../../screenshots/howto-seek-index.gif)

在输入框中按 Alt+W，一个按键即可完成第 2 和第 3 步。

## 保持索引更新

索引不会自行更新。建立索引后改动过的文件（大小或日期不同）会由输入框重新读取，因此答案不会出错，只是较慢。要更新索引，按 Alt+N 打开索引界面，在其所在行上按 Enter：只重新读取改动过的文件，并清除已不存在的文件。

在作者的主目录（949,174 个文件）上，第一次建立索引用了 6 分 21 秒；在 27 个文件改动后更新用了 12 秒。

## 开销

索引是文本文件中单词的副本，保存在 Xylem 的缓存中（`~/.cache/xylem/index`）。其大小取决于文本的数量，而非文件夹的大小：二进制文件只标记为二进制。源代码或日志文件夹的索引可能接近其文本的一半；照片和视频文件夹的索引则很小。[索引占用的空间](sql.md#索引占用的空间)给出了测量数据，[另一篇指南](howto-seek-space.md)介绍如何查看和删除索引。

索引排除的内容：二进制文件、超过 64 MiB 的文件、符号链接，以及 `index_ignore` 中的文件夹和文件（`.git`、`target`、`node_modules`、`.ssh`、`.gnupg`、`.env`、`*.key`、`*.pem`、`id_rsa`、`id_ed25519`）。输入框会自行读取这些文件，此时 `Text` 一行显示 `◐` 以及其中大多数文件所在的位置。

## 何时建立索引

- **值得：** 经常按单词查找、文本较多的文件夹：代码、笔记、日志、导出为文本的邮件。
- **不值得：** 只查找一次的文件夹，或存放照片、视频和归档文件、几乎没有文本可保存的文件夹。按名称、日期或大小查找从不需要索引。

另请参阅：[seeK](sql.md#索引)、[按文件中的词查找文件](howto-seek-words.md)、[整个磁盘的编目](howto-seek-disk.md)。
