# 远程主机 (SSH)

Xylem 可以通过 SSH 将另一台机器上的文件作为目录树显示出来：既可以单独显示，也可以在 [分屏](split.md) 模式下与本机并排显示。

## 打开远程连接

在 `L`（[Log](treespec.md)）中输入地址，或者在命令行启动 `xy` 时直接指定：

- `user@host:` — 主目录；`user@host:/srv/www` — 指定目录；
- `ssh://[user@]host[:port][/path]` — 指定端口，或省略用户名（使用 `~/.ssh/config` 中的配置）。

Xylem 直接调用系统自带的 `ssh`，因此您在终端中能用的配置在这里同样有效：`~/.ssh/config`（主机别名、端口、ProxyJump）、密钥、ssh-agent 以及 `known_hosts`。无需在远程主机上安装任何额外软件：Xylem 使用所有 SSH 服务器都自带的 SFTP 协议通信（支持 Linux、BSD、macOS、Windows）。

若想下次不必再输入地址就能回来，可把该文件夹保存为 [书签](bookmarks.md)（Ctrl+F11）并为它命名。

## 密码与验证提示

当 ssh 需要询问信息时，提示会显示在底部状态栏中：

- **密码** 或密钥的 **通行短语 (passphrase)**：输入时不回显；按 Enter 发送，按 Esc 放弃连接。Xylem 只负责将其传递给 ssh，不会保存任何密码。
- **未知主机 (unknown host)**：显示主机名及其密钥指纹，供您在输入 `yes` 前核对（确认后 ssh 会像往常一样将其记录到 `known_hosts` 中）。

连接过程中按 `Esc` 可取消。如果配置了密钥和 ssh-agent，则无需任何手动输入。

![ssh 在 Xylem 底栏询问 deploy@webserver 的密码](../../screenshots/remote-password.png)

## 支持的功能

目录树、文件窗口、[Filespec](filespec.md)、Branch、Showall、标记、[查看器](viewer.md)、[Ctrl+S 与 Ctrl+V](search.md)、自动预览 (Autoview)、Info（Alt+I）、各种显示模式（所有者模式显示 SFTP 返回的用户 ID 和组 ID）、[比较](compare.md) 以及打开（`O` 会下载副本并在本机打开；对该副本的修改只留在本机）。

**复制 (Copy)** 可将远程文件下载到本机，并保留其权限和修改日期（精确到秒，与 SFTP 一致），但本机的其他人不能写入：组和其他用户失去写权限。Windows 服务器的权限模式是它自己编出来的（`-rw----rwx`），所以来自它的文件以 `644` 保存；在分屏状态下，会默认建议将本机窗口作为目标目录。Alt+C（保留路径）同样可用，路径从远程窗口的根目录算起。

![分屏：左侧远程主机上已标记三个备份文件，即将复制到右侧本机的文件夹中](../../screenshots/remote.png)

**重命名**（单个文件、目录，或用掩码重命名已标记的文件）和 **新建目录** 在远程主机上的用法与本机相同。重命名绝不会不经询问就覆盖文件；回答"是"之后，如果服务器支持（OpenSSH 支持），会一步完成替换，否则 Xylem 会提示并保留两个文件。

**复制到远程主机** 也已支持：在本机窗口中操作；分屏时，远程窗口会作为建议的目标；也可以输入远程窗口中的路径，或其地址（`用户@主机:/srv/www`，须位于打开该窗口时所在的文件夹内）。每个文件先写入目标旁边的临时文件，核对大小，设置权限（去掉 setuid 和 setgid）和日期，然后才放到目标位置；按 Esc 会删除临时文件。在远程主机内部复制也是同样的方式。符号链接不会在远程重建，并会给出提示。

**移动** 在各个方向上都可用：从本机移到远程主机再移回（只有在副本已放到位并核对无误后才会删除原文件），以及在远程主机内部移动（即在远程重命名）。**删除**、**Prune** 以及 Usage 中的相同操作也都可用。远程主机上 **没有回收站**：确认提示会说明这一点，Oops 也无可恢复。任何删除都不会穿过符号链接：链接只删除其本身。Prune 会跳过分支内挂载的其他磁盘，这依靠 OpenSSH 的 `statvfs` 扩展来区分；服务器不支持该扩展时，Prune 会被拒绝。

**权限属性** 使用八进制权限（`644`）或 `chmod` 的写法（`u+x`），与 Unix 主机相同，即使从 Windows 操作也是如此。那台主机的 umask 无从得知，因此在那里修改必须写明对象（`a+x`，不能写 `+x`）；**修改日期** 精确到秒。两者都不会穿过符号链接。[重复文件](duplicates.md) 在远程同样可用。

**编辑**（`E`）同样可用：参见 [在远程主机上编辑文件](#在远程主机上编辑文件)。**执行 (eXecute)** 也可用：参见 [在远程主机上运行命令](#在远程主机上运行命令)。按 F3 重新读取目录；远程目录不会自动刷新。

在远程窗口中按 **F8** 会打开一个本机窗口（位于启动 Xylem 时的文件夹），方便将远程与本地并排操作。

## 在远程主机上编辑文件

在远程窗口中对文件按 `E`，会在您的编辑器中打开它；编辑器关闭后，服务器上的文件会被改写为您保存的内容。[分步指南](howto-ssh-edit.md) 以服务器的配置文件为例演示了这一过程。

### 具体过程

1. Xylem 下载该文件。底栏显示 `Downloading <name> from <dest>...`（`<dest>` 为 `user@host`，容器则为 `docker:container`）。按 **Esc** 可停止下载，且不会留下任何东西：`Download of <name> cancelled`。
2. 文件从本机上的一个副本在您的编辑器中打开，与在本机按 `E` 完全相同：[相同的编辑器、框架和主题](execute.md)。二进制文件需要十六进制编辑器，与本机相同。
3. 在编辑器中编辑并保存，然后退出编辑器。（框架内编辑器 `editor_in_frame` 的用法相同。如果在框架内编辑器打开期间另一个文件下载完毕，它会等待该编辑器关闭。）
4. Xylem 重新读取副本。如果副本有改动，底栏显示 `Sending <name> to <dest>...`，并改写服务器上的文件。
5. Xylem 从服务器读回该文件，核对其内容与发送的字节完全一致。只有这时底栏才显示 `Saved <name> on <dest>`，副本被删除，窗口显示新的大小和日期。如果查看器（`V`）正显示该文件，它会显示新的文本。

编辑器必须 **等待** 您关闭文件后才返回。终端编辑器（`vim`、`nano`、`nvim`、`micro`）都是如此。图形编辑器除非另行指定，否则会立即返回：`code --wait`、`subl -w`、`gedit -s`。可在 **F12** 第 1 页（或 `$VISUAL`）中设置。如果编辑器没有等待，Xylem 会发现副本未改动，并显示 `No changes; nothing sent (if the editor did not wait, set it to wait, e.g. code --wait)`。不会丢失任何内容：副本已被删除，只需将编辑器设为等待后再按一次 `E`。

### 改写的是文件本身

Xylem 以写入方式打开服务器上现有的文件，清空它，再写入新内容。它从不先写临时文件再重命名覆盖原文件（那是复制的做法）。因此文件保留了使它成为该文件的一切：所有者、组、权限、SELinux 标签以及硬链接。正因如此，`/etc/nginx/nginx.conf` 这种只有 root 能读取的文件，编辑后仍然只对原来那些用户可读。

代价是：写入不是原子操作。有一瞬间文件是空的或只写了一半，恰好在此时读取它的程序会看到这种状态。所以发送 **不能用 Esc 停止**（停止会让文件被截断），而且发送期间会拒绝退出 Xylem：`Sending <name> to <dest>; quit when it is saved`。不超过 1 MiB 的文件远不到一秒就能写完。一个结束不了的发送（服务器不再响应）不应让 Xylem 无法退出，因此在同一次发送期间再次退出时会询问：`The send of <name> to <dest> has not finished; quitting now may leave it cut on the server. Quit anyway?` 选 **Yes** 退出（Alt+Q 则退出到其目录），服务器上的文件可能被截断；选 **No** 则留下。

### 1 MiB 限制

服务器上的文件和编辑后的副本都限制在 **1 MiB**（1,048,576 字节）以内。这项功能面向配置文件、脚本和笔记，同时也限定了文件处于改写状态的时间。该限制是固定的：没有相应选项。

- 服务器上更大的文件不会被下载：
  `Too large to edit on the remote machine (over 1 MiB): Copy it here, edit, Copy it back`。
- 在编辑器中超过 1 MiB 的副本不会被发送：
  `The copy is over 1 MiB; not sent. It stays at <copy>`。

### 符号链接和其他文件

符号链接会被跟随：编辑的是它指向的文件，底栏会说明是哪个文件：`Editing <path> on <dest>`。同一文件的其他名称（例如 `sites-enabled` 中指向 `sites-available` 中文件的链接）最终落到同一处。链接本身不会被改动。

指向不存在目标的链接、目录以及任何非普通文件（设备、套接字）都会被拒绝：`Cannot edit on <dest>: <reason>`，原因可能是 `not a regular file`。

### 不发送的情况

以下情况下 Xylem 不发送任何内容，并说明原因：

- **副本未改动**，或您没有保存：如上所述的 `No changes; nothing sent ...`。
- 编辑期间 **副本被删除**：`The copy was deleted; nothing sent to <dest>`。
- **副本超过 1 MiB**，如上所述。
- **编辑器以错误状态退出**，例如 Vim 的 `:cq`（表示"不保存"），无论是否在框架内：`The editor exited with <status>; nothing sent. Your copy stays at <copy>`。
- **副本为空。** 空文件可能正是您想要的，也可能是失误，因此 Xylem 会询问：`The copy of <name> is empty. Empty it on <dest>?` 回答否（或按 Esc）会显示 `Nothing sent to <dest>. Your copy stays at <copy>`。

### 编辑期间服务器上的文件被改动

写入之前，Xylem 会比较服务器上现有的内容与下载时的内容（按字节比较，而不是按日期，因为服务器可能不更新日期）。如果两者不同，说明期间有人或程序改动了文件，写入会让这次改动丢失。此时会询问 `<name> changed on <dest> while you edited it. Overwrite it?`，有两个选项：

| 选项 | 作用 |
|---|---|
| Overwrite | 用您的副本覆盖服务器上的现有内容 |
| Do not send | 不发送任何内容：`Not sent. Your copy stays at <copy>` |

Esc 等同于 Do not send。不提供差异对比。如果您不清楚改动了什么，请选择 Do not send，查看服务器上的文件（用 `V` 打开），再做决定。

### 发送失败时：保留的副本

如果发送没有完成，底栏会显示 `Not saved on <dest>: <reason>. Your copy stays at <copy>`，副本连同您的编辑内容被保留。原因是服务器或连接给出的信息：`Permission denied`、`No such file`、连接中断。也可能是 `the server has other bytes than those sent`，即读回的内容不一致；此时服务器上的文件处于未知状态，请先查看它再做其他操作。

对同一文件再次按 `E`，Xylem 会询问 `<name> has a copy not sent to <dest>. Send it, or download again?`：

| 选项 | 作用 |
|---|---|
| Send it | 重新发送副本，不打开编辑器 |
| Download again | 删除副本并重新下载文件 |
| Cancel（或 Esc） | 保持一切不变 |

选择 "Send it" 时，比较的基准是 **第一次** 下载的内容，因此此后服务器上的改动也会被发现：询问变为 `<name> changed on <dest> since you opened it (a send that failed, or someone else). Overwrite it?`，选项相同。副本在编辑器中打开期间，`E` 会显示 `<name> is open in the editor`。另一个下载或发送进行期间，会显示 `Wait for the remote edit in progress`。

保留的副本会在 Xylem 退出时删除，因此退出前会先警告：`1 edited copy was not sent to the remote machine and will be lost. Quit anyway?`（多个时为 `<n> edited copies were ...`）。选 **No** 则留下；从副本路径复制您需要的那个，或用 `E` 发送它，然后再退出。该询问会取代 `Quit?`（Alt+Q 也一样）。正在进行的发送不会被询问：发送结束前 Xylem 不会退出，除非您退出两次（参见上文"改写的是文件本身"）。

### 连接中断

如果编辑器打开期间连接中断（笔记本休眠、VPN 重连），Xylem 会在发送前向同一地址建立新连接：`Connecting to <dest> to send <name>... (Esc cancels)`。如果 ssh 询问密码，提示会照常显示。按 **Esc** 取消连接：底栏显示 `Not saved on <dest>: cancelled. Your copy stays at <copy>`，之后对该文件按 `E` 会提供发送选项。

### 权限

写入由您连接时所用的登录用户完成，与使用 `ssh` 时相同。Xylem 从不使用 `sudo`，也从不询问它。以 **root** 登录时一切正常。使用其他登录用户时，您无权写入的文件照样会被下载和编辑，拒绝会在发送时出现，副本被保留：`Not saved on <dest>: Permission denied. Your copy stays at <copy>`。要编辑系统文件，请以有权写入它们的用户连接（`root@host:/etc`）。

### 副本与机密信息

副本存放在本次运行的 Xylem 的私有文件夹中（其运行目录下的 `edit-<n>`，权限 `0700`），副本文件的权限为 `0600`，因此本机的其他用户无法读取它，即使服务器上的文件是 `.env` 或密钥。发送核对通过后，或没有需要发送的内容时，副本会立即删除；任何保留的副本都会在 Xylem 退出时删除。副本的文件名就是该文件的真实名称，因此编辑器能选对语法高亮；副本存放在本机的什么位置从不由服务器决定。

### 打开（`O`）不是编辑

在远程主机上按 `O` 会用系统为该文件类型指定的程序打开一个 **副本**。无论如何保存，都不会传回服务器：消息会说明这一点，`Opened a copy; changes stay here (use E to edit on <dest>)`（多个文件时为 `Opened <n> copies; ...`）。要修改服务器上的文件，请使用 `E`。

### 容器

在 `docker://` 窗口中按 `E` 的用法相同，通过容器的 `sftp-server` 完成。属于本机挂载文件夹（`-v`）中的文件会在该处被改写，它是本机的文件。

### 消息一览

| 消息 | 含义 |
|---|---|
| `Downloading <name> from <dest>...` | 正在下载文件；Esc 可停止 |
| `Download of <name> cancelled` | 您按了 Esc；没有保留任何内容 |
| `Wait for the remote edit in progress` | 一次只能进行一个下载或发送 |
| `<name> is open in the editor` | 对正在编辑的文件再次按 `E` |
| `Editing <path> on <dest>` | 该文件是链接：这是真实路径 |
| `Cannot edit on <dest>: <reason>` | 无法下载该文件或无法创建副本 |
| `Too large to edit on the remote machine (over 1 MiB): ...` | 服务器上的文件超过 1 MiB |
| `No changes; nothing sent (...)` | 副本与下载时相同 |
| `The copy was deleted; nothing sent to <dest>` | 副本已不存在 |
| `The copy is over 1 MiB; not sent. It stays at <copy>` | 编辑后体积过大 |
| `The editor exited with <status>; nothing sent. Your copy stays at <copy>` | 编辑器以错误状态退出 |
| `The copy of <name> is empty. Empty it on <dest>?` | 询问空副本如何处理 |
| `Nothing sent to <dest>. Your copy stays at <copy>` | 您拒绝了清空 |
| `Connecting to <dest> to send <name>... (Esc cancels)` | 连接已中断，正在重新连接 |
| `Sending <name> to <dest>...` | 正在改写文件；不能按 Esc |
| `Sending <name> to <dest>; quit when it is saved` | 发送期间 Xylem 不会退出 |
| `The send of <name> to <dest> has not finished; quitting now may leave it cut on the server. Quit anyway?` | 同一次发送期间再次退出 |
| `Saved <name> on <dest>` | 已改写并读回：内容就是您保存的 |
| `Not saved on <dest>: <reason>. Your copy stays at <copy>` | 发送失败；副本被保留 |
| `<name> changed on <dest> while you edited it. Overwrite it?` | 服务器上的文件已不是下载时的那份 |
| `<name> changed on <dest> since you opened it (...). Overwrite it?` | 同上，发生在重新发送时 |
| `Not sent. Your copy stays at <copy>` | 您选择了 Do not send |
| `<name> has a copy not sent to <dest>. Send it, or download again?` | 对有保留副本的文件按 `E` |
| `Opened a copy; changes stay here (use E to edit on <dest>)` | 在远程主机上按 `O` |

## 在远程主机上运行命令

在远程窗口中按 **X** 会像在本机一样要求输入一行命令，并 **在远程主机上** 运行：位于窗口所在的文件夹，以您登录的用户身份（如果以 root 登录，则为 root）。例如：

```
nginx -t && systemctl reload nginx
sshd -t
systemctl restart %f        (with the cursor on a .service file)
chmod 640 %t
```

`%f`、`%t` 和 `%d` 会替换为远程主机上的路径，各自加单引号；`%%` 替换为 `%`。该行由 `sh` 运行，而不是登录 shell。包含 NUL 字节的名称会使命令被拒绝："A name with a NUL byte cannot go into a command"。如果窗口所在的文件夹已不存在，则不会运行任何命令，退出状态为 1。

结束时 Xylem 会显示 "Press Enter to return to Xylem"，与本地 `X` 相同。以 `@` 开头的行不会记入历史，历史记录的用法与之前相同。通过 ssh 返回退出状态 255 时会显示 "Command finished with exit status: 255 (also ssh's own code: the connection may have failed)"。命令结束后，该主机上的窗口会重新读取各自的文件夹。

很长的命令行（例如 `%t` 包含数百个已标记文件）可能被系统以 "Argument list too long" 拒绝；请少标记一些文件，或在服务器上使用通配模式。

在 Linux 和 macOS 上，命令会复用已建立的连接，因此无需再次输入密码；在 Windows 上，ssh 会在终端内提示输入密码。在 `docker://` 窗口中，该行在容器内以 `exec` 用户（地址中指定的用户，如有）身份运行。

Windows 服务器会被拒绝："eXecute needs a Unix shell on the remote machine"。批处理 (Batch)、Alt+O 和压缩包暂不支持："Not yet on a remote machine: archives and Batch come later"。

## 远程主机上的终端

在远程窗口中按 **Alt+X** 会在该远程主机上打开一个 shell（`ssh -t`），初始位于当前窗口所在的远程目录；在本地窗口中按 Alt+X 则像以前一样打开本地 shell（切换窗口时，两个 shell 都会在后台保持运行）。在 Linux 和 macOS 上，远程 shell 会复用已建立的 SSH 连接，因此无需再次输入密码；在 Windows 上，ssh 会在终端内提示输入密码。

![远程主机的 shell 位于其目录树下方，执行 cd logs 后，目录树也跟随定位到 logs](../../screenshots/remote-terminal.png)

当远程 shell 通过 OSC 7 序列上报其当前目录时，目录树会自动跟随远程 shell 的 `cd` 移动。许多系统默认已配置好此功能；对于 bash，可在 **远程主机上** 的 `~/.bashrc` 中添加以下内容：

```bash
PROMPT_COMMAND='printf "\033]7;file://%s%s\007" "$HOSTNAME" "$PWD"'
```

Xylem 绝不会向远程 shell 自动输入命令（因为它无法判断远程终端里是否正在运行其他程序），而且 Alt+O 和 `$XY_TAGGED` 仅适用于本地终端。当远程终端打开时退出 Xylem 会先询问确认。

## 登录时自动启动的 tmux 或 screen

有些用户会在远程主机的 `~/.bashrc` 中配置 SSH 登录时自动启动 tmux（或 screen），这样即使连接中断（如 Wi-Fi 不稳定、VPN 重连）也不会终止正在运行的程序，重新登录即可恢复同一会话。例如：

```bash
if [ -n "$SSH_CONNECTION" ] && [ -z "$TMUX" ]; then
    tmux attach-session -t remote 2>/dev/null || tmux new-session -s remote
fi
```

如果这样配置，Xylem 的远程终端也会在 tmux 内部打开。除了 **目录树无法跟随 shell 的 `cd`** 之外，其余功能均正常：因为 tmux 位于 shell 和 Xylem 之间，它会拦截 OSC 7 序列而不向外传递。

Xylem 启动远程 shell 时也会像本地终端一样设置 `XY_TERMINAL=1`，以便登录脚本区分这两种情况。在判断条件中加入对该变量的检查，即可在普通 `ssh` 登录时继续使用 tmux，而在 Xylem 连接时不启动 tmux：

```bash
if [ -n "$SSH_CONNECTION" ] && [ -z "$TMUX" ] && [ -z "$XY_TERMINAL" ]; then
    tmux attach-session -t remote 2>/dev/null || tmux new-session -s remote
fi
```

在 Xylem 内部，shell 不需要靠 tmux 来保活：只要 Xylem 打开着，它就会一直运行；而如果网络连接断开，远程窗口本身也会随之断开。

## 容器（Docker、Podman）

本机上的容器也可以用同样的方式打开，容器内无需 `sshd`：

- `docker://容器` —— 容器的工作目录；`docker://容器/app` —— 该目录；`docker://用户@容器/app` —— 以该用户身份（`docker exec -u`）。

Xylem 运行 `docker exec`，并在容器内启动容器自带的 `sftp-server`，也就是 SSH 服务器所用的同一个程序。大多数镜像没有它：请在容器内安装（Alpine 上 `apk add openssh-sftp-server`，Debian 和 Ubuntu 上 `apt install openssh-sftp-server`，Fedora 上 `dnf install openssh-server`），否则 Xylem 会提示缺少该程序。镜像需要有 `sh`，因此 distroless 镜像不受支持。

上述所有功能在容器中的用法与远程主机相同，**Alt+X** 会在容器内、窗口所在的文件夹中打开 shell。使用 **Podman** 时，请以 `XY_DOCKER=podman` 启动 Xylem。`DOCKER_HOST` 和 docker 上下文照常生效。

Xylem 只会运行 `docker exec`：不会启动、修改或下载任何容器。写入的内容进入容器，但从本机挂载的文件夹（`-v`）除外：那些是本机的文件。

关于 Google Drive、S3 等云端存储，请参阅 [云存储](cloud.md)。
