# 按文件中的词查找文件

本指南演示如何找出 `~/projects` 下在名称或文本中提到 `landlock` 的文件，然后用一个条件只保留其中较大的文件。

## 操作步骤

1. 在目录树中，将光标置于 `projects` 上并按 `K`。seeK 输入框打开，在该文件夹及其子文件夹中查找。
2. 输入 `landlock`。含有以它开头的词的文件随输入实时出现，每个文件附带找到该词的第一行。
3. 按 Ctrl+U，输入 `words('landlock*') AND size > 50000`。这是同一次查找，改写为 SQL 条件，并加上了大小。
4. 按 Enter。文件窗口列出找到的文件。

![四个步骤：在 projects 上按 K、输入 landlock 并看到找到的 2 个文件、带 words() 和大小的条件、按 Enter 列出这 2 个文件](../../screenshots/howto-seek-words.gif)

文件窗口的标题栏显示当前查找：`seeK: words('landlock*') AND size > 50000 · in ~/projects and subfolders (2)`。按 Esc 回到该文件夹，不再显示查找结果。按 `K` 会再次打开输入框，带着同一文本，以便修改。

## 单词还是条件

输入的内容按单词读取，除非其中含有 `=`、`<`、`>`、`!`、括号或用引号括起的文本。输入框中的行以 `Words ▸` 或 `SQL ▸` 开头，其下的 `↳` 一行说明它是如何被读取的。

| 输入 | 查找结果 |
|---|---|
| `landlock` | 名称中含有 `landlock`，或文本中有以它开头的词的文件 |
| `landlock seccomp` | 两个词都有的文件，每个词在名称或文本中均可，顺序不限 |
| `words('landlock*')` | 对文本而言与 `landlock` 相同，用在条件中 |
| `content LIKE '%Landlock::new%'` | 文本中含有该片段的文件，片段可位于词中任意位置 |

大小写和重音符号不计：`acao` 可找到 `Ação`。

## 读取的内容

没有[索引](howto-seek-index.md)时，停止输入后，输入框会读取条件其余部分未排除的每个文件的文本。`Text` 一行统计这些文件：`○ 93 files read from the disk, no index here`。按 Esc 停止读取并保留已找到的内容。

二进制文件不读取，因此无法按文本找到：前 8 KiB 中有一个零字节即视为二进制文件。PDF 和 Office 文件在此属于二进制文件：条件通过其元数据（`title`、`author`、`pages`）而非文本找到它们。超过 256 MiB 的文件和符号链接也不读取。

## 异常排查

- **提示 `No column "landlock"`。** 在条件中使用了单词而没有 `words()`：`landlock AND size > 50000` 会把 `landlock` 当作数据列。
- **确知含有该词的文件没有出现。** 它可能是二进制文件、PDF，或位于 `Where` 一行所示位置之外。什么也没找到时，输入框会说明有多少文件未被读取以及原因。
- **输入框在读取前先询问。** 当需要读取的文件合计超过 2 GiB、在另一台机器上或位于整个磁盘上时，会先询问。

另请参阅：[seeK](sql.md)、[单词索引](howto-seek-index.md)、[使用 seeK 找到的文件](howto-seek-use.md)。
