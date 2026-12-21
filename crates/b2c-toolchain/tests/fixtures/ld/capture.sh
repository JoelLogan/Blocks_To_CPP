#!/bin/sh
# Captures the GNU linker's messages for the sources in src/ with the `ld`
# in a folder, as g++ prints them when it links.
# Usage: sh crates/b2c-toolchain/tests/fixtures/ld/capture.sh <folder> <version> [g++]
# <folder> holds the `ld` to test (a link to an extracted binutils's
# x86_64-linux-gnu-ld.bfd, with LD_LIBRARY_PATH set for its libbfd);
# <version> is binutils's, which names the files. The programs are linked
# with -nostdlib so that an older ld need not read today's C library.
#   <version>-link-debug.txt       undefined references, with -g
#   <version>-link-plain.txt       the same without -g
#   <version>-multiple-debug.txt   a multiple definition, with -g
#   <version>-truncated-debug.txt  a relocation truncated to fit, with -g
# The folder's path is replaced by /usr/bin and this folder's by /work.
set -u
here=$(cd "$(dirname "$0")" && pwd)
bin=$(cd "$1" && pwd)
version=$2
gxx=${3:-g++}
cd "$here" || exit 1
link() {
    LC_ALL=C "$gxx" -B"$bin/" -nostdlib -Wl,-e,main -fdiagnostics-plain-output "$@" -o /dev/null 2>&1 |
        sed -e "s#$bin/ld#/usr/bin/ld#g" -e "s#$here#/work#g"
}
link -g "$here/src/link.cpp" > "$version-link-debug.txt"
link "$here/src/link.cpp" > "$version-link-plain.txt"
link -g "$here/src/first.cpp" "$here/src/second.cpp" > "$version-multiple-debug.txt"
link -g "$here/src/far.cpp" > "$version-truncated-debug.txt"
