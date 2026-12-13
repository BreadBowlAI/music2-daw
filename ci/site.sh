#!/bin/bash
# ci/site.sh: music2's website (SITE-1): the front page, from site/, and the guide under docs/.
#
#   ci/site.sh build <out> <m2> <web> [--packs <registry>]
#                       the guide first (ci/guide.sh check: its link check, mdBook, its Markdown,
#                       llms.txt and llms-full.txt), then ci/site.mjs puts the site together in
#                       <out>: the front page, the guide, the demo's songs exported by <m2>, the
#                       front page's song (SITE-7), and @music2/web's js/ from <web>, an installed
#                       package's folder; and checks every link and file of its pages. With
#                       --packs, that song is the one folder in site/songs/, its packs got from
#                       <registry> by its lock's hashes (`library`: music2's own; or an address,
#                       as M2_REGISTRY takes it); without, a stand-in on the repo's test pack,
#                       which needs no library: what the browser suite site builds, with the m2
#                       and the engine this checkout built (SITE-6)
#   ci/site.sh release <out> <version>
#                       build --packs library, with @music2/web <version> installed from npm into
#                       a scratch folder (no install scripts run) and the m2 it brings for this
#                       computer: what .github/workflows/pages.yml runs at a release's tag (SITE-5)
#
# In short: run it from the repo's root, as ci/guide.sh. Exit 0 when it worked, 1 when not, 2 on a
# usage error. Written for bash 3.2, which macOS ships.

set -u -o pipefail

usage() { sed -n '/^#   ci\/site.sh build/,/(SITE-5)$/p' "$0" | sed 's/^# //' >&2; exit 2; }

build() {
  ci/guide.sh check || return 1
  node ci/site.mjs "$@"
}

case ${1:-} in
  build)
    { [ $# -eq 4 ] || { [ $# -eq 6 ] && [ "$5" = --packs ] && [ -n "$6" ]; }; } || usage
    shift
    build "$@" ;;
  release)
    [ $# -eq 3 ] || usage
    case $(uname -s)-$(uname -m) in
      Linux-x86_64) cli=cli-linux-x64-gnu ;;
      Darwin-arm64) cli=cli-darwin-arm64 ;;
      *) echo "ci/site.sh: @music2/web brings no m2 for $(uname -s) on $(uname -m)" >&2; exit 1 ;;
    esac
    pkg=$(mktemp -d "${TMPDIR:-/tmp}/m2-site-npm.XXXXXX") || exit 1
    npm install --prefix "$pkg" --no-audit --no-fund --ignore-scripts "@music2/web@$3" || { rm -rf "$pkg"; exit 1; }
    build "$2" "$pkg/node_modules/@music2/$cli/bin/m2" "$pkg/node_modules/@music2/web" --packs library
    st=$?
    rm -rf "$pkg"
    exit $st ;;
  *) usage ;;
esac
