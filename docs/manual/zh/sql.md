# 查找文件：SQL 与搜索框

[Filespec](filespec.md) 按名称、日期和大小选择文件。Xylem 还能按 SQL 写成的条件查找文件，条件可以涉及它对每个文件所知的信息和文件内容（**W**），也能按文件中的单词查找（**P**）。要按名称片段前往某个文件或文件夹，请参阅[模糊查找](fuzzy.md)；所有查找方式见[查找文件和文件夹](finding.md)。

## SQL 条件 (W)

**W** 接受按照 SQL 查询的 `WHERE` 子句编写的条件，在 filespec 之上进一步筛选文件列表。**Ctrl+W** 仅在已标记文件中筛选。它在当前目录、Branch 以及 Showall 视图中均有效，且仅对已载入的文件生效：Xylem 未显示的文件绝不会成为结果。

```sql
ext = 'jpg' AND size > 10000000
ext IN ('md', 'txt') AND age_days < 7
name LIKE 'report%' AND depth >= 2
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
| `age_days` | 距上次修改经过的天数（`age_days < 7` 表示最近一周） |
| `mode` | 文件权限数值：`mode = 644` |
| `kind` | `file`、`link` 或 `other` |
| `tagged` | 文件是否已被标记：`NOT tagged` |
| `git` | 两个字母的 Git 状态（`' M'`, `'M '`, `'??'`, 干净时为 `'  '`）；在仓库外或未启用 Git 时为 `NULL` |
| `type` | 文件类型描述，如同 Alt+F 所见（`'PNG image, 800 x 600'`, `'Rust source'`, `'empty'`）；仅在条件需要时才读取 |
| `dup` | 重复文件组编号（1, 2...，若运行过 Alt+D）；非重复文件为 `NULL` |

可用运算符与 [表格过滤器](tables.md#sql-筛选) 一致：`=`, `<>`, `<`, `<=`, `>`, `>=`, `LIKE`, `ILIKE`, `REGEXP`, `IN`, `IS NULL`, `AND`, `OR`, `NOT` 以及括号。数字需写完整（如 `10000000`，不支持 `10e6`）。输入不存在的列名会被拒绝并提示可用列；若无任何文件匹配条件，则列表不会发生变动。

文件窗口的标题栏会在 filespec 后显示该条件，底部消息提示匹配的文件数量。按 **Ctrl+T** 可立即全部标记匹配文件，进而执行复制、移动、删除或生成 [Batch](execute.md) 批处理。在 **W** 提示行中留空直接回车可恢复完整列表。首次使用时，按 **↑** 可查看几个可供修改的示例。

### 文件内容搜索：contains()

`contains('text')` 在文件包含该文本时为真（不区分大小写），如同 Ctrl+S 的 [文本搜索](search.md)（文本内的 `*` 代表同行的任意字符）：

```sql
ext IN ('md', 'txt') AND contains('invoice')
contains('TODO') AND NOT contains('DONE')
```

`contains` 在条件运行时始终会直接读取文件，耗时相对较长；索引中只保留完整词语而非片段（索引见下文 `words`）。在开始读取之前，Xylem 会询问确认并显示待读文件数量与总字节数：`No index: read the contents of 1,234 files (2.3 GB)?`（远程主机上会说明需经由 SSH 下载）。仅当结果取决于其内容时才读取文件：例如 `ext = 'md' AND contains('x')` 只会读取 `.md` 文件。底部显示读取进度，按 **Esc** 可随时终止并保留已找到的结果。

某些文件会被跳过，最终提示会统计跳过的文件数：二进制文件（前 8 KiB 内含空字节）、符号链接（不追踪）、超过 256 MiB 的文件以及无法读取的文件。被跳过的文件绝不会出现在结果中，即便是 `NOT contains(...)` 也是如此。

在云挂载上禁止使用 `contains`，因为这需要逐个下载文件。列表保留读取时的结果：后续修改或新增的文件只有在重新运行 **W** 时才会反映。

`contains` 作为独立条件使用，并通过 `AND`, `OR`, `NOT` 结合（如 `contains('a') = 1` 会被拒绝），参数为单引号括起的文本。

### 完整单词与索引：words()

`words('invoice march')` 在文件包含所有指定词语时为真，词语出现的顺序和位置不受限制。词语由连续的字母和数字构成，比较时不区分大小写与重音符号：`words('acao')` 可匹配 `Ação`。与 `contains` 不同，它不匹配词语的局部：`words('invoice')` 不会匹配 `invoices`。单词末尾紧跟 `*` 可匹配以此为前缀的词：`words('invoice*')` 可匹配 `invoice` 与 `invoices`，`words('andre*')` 可匹配 `André` 与 `Andrea`。

```sql
words('invoice 2024') AND ext IN ('txt', 'md', 'csv')
words('fatur* 2024')
```

`words` 可直接由分支的 **索引** 返回结果，无需读取磁盘。在目录树（或文件窗口中光标所在文件夹）按 **Alt+N** 可在确认后对分支内已载入的文件建立索引：它在后台执行一次性读取，按 **Esc** 可中断并保留已完成部分。再次执行时仅读取改动的文件并清除已删除的文件。在已有索引的分支上，Alt+N 提供重新索引或删除索引的选项。

|  | 无索引 | 有索引 |
|---|---|---|
| 响应速度 | 运行 W 时逐个读取文件 | 瞬时完成 |
| 开销 | 每次查询耗费时间 | 建立索引时耗费时间与磁盘空间 |
| 查找内容 | 文本片段 (`contains`) 或单词与前缀 (`words`) | 单词与前缀 (`words`) |
| 后续改动文件 | 始终为当前内容 | 如同无索引，重新读取磁盘 |
| 范围 | 任何已载入位置 | 仅限通过 Alt+N 建立索引的分支 |

在读取前，确认提示会同时说明索引与待读文件情况：`Index: 3,120 files up to date. No index: read the contents of 12 files (1.2 MiB)?`。当所有文件都能由索引直接回答时无需确认，直接提示 `answered by the index`。索引保证结果的准确性：索引建立后发生变更（大小或日期改变）的文件均会立即重新读取。

索引排除的文件：二进制文件、超过 64 MiB 的文件（W 会在要求时读取）、符号链接，以及由 `config.toml` 中 `index_ignore`（或 F12 第 4 页 E 选项）配置的忽略项（默认包含 `.git`, `target`, `node_modules`, `.ssh`, `.gnupg`, `.env`, `*.key`, `*.pem`, `id_rsa`, `id_ed25519`）。移除敏感信息模式会导致私钥等凭据被存入索引。远程主机、归档文件内或云挂载上的文件不建立索引。

索引是文件词语的副本，保存在 Xylem 的缓存目录中（`~/.cache/xylem/index`，仅您本人可读取；Windows 上为 `%LOCALAPPDATA%\xylem\cache\index`），直至通过 Alt+N 删除或手动清理该目录。遇到损坏或版本不兼容的索引，系统会提示并直接读取文件，可通过 Alt+N 重新生成。

### 完整查询：SELECT

在 **W** 中输入的内容若以 `SELECT`（或 `WITH`）开头，它就是一条完整查询而不是条件：列表保持不变，结果在查看器中以[表格](tables.md)形式打开。列表中的文件就是表 `files`，列如上所述。**Ctrl+W** 只把已标记的文件交给查询。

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
| `contains()`、`words()` | 只能单独作为条件；读取前会询问；被排除的文件不算结果 | 是一个值，可用在查询的任何位置：1、0，被排除的文件为 `NULL`；不询问直接读取，另一台机器上除外（见下文） |
| `lines()`、`sha256()` | | 文本文件的行数，以及任何文件的 SHA-256：见下文。每个函数都会完整读取其文件 |
| `type` | 条件需要时才读取 | 相同：只有查询用到该列时才打开文件。不在本机磁盘上时（压缩包内、另一台机器上、云挂载上）不打开任何文件，类型只由文件名判断 |
| `owner`、`group_name` | | 文件所属的用户和组，与 `ls -l` 显示的一致：`GROUP BY owner`、`owner <> 'root'`。只有查询用到时才逐个文件向磁盘查询。不在本机磁盘上时以及在 Windows 上为 `NULL`。组的列名是 `group_name`，因为 `group` 是 SQL 的关键字 |
| `tagged` | `NOT tagged` | 相同；显示为 1 或 0 |
| `top` | | 顶层文件夹：列表起点（当前文件夹、Branch 的分支，或 Showall 中目录树的根）正下方、文件所在的那个文件夹的名称，不论文件在其下多深；起点文件夹自身的文件为 `.`。`GROUP BY top` 把每个第一层文件夹连同其所有子文件夹一起合计 |

[`contains('text')`](#文件内容搜索contains) 和 [`words('a b')`](#完整单词与索引words) 像在条件中一样查看文件内容，并且可以用在查询的任何位置：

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

对于多数人都会问的问题，不必自己写 SQL：按 **Alt+V**，再按 **Q**，会按各自回答的问题列出现成的查询。**Enter** 或旁边的按键在列表上运行该查询。**E** 则把它的 SQL 放进 W 的输入栏，以便在运行前修改：把 `LIMIT 20` 改成 `LIMIT 50`，或把 `365` 天改成 `90`。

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

## 搜索框 (P)

**P** 在屏幕上方打开一个搜索框，**Ctrl+P** 在已标记的文件上打开搜索框。它根据文件包含的词语查找文件，无需编写 SQL 条件。

如果在其中输入条件（例如 `ext = 'exe'`），会在文件内容中查找这些词语；搜索框会提示这一点，并指向用于输入条件的 **W**。

键入单词时，符合条件的文件随按键实时呈现：
- 单词按整词匹配，键入的最后一个词采用前缀匹配（如 `fatura mar` 检索 `fatura mar*`）。
- 分支已有索引（**Alt+N**）时，索引文件结果瞬时呈现。
- 若存在未索引文件，状态栏会显示未索引文件数量与字节大小，只有在明确确认后才会读取（按 **Alt+R**，或无索引结果时按 **Enter**）。
- 每行结果显示标记状态 (`*`)、文件名、所在目录、修改日期，以及匹配的首行文本片段（约 80 字符，过滤所有控制字符与双向文本控制符）。
- 搜索框内的快捷键：
  - **↑ / ↓**, **PgUp / PgDn**, **Ctrl+Home / Ctrl+End**：在结果列表中上下移动。
  - **Enter**：直接跳转至文件窗口中的所选文件并关闭搜索框。
  - **Ctrl+V**：在查看器中打开文件并定位到匹配片段所在行。
  - **Ctrl+T**：直接在搜索框内切换选中文件的标记状态。
  - **Alt+R**：确认并开始读取未索引文件。
  - **Esc**：终止未索引文件的读取，或关闭搜索框。
