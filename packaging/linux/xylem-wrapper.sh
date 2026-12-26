#!/bin/sh
# Xylem as the "open file" dialog of graphical programs, through
# xdg-desktop-portal-termfilechooser. In its configuration:
#
#   [filechooser]
#   cmd=xylem-wrapper.sh
#   env=TERMCMD=foot
#
# The portal calls this script with six arguments, then the words of
# TERMCMD (the terminal to run in):
#   multiple   1: the program takes several files
#   directory  1: it asks for a folder
#   save       1: it asks where to save
#   path       the file or folder it suggests
#   out        where the chosen paths go, one per line
#   debug      1: show the commands run
#
# The portal reads one path per line and makes the file:// URIs itself:
# no --chooser-nul here. Xylem refuses a name with a line break, which the
# portal could not read as one path. Nothing written, or an exit code that
# is not 0, is the dialog cancelled.

if [ "$#" -lt 6 ]; then
    echo "xylem-wrapper.sh: called with $# arguments; the portal passes 6 and TERMCMD" >&2
    exit 2
fi
multiple="$1"
directory="$2"
save="$3"
path="$4"
out="$5"
debug="$6"
shift 6 # what is left is TERMCMD

if [ "$debug" = 1 ]; then
    set -x
fi

# Saving needs a name typed, which Xylem does not ask for yet: the program
# sees the dialog cancelled, and the portal removes the file it made.
if [ "$save" = 1 ]; then
    echo "xylem-wrapper.sh: saving is not supported yet" >&2
    exit 1
fi

# A suggestion that is not there (the portal also turns ' into '\'' in
# it) starts at the nearest folder that is, else at home.
while [ -n "$path" ] && [ ! -e "$path" ]; do
    parent=$(dirname -- "$path")
    if [ "$parent" = "$path" ]; then
        path=""
    else
        path="$parent"
    fi
done
[ -n "$path" ] || path="$HOME"
# xy reads a name that starts with - as an option.
case "$path" in
    -*) path="./$path" ;;
esac

set -- "$@" xy --chooser-file "$out"
if [ "$directory" = 1 ]; then
    set -- "$@" --chooser-dir
elif [ "$multiple" != 1 ]; then
    set -- "$@" --chooser-one
fi
exec "$@" "$path"
