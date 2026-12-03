# 在服务器上编辑配置文件

本指南演示如何在本机用您自己的编辑器编辑 `root@webserver` 上的 `/etc/nginx/nginx.conf`，并在服务器上检查结果。

## 操作步骤

1. 按 `L`，输入 `root@webserver:/etc/nginx` 并按 Enter。窗口随后显示服务器上的该目录。（如果 ssh 询问密码，提示会显示在底部状态栏中。）
2. 将光标移至 `nginx.conf`，按 `E`。底部状态栏显示 `Downloading nginx.conf from root@webserver...`。
3. 您的编辑器打开该文件的一个副本。编辑并保存，然后退出编辑器。
4. 查看底部状态栏：`Saved nginx.conf on root@webserver`。服务器上的文件已被改写并读回核对，内容与您保存的完全一致。
5. 在服务器上测试新配置：按 `X`，输入 `nginx -t && systemctl reload nginx`。该行在服务器上、窗口所在的文件夹中运行，只有测试通过才会重新加载。（若要运行多行命令，可改按 Alt+X 在该机器上打开 shell；再按 Alt+X 返回。）

Xylem 从不重新加载或重启任何服务：它只负责写入文件。

## 开始之前

- 编辑器必须 **等待** 您关闭文件后才返回。终端编辑器都是如此。对于图形编辑器，请在 **F12** 第 1 页中设置 `code --wait`、`subl -w` 或 `gedit -s`。如果编辑器没有等待，底部状态栏会显示 `No changes; nothing sent (if the editor did not wait, set it to wait, e.g. code --wait)`。
- 地址中的登录用户就是执行写入的用户。请使用 `root@`（或有权写入该文件的用户）：Xylem 从不使用 `sudo`。
- 文件大小上限为 1 MiB。

## 异常排查

- **`Not saved on root@webserver: ... Your copy stays at <copy>`。** 写入失败（权限不足、磁盘已满、连接中断），服务器上的文件未被修改；如果消息说读回的内容不一致，则文件可能不完整：请检查它。您的编辑内容保存在副本中。排除原因后，对同一文件按 `E`：Xylem 会询问 `Send it, or download again?`，选择 **Send it**。副本会在 Xylem 退出时删除，因此退出前会先询问（`1 edited copy was not sent ... Quit anyway?`）：回答 No，在退出前把文件复制到别处，或将其发送出去。
- **`nginx.conf changed on root@webserver while you edited it. Overwrite it?`** 期间有人（或某个程序）修改了该文件。**Do not send** 保留您的副本，不动服务器上的文件；用 `V` 查看服务器上的文件并手动合并。**Overwrite** 则用您的副本替换它。
- **`Too large to edit ...`。** 文件超过 1 MiB。请将其复制到本机，编辑后再复制回去。
- **`The editor exited with ...; nothing sent`。** 编辑器以错误状态退出（Vim 的 `:cq`），无论是否在框架内，Xylem 都将其视为"不保存"。
- **`Sending ...; quit when it is saved`。** 退出会等待发送完成。如果服务器不再响应，请再次退出：Xylem 会询问 `The send of ... has not finished; quitting now may leave it cut on the server. Quit anyway?`，选 Yes 即退出，服务器上的文件可能被截断：请检查它。
- **文件是一个链接**（`sites-enabled/x` 指向 `sites-available/x`）。编辑的是链接目标，底部状态栏显示 `Editing <path> on root@webserver`。
- **编辑期间连接中断。** Xylem 会在发送前重新连接（按 Esc 取消，副本保留）。

另请参阅：[远程主机](remote.md#在远程主机上编辑文件)、[编辑](execute.md)、[在服务器上运行命令](remote.md#在远程主机上运行命令)、[通过 SSH 复制文件](howto-ssh-copy.md)。
