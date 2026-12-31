#!/bin/sh
# Regenerates the README screenshots (Linux): runs Xylem in an emulated
# 120x34 terminal (pyte) on a sample tree and saves each screen as a PNG,
# with Windows Terminal's "Campbell" colors, JetBrains Mono and the Nerd
# Fonts icons on.
#
# The sample tree is mounted at /home, so that paths read
# /home/user/projects, only inside a private namespace (unshare): nothing
# is created outside your home directory. The remote shots reach
# deploy@webserver (/home/deploy in the sample) through fake_ssh.py, which
# stands in for ssh: no SSH server is needed.
#
# Needs: unshare (util-linux), git, the font JetBrainsMono Nerd Font Mono
# (https://www.nerdfonts.com/font-downloads; found with fc-match, or given
# as SHOT_FONT and SHOT_FONT_BOLD, the paths of its Regular and Bold) and a
# Python with pyte and Pillow, e.g.
#   python3 -m venv ~/.cache/xylem-screenshots/venv
#   ~/.cache/xylem-screenshots/venv/bin/pip install pyte pillow
#   PYTHON=~/.cache/xylem-screenshots/venv/bin/python docs/screenshots/tools/run.sh
#
# Usage: run.sh [shot...]   (default: all; e.g. run.sh tree terminal demo-intro)
# The PNGs and the animations (demo-*, howto-*) go to docs/screenshots/.
#
# SHOT_VIDEO=1 run.sh demo-sqlite ... makes the demo-* and video-* scenes
# named as videos (1920x1080, needs ffmpeg) in
# ~/.cache/xylem-screenshots/video/ instead, and nothing in docs/screenshots/
# changes. SHOT_THEME=classic picks their theme (dark by default). The
# video-* scenes are made only this way.
set -e
TOOLS=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$TOOLS/../../.." && pwd)
WORK="${XDG_CACHE_HOME:-$HOME/.cache}/xylem-screenshots"
PYTHON=$(command -v "${PYTHON:-python3}")
mkdir -p "$WORK"
# The font: the icons are in the Nerd Font's own edition only.
font() { fc-match -f '%{file}' "JetBrainsMono Nerd Font Mono:style=$1" 2>/dev/null; }
SHOT_FONT=${SHOT_FONT:-$(font Regular)}
SHOT_FONT_BOLD=${SHOT_FONT_BOLD:-$(font Bold)}
for f in "$SHOT_FONT" "$SHOT_FONT_BOLD"; do
  case $(basename "$f") in *NerdFontMono*) [ -f "$f" ] && continue;; esac
  echo "run.sh: needs JetBrainsMono Nerd Font Mono (https://www.nerdfonts.com/font-downloads), or SHOT_FONT and SHOT_FONT_BOLD" >&2
  exit 1
done
export SHOT_FONT SHOT_FONT_BOLD
(cd "$REPO" && cargo build --release -q)
"$TOOLS/fixture.sh" "$WORK/root" "$REPO/src"
exec unshare -rm sh -c '
set -e
real="$1"; TOOLS="$2"; REPO="$3"; WORK="$4"; PYTHON="$5"; uid="$6"; gid="$7"; shift 7
# Root is needed here only for the mounts: Xylem itself runs as you again
# (a nested namespace), or it would show its ROOT badge.
# Paths under the home directory, seen from inside (where /home is the
# sample tree): the home directory is also mounted at /mnt/real.
inside() { case "$1" in "$real"/*) echo "/mnt/real${1#$real}";; *) echo "$1";; esac; }
mount -t tmpfs none /mnt
mkdir /mnt/real /mnt/tmp
mount --rbind "$real" /mnt/real
# A copy of the sample tree on a local file system: on a network home Xylem
# would ask before comparing or measuring it.
mount -t tmpfs none /home
cp -a "$(inside "$WORK")/root/home/." /home/
T=$(inside "$TOOLS"); X=$(inside "$REPO"); W=$(inside "$WORK"); PY=$(inside "$PYTHON")
export SHOT_FONT=$(inside "$SHOT_FONT") SHOT_FONT_BOLD=$(inside "$SHOT_FONT_BOLD")
# The remote shots reach deploy@webserver through fake_ssh.py, not ssh.
printf "#!/bin/sh\nexec \"%s\" -I \"%s/fake_ssh.py\" \"\$@\"\n" "$PY" "$T" > /mnt/tmp/ssh
chmod +x /mnt/tmp/ssh
D="\033[B"; U="\033[A"
down() { n=$1; s=""; while [ $n -gt 0 ]; do s="$s$D"; n=$((n-1)); done; printf %s "$s"; }
up() { n=$1; s=""; while [ $n -gt 0 ]; do s="$s$U"; n=$((n-1)); done; printf %s "$s"; }
WANT="$*"
wanted() { [ -z "$WANT" ] || case " $WANT " in *" $1 "*) ;; *) return 1;; esac; }
run() { name=$1; cfg=$2; shift 2
  wanted "$name" || return 0
  case $name in demo-*|howto-*) file=$X/docs/screenshots/$name.gif;; *) file=$X/docs/screenshots/$name.png;; esac
  case $name in video-*) [ -n "$SHOT_VIDEO" ] || return 0;; esac
  if [ -n "$SHOT_VIDEO" ]; then
    case $name in demo-*|video-*) ;; *) return 0;; esac
    mkdir -p "$W/video"; file=$W/video/$name.mp4; cfg=${SHOT_THEME:-$cfg}
  fi
  HOME=/home/user SHELL=/bin/bash XDG_CONFIG_HOME=$W/root/config/$cfg \
  XDG_STATE_HOME=/mnt/tmp/state XDG_CACHE_HOME=/mnt/tmp/cache \
  SHOT_DUMP=$SHOT_DUMP XY_SSH=/mnt/tmp/ssh FAKE_SSH_HOME=/home/deploy FAKE_SSH_ASK=$ask SHOT_CWD=/home/user/projects SHOT_KITTY=$kitty SHOT_GRAPHICS=$graphics \
  unshare --map-user="$uid" --map-group="$gid" "$PY" -I "$T/shot.py" "$file" "$X/target/release/xy" "${root:-/home/user/projects}" "$@"
  case $file in "$W"/*) echo "~/.cache/xylem-screenshots${file#$W}";; *) echo "${file#$X/}";; esac; }
# The theme gallery of the website: the same screen in each theme.
run theme-classic classic "*" sleep:1 "$(down 12)"
for theme in dark light mono norton solarized gruvbox nord slate graphite daylight vivid tropical forest ocean; do
  run theme-$theme $theme "*" sleep:1 "$(down 12)"
done
# Every other shot is in the dark theme, so the manual, the README and
# the website look the same, except a few in the newest themes (split in
# ocean, terminal-tagged in forest, remote in tropical, demo-comics in ocean).
run tree dark "*" sleep:1 "$(down 12)"
# The same screen with its five parts framed and numbered, for the manual.
if [ -z "$SHOT_VIDEO" ] && wanted tree; then
  "$PY" -I "$T/annotate.py" "$X/docs/screenshots/tree.png" "$X/docs/screenshots/tree-parts.png"
  echo docs/screenshots/tree-parts.png
fi
run branch-tagged dark "*" sleep:1 "$(down 3)" b "$D" t "$D$D" t t "$D$D"
run git-menu git-dark "*" sleep:1 "$(down 12)" "\r" "$(down 7)" "\007"
run split ocean "*" sleep:1 "$(down 12)" "\033[19~" "$(up 8)"
run terminal dark "*" sleep:1 "$(down 12)" "\033x" sleep:1.5 "cd model && ls\r" sleep:1
run terminal-tagged forest "*" sleep:1 "$(down 3)" b "$D" t "$D$D" t t "\033x" sleep:1.5 "\014" "wc -c " "\033o" sleep:8 "\r" sleep:3
run viewer dark "*" sleep:1 "$(down 12)" "\r" "$(down 10)" v sleep:1
# The Usage view (Alt+U) of the whole home directory.
root=/home/user
run usage dark sleep:1 "\033u" sleep:2
root=
# Ctrl and Alt held down, as in kitty: the menu changes while the key is held,
# in the tree and in the file window; then Ctrl+G and the Git menu.
kitty=1
run demo-menus git-dark hold:1 "*" hold:1 "$(down 12)" hold:1 \
  press:ctrl hold:2.5 release:ctrl hold:.8 press:alt hold:2.5 release:alt hold:1 \
  "\r" hold:1 press:ctrl hold:2.5 release:ctrl hold:.8 press:alt hold:2.5 release:alt hold:1 \
  "\007" hold:3 "\033" hold:1.5
kitty=
# The animation at the top of the README and of the website: the built-in
# terminal with the tree following a cd; then Branch, tags, and Alt+O typing
# the tagged files.
run demo-intro dark hold:1.5 "*" hold:1 "\033x" hold:1 "type:cd xylem/src" hold:.4 "\r" hold:2.5 \
  "\033x" hold:1 "$(up 9)" hold:.8 b hold:1.2 "$D" hold:.4 t hold:.5 "$D" hold:.3 "$D" hold:.4 \
  t hold:.5 t hold:1.5 "send:\033x" "\014" hold:.6 "type:wc -c " hold:.4 "\033o" hold:1 \
  "\r" hold:2.5 cover "\033x" hold:3
# The first video of the home page: every photo of the projects, from all their
# folders, in one list (Branch, then a filespec), all tagged.
run demo-branch dark hold:1.2 "*" hold:1 b hold:2 f hold:.6 "type:*.jpg" hold:.5 "\r" hold:2 \
  "\024" hold:1 cover hold:3 "$(down 6)" hold:2.5
# The file list filtered by a SQL condition, for the home page.
run sql-filter dark sleep:1 k "type:ext = '\''jpg'\'' AND size > 1000000" sleep:1 sleep:8 "\r" sleep:3
# The short videos on the website, with the demo files.
root=/home/user/showcase
# A database: the list of tables, a filter, a query with a join, and what it refuses.
run demo-sqlite dark hold:.8 "\r" hold:.5 "$D$D" hold:.6 v hold:2.5 "\t" hold:2 "type:ord" hold:.8 "\r" hold:2 \
  "&" hold:.5 "send:\025" "type:price > 100" hold:.5 "\r" hold:2.5 \
  "&" hold:.5 "send:\025" "type:SELECT c.name, count(*) AS orders, sum(o.price) AS total FROM customers c JOIN orders o ON o.customer = c.id GROUP BY c.name ORDER BY total DESC" hold:.8 "\r" hold:4.5 cover \
  "&" hold:.3 "send:\025" "type:DELETE FROM orders" hold:.4 "\r" hold:4
# A tour of the formats, all with the same data, and a log filtered by a regular expression.
run demo-formats dark hold:.8 "\r" hold:.5 "$(down 8)" hold:.6 v hold:2.5 "]" hold:2.5 cover "\033" hold:.4 \
  "$(up 2)" hold:.3 v hold:2.5 "\033" hold:.4 "$(up 2)" hold:.3 v hold:3 "\033" hold:.4 "$(up 1)" hold:.3 v hold:2.5 "\033" hold:.4 \
  "$(up 3)" hold:.4 v hold:2 "&" hold:.4 "\033OS" hold:.6 "type:\" [45][0-9][0-9] " hold:.6 "\r" hold:4
# Markdown shown rendered, and its source.
run demo-markdown dark hold:.8 "\r" hold:.5 "$(down 10)" hold:.6 v hold:3.5 "\033[6~" hold:3 "t" hold:3 "t" hold:2.5
# Duplicates: the copies found, and choosing which go, without deleting anything.
run demo-duplicates dark hold:.8 "*" hold:1 "\033d" sleep:1 hold:3.5 "a" hold:3.5 "a" hold:3 "g" hold:4
# Last, since it writes files into the list: a table becomes a page, then a script with
# its values escaped, then a database.
run demo-batch dark hold:1 "\r" hold:.6 "$D" hold:.8 v hold:2.5 \
  "\002" hold:.6 "send:\025" "type:report.html" hold:.4 "\r" hold:2.5 "type::report" hold:.8 "\r" hold:4 "\r" hold:2 \
  "\002" hold:.6 "send:\025" "type:update.sql" hold:.4 "\r" hold:1 "type::update" hold:.8 "\r" hold:5 "\r" hold:2 \
  "\002" hold:.6 "send:\025" "type:out.db" hold:.4 "\r" hold:1 "\r" hold:3 "\r" hold:2 \
  "\033" hold:1 "$(down 9)" hold:1 v hold:4
root=
# How-to: copy the photos of a whole branch, keeping their folders.
run howto-copy-paths dark hold:1.2 "step:cursor on projects" hold:1.5 \
  "step:B" b hold:2 \
  "step:F  *.jpg  Enter" f hold:.6 "type:*.jpg" hold:.5 "\r" hold:2 \
  "step:Ctrl+T" "\024" hold:2 \
  "step:Alt+C" "\033c" hold:1.5 \
  "step:/mnt/backup  F7" "type:/mnt/backup" hold:.6 "\033[18~" hold:1.2 "\033[18~" hold:1.2 "\033[18~" hold:2 \
  "step:Enter" "\r" hold:2.5 y "expect:Copied 21 of 21 files" hold:4
# How-to: rename the photos of a folder with a counter.
run howto-rename-mask dark hold:1 "*" hold:.8 "step:cursor on trip  Enter" "$(down 6)" hold:.8 "\r" hold:1.5 \
  "step:Ctrl+T" "\024" hold:1.5 \
  "step:Ctrl+R" "\022" hold:1.2 \
  "step:Ctrl+U  trip_<001>.*  Enter" "\025" hold:.8 "type:trip_<001>.*" hold:.8 "\r" hold:1 \
  "expect: trip_001.jpg" "expect:Renamed 9 of 9 files" hold:4
# How-to: list the files that meet a SQL condition (seeK), and tag them.
run howto-sql-filter dark hold:1 "step:cursor on projects  K" k hold:1.5 \
  "step:ext = '\''jpg'\'' AND size > 1000000" "type:ext = '\''jpg'\'' AND size > 1000000" sleep:.5 snap hold:2.5 "expect:12 found" \
  "step:Enter" "\r" hold:2 "expect:12 files found" \
  "step:Ctrl+T" "\024" hold:1 "expect:■ " "expect:IMG_20240201.jpg" hold:4
# How-to: find files by the words in their text (seeK), then by a condition.
run howto-seek-words dark hold:1 "step:cursor on projects  K" k hold:1.5 \
  "step:landlock" "type:landlock" sleep:2 snap hold:3 "expect:2 found" \
  "step:Ctrl+U  words('\''landlock*'\'') AND size > 50000" "\025" hold:.6 "type:words('\''landlock*'\'') AND size > 50000" sleep:2 snap hold:3 \
  "step:Enter" "\r" hold:2 "expect:2 files found" hold:4
# How-to: index the words of a folder, so seeK answers from the index.
run howto-seek-index dark hold:1 "step:cursor on projects  K  landlock" k hold:1 "type:landlock" sleep:2 snap hold:2.5 \
  "expect:read from the disk" \
  "step:Alt+N" "\033n" hold:3 \
  "step:W" w sleep:3 snap hold:3 "expect:Indexed /home/user/projects" \
  "step:Esc" "\033" sleep:2 snap hold:4 "expect:the index of this folder answered"
# How-to: a catalog of the disk, so seeK on the whole disk answers from it first.
run howto-seek-disk dark hold:1 "step:cursor on projects  K" k hold:1.2 \
  "step:Alt+N  F" "\033n" hold:1.5 f sleep:3 snap hold:2.5 "expect:Files of the disk   /home" \
  "step:Esc  Tab" "\033" hold:1 "\t" hold:2 "expect:the whole disk" \
  "step:ext = '\''mp4'\''" "type:ext = '\''mp4'\''" sleep:1 snap hold:3 "expect:checked the disk since the catalog of" "expect:birthday.mp4" \
  "step:Enter  Enter" sleep:6 "\r" hold:2.5 "expect:/home becomes the tree of this window" "\r" sleep:1 hold:4 "expect:2 files found"
# How-to: what the indexes take in the cache, and deleting one.
run howto-seek-space dark hold:1 "step:cursor on projects  K" k hold:1.2 \
  "step:Alt+N  W  F" "\033n" hold:1.5 w sleep:2 snap hold:1.5 f sleep:3 snap hold:3.5 "expect:95.1 KiB" "expect:238 files" \
  "step:↑  Del" "\033[A" hold:1 "\033[3~" hold:2.5 "expect:Delete the index of" \
  "step:Y" y sleep:1 hold:4 "expect:The index of /home/user/projects was deleted"
# How-to: use the results of seeK: tag them, put them in a zip, and list them in a CSV with Batch.
run howto-seek-use dark hold:1 "step:cursor on projects  K" k hold:1.2 \
  "step:ext = '\''jpg'\'' AND size > 1000000  Enter" "type:ext = '\''jpg'\'' AND size > 1000000" sleep:.5 snap hold:1.5 "\r" hold:2 "expect:12 files found" \
  "step:Ctrl+T" "\024" hold:1.5 \
  "step:Ctrl+F5  big-photos.zip  Enter" "\033[15;5~" hold:1.2 "\025" "type:big-photos.zip" hold:.6 "\r" sleep:2 snap hold:2.5 "expect:Archived 12 files into /home/user/projects/big-photos.zip" \
  "step:Ctrl+B  big-photos.csv  Enter" "\002" hold:1.2 "\025" "type:big-photos.csv" hold:.6 "\r" hold:1.5 \
  "step:%N;%S  Enter" "type:%N;%S" hold:.8 "\r" sleep:1 hold:4 "expect:Wrote 12 lines to /home/user/projects/big-photos.csv"
# How-to: use the tagged files in a command of the built-in terminal.
run howto-terminal-tagged dark hold:1 "step:cursor on notes  →  Enter" "$D$D" hold:.6 "\033[C" hold:.6 "\r" hold:1.2 \
  "step:Ctrl+T" "\024" hold:1.5 \
  "step:Alt+X" "\033x" sleep:1.5 hold:1.5 \
  "step:wc -c  Alt+O" "type:wc -c " hold:.6 "\033o" hold:2 \
  "step:Enter" "\r" sleep:1 "expect:total" hold:4
# How-to: copy files from a machine over SSH (fake_ssh.py stands in for ssh).
run howto-ssh-copy dark hold:1 "step:F8" "\033[19~" hold:1.2 \
  "step:L  deploy@webserver:  Enter" l hold:.6 "type:deploy@webserver:" hold:.6 "\r" sleep:3 "expect:Connected to deploy@webserver" hold:2 \
  "step:cursor on backups  →  Enter" "$D" hold:.6 "\033[C" sleep:1 hold:.8 "\r" hold:1.5 \
  "step:T  T  T" t hold:.4 t hold:.4 t hold:1.2 \
  "step:Ctrl+C" "\003" hold:2.5 \
  "step:Enter" "\r" sleep:2 "expect:Copied 3 of 3 files" hold:4
# How-to: find duplicates and keep one copy of each.
root=/home/user/showcase
# How-to: filter a CSV file with a SQL condition in the viewer.
run howto-table-sql dark hold:1 "step:Enter  cursor on customers.csv  V" "\r" hold:.6 "$D" hold:.6 v sleep:1 hold:2.5 \
  "step:&" "&" hold:1.2 \
  "step:plan = '\''team'\'' OR balance > 1000  Enter" "type:plan = '\''team'\'' OR balance > 1000" hold:.8 "\r" sleep:1 "expect:Zoë Müller" hold:4
run howto-duplicates dark hold:1 "step:*" "*" hold:1 \
  "step:Alt+D" "\033d" sleep:1 hold:2.5 \
  "step:A" a hold:2.5 \
  "step:D  T  Y" d hold:2 t hold:2 y hold:1 "expect:Trashed 4 of 4 files" hold:3
# How-to: find what fills the disk.
root=/home/user
run howto-disk-space dark hold:1 "step:Alt+U" "\033u" sleep:2 hold:2.5 \
  "step:↓  Enter" "$D" hold:.8 "\r" hold:2 \
  "step:Enter" "\r" hold:2.5 \
  "step:↓  Del" "$D" hold:.8 "\033[3~" "expect:DELETE projects-2026-09.tar.gz?" hold:2.5 \
  "step:T  Y" t "expect:to trash?" hold:2 y hold:1 "expect:Trashed 1 of 1 files" hold:4
root=
# A file of ten million lines in the viewer, its line numbers on (N), filtered by a
# name, then by a regular expression: the gaps in the numbers show what was left
# out. It is made here, only for this scene, and removed after it: the other
# scenes, and the Usage view, never see it.
if wanted demo-bigfile; then
  mkdir /home/user/sales
  "$PY" -I "$T/sales.py" /home/user/sales/transactions.txt
  root=/home/user/sales
  run demo-bigfile dark hold:1 "\r" hold:.6 v sleep:2 "expect:of 10,000,000" hold:1.5 n hold:2.5 \
    "&" hold:.6 "type:Aiko Lee" hold:.6 "\r" hold:.5 sleep:1 snap hold:.5 sleep:1 snap hold:.5 \
    sleep:6 "expect:Filter: 49,721 of 10,000,000 lines" snap hold:3.5 cover \
    "&" hold:.5 "send:\025" "\033OS" hold:.6 "type:Aiko Lee[|]P2M[|]1[0-9]{8}$" hold:.8 \
    "\r" hold:.5 sleep:1 snap hold:.5 sleep:1 snap hold:.5 \
    sleep:6 "expect:Filter: 8,301 of 10,000,000 lines" snap hold:5
  root=
  rm -r /home/user/sales
fi
# A JSON file as a tree that folds: icon-families.json of Font Awesome Free
# (5 MB, CC BY 4.0), which is not in this repository. SHOT_ICONS is its path
# (metadata/icon-families.json in the npm package @fortawesome/fontawesome-free).
# Without it the scene is left out.
icons=$(inside "$SHOT_ICONS")
if wanted demo-json && [ -f "$icons" ]; then
  mkdir /home/user/icons
  cp "$icons" /home/user/icons/icon-families.json
  root=/home/user/icons
  R="\033[C"; L="\033[D"
  run demo-json dark hold:1 "\r" hold:.6 v sleep:2 "expect:TREE: JSON" hold:2 \
    "/" hold:.5 "type:label: \"Rocket\"" hold:.6 "\r" sleep:1 "expect:label: \"Rocket\"" hold:2 \
    c "expect:Copied the value of the node" hold:2 k "expect:Copied the path of the node" hold:2 \
    "$U" hold:.3 "$U" hold:.6 "$R" hold:1 "$R" hold:.5 "$R" hold:2.5 "$L" hold:.5 "$L" hold:.8 \
    c "expect:Copied the node as JSON" hold:2.5 "$L" hold:.8 \
    "$D" hold:.3 "$D" hold:.3 "$D" hold:.3 "$D" hold:.6 "*" hold:3.5 \
    "$L" hold:.8 "$L" hold:.6 "$L" hold:3
  root=
  rm -r /home/user/icons
elif wanted demo-json; then
  echo "run.sh: demo-json left out: SHOT_ICONS is not the path of icon-families.json" >&2
fi
# Pictures in Autoview and in the viewer: three images of the author, which
# are not in this repository. SHOT_PICTURES is the folder that holds them
# (avatar1.jpeg, avatar2.webp and xylem_cool.jpeg). Without it the scene is left
# out. The terminal of the shots has the graphics of kitty here, so they show
# in their own pixels, as in Kitty and Ghostty.
pictures=$(inside "$SHOT_PICTURES")
if wanted demo-images && [ -f "$pictures/xylem_cool.jpeg" ]; then
  mkdir /home/user/pictures
  cp "$pictures/avatar1.jpeg" "$pictures/avatar2.webp" "$pictures/xylem_cool.jpeg" /home/user/pictures/
  root=/home/user/pictures
  R="\033[C"; L="\033[D"
  graphics=1
  run demo-images dark hold:1 "\r" hold:.8 "\033[18~" sleep:1 "expect:JPEG 460 x 460" hold:2.5 \
    "$D" sleep:1 "expect:WebP 1024 x 1024" hold:2.5 \
    "$D" sleep:1 "expect:JPEG 2688 x 1512" hold:3 cover \
    v sleep:1.5 "expect:PICTURE" hold:2.5 \
    "+" hold:1 "+" hold:1 "+" hold:2 "$R" hold:.7 "$R" hold:.7 "$R" hold:.7 "$R" hold:2 \
    "$D" hold:.7 "$D" hold:2 "$L" hold:.7 "$L" hold:2 0 hold:2.5 "\033" hold:2
  root=
  graphics=
  rm -r /home/user/pictures
elif wanted demo-images; then
  echo "run.sh: demo-images left out: SHOT_PICTURES is not the folder of the three images" >&2
fi
# A comic read in the viewer: episode 6 of Pepper&Carrot, by David Revoy
# (CC BY 4.0, www.peppercarrot.com), which is not in this repository either.
# SHOT_COMICS is the folder that holds peppercarrot_episode06.cbz; without it
# the scene is left out. Its cover in Autoview, then the comic: the cover
# alone, pages 2 and 3 side by side, panel by panel across them, the pair
# whole and the report.
comics=$(inside "$SHOT_COMICS")
if wanted demo-comics && [ -f "$comics/peppercarrot_episode06.cbz" ]; then
  mkdir /home/user/comics
  cp "$comics/peppercarrot_episode06.cbz" /home/user/comics/
  root=/home/user/comics
  graphics=1
  run demo-comics ocean hold:1 "\r" hold:.8 "\033[18~" sleep:1 "expect:JPEG 992 x 1373" hold:2.5 \
    v sleep:1.5 "expect:page 1 of 11" hold:2.5 \
    " " sleep:1 "expect:pages 2" hold:3 cover \
    "]" sleep:.5 "expect:panel 1 of 8" hold:2 "]" hold:1.8 "]" hold:1.8 "]" hold:1.8 \
    "]" sleep:.5 "expect:panel 5 of 8" hold:2.2 "]" hold:1.8 \
    0 hold:2 I sleep:.5 "expect:ComicInfo.xml" hold:3.5 I hold:1.5 "\033" hold:1.5
  root=
  graphics=
  rm -r /home/user/comics
elif wanted demo-comics; then
  echo "run.sh: demo-comics left out: SHOT_COMICS is not the folder of peppercarrot_episode06.cbz" >&2
fi
# The scenes of the video, in the order of its script (video.py): made
# only with SHOT_VIDEO=1, each with the keys it presses shown under the screen.
# The main screen: the tree, opened, and the cursor going down it.
run video-main dark hold:1.5 "key:*" "*" hold:1.5 key: "$D" hold:.4 "$D" hold:.4 "$D" hold:.4 "$D" hold:.4 \
  "$D" hold:.4 "$D" hold:.4 "$D" hold:.4 "$D" hold:.4 "$D" hold:.4 "$D" hold:.4 "$D" hold:.4 "$D" hold:3
# The opening: ten million lines filtered by a name, then by a regular expression.
if [ -n "$SHOT_VIDEO" ] && wanted video-hook; then
  mkdir /home/user/sales
  "$PY" -I "$T/sales.py" /home/user/sales/transactions.txt
  root=/home/user/sales
  run video-hook dark hold:.6 "\r" hold:.4 key:V v sleep:2 "expect:of 10,000,000" hold:1.5 \
    "key:&" "&" hold:.4 "type:Aiko Lee" hold:.3 "key:&  Enter" "\r" hold:.4 sleep:1 snap hold:.4 \
    sleep:7 "expect:Filter: 49,721 of 10,000,000 lines" snap hold:2.5 \
    "key:&  F4" "&" hold:.3 "send:\025" "\033OS" hold:.4 pace:60 "type:Aiko Lee[|]P2M[|]1[0-9]{8}$" hold:.4 \
    "key:&  F4  Enter" "\r" hold:.4 sleep:1 snap hold:.4 \
    sleep:7 "expect:Filter: 8,301 of 10,000,000 lines" snap hold:3.5
  root=
  rm -r /home/user/sales
fi
# The name: a query joining two tables of a SQLite database.
root=/home/user/showcase
run video-join dark hold:.6 "\r" hold:.4 "$D$D" hold:.4 key:V v hold:1.5 "\t" hold:.6 "type:ord" hold:.3 "\r" hold:.8 \
  "key:&" "&" hold:.4 "send:\025" pace:45 "type:SELECT c.name, count(*) AS orders, sum(o.price) AS total FROM customers c JOIN orders o ON o.customer = c.id GROUP BY c.name ORDER BY total DESC" hold:.5 \
  "key:&  Enter" "\r" "expect:Query gave 4 rows" hold:5
root=
# The XTree way: the PDFs of every folder in one list, tagged and copied. The
# PDFs are made here, for this scene only: no other screen has them.
if [ -n "$SHOT_VIDEO" ] && wanted video-branch; then
  P=/home/user/projects
  mkdir "$P/notes/scans" /home/user/pdfs
  for f in "backup/restore-guide.pdf 284113" "notes/meeting-2026-10.pdf 91240" "notes/scans/contract.pdf 1204881" \
           "notes/scans/receipt-0412.pdf 48770" "photos/2025/trip/tickets.pdf 310452" "website/press-kit.pdf 2210406"; do
    set -- $f; head -c "$2" /dev/zero > "$P/$1"; touch -d "2026-10-09 17:20" "$P/$1"
  done
  run video-branch dark hold:1 "*" hold:1 key:B b hold:4 "key:F" f hold:.5 "type:*.pdf" hold:.4 "key:F  Enter" "\r" hold:4 \
    "key:Ctrl+T" "\024" hold:4 "key:Ctrl+C" "\003" hold:1.5 "send:\025" "type:/home/user/pdfs" hold:.6 "\r" \
    "expect:Copied 6 of 6 files" hold:5
  rm -r "$P/notes/scans" /home/user/pdfs "$P/backup/restore-guide.pdf" "$P/notes/meeting-2026-10.pdf" \
    "$P/photos/2025/trip/tickets.pdf" "$P/website/press-kit.pdf"
fi
# Data: a Parquet file as a grid with a SQL filter, a DELETE refused in a
# database, and a table turned into a page by Batch.
root=/home/user/showcase
run video-data dark hold:.6 "\r" hold:.3 "$(down 6)" hold:.5 key:V v sleep:1 hold:2 \
  "key:&" "&" hold:.4 pace:60 "type:plan = '\''team'\'' OR balance > 1000" hold:.4 "key:&  Enter" "\r" sleep:1 hold:3 \
  key: "\033" hold:.4 "$(up 4)" hold:.4 key:V v hold:1.2 "\t" hold:.5 "type:ord" hold:.3 "\r" hold:1 \
  "key:&" "&" hold:.3 "send:\025" "type:DELETE FROM orders" hold:.4 "key:&  Enter" "\r" "expect:Xylem only reads here" hold:3.5 \
  key: "\t" hold:.5 "type:cus" hold:.3 "\r" hold:1 \
  "key:Ctrl+B" "\002" hold:.6 "send:\025" "type:report.html" hold:.4 "\r" hold:1 "type::report" hold:.6 "\r" "expect:<table>" hold:4.5 "\r" hold:2.5
# And also: the Usage view, duplicates, a server over SSH and the built-in terminal.
run video-duplicates dark hold:.6 "*" hold:.8 "key:Alt+D" "\033d" sleep:1 hold:4.5
root=/home/user
run video-usage dark hold:.8 "key:Alt+U" "\033u" sleep:2 hold:4.5
root=deploy@webserver:
run video-remote dark hold:.5 sleep:2 "*" hold:4.5
root=
run video-terminal dark hold:.6 "*" hold:.6 "key:Alt+X" "\033x" sleep:1.5 hold:.8 "type:cd xylem/src" hold:.4 "\r" hold:4
# The scenes of the video about the reports on files from outside: a Word document
# with macros and a remote template, a program without its protections, and
# the Scan view of the folder. Made here, for these scenes only, as above.
if [ -n "$SHOT_VIDEO" ] && { wanted video-office || wanted video-program || wanted video-scan; }; then
  "$PY" -I "$T/suspect.py" /home/user/incoming
  root=/home/user/incoming
  run video-office dark hold:1 "\r" hold:.8 key:V v sleep:1 hold:5
  run video-program dark hold:1 "\r" hold:.6 "\033[F" hold:.8 key:V v sleep:1 hold:5
  run video-scan dark hold:1 "key:Alt+V" "\033v" hold:1.5 "key:Alt+V  S" s sleep:2 hold:5
  root=
  rm -r /home/user/incoming
fi
# A remote machine: xy deploy@webserver:
root=deploy@webserver:
# Three backups copied here (Ctrl+C), into the folder picked on the right.
copy() { run "$1" "$2" sleep:2 "*" sleep:1 "\033[19~" sleep:1 "\t" "$D" "\t" "$D" "\r" t t t "\003"; }
# The terminal there (Alt+X), the tree following its cd.
terminal() { run "$1" "$2" sleep:2 "*" sleep:1 "\033x" sleep:1.5 "cd logs && du -h *\r" sleep:1; }
copy remote tropical
# The video of a server on the home page: its tree, three backups copied here, and
# its shell with the tree following the cd.
run demo-remote dark hold:1 sleep:2 "*" hold:1.2 "\033[19~" hold:1.2 "\t" "$D" "\t" "$D" hold:.8 "\r" hold:1.5 \
  t hold:.4 t hold:.4 t hold:1 cover hold:2 "\003" hold:2 "\r" sleep:2 "expect:Copied 3 of 3 files" hold:3 \
  "\033x" sleep:1.5 hold:1 "type:cd logs && du -h *" hold:.4 "\r" sleep:1 hold:4
terminal remote-terminal dark
# ssh asking for the password, in the footer.
ask=1; run remote-password dark sleep:2 "send:s3cr3t"; ask=
# The password shot leaves ssh and xy --askpass waiting for an answer.
pkill -f "$T/fake_ssh.py|$X/target/release/xy --askpass" || true
' sh "$HOME" "$TOOLS" "$REPO" "$WORK" "$PYTHON" "$(id -u)" "$(id -g)" "$@"
