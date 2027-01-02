# 比较

## 致谢

我从 1990 年代起就一直在用各种版本的 XTree，自 2013 年起拥有一份付费的 ZTreeWin 授权。在我看来，ZTreeWin 至今仍是最好的文本模式文件管理器：快速、可预期、完全由键盘操作，并围绕一种其他文件管理器都未能企及的工作方式而构建（载入目录树、在整个分支中标记文件、对已标记的文件执行操作）。Kim Henkel 数十年来一直让 XTree 的工作方式在 Windows 上延续下来，没有这份工作就不会有 Xylem。

Xylem 并不打算取代 ZTreeWin。它的起点是我想在 Linux 上拥有同样的工作方式。它是开源的，首先为 Linux 打造。由于 Rust 让跨平台编译变得容易，Xylem 也能在 Windows 上编译，但这并不是我的目标：在 Windows 上，ZTreeWin 完全值得购买：[ztree.com](https://www.ztree.com/)，以及其用户[论坛](https://groups.io/g/ZTreeWin)。

查看器能读取 Norton Guides，即 DOS 和 Clipper 的帮助文件，这要感谢 Dave Pearson：他在 1990 年代弄清了这种格式，此后一直让这些文件保持可读：[davep.org/norton-guides](https://www.davep.org/norton-guides/)。

## 其他终端文件管理器

终端下有许多优秀的文件管理器，大多数尝试 Xylem 的人已经在用其中一款。下面尽我所能公平地说明它们的区别。内容于 2026 年 11 月对照各项目自己的文档核对；这些程序变化很快，如果这里有内容已经过时，欢迎提交 issue。

| 程序 | 布局 | 特点 |
|---|---|---|
| ranger | 三栏（上级目录、当前目录、预览） | vi 按键、通过脚本预览、用 Python 扩展 |
| lf | 三栏，与 ranger 相同 | 单个小巧的二进制文件、速度快、以 shell 命令作为扩展方式 |
| yazi | 三栏 | 速度（一切皆异步）、图片预览、带包管理器的 Lua 插件、内置 SFTP |
| superfile | 多个并排的面板 | 现代外观、图片预览、主题 |
| nnn | 单个列表 | 小巧快速、跨目录选择、磁盘占用模式、大量插件 |
| Midnight Commander (mc) | 双面板 | 经典之作：自带查看器和编辑器，SFTP 与归档文件作为文件夹打开，Find file 的结果显示在面板中 |
| vifm | 双面板 | vim 的按键与命令、`:find` 的结果作为可操作的列表、树形视图 |
| broot | 一棵适应屏幕大小的树 | 在整棵树中模糊搜索、大小统计、用于操作多个文件夹中文件的暂存区 |
| far2l | 双面板 | Linux 版 Far Manager 及其插件：SFTP、SMB、NFS、WebDAV 和 S3（NetRocks）、十六进制编辑器、Python 脚本 |

**Xylem 的不同之处。** 目录树被读入内存，一个按键即可把整个分支或全部已载入内容中的文件列在一个列表中（Branch、Showall），并可按名称、日期和大小（Filespec）或 SQL 条件（seeK，`K`）筛选，匹配的字节数与已标记的字节数随时统计。在这里标记所需的文件，然后一次性复制、移动、重命名或删除。上面的几款程序也能把多个文件夹中的文件放进一个列表（mc 的 panelize、vifm 的自定义视图、yazi 的搜索结果、broot 的暂存区），或跨文件夹保留选择（nnn、yazi）；而在 Xylem 中，这个列表就是日常的工作方式，而不是一次搜索的结果。除此之外，其他程序都没有在同一个程序中提供：

- 电子表格、CSV、SQLite（支持 `JOIN`）和 Parquet 的表格视图与 SQL 过滤，并可把记录转成脚本、页面或数据库（Batch）。yazi 有一个基于 DuckDB 的插件，可显示 CSV 和 Parquet 文件的预览与摘要，但没有过滤、查询或导出；
- 针对不可信文件的报告：Office 文档中的宏、远程模板和隐藏文本，可执行文件的保护措施与加壳迹象，补丁中需要检查的文件名，且不运行其中任何内容；
- 重复的文件和文件夹，即使在 Google Drive 上也无需下载；
- 逐格阅读的漫画，以及用 Rust 读取的 PDF：在 Linux 上，读取它的进程在读取文件的任何一个字节之前就被内核关起来；
- 内置终端，其目录树会跟随 shell 的 `cd`；
- 来自外部的文件在任何地方都被视为潜在恶意，所读取的一切都有上限（[安全](security.md)）。

**其他程序领先的地方。** 在更多终端中、对更多格式的图片预览（yazi、superfile、ranger）：Xylem 只在 Kitty 和 Ghostty 中用终端的图形绘制 PNG、JPEG、GIF、WebP 和 BMP，在其他终端中用半块字符绘制。插件系统以及已经为其编写的插件（yazi、nnn、ranger、lf、far2l）：Xylem 没有插件，只有 eXecute 和 Batch。从一开始就采用 vi 按键（ranger、lf、yazi、vifm），而 Xylem 有自己的单字母命令。多年来被许多人使用，并有经过测试的 macOS 版本；而 Xylem 是新项目，只在两台 Mac 上试用过（一台 Intel，一台 Apple 芯片）。

## 名称

Xylem 是一个独立项目，从零开始编写。它与 Zedtek, Inc.（ZTreeWin）、XTree 的所有者以及本页提到的其他程序的作者均无隶属、认可或其他关联，也不包含其中任何一方的代码。提及这些名称只是为了说明 Xylem 的灵感来源以及它与这些程序的比较。XTree、ZTree 和 ZTreeWin 是其各自所有者的商标。
