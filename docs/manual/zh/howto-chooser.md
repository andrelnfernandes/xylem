# 为编辑器、脚本或对话框挑选文件

`xy --chooser-file FILE` 让其他程序向您索取文件：Xylem 把您选择的路径写入 `FILE`，每行一个，再由该程序读取。按键和选项见[命令行](cli.md#为其他程序选择文件)。

## 在 shell 脚本中

```sh
list=$(mktemp)
if xy --chooser-file "$list"; then
    while IFS= read -r path; do
        printf 'chosen: %s\n' "$path"
    done < "$list"
fi
rm -f -- "$list"
```

选择了内容时 `xy` 以 0 退出，按 Q 离开时以 1 退出，因此放弃选择时 `if` 会跳过循环。含换行符的名称无法用这种方式选择；使用 `--chooser-nul` 时路径以 NUL 结尾，`xargs -0` 可以读取它们，无论名称是什么：

```sh
xy --chooser-file "$list" --chooser-nul && xargs -0 -a "$list" du -h
```

## 在 Neovim 中

下面的代码在浮动窗口中打开 Xylem，定位到正在编辑的文件所在的文件夹，并在 Neovim 中打开您在那里选择的文件。把它放进您的 `init.lua`，把 `<leader>x` 换成您喜欢的按键：

```lua
vim.keymap.set("n", "<leader>x", function()
  local out = vim.fn.tempname()
  local dir = vim.fn.expand("%:p:h")
  if dir == "" then
    dir = vim.fn.getcwd()
  end
  local w = math.floor(vim.o.columns * 0.9)
  local h = math.floor(vim.o.lines * 0.9)
  local win = vim.api.nvim_open_win(vim.api.nvim_create_buf(false, true), true, {
    relative = "editor",
    width = w,
    height = h,
    row = math.floor((vim.o.lines - h) / 2),
    col = math.floor((vim.o.columns - w) / 2),
    border = "rounded",
  })
  vim.fn.termopen({ "xy", "--chooser-file", out, dir }, {
    on_exit = function(_, code)
      vim.api.nvim_win_close(win, true)
      if code == 0 then
        for _, path in ipairs(vim.fn.readfile(out)) do
          vim.cmd.edit(vim.fn.fnameescape(path))
        end
      end
      vim.fn.delete(out)
    end,
  })
  vim.cmd.startinsert()
end)
```

在 Xylem 中，用 `T` 标记文件后按 Enter，或在一个文件上按 Enter。Q 关闭窗口，不打开任何文件。

## 作为图形程序的“打开文件”对话框

在 Linux 上，使用桌面门户（desktop portal）的程序（Firefox、GTK 和 Qt 程序）可以通过 `xdg-desktop-portal-termfilechooser` 在终端中显示 Xylem，代替它们自己的对话框。Xylem 的安装包会安装门户调用的脚本 `xylem-wrapper.sh`；在源码中它是 `packaging/linux/xylem-wrapper.sh`。

1. 安装 `xdg-desktop-portal-termfilechooser`（您的发行版的软件包、AUR 或其源码）。
2. 在 `~/.config/xdg-desktop-portal-termfilechooser/config` 中让它使用 Xylem，并指定要打开的终端：

   ```
   [filechooser]
   cmd=xylem-wrapper.sh
   env=TERMCMD=foot
   ```

3. 在 `~/.config/xdg-desktop-portal/portals.conf` 中把它设为选择文件的门户：

   ```
   [preferred]
   org.freedesktop.impl.portal.FileChooser=termfilechooser
   ```

4. 重启门户：`systemctl --user restart xdg-desktop-portal`。
5. 试一试：`GTK_USE_PORTAL=1 zenity --file-selection`。在 Firefox 中，在 `about:config` 里把 `widget.use-xdg-desktop-portal.file-picker` 设为 1。

只接受一个文件的程序得到光标下的文件（`--chooser-one`），请求文件夹的程序得到目录树中光标下的文件夹（`--chooser-dir`）。

## 结果与预期不符时

- **保存文件会取消对话框。** Xylem 目前还不会询问新文件名，因此脚本放弃“另存为”，程序看到的是对话框被取消。
- **Enter 提示文件位于归档内或另一台主机上。** 发出请求的程序无法打开它们。请先把它们复制到一个文件夹。
- **Enter 提示名称含换行符。** 如果读取列表的程序能够处理，请使用 `--chooser-nul`。门户不能处理。
- **对话框中没有任何反应。** 手动运行脚本以查看它的消息：`xylem-wrapper.sh 1 0 0 "$HOME" /tmp/out 1 foot`。

尚未与门户本身一起试过：脚本是单独测试的，调用方式与门户相同。

另请参阅：[命令行](cli.md)、[退出](quit.md)、[标记](tagging.md)。
