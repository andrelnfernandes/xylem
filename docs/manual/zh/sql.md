# 查找文件：seeK

**K**（seeK）按 Xylem 对每个文件所知的信息（名称、扩展名、大小、日期、权限、类型）和文件内的文本来查找文件，并把结果显示在文件列表中，所有命令都能对它们使用：复制、移动、删除、重命名、Batch。**Ctrl+K** 在已标记的文件中查找。[Filespec](filespec.md)（**F**）仍是按名称、日期和大小快速过滤的方式。要按名称片段前往某个文件或文件夹，请参阅[模糊查找](fuzzy.md)；所有查找方式见[查找文件和文件夹](finding.md)。

## 输入框

**K** 在屏幕上方打开一个输入框。输入的内容按三种方式之一解读，输入框下方的一行会说明是哪一种：

| 输入 | 解读为 | 查找什么 |
|---|---|---|
| `invoice march` | 单词 | 名称中含有每个单词，或文本中有以该单词开头的词的文件 |
| `ext = 'pdf' AND size > 1000000` | SQL 条件 | 满足该条件的文件：见[各列](#sql-条件) |
| `SELECT ext, count(*) FROM files GROUP BY ext` | 完整查询 | 在查看器中显示一张表：见[下文](#完整查询select) |

文本含有 `=`、`<`、`>`、`!`、括号或带引号的文本，或者只由列名和 SQL 的词组成（`NOT tagged`）时，它是条件。其余都是单词，所以 `o'brien` 和 `name` 是单词。

结果随输入实时出现，带有文件夹、日期，以及读取过文本时单词所在的第一行。**Enter** 把结果显示在文件列表中，使用所查找位置的视图（见下文），光标停在所选的结果上；不会标记任何文件。之后在列表中按 **Ctrl+T** 可全部标记。文件窗口的标题显示该条件；按 **K**，然后什么也不输入直接按 **Enter**，会再次显示完整列表。

### 查找位置

`In:` 一行说明输入框在哪里查找、共有多少个文件，以及 **Tab** 接下来切换到哪里（Shift+Tab 反向）：

| 位置 | 查找的文件 | Enter 把结果显示在 |
|---|---|---|
| tagged | 所有已载入内容中已标记的文件（**Ctrl+K** 的位置） | Showall |
| the list | 文件窗口当前显示的列表中的文件：文件夹、Branch 或 Showall | 同一视图 |
| this folder | 该文件夹中的文件，不含其子文件夹 | 该文件夹 |
| folder and subfolders | 该文件夹及其下所有子文件夹（**K** 的位置） | Branch |
| the whole disk | 该文件夹所在磁盘上的每个文件夹，从磁盘顶部开始，无论是否已载入 | Showall |

这里的文件夹是目录树光标所在的文件夹；窗口显示 Branch 时，则是 Branch 的顶部。尚未载入的子文件夹，在输入框第一次查找它们时从磁盘读取，与 **B** 的读取方式相同。隐藏文件和 filespec 的算法与列表相同：列表不会显示的文件不会被查找。

### 整个磁盘

顶部在 Windows 上是 `C:\`，在其他系统上是该文件夹所在文件系统的挂载点（`/`，或该文件夹所在的是独立磁盘时的 `/home`）。输入框在后台从那里读取每个文件夹，不把它们载入目录树；不进入挂载在其中的其他磁盘，在不显示隐藏文件时也不进入隐藏文件夹；不跟随任何符号链接。底部一行统计已读取的文件夹和文件，按 **Esc** 可终止，并保留已找到的内容。无法读取的文件夹（无权限）会被计数，什么都没找到时会说明。

针对文本的条件和单词会读取整个磁盘的文件：输入框会先询问。带着结果按 **Enter** 只载入结果所在的文件夹，并在 Showall 中显示。当其中一些在窗口的目录树之外时，它会先询问，磁盘顶部随后成为窗口的目录树，与 **L** 处理目录树之外的路径一样：已读取的内容被丢弃，包括标记。

整个磁盘只适用于本机的文件夹：不适用于另一台机器、压缩包内或云挂载。

有了在输入框中用 Alt+N 建立的[磁盘编目](#磁盘编目)，输入框先在编目中查找，结果在几秒内出现；然后再如上所述遍历磁盘，把答案更新到最新。底部一行说明它正在做这两件事中的哪一件。

### 单词

每个单词必须出现在文件名的任何位置，或者是文件文本中某个词的开头：`invoice` 可找到 `Invoice-03.pdf`，也可找到文本中有 `invoices` 的文件，但找不到文本中只有 `reinvoice` 的文件。不区分大小写和重音符号：`acao` 可找到 `Ação`。所有单词都必须找到，每个单词在名称或文本中均可，顺序不限。

### 读取文件

当输入的内容需要文件文本时，输入框会在停止输入后自行读取：底部一行显示已读取的文件数，按 **Esc** 可停止，并保留已找到的结果。读取期间按 **Enter**，会在读取结束时把结果显示在列表中。只读取条件的其余部分尚未排除的文件：用 `ext = 'md' AND content LIKE '%x%'` 时，只读取 `.md` 文件。分支建有[索引](#索引)时，单词无需读取文件即可得到结果。

需要读取的文件合计超过 2 GiB 时、在另一台机器上（文件经 SSH 下载）时，以及在整个磁盘上时，它会先询问（`Enter reads the text of 1,234 files (2.3 GiB); Esc does not`）。询问期间可以继续输入。在云挂载上不读取文本：每个文件都要下载。

有些文件不会被读取：二进制文件（前 8 KiB 内含空字节，UTF-16 文本除外）、符号链接（不追踪）、超过 256 MiB 的文件以及无法读取的文件。未读取的文件绝不会成为结果，即便是 `NOT` 也是如此。

### 找不到时

输入框保持打开，并说明可能是什么把文件排除在外：

- 条件的哪一部分没有任何文件满足（`No file here meets: ext = 'exe'`）；对于 `ext` 上的条件，还会列出现有的扩展名，最常见的在前；
- 有多少文件未被读取以及原因（二进制、超过 256 MiB、链接、无法读取）；
- 对于单词，说明查找的方式；
- 隐藏文件，以及被 filespec 排除在列表之外的文件；
- 在 **Tab** 能查找更多位置时，说明它只查找了此文件夹、列表或已标记的文件；
- 无法解读的条件，以及错在哪里，或现有的列名。

### 输入框中的按键

| 按键 | |
|---|---|
| Enter | 把结果显示在列表中；什么也不输入时，再次显示完整列表；`SELECT` 则打开它的表 |
| Tab, Shift+Tab | 下一个或上一个查找位置 |
| ↑ ↓ PgUp PgDn, Ctrl+Home, Ctrl+End | 在结果中移动 |
| 在第一个结果上按 ↑ | 以列表显示此前的查找：↑ ↓ 选择，输入文字可筛选，Enter 将其放入输入行，Del 将其删除，Esc 关闭列表 |
| Ctrl+V | 在查看器中打开该结果，定位到找到的那一行 |
| Ctrl+T | 标记或取消标记该结果 |
| Alt+N | [索引](#索引)：建立、更新或删除索引 |
| F2 | 此前的查找，最近的在前；再按一次，是再前一个 |
| Esc | 停止读取；否则关闭输入框 |
| F1 | 本页 |

## SQL 条件

条件按照 SQL 查询的 `WHERE` 子句编写。几个可供修改的例子：

```sql
ext = 'jpg' AND size > 10000000
ext IN ('md', 'txt') AND age_days < 7
name LIKE 'report%' AND depth >= 2
ext IN ('md', 'txt') AND content LIKE '%invoice%'
```

每个文件相当于具有下列列属性的数据行：

| 列名 | 说明 |
|---|---|
| `name` | 文件名（含扩展名） |
| `ext` | 文件扩展名，小写且不含点号（无扩展名时为 `''`） |
| `path`, `dir` | 文件的完整路径及其所在目录路径 |
| `depth` | 文件所在目录相对于目录树根节点的深度层级 |
| `size`, `disk` | 文件字节大小及在磁盘上占用的空间 |
| `modified` | 上次修改时间（本地时间，格式如 `2026-11-15 09:30:00`）：`modified >= '2026-01-01'` |
| `created` | 文件的创建时间，写法同 `modified`：`created >= '2026-12-01'`。文件系统不记录创建时间的地方、在其他机器上以及在归档文件内部为 `NULL` |
| `age_days` | 距上次修改经过的天数（`age_days < 7` 表示最近一周） |
| `mode` | 文件权限数值：`mode = 644` |
| `kind` | `file`、`link` 或 `other` |
| `tagged` | 文件是否已被标记：`NOT tagged` |
| `owner`、`group_name` | 文件所属的用户和组，与 `ls -l` 显示的一致：`owner <> 'root'`。在 Windows 上是文件安全描述符中的所有者和主要组（`Administrators`），或之后被删除的账户的 SID（`S-1-5-21-…-1001`）。在其他机器上是 SFTP 发送的数字（`1000`）；在归档文件内部为 `NULL`。组的列名是 `group_name`，因为 `group` 是 SQL 的关键字 |
| `git` | 两个字母的 Git 状态（`' M'`, `'M '`, `'??'`, 干净时为 `'  '`）；在仓库外或未启用 Git 时为 `NULL` |
| `type` | 文件类型描述，如同 Alt+F 所见（`'PNG image, 800 x 600'`, `'Rust source'`, `'empty'`）；仅在条件需要时才读取 |
| `dup` | 重复文件组编号（1, 2...，若运行过 Alt+D）；非重复文件为 `NULL` |
| `content` | 文件内的文本，只能与 `LIKE` 或 `ILIKE` 一起使用：见[下文](#文件内的文本content) |
| `title`、`author`、`pages` | 文档自身记录的信息：见[文件自身的信息](#文件自身的信息) |
| `width`、`height`、`camera`、`taken` | 图片的尺寸，以及照片 EXIF 中的相机和日期 |
| `artist`、`album`、`year`、`duration` | 歌曲的标签，以及它的时长（秒） |

可用运算符与 [表格过滤器](tables.md#sql-筛选) 一致：`=`, `<>`, `<`, `<=`, `>`, `>=`, `LIKE`, `ILIKE`, `REGEXP`, `IN`, `IS NULL`, `AND`, `OR`, `NOT` 以及括号。数字需写完整（如 `10000000`，不支持 `10e6`）。输入不存在的列名会被拒绝并提示可用列。

### 文件内的文本：content

`content LIKE '%invoice%'` 对文本中含有 `invoice` 的文件为真，不区分大小写：这里 `ILIKE` 与 `LIKE` 相同。两端的 `%` 可以省略，因为它始终查找文本的一部分；中间的 `%` 代表同一行内的任意内容（`content LIKE 'error%disk'`），`_` 是普通字符。`content NOT LIKE '%draft%'` 取不含该文本的文件。

```sql
ext IN ('md', 'txt') AND content LIKE '%invoice%'
content LIKE '%TODO%' AND content NOT LIKE '%DONE%'
```

每个文本会同时按 UTF-8、UTF-16 和 Windows-1252 查找，与 **Ctrl+S** 的查找方式相同（[搜索已标记的文件](search.md)）。UTF-16 文件（例如记事本保存的 `.txt`）按文本读取，不会被当作二进制文件排除：通过字节顺序标记识别；没有标记时，则根据 UTF-16 拉丁文本在每对字节一侧出现的零字节识别。`words` 和索引同样能找到其中的单词。`content` 只接受 `LIKE` 和 `ILIKE`，以及带引号的文本。

早期版本的函数仍然可用：`contains('invoice')` 即 `content LIKE '%invoice%'`；`words('invoice march')` 对含有所有这些完整单词（顺序不限）的文件为真（`words('invoice*')` 取以它开头的词）。

### 文件自身的信息

有些文件带有关于自身的信息，这些列可以读取它们：

```sql
author LIKE '%Machado%' AND ext IN ('epub', 'pdf')
camera LIKE 'Canon%' AND taken >= '2024-01-01'
width >= 3000 AND height >= 2000
artist = 'Tom Jobim' AND duration > 300
```

| 列 | 读取自 |
|---|---|
| `title`、`author` | PDF（其 Info 字典）、Word、PowerPoint、Excel 和 OpenDocument（`core.xml`、`meta.xml`）、EPUB（OPF）、MOBI 和 AZW、FB2，以及带 `ComicInfo.xml` 的漫画（标题，没有则用系列和编号；作者）。`title` 也是歌曲或视频的标题标签 |
| `pages` | PDF、Word 和 Writer（保存它的程序所统计的页数）、PowerPoint 和 Impress（幻灯片数）、漫画 |
| `width`、`height` | PNG、JPEG、GIF、WebP 和 BMP，取自文件头；MP4 和 MOV 视频 |
| `camera` | JPEG、TIFF、PNG、WebP 或基于 TIFF 的 raw 文件（`.dng`、`.nef`、`.cr2`...）的 EXIF 中的品牌和型号：`Canon EOS 80D` |
| `taken` | 照片的拍摄日期（`DateTimeOriginal`），写法同 `modified`：`taken >= '2024-06-01'` |
| `artist`、`album`、`year` | MP3（ID3）、FLAC、Ogg Vorbis 和 Opus 以及 M4A 的标签 |
| `duration` | 上述文件以及 MP4 和 MOV 视频的时长，单位为秒：`duration > 600` |

读取器按扩展名选择，因此这些列对其他类型的文件没有任何开销，在那里为 `NULL`。每个读取器只读所需的内容（图片的文件头、文档的元数据部分、歌曲的标签），有字节数和时间的限制，并且只在条件用到该列时才读取：对 `ext = 'pdf' AND author = 'x'`，只打开 PDF。PDF 由查看器所用的同一个隔离进程打开。只在本机磁盘上读取：在其他机器上和归档文件内部为 `NULL`。RAR 格式的漫画不在其内，因为读取它需要外部程序。

### 索引

在 seeK 输入框中按 **Alt+N** 打开**索引界面**：现有的每个单词索引和每个磁盘编目各占一行，显示其大小或文件数以及日期。按 Esc 回到原样的输入框，并重新查找。

| 按键 | |
|---|---|
| W | 为输入框起始所在的文件夹建立单词索引（本节） |
| F | 建立该文件夹所在磁盘的[磁盘编目](#磁盘编目) |
| F2 | 在目录树中选择另一个文件夹，并为其单词建立索引 |
| Enter, U | 更新该行的索引：单词索引只读取改动的文件；编目则重新建立 |
| Del, D | 询问后删除该行的索引 |
| Esc | 停止正在建立的索引或编目；否则回到输入框 |

在按下 W 或 F 之前，底部一行就写明 W 作用的文件夹和 F 作用的磁盘。自 0.12.0 起，在目录树和文件窗口中按 Alt+N 只会提示索引已移到 seeK 中。

单词和 `words()` 可以由分支的 **索引** 直接回答，此时不读取任何文件。索引在后台遍历磁盘上的分支一次，无论是否已载入，按 **Esc** 可中断并保留已完成部分：包括隐藏文件夹，不跟随符号链接，不进入挂载在其中的其他文件系统，也不进入 Xylem 自己的缓存。再次执行时仅读取改动的文件并清除已删除的文件。

|  | 无索引 | 有索引 |
|---|---|---|
| 响应速度 | 运行 seeK 时逐个读取文件 | 瞬时完成 |
| 开销 | 每次条件耗费时间 | 建立索引时耗费时间与磁盘空间 |
| 查找内容 | 单词，以及文本片段（`content LIKE`） | 单词和词的开头 |
| 后续改动文件 | 始终为当前内容 | 如同无索引，重新读取磁盘 |
| 范围 | 任何已载入位置 | 仅限通过 Alt+N 建立索引的分支 |

输入框只自行读取索引无法回答的文件。索引在后台查询，期间可以继续输入：对整个磁盘的索引，第一次查找需要几秒，之后更快，并且只计入所查分支下的文件。索引保证结果的准确性：索引建立后发生变更（大小或日期改变）的文件均会重新读取。无法读取的索引会在输入框中说明。

索引排除的文件：二进制文件、超过 64 MiB 的文件（seeK 会读取它们）、符号链接，以及这些体积大、经常变化或含有机密的文件夹和文件：`.git`, `target`, `node_modules`, `.ssh`, `.gnupg`, `.env`, `*.key`, `*.pem`, `id_rsa`, `id_ed25519`。忽略的模式列表可通过 `config.toml` 中的 `index_ignore` 或设置界面（F12 第 4 页 E 选项）配置。移除敏感信息模式会导致私钥等凭据被存入索引。远程主机、归档文件内或云挂载上的文件不建立索引。

索引是文件词语的副本，保存在 Xylem 的缓存目录中（`~/.cache/xylem/index`，仅您本人可读取；Windows 上为 `%LOCALAPPDATA%\xylem\cache\index`），直至在索引界面中删除或手动清理该目录。遇到损坏或版本不兼容的索引，输入框会提示并直接读取文件，在索引界面中对其所在行按 Enter 可重新生成。

### 磁盘编目

在[整个磁盘](#整个磁盘)上运行 seeK 时，每次查找都要遍历磁盘的每个文件夹，耗时与 `find /` 大致相当。**编目**保存这次遍历读到的内容，使之后的查找先从编目中回答。索引界面中的 **F**（在输入框中按 Alt+N 打开）建立编目：它像 seeK 一样从磁盘顶部遍历磁盘，包括隐藏文件夹，并保存每个文件的名称、大小、日期、模式、所有者和组。底部一行统计文件夹和文件，按 **Esc** 可终止，并保留之前的编目。

有了编目，在整个磁盘上运行 seeK 分两部分进行：

1. 对编目中的文件判断条件，并显示找到的结果。在编目中找到的文件先在磁盘上核对（仍然存在、大小和日期相同）；此后被删除或改动的文件不显示。
2. 像没有编目时一样遍历磁盘，只判断编目中没有其当前状态的文件：新文件、改动过的文件或模式不同的文件。在编目中找到、但遍历不再看到的文件，在遍历结束时从结果中移除。

遍历结束时，答案与没有编目时相同。针对 `owner`、`group_name` 或 `created` 的条件会在遍历中重新判断所有文件，因为更换所有者不会改变大小或日期。文件的文本（`content`、单词）只读取一次，在第一部分中，针对编目中已有的文件。

**Enter** 等待遍历完成，与没有编目时相同。遍历期间按 **Esc** 会终止遍历并保留已找到的内容；之后按 Enter 显示这些内容。

|  | 无编目 | 有编目 |
|---|---|---|
| 最初的结果 | 随遍历找到而出现 | 几秒内 |
| 完整答案 | 遍历结束时 | 遍历结束时，稍晚一些 |
| 开销 | 每次查找都要遍历 | 编目：一次遍历，以及缓存中每个文件约 60 字节 |
| 保持更新 | （不保存任何内容） | 由您在索引界面中按 Enter 更新；seeK 无论如何都会核对磁盘 |

在一个有 180 万个文件的 Linux 磁盘上测得：建立编目约用 20 秒，占用 110 MB，seeK 在 3 秒内判断完编目中的所有文件。

元数据列（`title`、`camera`、`artist`……）不在编目中：条件用到它们时从文件中读取。编目是磁盘上所有文件名称的列表，保存在 Xylem 的缓存目录中（`~/.cache/xylem/catalog`，仅您本人可读取；Windows 上为 `%LOCALAPPDATA%\xylem\cache\catalog`），直至在索引界面中删除或手动清理该目录。无法读取的编目（损坏或来自其他版本的 Xylem）会在输入框中说明，磁盘按没有编目时的方式遍历。

### 完整查询：SELECT

在 **K** 中输入的内容若以 `SELECT`（或 `WITH`）开头，它就是一条完整查询而不是条件：列表保持不变，**Enter** 在查看器中以[表格](tables.md)形式打开结果。表 `files`（列如上所述）包含用 Tab 选定的位置中的文件：

| 位置 | 表 `files` |
|---|---|
| tagged | 列表中已标记的文件 |
| the list | 列表中的文件，与文件窗口显示的一致 |
| this folder | seeK 起始所在文件夹中的文件，从磁盘读取 |
| folder and subfolders | 该文件夹及其下的每个文件夹，从磁盘读取 |
| the whole disk | 从磁盘顶部开始的每个文件夹，从磁盘读取 |

后三种在按 **Enter** 执行查询时读取，读取方式与 seeK 读取[整个磁盘](#整个磁盘)相同：不跟随任何符号链接，不进入挂载在其中的其他磁盘，在不显示隐藏文件时也不包括隐藏的文件和文件夹。目录树不变，也不载入任何文件夹。底部一行先统计已读取的文件夹和文件，然后显示查询的秒数；按 **Esc** 可终止其中任一阶段。不使用磁盘编目：查询只需要一个答案，遍历就能给出。一次查询最多读取 5,000,000 个文件（运行期间每个约占 130 字节内存）；超出时会说明。在另一台机器上、压缩包内和云挂载上，查询只能在列表或其中已标记的文件上运行。对从磁盘读取的文件，`git` 和 `dup` 列为空。在一个有 180 万个文件的 Linux 磁盘上测得：在整个磁盘上执行 `SELECT ext, count(*) FROM files GROUP BY ext` 约用半分钟。

在表格中按 **Esc** 会带着该查询及其位置回到输入框，以便修改；查询出错或没有结果行时也会回到输入框。

```sql
SELECT ext, count(*) AS quantity, sum(size) AS total_size, avg(size) AS average
FROM files GROUP BY ext ORDER BY total_size DESC

SELECT dir, sum(size) AS bytes FROM files GROUP BY dir HAVING sum(size) > 1000000000

SELECT a.path FROM files a LEFT JOIN files b
  ON b.dir = a.dir AND b.name = a.name || '.sig'
WHERE a.ext = 'iso' AND b.name IS NULL
```

第一条给出哪些扩展名占用空间最多；第二条给出超过 1 GB 的文件夹；第三条给出旁边没有签名文件的 `.iso` 文件。

`human(n)` 按面板的写法显示字节数：`human(sum(size))` 得到 `1.4 GiB`。它是文本，所以排序要用字节数本身：`ORDER BY sum(size) DESC`。

查询由 SQLite 执行，因此语言就是 SQLite 的：`GROUP BY`, `HAVING`, `ORDER BY`, `LIMIT`, `JOIN`、子查询、`CASE` 以及它的函数 (`count`, `sum`, `avg`, `min`, `max`, `group_concat`, `lower`, `substr`, `strftime`...)。与条件的不同之处：

| | 条件（`ext = 'jpg'`） | 完整查询（`SELECT ...`） |
|---|---|---|
| `LIKE` | 区分大小写；`ILIKE` 不区分 | 对字母 A 到 Z 不区分大小写；没有 `ILIKE` |
| `REGEXP` | 相同 | `name REGEXP '^log-[0-9]{4}'`：在文本任意位置匹配的正则表达式；区分大小写，开头加 `(?i)` 则不区分 |
| `contains()`、`words()` | 作为独立条件（`content LIKE`）；由输入框读取；被排除的文件不算结果 | 是一个值，可用在查询的任何位置：1、0，被排除的文件为 `NULL`；不询问直接读取，另一台机器上除外（见下文） |
| `lines()`、`sha256()` | | 文本文件的行数，以及任何文件的 SHA-256：见下文。每个函数都会完整读取其文件 |
| `type` | 条件需要时才读取 | 相同：只有查询用到该列时才打开文件。不在本机磁盘上时（压缩包内、另一台机器上、云挂载上）不打开任何文件，类型只由文件名判断 |
| `owner`、`group_name`、`created`，以及[文件自身的信息](#文件自身的信息)中的列 | 相同，只有条件用到时才向磁盘查询 | 相同，只有查询用到时才查询：`GROUP BY owner`、`GROUP BY camera`。不在本机磁盘上时为 `NULL` |
| `tagged` | `NOT tagged` | 相同；显示为 1 或 0 |
| `top` | | 顶层文件夹：列表起点（当前文件夹、Branch 的分支，或 Showall 中目录树的根）正下方、文件所在的那个文件夹的名称，不论文件在其下多深；起点文件夹自身的文件为 `.`。`GROUP BY top` 把每个第一层文件夹连同其所有子文件夹一起合计 |

[`contains('text')`](#文件内的文本content) 和 [`words('a b')`](#文件内的文本content) 像在条件中一样查看文件内容，并且可以用在查询的任何位置：

```sql
SELECT ext, count(*) AS files FROM files WHERE contains('TODO') GROUP BY ext
SELECT top, sum(words('invoice 2024')) AS with_it, count(*) AS files FROM files GROUP BY top
```

每个调用对其文件给出 1 或 0，对被排除的文件（二进制文件、符号链接、超过 256 MiB 或无法读取）给出 `NULL`，因此这样的文件既不是 `contains(...)` 的结果，也不是 `NOT contains(...)` 的结果；`WHERE contains('x') IS NULL` 可列出它们。分支有索引时，`words` 由索引回答；`contains` 始终读取文件。读取前不会询问：只读取到达该调用的行所对应的文件（`WHERE ext = 'md' AND contains('x')` 只读取 `.md` 文件），底部显示查询正在运行，按 **Esc** 可终止。在压缩包内，它们读取其中的条目。在另一台机器上，文件在读取时通过 SSH 下载，这时查询会先询问：`The query reads the contents of files through SSH: up to 1,234 files (2.3 GiB) may be downloaded. Run it?`。这个数字是整个列表，也就是可能的最大值：查询在运行前并不知道会读取哪些文件，所以请缩小范围（`WHERE ext = 'log' AND contains('x')`）以减少下载。`words` 的索引只针对本机磁盘。在云挂载上它们会被拒绝，与条件中一样。

查询中两次用到 `files` 时，用隐藏列 `file_id` 指明是哪一个：`contains(a.file_id, 'x')`。

#### 行数与哈希：lines() 和 sha256()

另有两个函数会读取文件，括号内不带任何内容：

```sql
SELECT ext, count(*) AS files, sum(lines()) AS lines FROM files GROUP BY ext ORDER BY lines DESC
SELECT path FROM files WHERE sha256() = 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855'
SELECT sha256() AS hash, count(*) AS copies, group_concat(name, ' | ') AS names FROM files GROUP BY hash HAVING copies > 1
```

第一条统计每种扩展名的代码行数；第二条找出具有某个已公布哈希的文件；第三条找出列表中内容相同的文件。

| | |
|---|---|
| `lines()` | 文本文件的行数：每个行尾算一行，最后一行没有行尾时再加一行。空文件为 0。被 `contains()` 排除的文件为 `NULL`：二进制文件、符号链接、超过 256 MiB 的文件或无法读取的文件。`sum(lines())` 对其余文件求和 |
| `sha256()` | 文件的 SHA-256，即 `sha256sum` 输出的 64 位小写十六进制数字。适用于任何文件，无论是否为文本，无论大小。符号链接和无法读取的文件为 `NULL` |

每次调用都会从头到尾读取其文件，因此请在它之前缩小查询范围：使用 `WHERE size > 1000000 AND sha256() = '...'` 时，只读取超过该大小的文件。无论查询中调用出现多少次，一个文件只读取一次。与 `contains()` 一样，读取前不询问，**Esc** 停止查询，在压缩包内读取其条目，在另一台机器上查询会在下载前询问，在云挂载上则被拒绝。查询中两次使用 `files` 时：`lines(a.file_id)`。

校验和文件对 `file()` 来说是一张表格，包含 `hash`、`name` 和 `algo` 三列，因此用一条查询就能对照它校验整个文件夹：

```sql
SELECT s.name, CASE WHEN f.name IS NULL THEN 'missing' WHEN sha256(f.file_id) = s.hash THEN 'equal' ELSE 'different' END AS state
FROM file('SHA256SUMS') s LEFT JOIN files f ON f.name = s.name
```

`sha256()` 是查询能计算的唯一一种哈希，所以这适用于 SHA-256 的校验和文件。要用任意一种哈希校验单个文件，请用 `H`。

在结果表格中，`\` 筛选行，**Ctrl+B** 通过 [Batch](execute.md) 把它们写入文件，与任何表格一样。下方的提示说明从多少个文件得到多少行，以及用了多长时间。

**s** 按光标所在的列对行排序，在同一列上再按一次 **s** 则反向排序；查询不会重新运行。顺序与 `ORDER BY` 相同：空单元格（`NULL`）在前，然后是按数值排列的数字，然后是文本，不区分大小写。用 `human()` 生成的列是文本，按文本排序：要按大小排序，请同时把字节数放在一列中（`sum(size) AS bytes`）并按该列排序。排序会清除行的标记。

**Ctrl+T** 在目录树中标记各行对应的文件，之后就可以像其他已标记文件一样复制、移动或删除它们。为此，查询必须说明每一行是哪个文件：给出 `path` 列，或者同时给出 `dir` 和 `name`：

```sql
SELECT path, size FROM files WHERE size > 100000000 ORDER BY size DESC
```

如果有已标记的行（`m`），只标记这些行的文件；如果启用了筛选，只标记筛选保留的行的文件。出现在多行中的文件只标记一次。提示会说明标记了多少个、有多少个原本已标记，以及有多少个已不在目录树中（查询运行后被删除或重命名）。分组的结果（`GROUP BY ext`）各行没有对应的文件，此时 Ctrl+T 会说明缺少什么。

#### 来自文件的表：file()

查询中的 `file('路径')` 是保存在文件里的一张表，用来与列表连接：记录每个项目负责人的电子表格、应当存在的名称清单、其他程序的导出文件。

```sql
SELECT f.path, o.owner FROM files f JOIN file('owners.csv') o ON o.name = f.name
SELECT o.name FROM file('~/expected.csv') o LEFT JOIN files f ON f.name = o.name WHERE f.name IS NULL
SELECT name FROM files WHERE name NOT IN (SELECT name FROM file('book.xlsx', 2))
```

第一条为每个文件加上 CSV 给出的负责人；第二条列出 CSV 期望而列表中没有的名称；第三条列出电子表格第二个工作表没有列出的文件。

| | |
|---|---|
| 格式 | 查看器能以[表格](tables.md)显示的格式：`csv`, `tsv`, `jsonl`, `xlsx`, `ods`, `xls`, `xlsb`, `dbf`, `sqlite`, `parquet`。还有校验和文件，无论叫什么名字（`SHA256SUMS`、`name.sha256`，`sha256sum` 或 BSD 格式的行）：`hash` 为小写，`name` 按文件中的写法，`algo`；全部为文本，最多读取 4 MiB、100,000 行 |
| 路径 | 写在查询中的带引号文本；相对于列表起点所在的文件夹，或完整路径（`/data/x.csv`、`~/x.csv`）。始终是本机磁盘上的文件 |
| 工作表 | 按编号，从 1 开始：`file('book.xlsx', 2)`。不写则为第一个 |
| 数据库中的表 | 按名称：`file('data.sqlite', 'people')`。不写则为第一个 |
| 列 | 文件给出的名称。空名称变为 `col3`（按其位置），重复的名称变为 `name_2`；带空格的名称用双引号：`o."Full name"` |
| 值 | 是数字的单元格就是数字，即使在 CSV 中：`quota > 9` 按数字比较，`007` 是 7 |
| 限制 | 一条查询最多 4 个文件，每个文件的单元格最多 64 MiB。更大的文件会被拒绝而不是截断：与半张表连接会得到错误的结果 |

文件在查询开始前由查看器的读取器完整读取并复制到内存；文件不会被修改，SQLite 也不会打开它。`ATTACH` 仍被拒绝。

查询只读取。SQLite 在内存中工作，使用查询开始时取得的列表副本，它自己不打开任何文件：不会创建、修改或附加任何东西，`PRAGMA` 会被拒绝。一次只能执行一条语句。运行期间，页脚显示查询和已用秒数，**Esc** 可停止它。超过 256 MiB 的结果会在该处截断，提示中会说明；排序或连接需要超过 1 GiB 内存的查询会被拒绝。

### 现成的查询

对于多数人都会问的问题，不必自己写 SQL：按 **Alt+V**，再按 **Q**，会按各自回答的问题列出现成的查询。**Enter** 或旁边的按键在列表上运行该查询。**E** 则把它的 SQL 放进 seeK 的输入框，以便在运行前修改：把 `LIMIT 20` 改成 `LIMIT 50`，或把 `365` 天改成 `90`。

| | 查询 | 显示内容 |
|---|---|---|
| 1 | Space by top folder, with all that is under it | 列表中每个第一层文件夹：总大小和文件数，包含子文件夹；`.` 表示起点文件夹自身的文件。请在 Branch 或 Showall 中使用：在单个文件夹中只有 `.` |
| 2 | Space by extension | 每个扩展名：总大小、文件数、平均大小 |
| 3 | The 20 largest files | 路径、大小和日期 |
| 4 | The folders with the most bytes in them | 自身文件（不含子文件夹）合计最大的 20 个文件夹 |
| 5 | Large files not changed for over a year | 超过 100 MiB 且超过 365 天未改动 |
| 6 | How much is kept from each year | 按最后修改年份统计的文件数和总大小 |
| 7 | Files by range of size | 小于 1 KiB、小于 1 MiB、小于 1 GiB、1 GiB 及以上 |
| 8 | What the duplicates waste | 每组重复文件：副本数、单个大小，以及多余副本占用的空间。请先运行 [Alt+D](duplicates.md)：否则没有分组，查询不会返回任何行 |
| 9 | The same name in more than one folder | 重复出现的文件名，以及出现在多少处 |
| 0 | Empty files, by folder | 每个文件夹中大小为 0 的文件数 |
| A | What changed in the last 30 days, day by day | 每天的文件数和总大小 |
| B | Names that differ only in upper and lower case | 在每个文件夹中，那些在不区分 `Readme` 与 `README` 的磁盘（Windows、macOS）上会成为同一个文件的名称：有多少个，各自如何书写。只比较字母 A 到 Z |
| C | Names that Windows does not take | 名称中含有 Windows 禁止的字符（`< > : " \ | ? *` 或控制字符）、以点或空格结尾，或属于 Windows 保留名称（`CON`、`PRN`、`AUX`、`NUL`、`COM1` 至 `COM9`、`LPT1` 至 `LPT9`，带任何扩展名）的文件，以及属于三种情况中的哪一种 |
| D | Paths too long for Windows (260 characters and over) | 260 个字符及以上的路径，最长的在前。计算的是本机上的路径：在另一块磁盘上，路径的开头会不同 |

查询 3、5、C 和 D 给出每个文件的路径，因此在它们的结果中按 **Ctrl+T** 会标记这些文件：例如在复制到另一个系统之前先重命名。只查看列表中的文件，不查看文件夹。

你自己的查询也放在同一个列表里。在查询结果的表格中，**Ctrl+S** 会询问标题并以该标题保存查询；此后 **Alt+V**、**Q** 会把它列在现成查询之后的 `Yours` 之下，使用下一个按键（`F`、`G`……；`E` 用于编辑）。与其他查询一样，**Enter** 运行，**E** 编辑其 SQL。要修改已保存的查询，用 **E** 编辑、运行，再用 **Ctrl+S** 保存一次：提示行会给出它的标题，相同的标题会替换旧查询。在自己的查询上按 **Del**，确认后将其删除。

最多保存 20 个查询，标题最长 60 个字符，保存在 `~/.local/state/xylem/history.toml` 中，与提示行的历史记录放在一起。已保存的查询和其他查询一样只能读取。

### 这个想法从何而来

用 SQL 向磁盘提问是一个老想法。2000 年代初，微软为当时代号 Longhorn 的 Windows 版本规划了 WinFS：一个建立在 NTFS 之上、基于 SQL Server 引擎的关系型存储；它在 2004 年被从该版本中移除，并于 2006 年取消。作者对这个主题的兴趣即源于此。Xylem 只取这个想法中不需要新文件系统的部分：文件留在原处，SQL 条件在已读取的文件中进行筛选。
