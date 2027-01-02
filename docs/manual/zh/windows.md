# Windows

Xylem 也可以在 Windows（Windows Terminal 或经典控制台）上编译运行。它在 Windows 上通过了自动化测试，但尚未经过大量日常使用检验，因此可能还有一些细节不够完善。主要差异如下：

- **属性**（`A`）编辑 R、H、S 和 A 属性：`RA` 精确设置为这些属性，`+H -A` 单独开启或关闭某些属性。文件列表中会将它们显示为 `r-sa`。
- **隐藏** 文件和目录是指带有 H 属性的条目（以点 `.` 开头的文件名在 Windows 上视为普通名称）。
- **执行 (eXecute)** 和 **编辑 (Edit)** 通过 `cmd` 运行，文件名会用双引号括起。文件名中包含的 `%NAME%` 仍会被 `cmd` 作为环境变量展开。
- 默认编辑器为 `notepad`，`O` 使用 `start` 打开文件，Ctrl+B 默认建议生成 `xy-batch.bat`（以 `@echo off` 开头）。
- 删除只读文件时会直接删除，行为与 Linux 上的 `rm` 一致。
- 复制符号链接需要开启“开发者模式”或具备管理员权限。
- 所有者显示模式（Alt+F），以及 seeK 中的 `owner` 和 `group_name`，给出文件安全描述符中的所有者和主要组，用不带域的账户名表示（`Administrators:None`）。之后被删除的账户显示为其 SID，与资源管理器相同（`S-1-5-21-…-1001`）。
- 配置文件保存在 `%APPDATA%\xylem\config.toml`，历史记录保存在 `%LOCALAPPDATA%\xylem\`。
- 内置终端（Alt+X）运行 `cmd`（`%COMSPEC%`）。进入终端时仍会将 shell 切换到目录树所在的目录，但目录树不会跟随 shell 的 `cd` 移动，也没有 `$XY_TAGGED` 变量。

关于在 PowerShell 中使用 Alt+Q，请参阅 [退出](quit.md)。

## 图片

在 Windows Terminal 1.22 及以上版本中，图片、PDF 页面、漫画和分页的书籍通过 Sixel 用屏幕像素绘制：每张图片 256 色，终端把单元格当作 10×20 像素并拉伸到自己的字体，所以页面可以阅读，但不如 Linux 上的 Kitty 清晰。Noctty 是基于 Ghostty 内核的终端，具备 Kitty 协议和全部颜色；它只有在 OpenGL 4.3 下才绘制图片（大多数虚拟机和远程桌面没有）。经典控制台以及使用较旧 ConPTY 的终端显示半块字符。`xy --graphics` 输出终端的回答。见[图片](viewer.md#图片)。

## 资源管理器的右键菜单

版本 zip 中与 `xy.exe` 放在一起的 `explorer-menu.ps1` 会在资源管理器的右键菜单中添加 **Open with Xylem**。在文件夹、文件夹空白处和驱动器上，它把该文件夹作为目录树的根打开；在文件上，打开其所在文件夹并让光标停在该文件上。它只修改您自己的注册表部分（`HKCU\Software\Classes`），因此不需要管理员权限：

```
powershell -ExecutionPolicy Bypass -File explorer-menu.ps1
```

在 Windows 11 上，该菜单项位于 **显示更多选项** 中。`-Uninstall` 将其移除，`-Path` 指定位于其他位置的 `xy.exe`；不指定时，脚本使用与它放在一起的那个，否则使用 `PATH` 中的那个。移动 `xy.exe` 之后请重新运行它。

## 用 Noctty 显示图片

Windows Terminal 通过 Sixel 绘制图像、漫画和 PDF 页面，每张图片 256 色；经典控制台用半块字符绘制（参见[查看器](viewer.md#图片)）。[Noctty](https://noctty.com) 是一个基于 Ghostty 的 Windows 终端，它像 Linux 和 macOS 上的 Ghostty 一样，用全部像素和全部颜色绘制它们。无需任何设置：Xylem 会询问终端支持什么，信息页（`?`）在 Pictures 一行显示 `the terminal's graphics (Ghostty, compressed)`。

Scoop 无需管理员权限即可安装 Noctty，并把它加入 `PATH`：

```
scoop bucket add noctty https://github.com/amanthanvi/scoop-noctty
scoop install noctty/noctty
```

它的便携版 zip 同样不需要管理员权限；它的安装程序、WinGet 和 Chocolatey 则需要。

Noctty 只有在 OpenGL 4.3 下才绘制图片。通过远程桌面以及在没有 3D 加速的虚拟机中，它会改用 Direct3D，只绘制文字而不绘制图片：这时查看器显示一个空框。在这种情况下，把 **查看器中的图片**（F12 第 2 页的 **S**）设为 `blocks`。
