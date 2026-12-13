#!/bin/bash
# ci/site.sh: music2's website (SITE-1): the front page, from site/, and the guide under docs/.
#
#   ci/site.sh build <out> <m2> <web>
#                       the guide first (ci/guide.sh check: its link check, mdBook, its Markdown,
#                       llms.txt and llms-full.txt), then ci/site.mjs puts the site together in
#                       <out>: the front page, the guide, the demo's songs and the front page's
#                       song (SITE-7) exported by <m2>, and @music2/web's js/ from <web>, an
#                       installed package's folder; and checks every link and file of its pages.
#                       The browser suite site builds it with the m2 and the engine this checkout
#                       built (SITE-6)
#   ci/site.sh release <out> <version>
#                       build, with @music2/web <version> installed from npm into a scratch folder
#                       (no install scripts run) and the m2 it brings for this computer: what
#                       .github/workflows/pages.yml runs at a release's tag (SITE-5)
#
# In short: run it from the repo's root, as ci/guide.sh. Exit 0 when it worked, 1 when not, 2 on a
# usage error. Written for bash 3.2, which macOS ships.

set -u -o pipefail

usage() { sed -n '/^#   ci\/site.sh build/,/^#                       .github\/workflows/p' "$0" | sed 's/^# //' >&2; exit 2; }

build() {
  ci/guide.sh check || return 1
  node ci/site.mjs "$1" "$2" "$3"
}

case ${1:-} in
  build)
    [ $# -eq 4 ] || usage
    build "$2" "$3" "$4" ;;
  release)
    [ $# -eq 3 ] || usage
    case $(uname -s)-$(uname -m) in
      Linux-x86_64) cli=cli-linux-x64-gnu ;;
      Darwin-arm64) cli=cli-darwin-arm64 ;;
      *) echo "ci/site.sh: @music2/web brings no m2 for $(uname -s) on $(uname -m)" >&2; exit 1 ;;
    esac
    pkg=$(mktemp -d "${TMPDIR:-/tmp}/m2-site-npm.XXXXXX") || exit 1
    npm install --prefix "$pkg" --no-audit --no-fund --ignore-scripts "@music2/web@$3" || { rm -rf "$pkg"; exit 1; }
    # The platform package is optional to npm, so an install made before npm serves it leaves it out.
    [ -f "$pkg/node_modules/@music2/$cli/bin/m2" ] || {
      echo "ci/site.sh: npm installed @music2/web@$3 without its m2 (@music2/$cli@$3): npm may not serve it yet, minutes after the release's npm job; run the site's workflow again" >&2
      rm -rf "$pkg"
      exit 1
    }
    build "$2" "$pkg/node_modules/@music2/$cli/bin/m2" "$pkg/node_modules/@music2/web"
    st=$?
    rm -rf "$pkg"
    exit $st ;;
  *) usage ;;
esac
