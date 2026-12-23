set -uo pipefail
bad=0
base=eadeaf1387c2779681ac0319ed6b21418c30f591
last=5273d9e3dad3f52667ef3ba0e2769a3de75eda2a
script=v2/tools/ops/release/inbox-switch-back.sh
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
git fetch -q --depth 30 origin "$GITHUB_REF" && git merge-base --is-ancestor $base HEAD && echo "base found" || bad=1
git fetch -q --depth 1 origin tag v0.197 || bad=1
git fetch -q --depth 1 origin tag v4.18 || bad=1
git tag --list | tr '\n' ' '; echo
run() { local name=$1; shift; echo "== $name"; local from=$SECONDS; "$@" > $RUNNER_TEMP/o 2>&1; code=$?; grep -vE "$q" $RUNNER_TEMP/o | cut -c1-500 | tail -${LINES_KEPT:-45}; echo "$name exit $code, $((SECONDS - from)) s"; }
one() { run "$@"; [ $code = 0 ] || bad=1; }
# Must fail, for the reason named, and must not say that it passed.
red() { local why=$1; shift; run "$@"; [ $code != 0 ] && grep -q "$why" $RUNNER_TEMP/o && ! grep -q "inbox-switch-back: passed" $RUNNER_TEMP/o || { echo "NOT RED FOR THAT"; bad=1; }; }
one format bash -c 'cd v2 && cargo fmt -p worldd -- --check'
one scope-test node --test .github/scripts/ci-scope.test.mjs
one switch-back-with-the-stray-tag-here bash $script
grep -q "^building the gateway of v0.197 ($last)" $RUNNER_TEMP/o && echo "it took v0.197" || { echo "it took another"; bad=1; }
old=$PWD/.local/inbox-switch-back/gatewayd-$last
cat > $RUNNER_TEMP/empties <<EOF
#!/bin/bash
# The last release's gateway, started on an inbox folder that was emptied.
a=("\$@"); for i in "\${!a[@]}"; do [ "\${a[i]}" = --inbox-dir ] && rm -rf "\${a[i+1]:?}"/*; done
exec $old "\$@"
EOF
chmod +x $RUNNER_TEMP/empties
red "it reads what was kept" on-an-emptied-inbox env OLD_GATEWAYD=$RUNNER_TEMP/empties bash $script
sed 's/^  i9515_the_last_releases_gateway_and_this_one_share_an_inbox/  i9515_a_name_no_test_has/' $script > v2/tools/ops/release/renamed.sh; cmp -s $script v2/tools/ops/release/renamed.sh && { echo "not renamed"; bad=1; }
red "the test did not run" with-no-test-of-that-name env OLD_GATEWAYD=$old bash v2/tools/ops/release/renamed.sh
rm v2/tools/ops/release/renamed.sh
LINES_KEPT=25 one quick env V2_QUICK_BASE=$base bash -c 'cd v2 && bash tools/ci.sh quick'
echo "all exit $bad"
exit $bad
