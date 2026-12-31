# 用 SQL 条件挑选文件

本指南演示如何列出 `~/projects` 下所有大于 1 MB 的 JPG 文件并进行标记，以便后续执行复制、移动或删除。

## 操作步骤

1. 在目录树中，将光标置于 `projects` 上并按 `K`。seeK 输入框打开，在该文件夹及其子文件夹中查找。
2. 输入 `ext = 'jpg' AND size > 1000000`。符合条件的文件随输入实时出现。
3. 按 Enter。文件窗口在 Branch 中列出它们。
4. 按 Ctrl+T。列表中的文件全部被标记。

![四个步骤：在 projects 上按 K、输入条件并看到找到的 12 个文件、按 Enter、用 Ctrl+T 标记这 12 个文件](../../screenshots/howto-sql-filter.gif)

文件窗口的标题栏显示当前查找：`seeK: ext = 'jpg' AND size > 1000000 · in ~/projects and subfolders (12)`。按 Esc 回到该文件夹，不再显示查找结果；已有标记将继续保留。按 `K` 会再次打开输入框，带着同一条件，以便修改。

## 编写条件

条件内容等同于 SQL 查询中 `WHERE` 子句的内容。文本需用单引号括起，数字需完整输入。

| 筛选目标 | SQL 条件 |
|---|---|
| 最近一周修改过的文件 | `age_days < 7` |
| Markdown 与文本文件 | `ext IN ('md', 'txt')` |
| 文件名以 `report` 开头 | `name LIKE 'report%'` |
| 用正则表达式匹配 `log-2026.txt` 这样的文件名 | `name REGEXP '^log-[0-9]{4}'` |
| 尚未标记的文件 | `NOT tagged` |
| 包含指定文本的文件 | `content LIKE '%invoice%'` |

[SQL 条件](sql.md#sql-条件)列出了所有可用的数据列。

## 异常排查

- **提示 `No column "jpg"`。** 文本未用单引号括起。`ext = jpg` 会被当作比较两个数据列；`ext = 'jpg'` 才是与字符串比较。
- **没有找到任何文件。** 输入框会说明条件的哪一部分没有任何文件满足，以及列表排除了什么（隐藏文件、filespec）。
- **预期的文件未出现在结果中。** 看 `Where` 一行：Tab 切换输入框查找的位置（tagged、the list、this folder、folder and subfolders、the whole disk），F2 另选一个文件夹。
- **`content` 会先询问。** 只有需要读取的文件合计超过 2 GiB，或在另一台机器上时才会询问。

另请参阅：[Filespec](filespec.md)、[标记](tagging.md)、[保留路径复制](howto-copy-with-paths.md)、[按文件中的词查找文件](howto-seek-words.md)、[使用 seeK 找到的文件](howto-seek-use.md)。
