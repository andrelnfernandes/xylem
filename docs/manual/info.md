# Information

- **Info (Alt+I):** type, size, permissions, owner and group, dates
  (modification, access and change), inode, links and device of the file or
  directory; for a link, where it points; for a directory, also what is logged
  in it and in its branch. On Linux, macOS and the BSDs, also the extended
  attributes of the file, when it has any: where a browser or `wget` says a
  download came from (`user.xdg.origin.url`), the quarantine of macOS
  (`com.apple.quarantine`), the label of SELinux, ACLs. They are text written
  by whoever made the file: a value that is not plain text is shown as its
  first bytes in hexadecimal, up to 64 attributes are listed, and those of a
  symbolic link are its own, not those of the file it points to. Not shown on
  another machine nor inside an archive.
  For a text file, also its count, under `TEXT`: the encoding, the lines, the
  words, the characters and the longest line, with its number. A line ends at
  a line feed (the last one counts when it has anything), a word is what
  stands between white space, and a character is a code point, the ends of
  the lines included, as `wc -m` counts. The file is read whole for it, so one
  over 32 MiB says `not counted`, and a file on a mount where each read goes
  through a network (rclone, SMB, SSHFS, WebDAV) is not counted at all.
- **Avail (`A` in the tree):** the mounted file systems with total, used, free
  and % used, like `df`.
- **Statistics (`?`):** what the window has logged, the list, the tagged files
  and the disk (mount point, free and used); below it, the machine (system and
  kernel, CPU, uptime, load, memory and swap, shell, terminal), the network
  (addresses of each interface, gateway and DNS) and Xylem itself (version,
  PID, memory, executable and configuration file). On macOS and FreeBSD the
  machine comes from `sysctl` (no swap on FreeBSD).

## Directory sizes (Alt+K)

Shows to the right of each directory in the tree the **S**ize (total in K),
the **C**ount of files or the **P**ercent; **N**one turns it off. Before
choosing, **A**ll or **T**agged count all files or only the tagged ones, and
**B**ranch or **D**irectory add up the whole branch or just the directory.
Directories not yet logged show `?`. Each window has its own setting.

**Percent** shows how much of the directory above each branch takes, and a
bar: the largest directory among its siblings fills it, and the others are
drawn in proportion, so the one taking the space stands out. Its color says
how much of the directory above it is: up to 10% (green, in most themes), up
to 40% (amber) or more (red). It always adds
up whole branches. The files of the directory above count in its total, so
the shares of its subdirectories may add up to less than 100%. To find what
fills a disk, log the branch with `*` first: a directory not yet logged
counts as empty. With Google Drive or S3 mounted through rclone, this is how to
find what fills them: see [Cloud storage](cloud.md). For a whole disk, the
[Usage view](usage.md) (Alt+U) does more: files and folders together, the
space on the disk, hard links counted once.
