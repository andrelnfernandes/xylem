# 查看并释放索引占用的空间

本指南演示如何列出 seeK 保存的索引及各自占用的空间，并删除其中一个。

## 操作步骤

1. 在目录树中，按 `K` 打开 seeK 输入框。
2. 按 Alt+N。索引界面打开，每个索引占一行：单词索引显示其大小，磁盘编目显示其文件数，并显示各自建立的日期。这里先用 `W` 和 `F` 各建立一个。
3. 移动到要删除的索引上并按 Del。Xylem 询问：`Delete the index of the words of /home/user/projects? (it can be made again)`。
4. 按 `Y`。底部一行显示 `The index of /home/user/projects was deleted`，该行随之消失。

![四个步骤：按 K、按 Alt+N 并用 W 和 F 建立一个索引和一个编目、在索引上按 Del、按 Y 删除](../../screenshots/howto-seek-space.gif)

删除索引只释放其占用的空间：该文件夹中的文件均不受影响。之后 seeK 会像建立索引之前一样重新读取文件。

## 占用多少空间

单词索引占用的空间与其覆盖的文件的文本量成正比。在 Linux 上使用默认的 `index_ignore` 测得：

| 文件夹 | 文件 | 索引 | 建立用时 | 更新用时 |
|---|---|---|---|---|
| Xylem 的源代码（148 MB，其中约 9.3 MB 为文本） | 19,810 个，其中 3,505 个文本文件 | 3.9 MB | 1.1 秒 | 0.3 秒 |
| 作者的主目录 | 949,174 个，其中 447,112 个文本文件 | 约 1 GB | 6 分 21 秒 | 12 秒 |

磁盘编目每个文件约占 60 字节：180 万个文件占 110 MB。

索引保存在 Xylem 的缓存中，位于仅您本人可读取的文件夹里：

| | Linux、macOS、BSD | Windows |
|---|---|---|
| 单词索引 | `~/.cache/xylem/index` | `%LOCALAPPDATA%\xylem\cache\index` |
| 编目 | `~/.cache/xylem/catalog` | `%LOCALAPPDATA%\xylem\cache\catalog` |

在 Windows 以外的系统上，`XDG_CACHE_HOME` 可改变 `~/.cache` 的位置。删除这些文件夹会删除所有索引；之后 Alt+N 不再列出任何索引。

索引界面的顶部一行统计索引的数量：`1 index kept in Xylem's cache`。

另请参阅：[索引](sql.md#索引占用的空间)、[为文件夹建立索引](howto-seek-index.md)、[找出占满磁盘的内容](howto-disk-space.md)。
