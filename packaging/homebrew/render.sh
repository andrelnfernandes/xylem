#!/bin/sh
# The formula of the Homebrew tap for a version (docs/plans/packaging-homebrew.md),
# on stdout: the version and the SHA-256 of the source tarball GitHub makes for
# its tag, put into xylem.rb.in. The tag must be published.
#
#   sh packaging/homebrew/render.sh v0.11.0 > xylem.rb
set -eu

version=${1#v}
case $version in
    '' | *[!0-9.]*)
        echo "render.sh: not a version: $1" >&2
        exit 2
        ;;
esac
dir=$(dirname "$0")
url="https://github.com/andrelnfernandes/xylem/archive/refs/tags/v$version.tar.gz"
# Downloaded to a file first: in a pipe, a failed download would hash nothing.
tarball=$(mktemp)
trap 'rm -f "$tarball"' EXIT
curl -fsSL -o "$tarball" "$url"
if command -v sha256sum > /dev/null; then
    sum=$(sha256sum "$tarball" | cut -d' ' -f1)
else
    sum=$(shasum -a 256 "$tarball" | cut -d' ' -f1)
fi
sed -e "s/@VERSION@/$version/g" -e "s/@SHA256@/$sum/g" "$dir/xylem.rb.in"
