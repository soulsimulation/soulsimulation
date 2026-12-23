set -uo pipefail
bad=0
here=$PWD
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
cat .local-trial/speak.rs >> v2/crates/worldd/tests/words_over_restart.rs
(cd v2 && cargo build -p worldd -p gatewayd --bins --locked 2>&1 | grep -vE "$q" | tail -20; exit ${PIPESTATUS[0]}) || bad=1
speak=$(cd v2 && cargo test -p worldd --locked --test words_over_restart --no-run 2>&1 | tee $RUNNER_TEMP/b | sed -n 's/.*Executable.*(\(.*\)).*/\1/p'); tail -20 $RUNNER_TEMP/b | grep -vE "$q"
echo "built $bad"
git clone -q --depth 1 --branch v0.6.36 https://github.com/soulsimulation/soul.git $RUNNER_TEMP/soul || bad=1
cd $RUNNER_TEMP/soul && git log -1 --format='client %H' && node --version
npm ci --no-audit --no-fund 2>&1 | tail -3; npm run -s kit 2>&1 | tail -3
export WORLDD=$here/v2/target/debug/worldd GATEWAYD=$here/v2/target/debug/gatewayd SPEAK=$here/v2/$speak
cp $here/.local-trial/client-on.mjs .
for round in 1 2; do for what in none gw gk w both; do
  timeout 240 node client-on.mjs $what; c=$?; echo "$what $round exit $c"; [ $c = 0 ] || bad=1
done; done
echo "all exit $bad"
exit $bad
