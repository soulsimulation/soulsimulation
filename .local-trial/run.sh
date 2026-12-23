set -uo pipefail
bad=0
here=$PWD
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
cat .local-trial/speak.rs >> v2/crates/worldd/tests/words_over_restart.rs
(cd v2 && cargo build -p worldd -p gatewayd --bins --locked 2>&1 | grep -vE "$q" | tail -20; exit ${PIPESTATUS[0]}) || bad=1
speak=$(cd v2 && cargo test -p worldd --locked --test words_over_restart --no-run 2>&1 | tee $RUNNER_TEMP/b | sed -n 's/.*Executable.*(\(.*\)).*/\1/p'); tail -20 $RUNNER_TEMP/b | grep -vE "$q"
echo "built $bad"
export WORLDD=$here/v2/target/debug/worldd GATEWAYD=$here/v2/target/debug/gatewayd SPEAK=$here/v2/$speak
for which in as-it-ships:v0.6.36 mended:agent/9515-told-once; do
  dir=$RUNNER_TEMP/${which%%:*}
  git clone -q --depth 1 --branch ${which#*:} https://github.com/soulsimulation/soul.git $dir || bad=1
  cd $dir && echo "== ${which%%:*} $(git log -1 --format=%H)"
  npm ci --no-audit --no-fund 2>&1 | tail -1; npm run -s kit 2>&1 | tail -1
  cp $here/.local-trial/agent.mjs .
  for round in 1 2; do for what in none gw gk w both; do
    timeout 240 node agent.mjs $what; c=$?; echo "${which%%:*} $what $round exit $c"; [ $c = 0 ] || bad=1
  done; done
done
echo "all exit $bad"
exit $bad
