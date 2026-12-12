#!/bin/bash
# ci/pr-test.sh: tries the verdicts of the PR tier on tables of made-up results, so a change to how
# a result is judged is tested before any real run. ci/pr.sh runs it in its "quick" step.
#
# In short: three tables. First, ci/pr.sh suites: what it says when e2e/run.mjs reports every run
# ok, a run that failed (and then passed or failed again alone), a run that was PART (it passed,
# but not in full), both at once, or a crash, and the list of what passed only on a retry it
# writes (its flaky file; ci/pr.sh rust's too, from nextest's FLAKY lines), and that ci/pr.sh rust
# --archive runs only at the paths its archive was built at, into a target folder with no build. Second, ci/check.sh --pr: what its summary says for
# a change that is docs only (no plugins needed), the whole tier with the plugins, with
# M2_NO_PLUGINS, with M2_LATE_SLEEPS, with a step that failed, and that its "passed only on a
# retry" is ci/pr.sh's lists, not words in a step's output. Third, ci/pr.sh changes: whether it says a change
# touches a Cargo.lock or deny.toml (deps=true), so the pull request checks RustSec's advisories
# too; whether a run is the whole tier (full=true) or a pull request's light one (PLAT-6); and which
# files it touches (changed=, WEB-52), which ci/pr.sh suites hands e2e/run.mjs, and which runs
# run.mjs then leaves out for their paths. Each case runs the real script in a small git repo
# made in a temporary folder, with stand-ins for everything else: cargo, npm, node and the browser
# for ci/pr.sh, ci/pr.sh itself for ci/check.sh. Nothing is built and no browser opens.
#
# Prints a PASS or FAIL line for each case, then a total. Exit status: 0 when every case passed, 1
# when not, 2 when it couldn't start. Written for bash 3.2, which macOS ships.

set -u -o pipefail
HERE=$(cd "$(dirname "$0")" && pwd) || exit 2
TMP=$(mktemp -d "${TMPDIR:-/tmp}/m2-pr-test.XXXXXX") || exit 2
trap 'rm -rf "$TMP"' EXIT
# git without your settings (no global or system config, so no hooks or signing) and a fixed author;
# nothing of CI's own (a case must not write into the real job's summary or outputs).
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_OBJECT_DIRECTORY GIT_ALTERNATE_OBJECT_DIRECTORIES \
  GIT_CEILING_DIRECTORIES GIT_CONFIG_GLOBAL GIT_CONFIG_PARAMETERS GIT_CONFIG_COUNT \
  GITHUB_ACTIONS GITHUB_OUTPUT GITHUB_STEP_SUMMARY CLAP_PATH M2_NO_PLUGINS M2_LATE_SLEEPS M2_PR_JOBS M2_CHECK_JOBS \
  CARGO_TARGET_DIR E2E_CHROME M2_PR_OUT M2_CHECK_OUT M2_CHANGED
export HOME=$TMP/home XDG_CONFIG_HOME=$TMP/config XDG_CACHE_HOME=$TMP/cache GIT_CONFIG_NOSYSTEM=1 \
  GIT_AUTHOR_NAME=check GIT_AUTHOR_EMAIL=check@example.invalid GIT_COMMITTER_NAME=check \
  GIT_COMMITTER_EMAIL=check@example.invalid
mkdir -p "$HOME" "$TMP/clap/Surge XT.clap" "$TMP/clap/Airwindows Consolidated.clap" "$TMP/bin" "$TMP/bin-check" || exit 2
PATH0=$PATH

# Stand-ins for ci/pr.sh suites and rust: npm does nothing, and cargo nothing but, asked for
# nextest's list, print $FAKE_LIST (with \n for each new line; or the file $FAKE_LIST_FILE), and asked to run nextest, print
# $FAKE_TEST and add its arguments, one a line, to the file $FAKE_ARGS when it is set (a build,
# --no-run, does nothing; cargo-nextest, below, is the same stand-in); ci/tools.sh names the stand-ins' folder;
# the browser is a file that can run; node, asked to run e2e/run.mjs, prints $FAKE_ALL and exits
# $FAKE_ALL_EXIT for `all`, and exits $FAKE_ONE_EXIT for one suite run again alone.
cat > "$TMP/bin/cargo" << 'EOF'
#!/bin/sh
if [ "$1" = nextest ] && [ "$2" = list ] && [ -n "${FAKE_LIST_FILE:-}" ]; then cat "$FAKE_LIST_FILE"; exit 0; fi
if [ "$1" = nextest ] && [ "$2" = list ]; then printf '%b' "${FAKE_LIST:-}"; exit 0; fi
case " $* " in *" --no-run "*) exit 0 ;; esac
if [ "$1" = nextest ]; then
  printf '%b' "${FAKE_TEST:-}"
  if [ -n "${FAKE_ARGS:-}" ]; then printf '%s\n' "$@" >> "$FAKE_ARGS"; fi
fi
exit 0
EOF
printf '#!/bin/sh\nexit 0\n' > "$TMP/bin/npm"
printf '#!/bin/sh\nexit 0\n' > "$TMP/chrome"
cat > "$TMP/bin/node" << 'EOF'
#!/bin/sh
shift
# With $NODE_ARGS set, the run's arguments (one a line) go there, and the file --changed names after
# them, between the lines "changed:" and "end:" (WEB-52).
if [ "$1" = all ] && [ -n "${NODE_ARGS:-}" ]; then
  printf '%s\n' "$@" >> "$NODE_ARGS"
  prev=
  for a in "$@"; do if [ "$prev" = --changed ]; then { echo changed:; cat "$a"; echo end:; } >> "$NODE_ARGS"; fi; prev=$a; done
fi
if [ "$1" = all ]; then printf '%b' "$FAKE_ALL"; exit "$FAKE_ALL_EXIT"; fi
exit "$FAKE_ONE_EXIT"
EOF
# For ci/check.sh --pr: rustc only names itself.
printf '#!/bin/sh\necho "rustc 0.0.0 (stand-in)"\n' > "$TMP/bin-check/rustc"
chmod +x "$TMP/bin/cargo" "$TMP/bin/npm" "$TMP/bin/node" "$TMP/chrome" "$TMP/bin-check/rustc" || exit 2

# fixture <dir> <ci/pr.sh to use>: a git repo holding ci/check.sh, that ci/pr.sh (and the file it
# sources), and the folders the steps go into.
fixture() {
  mkdir -p "$1/ci" "$1/web" "$1/e2e" && cp "$HERE/check.sh" "$1/ci/check.sh" && cp "$2" "$1/ci/pr.sh" &&
    cp "$HERE/nightly-list.sh" "$1/ci/nightly-list.sh" && cp "$HERE/tally.sh" "$1/ci/tally.sh" &&
    cp "$HERE/cache-left.sh" "$1/ci/cache-left.sh" &&
    echo '# a song-as-program DAW' > "$1/README.md" && echo '{}' > "$1/web/package.json" &&
    echo '{}' > "$1/e2e/package.json" && printf 'target/\n' > "$1/.gitignore" &&
    (cd "$1" && git init -q && git symbolic-ref HEAD refs/heads/main && git add -A && git commit -q -m fixture)
}
mkdir -p "$TMP/suites/ci" && printf '#!/bin/sh\necho "%s"\n' "$TMP/bin" > "$TMP/suites/ci/tools.sh" &&
  chmod +x "$TMP/suites/ci/tools.sh" && fixture "$TMP/suites" "$HERE/pr.sh" || exit 2

passed=0
failed=0
n=0
# result <name> <ok?> <what it said>: one line of the table.
result() {
  if [ "$2" = 1 ]; then
    passed=$((passed + 1))
    echo "PASS  $1: $3"
  else
    failed=$((failed + 1))
    echo "FAIL  $1: $3"
  fi
}

# flaky_is <name> <its folder> <want>: the step's flaky file holds exactly the lines <want>.
flaky_is() {
  got=$(cat "$2/flaky" 2> /dev/null)
  if [ "$got" = "$3" ]; then
    result "$1" 1 "$(printf '%s' "${got:-nothing}" | tr '\n' '|')"
  else
    result "$1" 0 "wanted \"$(printf '%s' "$3" | tr '\n' '|')\", got \"$(printf '%s' "$got" | tr '\n' '|')\""
  fi
}
# suites_case <name> <want: PASS|FAIL> <words its row holds> <run.mjs's lines for all> <its exit>
#   <a run's exit, alone> <flaky>: ci/pr.sh suites with that made-up run.mjs. The step must exit 0
#   exactly when <want> is PASS, and its "browser suites" row must say <want> and hold <words>;
#   its flaky file must hold exactly <flaky> (the runs that passed only on a retry).
suites_case() {
  n=$((n + 1))
  out=$TMP/suites-out-$n
  (cd "$TMP/suites" && env PATH="$TMP/bin:$PATH0" CLAP_PATH="$TMP/clap" E2E_CHROME="$TMP/chrome" M2_PR_OUT="$out" \
    FAKE_ALL="$4" FAKE_ALL_EXIT="$5" FAKE_ONE_EXIT="$6" ci/pr.sh suites) > "$TMP/suites-$n.log" 2>&1 < /dev/null
  st=$?
  row=$(awk -F'\t' '$1 == "browser suites" { print $2 "  " $3 }' "$out/results" 2> /dev/null)
  if [ "$2" = PASS ]; then want=0; else want=1; fi
  case $st:$row in
    "$want:$2  "*"$3"*) result "suites: $1" 1 "$row" ;;
    *) result "suites: $1" 0 "wanted $2 with \"$3\", got exit $st and \"${row:-no row}\" (see below)"
       tail -5 "$TMP/suites-$n.log" | sed 's/^/        /' ;;
  esac
  flaky_is "suites: $1: its flaky list" "$out" "$7"
}

TOTAL='\n2/2 suites ok; 16 of 16 expected checks passed, 0 failed, 0 skipped. Logs: /x\ntime: 0.1 min, up to 2 suites at once\n'
ONEFAILED='\n1/2 suites ok, 1 failed; 8 of 16 expected checks passed, 1 failed, 0 skipped. Logs: /x\ntime: 0.1 min, up to 2 suites at once\n  failed: bus-mix-fix (exit 1) /x/bus-mix-fix.log\n'
ONEPART='\n1/2 suites ok, 1 PART (passed, but not in full); 14 of 16 expected checks passed, 0 failed, 0 skipped. Logs: /x\ntime: 0.1 min, up to 2 suites at once\n  PART:   s4-meter-fix: passed 6 checks, not the 8 expected. /x/s4-meter-fix.log\n'
BOTH='\n1/3 suites ok, 1 PART (passed, but not in full), 1 failed; 20 of 24 expected checks passed, 1 failed, 0 skipped. Logs: /x\ntime: 0.1 min, up to 2 suites at once\n  PART:   s4-meter-fix: passed 6 checks, not the 8 expected. /x/s4-meter-fix.log\n  failed: bus-mix-fix (exit 1) /x/bus-mix-fix.log\n'

suites_case "every run ok" PASS "s" "$TOTAL" 0 0 ""
suites_case "a run failed, then passed alone" PASS "passed only on a retry alone: bus-mix-fix" "$ONEFAILED" 1 0 "suite bus-mix-fix"
suites_case "a run failed, and failed again alone" FAIL "bus-mix-fix failed" "$ONEFAILED" 1 1 ""
suites_case "a run was PART" FAIL "s4-meter-fix" "$ONEPART" 3 0 ""
suites_case "a run was PART, and another failed, then passed alone" FAIL "s4-meter-fix" "$BOTH" 1 0 "suite bus-mix-fix"
suites_case "run.mjs stopped, naming no run" FAIL "run.mjs stopped" 'Error: something broke\n' 1 0 ""
suites_case "run.mjs crashed" FAIL "run.mjs stopped" 'Aborted\n' 134 0 ""
suites_case "exit 0, but no total line" FAIL "run.mjs stopped" 'time: 0.1 min\n' 0 0 ""

# handed_case <name> <want: the files run.mjs got with --changed, |-joined, or "none"> <M2_CHANGED,
#   or "unset"> [--all]: ci/pr.sh suites hands run.mjs the change (WEB-52): M2_CHANGED's list (CI's
#   changes job's), none when it is empty (it couldn't say); unset, the change git says since main
#   by hand, but never in a CI job, whose checkout is shallow (GITHUB_ACTIONS); with --all (the
#   nightly), none. In the repo $IN (the suites fixture, on main, unless given), as a CI job when
#   $GHA is set.
handed_case() {
  n=$((n + 1))
  out=$TMP/suites-out-$n
  : > "$TMP/node-args-$n"
  (cd "${IN:-$TMP/suites}" && if [ "$3" = unset ]; then unset M2_CHANGED; else M2_CHANGED=$3 && export M2_CHANGED; fi &&
    if [ -n "${GHA:-}" ]; then GITHUB_ACTIONS=true && export GITHUB_ACTIONS; fi &&
    env PATH="$TMP/bin:$PATH0" CLAP_PATH="$TMP/clap" E2E_CHROME="$TMP/chrome" M2_PR_OUT="$out" NODE_ARGS="$TMP/node-args-$n" \
    FAKE_ALL="$TOTAL" FAKE_ALL_EXIT=0 FAKE_ONE_EXIT=0 ci/pr.sh suites ${4:-}) > "$TMP/suites-$n.log" 2>&1 < /dev/null
  got=$(awk '/^changed:$/ { on = 1; next } /^end:$/ { if (on) exit } on' "$TMP/node-args-$n" | paste -sd'|' -)
  if ! grep -qx -- --changed "$TMP/node-args-$n"; then got=none; fi
  if [ "$got" = "$2" ]; then result "suites hands the change: $1" 1 "$got"; else result "suites hands the change: $1" 0 "wanted $2, got $got"; fi
}
handed_case "M2_CHANGED's list" 'core/web/js/a.mjs|docs/a b.md' '["core/web/js/a.mjs","docs/a b.md"]'
handed_case "M2_CHANGED empty: it couldn't say" none ''
handed_case "no M2_CHANGED, nothing changed since main" none unset
handed_case "--all: every run, the nightly's" none '["core/web/js/a.mjs"]' --all
# A branch with a change since main: git's by hand; in a CI job with no M2_CHANGED, none (decided
# once, by the changes job, for every part: a part that read git could deal the runs differently).
cp -R "$TMP/suites" "$TMP/suites-branch" && (cd "$TMP/suites-branch" && git checkout -q -b topic && mkdir -p core/web &&
  echo a > core/web/a.mjs && git add -A && git commit -qm web) || exit 2
IN=$TMP/suites-branch handed_case "no M2_CHANGED, by hand on a branch: git's change since main" 'core/web/a.mjs' unset
IN=$TMP/suites-branch GHA=1 handed_case "no M2_CHANGED in a CI job: none, every run runs" none unset

# ci/pr.sh rust (part 2 of 2: no own-main tests) on nextest's made-up log: its flaky file names
# each FLAKY test once, as ci/check.sh's own list does ("test <binary> <name>"), with or without
# the counter, and not a test that failed.
n=$((n + 1))
out=$TMP/rust-out-$n
(cd "$TMP/suites" && env PATH="$TMP/bin:$PATH0" CLAP_PATH="$TMP/clap" M2_PR_OUT="$out" FAKE_LIST='m2-song data::tests::once\n' \
  FAKE_TEST='  TRY 1 FAIL [   0.500s] ( 100/1975) m2-song data::tests::once\n   FLAKY 2/2 [   0.512s] ( 100/1975) m2-song data::tests::once\n  TRY 2 FAIL [   1.111s] ( 720/1975) m2-play tests::bad\n     Summary [ 125.195s] 1975 tests run: 1974 passed, 1 failed\n   FLAKY 2/2 [   0.914s] (1387/1975) m2-server graph::tests::a_failed_build_then_a_lane_edit_rebuilds\n   FLAKY 2/2 [   0.512s] ( 100/1975) m2-song data::tests::once\n   FLAKY 2/2 [   0.300s] m2-os tests::no_counter\n' \
  ci/pr.sh rust 2/2) > "$TMP/rust-$n.log" 2>&1 < /dev/null
flaky_is "rust: nextest's FLAKY tests, its flaky list" "$out" "test m2-os tests::no_counter
test m2-server graph::tests::a_failed_build_then_a_lane_edit_rebuilds
test m2-song data::tests::once"

# archive_case <name> <want: PASS|FAIL> <the row that says it> <words it holds> <where the
#   archive says it was built: checkout|elsewhere> <what the target folder holds first: none|build>:
#   ci/pr.sh rust 2/2 --archive on a made-up archive (a plain tar; tar reads either kind), with a
#   stand-in cargo-nextest that lists $FAKE_LIST and prints $FAKE_TEST (cargo's stand-in). Its
#   paths must be this checkout's and target folder's, and the target folder must hold no build,
#   or the step fails before any test runs.
cp "$TMP/bin/cargo" "$TMP/bin/cargo-nextest" && chmod +x "$TMP/bin/cargo-nextest" || exit 2
archive_case() {
  n=$((n + 1))
  out=$TMP/archive-out-$n
  tgt=$TMP/archive-target-$n
  root=$(cd "$TMP/suites" && pwd -P)
  if [ "$5" = checkout ]; then built=$root; else built=/elsewhere; fi
  mkdir -p "$TMP/archive-$n/target/nextest" "$TMP/archive-$n/target/own-main" &&
    printf '{"packages":[],"target_directory":"%s","workspace_root":"%s"}' "$tgt/pr" "$built" > "$TMP/archive-$n/target/nextest/cargo-metadata.json" &&
    echo '{}' > "$TMP/archive-$n/target/nextest/binaries-metadata.json" &&
    (cd "$TMP/archive-$n" && tar -cf "$TMP/archive-$n.tar.zst" target) || exit 2
  if [ "$6" = build ]; then mkdir -p "$tgt/pr/debug" || exit 2; fi
  (cd "$TMP/suites" && env PATH="$TMP/bin:$PATH0" CLAP_PATH="$TMP/clap" M2_PR_OUT="$out" CARGO_TARGET_DIR="$tgt" \
    FAKE_LIST='m2-song data::tests::once\n' FAKE_TEST='     Summary [   1.000s] 10 tests run: 10 passed, 0 skipped\n' \
    ci/pr.sh rust 2/2 --archive "$TMP/archive-$n.tar.zst") > "$TMP/archive-$n.log" 2>&1 < /dev/null
  st=$?
  row=$(awk -F'\t' -v r="$3" '$1 == r { print $2 "  " $3 }' "$out/results" 2> /dev/null)
  said=$(cat "$out/archive.log" "$TMP/archive-$n.log" 2> /dev/null)
  if [ "$2" = PASS ]; then want=0; else want=1; fi
  case $st:$row in
    "$want:$2"*) case $said in
        *"$4"*) result "rust --archive: $1" 1 "$3: $row" ;;
        *) result "rust --archive: $1" 0 "wanted the words \"$4\" (see below)"; tail -5 "$TMP/archive-$n.log" | sed 's/^/        /' ;;
      esac ;;
    *) result "rust --archive: $1" 0 "wanted $3 $2, got exit $st and \"${row:-no row}\" (see below)"
       tail -5 "$TMP/archive-$n.log" | sed 's/^/        /' ;;
  esac
}
archive_case "built at this checkout's paths" PASS "rust tests" "here too" checkout none
archive_case "built in another checkout" FAIL archive "they run only there" elsewhere none
archive_case "a build in the target folder already" FAIL archive "holds a build already" checkout build

# ci/pr.sh rust i/n's time split (PLAT-6), in a fixture with its own ci/rust-times.txt: nextest's
# list ($FAKE_LIST) dealt out by time, longest first, each to the part with the least so far. The
# tests a part runs are read back from the -E arguments the stand-in nextest was given.
fixture "$TMP/split" "$HERE/pr.sh" && cp "$TMP/suites/ci/tools.sh" "$TMP/split/ci/tools.sh" &&
  printf '# made-up times\ndefault 0.5\nm2-a slow 10\nm2-a mid 4.0\nm2-b mid 4\nm2-b small 2\n' > "$TMP/split/ci/rust-times.txt" &&
  (cd "$TMP/split" && git add -A && git commit -q -m times) || exit 2
# ran <args file>: the tests the -E arguments name, "<binary id> <test name>" a line, sorted.
ran() {
  awk 'p { print; p = 0; next } $0 == "-E" { p = 1 }' "$1" 2> /dev/null |
    grep -o 'binary_id(=[^)]*) & test(=[^)]*)' | sed -E 's/^binary_id\(=([^)]*)\) & test\(=([^)]*)\)$/\1 \2/' | LC_ALL=C sort
}
# split_case <name> <part> <want: PASS|FAIL> <the list> <the tests the part runs, or - for none>:
#   ci/pr.sh rust <part> on that list. PASS: its "time split" and "rust tests" rows pass (part 1's
#   list checks have no lists to check here), nextest ran with neither --partition nor an -E over
#   60,000 bytes, and the part ran exactly those tests. FAIL: the row and the step fail, and no
#   test ran.
split_case() {
  n=$((n + 1))
  out=$TMP/split-out-$n
  (cd "$TMP/split" && env PATH="$TMP/bin:$PATH0" CLAP_PATH="$TMP/clap" M2_PR_OUT="$out" FAKE_ARGS="$TMP/split-args-$n" \
    FAKE_LIST="$4" FAKE_TEST='     Summary [   1.000s] 1 tests run: 1 passed, 0 skipped\n' \
    ci/pr.sh rust "$2") > "$TMP/split-$n.log" 2>&1 < /dev/null
  st=$?
  row=$(awk -F'\t' '$1 == "time split" { print $2 "  " $3 }' "$out/results" 2> /dev/null)
  tests=$(awk -F'\t' '$1 == "rust tests" { print $2 }' "$out/results" 2> /dev/null)
  got=$(ran "$TMP/split-args-$n")
  long=$(awk 'p && length($0) > 60000 { n++ } { p = ($0 == "-E") } END { print n + 0 }' "$TMP/split-args-$n" 2> /dev/null)
  if [ "${row%%  *}" != "$3" ] || { [ "$3" = PASS ] && [ "$tests" != PASS ]; } || { [ "$3" = FAIL ] && [ $st -ne 1 ]; }; then
    result "rust split: $1" 0 "wanted $3, got exit $st, \"${row:-no row}\" and rust tests ${tests:-not run} (see below)"
    tail -5 "$TMP/split-$n.log" | sed 's/^/        /'
  elif [ "$3" = FAIL ] && [ -e "$TMP/split-args-$n" ]; then
    result "rust split: $1" 0 "the split failed, yet nextest ran: $(tr '\n' ' ' < "$TMP/split-args-$n" | cut -c1-120)"
  elif [ "$3" = PASS ] && grep -q -- '--partition' "$TMP/split-args-$n"; then
    result "rust split: $1" 0 "nextest was given --partition too"
  elif [ "$3" = PASS ] && [ "$long" != 0 ]; then
    result "rust split: $1" 0 "$long -E arguments over 60,000 bytes"
  elif [ "$3" = PASS ] && [ "$got" != "$(printf '%b' "$5" | LC_ALL=C sort)" ]; then
    result "rust split: $1" 0 "ran \"$(printf '%s' "$got" | tr '\n' '|')\", wanted \"$(printf '%b' "$5" | LC_ALL=C sort | tr '\n' '|')\""
  else
    result "rust split: $1" 1 "${row:-no row}"
  fi
}
# 10, 4, 4, 2, then four at the default 0.5 s (in name order): part 1 gets 10, 0.5, 0.5 (11 s);
# part 2 gets 4, 4, 2, 0.5 (10.5 s).
SEVEN='m2-a slow\nm2-a mid\nm2-a quick\nm2-b mid\nm2-b small\nm2-b new\nm2-c quick\n'
split_case "part 1 of 2: the longest, then what evens it" 1/2 PASS "$SEVEN" 'm2-a slow\nm2-a quick\nm2-c quick\n'
split_case "part 2 of 2: the rest" 2/2 PASS "$SEVEN" 'm2-a mid\nm2-b mid\nm2-b small\nm2-b new\n'
# Three parts: 10; 4 then 2 (the tie of 4 and 4 goes to the lower part); 4 then the three short.
split_case "part 3 of 3: the second 4 s test, then the short ones" 3/3 PASS "$SEVEN" 'm2-b mid\nm2-a quick\nm2-b new\nm2-c quick\n'
split_case "more parts than tests: an empty part runs none" 3/3 PASS 'm2-a slow\nm2-a mid\n' ''
split_case "a list line with a name nextest can't be asked for" 1/2 FAIL 'm2-a slow\nm2-a a(b)\n' -
split_case "a list line that isn't two words" 1/2 FAIL 'm2-a slow\nm2-a mid extra\n' -
split_case "nextest lists nothing" 1/2 FAIL '' -
# Two thousand tests at the default time: every one in exactly one of the two parts, and each
# part's tests in -E arguments of 60,000 bytes or less (one is about 90 KB).
i=0
while [ $i -lt 2000 ]; do printf 'm2-big tests::a_test_whose_name_is_long_enough_to_fill_the_filter_%04d\n' $i; i=$((i + 1)); done > "$TMP/big-list.txt"
for p in 1/2 2/2; do
  n=$((n + 1))
  (cd "$TMP/split" && env PATH="$TMP/bin:$PATH0" CLAP_PATH="$TMP/clap" M2_PR_OUT="$TMP/split-out-$n" FAKE_ARGS="$TMP/big-args-${p%/*}" \
    FAKE_LIST_FILE="$TMP/big-list.txt" ci/pr.sh rust "$p") > "$TMP/split-$n.log" 2>&1 < /dev/null
done
both=$( { ran "$TMP/big-args-1"; ran "$TMP/big-args-2"; } | LC_ALL=C sort)
args=$(cat "$TMP/big-args-1" "$TMP/big-args-2" 2> /dev/null | grep -c -- '^-E$')
long=$(cat "$TMP/big-args-1" "$TMP/big-args-2" 2> /dev/null | awk 'p && length($0) > 60000 { n++ } { p = ($0 == "-E") } END { print n + 0 }')
if [ "$both" = "$(LC_ALL=C sort "$TMP/big-list.txt")" ] && [ "$(ran "$TMP/big-args-1" | wc -l | tr -d ' ')" = 1000 ] && [ "$args" -gt 2 ] && [ "$long" = 0 ]; then
  result "rust split: 2,000 tests in two parts" 1 "each test in one part, 1,000 a part, in $args -E arguments of 60,000 bytes or less"
else
  result "rust split: 2,000 tests in two parts" 0 "the parts ran $(printf '%s\n' "$both" | grep -c .) tests ($(printf '%s\n' "$both" | sort -u | grep -c .) different) of 2000, in $args -E arguments, $long over 60,000 bytes"
fi
# One part: no list and no split, the filter itself (ci/check.sh --pr, the Mac's nightly job).
n=$((n + 1))
(cd "$TMP/split" && env PATH="$TMP/bin:$PATH0" CLAP_PATH="$TMP/clap" M2_PR_OUT="$TMP/split-out-$n" FAKE_ARGS="$TMP/one-args" \
  FAKE_LIST="$SEVEN" ci/pr.sh rust 1/1) > "$TMP/split-$n.log" 2>&1 < /dev/null
one=$(awk 'p { print; p = 0; next } $0 == "-E" { p = 1 }' "$TMP/one-args" 2> /dev/null)
case $(printf '%s\n' "$one" | grep -c .):$one in
  "1:not (binary(=main_thread)"*) result "rust split: one part runs the filter itself" 1 "$(printf '%s' "$one" | cut -c1-60)" ;;
  *) result "rust split: one part runs the filter itself" 0 "nextest's -E arguments: $(printf '%s' "$one" | tr '\n' '|' | cut -c1-160)" ;;
esac

# changes_case <name> <want: true|false> <base> <commands that make the change>: whether
#   ci/pr.sh changes <base> says deps=<want> (a Cargo.lock or deny.toml changed, or git can't
#   say), on a branch "topic" taken from main in a copy of a small repo.
fixture "$TMP/changes" "$HERE/pr.sh" && cp "$HERE/docs-only.sh" "$TMP/changes/ci/docs-only.sh" &&
  (cd "$TMP/changes" && mkdir -p core docs std/kernels-src && for f in Cargo.lock std/kernels-src/Cargo.lock deny.toml core/a.rs docs/a.md; do
    echo one > "$f"; done && git add -A && git commit -q -m files) || exit 2
changes_case() {
  n=$((n + 1))
  d=$TMP/changes-$n
  cp -R "$TMP/changes" "$d" || exit 2
  if ! (cd "$d" && git checkout -q -b topic && eval "$4") > "$TMP/setup.log" 2>&1; then
    result "changes: $1" 0 "setting it up failed: $(head -1 "$TMP/setup.log")"
    return
  fi
  said=$(cd "$d" && ci/pr.sh changes "$3" 2>&1 < /dev/null)
  st=$?
  got=$(printf '%s\n' "$said" | sed -n 's/^deps=//p')
  if [ $st -eq 0 ] && [ "$got" = "$2" ]; then
    result "changes: $1" 1 "deps=$got"
  else
    result "changes: $1" 0 "wanted deps=$2, got exit $st and deps=${got:-nothing}: $(printf '%s' "$said" | head -1)"
  fi
}
edit='echo two >> "$f" && git commit -qam change'
changes_case "a docs change" false main "f=docs/a.md && $edit"
changes_case "a Rust change, the same crates" false main "f=core/a.rs && $edit"
changes_case "Cargo.lock" true main "f=Cargo.lock && $edit"
changes_case "std's kernels' Cargo.lock" true main "f=std/kernels-src/Cargo.lock && $edit"
changes_case "deny.toml" true main "f=deny.toml && $edit"
changes_case "a new Cargo.lock in a new folder" true main "mkdir -p tools/x && echo a > tools/x/Cargo.lock && git add -A && git commit -qm new"
changes_case "nothing changed (main itself)" false main ":"
changes_case "a change not yet committed" true main "echo two >> core/a.rs"
changes_case "a base git doesn't know" true no-such-branch "f=core/a.rs && $edit"

# full_case <name> <want: true|false> <event, or - for none> <base> <commands that make the change>:
#   whether ci/pr.sh changes <base> <event> says full=<want>: the whole tier (PLAT-6). Only a pull
#   request's run may be light, and not when its change touches how CI runs (.github/, ci/,
#   .config/, e2e/run.mjs) or a lockfile (Cargo.lock, package-lock.json), or git can't say what
#   changed.
full_case() {
  n=$((n + 1))
  d=$TMP/changes-$n
  cp -R "$TMP/changes" "$d" || exit 2
  if ! (cd "$d" && git checkout -q -b topic && eval "$5") > "$TMP/setup.log" 2>&1; then
    result "changes: $1" 0 "setting it up failed: $(head -1 "$TMP/setup.log")"
    return
  fi
  if [ "$3" = - ]; then said=$(cd "$d" && ci/pr.sh changes "$4" 2>&1 < /dev/null); else said=$(cd "$d" && ci/pr.sh changes "$4" "$3" 2>&1 < /dev/null); fi
  st=$?
  got=$(printf '%s\n' "$said" | sed -n 's/^full=//p')
  if [ $st -eq 0 ] && [ "$got" = "$2" ]; then
    result "changes: $1" 1 "full=$got"
  else
    result "changes: $1" 0 "wanted full=$2, got exit $st and full=${got:-nothing}: $(printf '%s' "$said" | head -1)"
  fi
}
new='mkdir -p "$(dirname "$f")" && echo a > "$f" && git add -A && git commit -qm new'
full_case "a pull request's Rust change: light" false pull_request main "f=core/a.rs && $edit"
full_case "a pull request's docs change: light (docs only decides)" false pull_request main "f=docs/a.md && $edit"
full_case "a pull request's new browser suite: light" false pull_request main "f=e2e/new.mjs && $new"
full_case "a pull request's workflow: whole" true pull_request main "f=.github/workflows/ci.yml && $new"
full_case "a pull request's issue form: whole (.github/)" true pull_request main "f=.github/ISSUE_TEMPLATE/bug.yml && $new"
full_case "a pull request's ci/ script: whole" true pull_request main "f=ci/check.sh && $edit"
full_case "a pull request's new ci/ file: whole" true pull_request main "f=ci/new.txt && $new"
full_case "a pull request's .config/nextest.toml: whole" true pull_request main "f=.config/nextest.toml && $new"
full_case "a pull request's e2e/run.mjs: whole" true pull_request main "f=e2e/run.mjs && $new"
full_case "a pull request's Cargo.lock (Dependabot's): whole" true pull_request main "f=Cargo.lock && $edit"
full_case "a pull request's web/package-lock.json: whole" true pull_request main "f=web/package-lock.json && $new"
full_case "a pull request's Rust change beside a workflow: whole" true pull_request main "echo two >> core/a.rs && mkdir -p .github/workflows && echo a > .github/workflows/ci.yml && git add -A && git commit -qm both"
full_case "a pull request whose tree isn't clean: whole" true pull_request main "echo two >> core/a.rs"
full_case "a pull request on a base git doesn't know: whole" true pull_request no-such-branch "f=core/a.rs && $edit"
full_case "a pull request that changes nothing: whole" true pull_request main ":"
full_case "the merge queue's Rust change: whole" true merge_group main "f=core/a.rs && $edit"
full_case "a push to main: whole" true push main "f=core/a.rs && $edit"
full_case "a run by hand: whole" true workflow_dispatch main "f=core/a.rs && $edit"
full_case "no event named (your own machine): whole" true - main "f=core/a.rs && $edit"

# changed_case <name> <want: the line changed=…> <base> <commands that make the change>: the change
#   ci/pr.sh changes gives e2e/run.mjs's paths (WEB-52), as a JSON list; nothing when it can't say.
changed_case() {
  n=$((n + 1))
  d=$TMP/changes-$n
  cp -R "$TMP/changes" "$d" || exit 2
  if ! (cd "$d" && git checkout -q -b topic && eval "$4") > "$TMP/setup.log" 2>&1; then
    result "changed: $1" 0 "setting it up failed: $(head -1 "$TMP/setup.log")"
    return
  fi
  said=$(cd "$d" && env GITHUB_OUTPUT="$d/out" ci/pr.sh changes "$3" 2>&1 < /dev/null)
  got=$(printf '%s\n' "$said" | grep '^changed=')
  out=$(grep '^changed=' "$d/out" 2> /dev/null)
  if [ "$got" = "$2" ] && [ "$out" = "$2" ]; then
    result "changed: $1" 1 "$got"
  else
    result "changed: $1" 0 "wanted \"$2\" said and in GITHUB_OUTPUT, got \"$got\" and \"$out\""
  fi
}
changed_case "one file" 'changed=["core/a.rs"]' main "f=core/a.rs && $edit"
changed_case "two, a new folder's too" 'changed=["docs/a.md","tools/x/b.txt"]' main "mkdir -p tools/x && echo a > tools/x/b.txt && echo two >> docs/a.md && git add -A && git commit -qm two"
changed_case "a name with a space" 'changed=["docs/a b.md"]' main "echo a > 'docs/a b.md' && git add -A && git commit -qm space"
changed_case "a name JSON would need to escape: can't say" 'changed=' main "echo a > 'docs/a\"b.md' && git add -A && git commit -qm quote"
changed_case "nothing changed (a push to main): can't say" 'changed=' main ":"
changed_case "a change not yet committed: can't say" 'changed=' main "echo two >> core/a.rs"
changed_case "a base git doesn't know: can't say" 'changed=' no-such-branch "f=core/a.rs && $edit"

# The runs e2e/run.mjs leaves out for their paths (WEB-52), the real one with --list: a suite that
# names paths (web-bundlers) runs when the change touches one, is left out when it touches none,
# and runs with no --changed.
listed() { node "$HERE/../e2e/run.mjs" all --tier pr --list "$@" 2> "$TMP/list-err.log"; }
gate_case() {
  n=$((n + 1))
  printf '%s' "$3" > "$TMP/changed-$n.txt"
  if [ "$3" = none ]; then got=$(listed); else got=$(listed --changed "$TMP/changed-$n.txt"); fi
  st=$?
  case $st:$(printf '%s\n' "$got" | grep -cx 'web-bundlers-web'):$(printf '%s\n' "$got" | grep -cx 'web-vite-web') in
    "0:$2:1") result "run.mjs paths: $1" 1 "web-bundlers-web listed: $2" ;;
    *) result "run.mjs paths: $1" 0 "wanted exit 0, web-bundlers-web listed $2 times and web-vite-web once, got exit $st: $(head -3 "$TMP/list-err.log")" ;;
  esac
}
gate_case "a change to core/web/" 1 'core/web/js/player.mjs
docs/a.md'
gate_case "a change to its own suite" 1 "e2e/web-bundlers.mjs"
gate_case "a change to its fixtures" 1 "e2e/fixtures/web-bundlers/play.js"
gate_case "a change to e2e's package.json" 1 "e2e/package.json"
gate_case "a change elsewhere: left out" 0 'core/runtime/src/lib.rs
e2e/web-vite.mjs'
gate_case "a file whose name only starts as its folder's: left out" 0 "core/webby/a.rs"
gate_case "an empty change: left out" 0 ""
gate_case "no --changed: every run" 1 none
n=$((n + 1))
printf 'core/runtime/src/lib.rs\n' > "$TMP/changed-elsewhere.txt"
listed --changed "$TMP/changed-elsewhere.txt" > /dev/null
if grep -q -- "--changed: web-bundlers-web, site-web left out, as the change touches none of their paths" "$TMP/list-err.log" &&
   grep -q "^  left out: web-bundlers-web: the change touches none of core/web/, " "$TMP/list-err.log" &&
   grep -q "^  left out: site-web: the change touches none of site/, " "$TMP/list-err.log"; then
  result "run.mjs paths: --list says what it left out, and why" 1 "$(head -1 "$TMP/list-err.log")"
else
  result "run.mjs paths: --list says what it left out, and why" 0 "it said: $(head -2 "$TMP/list-err.log")"
fi
n=$((n + 1))
if ! node "$HERE/../e2e/run.mjs" all --list --changed "$TMP/no-such-file" > /dev/null 2>&1 &&
   ! node "$HERE/../e2e/run.mjs" web-vite --changed "$TMP/changed-1.txt" > /dev/null 2>&1; then
  result "run.mjs paths: --changed with no such file, or with one suite, is refused" 1 "exit 2"
else
  result "run.mjs paths: --changed with no such file, or with one suite, is refused" 0 "it was taken"
fi

# A stand-in for ci/pr.sh, for ci/check.sh --pr: it prints the file $FAKE/<step> (its rows) and
# exits with $FAKE/<step>.exit (default 0), then its last line as ci/pr.sh's; $FAKE/<step>.flaky,
# if there, is its list of what passed only on a retry (M2_PR_OUT/flaky).
cat > "$TMP/fake-pr.sh" << 'EOF'
#!/bin/sh
step=$1
cat "$FAKE/$step" 2> /dev/null
if [ -f "$FAKE/$step.flaky" ]; then mkdir -p "$M2_PR_OUT" && cp "$FAKE/$step.flaky" "$M2_PR_OUT/flaky"; fi
st=$(cat "$FAKE/$step.exit" 2> /dev/null || echo 0)
if [ "$step" != changes ]; then
  if [ "$st" -eq 0 ]; then v=PASS; else v=FAIL; fi
  echo
  echo "ci/pr.sh $step: $v in 0 min 1 s (logs in /x)"
fi
exit "$st"
EOF
chmod +x "$TMP/fake-pr.sh" || exit 2
fixture "$TMP/check" "$TMP/fake-pr.sh" || exit 2

# fake <case> <step> <exit> <rows...>: what the stand-in prints for that step in that case.
fake() {
  d=$TMP/fake-$1 s=$2 e=$3
  shift 3
  mkdir -p "$d" && printf '%s\n' "$@" > "$d/$s" && echo "$e" > "$d/$s.exit"
}
# check_case <name> <case> <want exit> <the words the summary's first line starts with> [VAR=value...]:
#   ci/check.sh --pr with the stand-in's files of <case>. With $NAMED set, the summary must also hold
#   that line under "what failed"; with $UNNAMED set, it must not. With $RETRIED set, its "passed
#   only on a retry" must be exactly those lines ("-": none at all).
check_case() {
  n=$((n + 1))
  name=$1 c=$2 want=$3 words=$4
  shift 4
  out=$TMP/check-out-$n
  (cd "$TMP/check" && env PATH="$TMP/bin-check:$PATH0" FAKE="$TMP/fake-$c" M2_CHECK_OUT="$out" "$@" ci/check.sh --pr) \
    > "$TMP/check-$n.log" 2>&1 < /dev/null
  st=$?
  line=$(grep -m1 '^music2 check --pr: ' "$out/summary.txt" 2> /dev/null)
  failed_list=$(sed -n '/^what failed:$/,/^$/p' "$out/summary.txt" 2> /dev/null)
  if [ -n "${NAMED:-}" ] && ! printf '%s\n' "$failed_list" | grep -qxF "  $NAMED"; then line="$line (what failed doesn't name \"$NAMED\")"; fi
  if [ -n "${UNNAMED:-}" ] && printf '%s\n' "$failed_list" | grep -qF "$UNNAMED"; then line="$line (what failed names \"$UNNAMED\")"; fi
  if [ -n "${RETRIED:-}" ]; then
    retried=$(sed -n '/^passed only on a retry:$/,/^$/p' "$out/summary.txt" 2> /dev/null | sed '1d; /^$/d; s/^  //')
    if [ "$retried" != "${RETRIED#-}" ]; then line="$line (passed only on a retry: \"$retried\", not \"${RETRIED#-}\")"; fi
  fi
  case $st:$line in
    *"(what failed "*|*"(passed only on a retry: "*) result "check --pr: $name" 0 "$line"; sed 's/^/        /' "$out/summary.txt" | tail -8 ;;
    "$want:music2 check --pr: $words"*) result "check --pr: $name" 1 "$line" ;;
    *) result "check --pr: $name" 0 "wanted exit $want and \"$words\", got exit $st and \"${line:-no summary}\" (see below)"
       tail -5 "$TMP/check-$n.log" | sed 's/^/        /' ;;
  esac
}

PLUGINS_PASS="plugins          PASS  $TMP/clap"
PLUGINS_SKIP='plugins          SKIP  M2_NO_PLUGINS is set: the tests that host plugins skip'
fake docs changes 0 'docs  only docs/ changed since main (1 file)' 'docs_only=true'
fake docs docs 0 'docs rule        PASS  1 s'
fake full changes 0 'full  ci/pr.sh changed' 'docs_only=false'
for s in quick clippy renders; do fake full $s 0 "$s            PASS  1 s"; done
fake full rust 0 "$PLUGINS_PASS" 'rust tests       PASS  1 s'
fake full suites 0 "$PLUGINS_PASS" 'browser suites   PASS  1 s'
cp -R "$TMP/fake-full" "$TMP/fake-noplugins" && cp -R "$TMP/fake-full" "$TMP/fake-failed" || exit 2
fake noplugins rust 0 "$PLUGINS_SKIP" 'rust tests       PASS  1 s'
fake noplugins suites 0 "$PLUGINS_SKIP" 'browser suites   PASS  1 s'
fake failed rust 1 "$PLUGINS_PASS" 'rust tests       FAIL  exit 100 after 1 s: see test.log'
# The Mac's nightly job: its sleeps run long, so the steps leave out what needs them on time.
cp -R "$TMP/fake-full" "$TMP/fake-sleeps" || exit 2
SLEEPS_SKIP="late sleeps      SKIP  M2_LATE_SLEEPS is set: this machine's sleeps run long, so what needs them on time is left out"
fake sleeps rust 0 "$PLUGINS_PASS" "$SLEEPS_SKIP: a_test (ci/sleeps-tests.txt)" 'rust tests       PASS  1 s'
fake sleeps suites 0 "$PLUGINS_PASS" "$SLEEPS_SKIP: a-fix (e2e/run.mjs's sleeps tags)" 'browser suites   PASS  1 s'
# The Mac's nightly job too: a shared machine's CPU time misjudges some speed tests.
cp -R "$TMP/fake-full" "$TMP/fake-shared" || exit 2
fake shared rust 0 "$PLUGINS_PASS" "shared cpu       SKIP  M2_SHARED_CPU is set: this machine's CPU time misjudges these speed tests, so they are left out: a_test (ci/shared-cpu-tests.txt)" 'rust tests       PASS  1 s'
# Both, as the Mac's nightly job sets them: the summary names each reason (review Y7).
cp -R "$TMP/fake-full" "$TMP/fake-both" || exit 2
fake both rust 0 "$PLUGINS_PASS" "$SLEEPS_SKIP: a_test (ci/sleeps-tests.txt)" "shared cpu       SKIP  M2_SHARED_CPU is set: this machine's CPU time misjudges these speed tests, so they are left out: b_test (ci/shared-cpu-tests.txt)" 'rust tests       PASS  1 s'
fake both suites 0 "$PLUGINS_PASS" "$SLEEPS_SKIP: a-fix (e2e/run.mjs's sleeps tags)" 'browser suites   PASS  1 s'
cp -R "$TMP/fake-full" "$TMP/fake-advisory" || exit 2
fake advisory changes 0 'full  Cargo.lock changed' 'docs_only=false' 'deps=true'
fake advisory advisories 1 'advisories       FAIL  exit 1 after 1 s: see advisories.log'
# A Rust test whose process crashed on both tries, as nextest prints it, and one that failed once
# and then passed (FLAKY): only the first is a failure.
cp -R "$TMP/fake-full" "$TMP/fake-crash" || exit 2
fake crash rust 1 "$PLUGINS_PASS" 'rust tests       FAIL  exit 100 after 133 s: see test.log' \
  '                       Summary [ 125.195s] 1733 tests run: 1732 passed, 1 failed, 47 skipped' \
  '                       FLAKY 2/2 [   0.512s] ( 100/1733) m2-song data::tests::once' \
  '' '=== rust tests: the last 60 lines of /x/test.log' \
  '  TRY 1 FAIL [   0.500s] ( 100/1733) m2-song data::tests::once' \
  '  TRY 1 SEGV [   1.104s] ( 719/1733) m2-plugins tests::airwindows_processes_audio' \
  '  TRY 2 SEGV [   1.111s] ( 720/1733) m2-plugins tests::airwindows_processes_audio' \
  '     Summary [ 125.195s] 1733 tests run: 1732 passed, 1 failed, 47 skipped' \
  '   FLAKY 2/2 [   0.512s] ( 100/1733) m2-song data::tests::once' \
  '  TRY 2 SEGV [   1.111s] ( 720/1733) m2-plugins tests::airwindows_processes_audio' \
  'error: test run failed'
printf 'test m2-song data::tests::once\n' > "$TMP/fake-crash/rust.flaky" || exit 2
# What passed only on a retry is ci/pr.sh's lists, and only them: a test in rust's list that its
# output doesn't print, and a suite in suites'; not the suite pr-test.sh's own table names in its
# rows, printed in quick's output when its "pr verdicts" row failed.
cp -R "$TMP/fake-full" "$TMP/fake-retried" || exit 2
fake retried quick 1 'pr verdicts      FAIL  exit 1 after 9 s: see pr-test.log' \
  '' '=== pr verdicts: the last 60 lines of /x/pr-test.log' \
  'PASS  suites: a run failed, then passed alone: PASS  0 s; passed only on a retry alone: bus-mix-fix' \
  'PASS  suites: a run was PART, and another failed, then passed alone: FAIL  PART (passed, but not in full): s4-meter-fix; passed only on a retry alone: bus-mix-fix: see e2e.log' \
  'FAIL  check --pr: a made-up case: wanted PASS'
printf 'test m2-server graph::tests::a_failed_build_then_a_lane_edit_rebuilds\n' > "$TMP/fake-retried/rust.flaky" &&
  printf 'suite sx-follow\n' > "$TMP/fake-retried/suites.flaky" || exit 2
fake retried suites 0 "$PLUGINS_PASS" 'browser suites   PASS  1 s; passed only on a retry alone: sx-follow'

check_case "docs only, with no plugins: what CI passes" docs 0 "PASS"
check_case "the whole tier, with the plugins" full 0 "PASS" CLAP_PATH="$TMP/clap"
check_case "the whole tier, M2_NO_PLUGINS: not all CI runs" noplugins 1 "PART" M2_NO_PLUGINS=1
check_case "the whole tier, M2_LATE_SLEEPS: not all CI runs" sleeps 1 "PART: no row failed, but M2_LATE_SLEEPS left out the tests that need sleeps on time (rust, suites)" CLAP_PATH="$TMP/clap" M2_LATE_SLEEPS=1
check_case "the whole tier, M2_SHARED_CPU: not all CI runs" shared 1 "PART: no row failed, but M2_SHARED_CPU left out the speed tests a shared machine misjudges (rust)" CLAP_PATH="$TMP/clap" M2_SHARED_CPU=1
check_case "the whole tier, M2_LATE_SLEEPS and M2_SHARED_CPU: each said" both 1 "PART: no row failed, but M2_LATE_SLEEPS left out the tests that need sleeps on time (rust, suites), and M2_SHARED_CPU left out the speed tests a shared machine misjudges (rust), so it isn't all CI runs" CLAP_PATH="$TMP/clap" M2_LATE_SLEEPS=1 M2_SHARED_CPU=1
check_case "the whole tier, a step failed" failed 1 "FAIL (1 of" CLAP_PATH="$TMP/clap"
check_case "a Cargo.lock changed, and RustSec has an advisory" advisory 1 "FAIL (1 of" CLAP_PATH="$TMP/clap"
NAMED="test m2-plugins tests::airwindows_processes_audio" UNNAMED="data::tests::once" RETRIED="test m2-song data::tests::once"
check_case "a Rust test crashed twice: what failed names it, and not the flaky one" crash 1 "FAIL (1 of" CLAP_PATH="$TMP/clap"
NAMED= UNNAMED=
RETRIED="test m2-server graph::tests::a_failed_build_then_a_lane_edit_rebuilds
suite sx-follow"
check_case "passed only on a retry: ci/pr.sh's lists, not a failed step's words" retried 1 "FAIL (1 of" CLAP_PATH="$TMP/clap"
RETRIED=-
check_case "every step passed, none on a retry: no such list" full 0 "PASS" CLAP_PATH="$TMP/clap"
RETRIED=

echo "PR tier verdicts: $passed of $((passed + failed)) cases passed"
[ $failed -eq 0 ]
