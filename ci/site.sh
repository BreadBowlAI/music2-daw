#!/bin/bash
# ci/site.sh: music2's website (SITE-1): the front page, from site/, and the guide under docs/.
#
#   ci/site.sh build <out> <m2> <web>
#                       the guide first (ci/guide.sh check: its link check, mdBook, its Markdown,
#                       llms.txt and llms-full.txt), then ci/site.mjs puts the site together in
#                       <out>: the front page, the guide, the demo's songs exported by <m2>, and
#                       @music2/web's js/ from <web>, an installed package's folder; and checks
#                       every link and file of its pages. .github/workflows/pages.yml runs it at a
#                       release's tag with that release's @music2/web from npm (SITE-5); the browser
#                       suite site with the m2 and the engine this checkout built (SITE-6).
#
# In short: run it from the repo's root, as ci/guide.sh. Exit 0 when it worked, 1 when not, 2 on a
# usage error. Written for bash 3.2, which macOS ships.

set -u -o pipefail

usage() { sed -n '/^#   ci\/site.sh build/,/^#                       suite site/p' "$0" | sed 's/^# //' >&2; exit 2; }
[ $# -eq 4 ] && [ "$1" = build ] || usage

ci/guide.sh check || exit 1
node ci/site.mjs "$2" "$3" "$4"
