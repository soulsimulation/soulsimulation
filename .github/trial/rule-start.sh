# One real start with <folder>/rule as that start writes it: three kinds on and off, both marks, a broken file.
set -u; export BRAIN_MODE=fake
git log -1 --format='trial %H'
D=$(mktemp -d /tmp/l11rule.XXXX)/pond; echo "== start"; date; P=$(node --input-type=module -e "import { freePorts } from '$PWD/tools/playtest/arena/new-engine/world.mjs'; console.log(await freePorts(undefined, undefined, 5)); process.exit()"); echo "port $P"
setsid v2/tools/dev/run.sh --copy pond-village --dir $D --port $P > $D.log 2>&1 & RUNS=$!
for i in $(seq 1 1800); do grep -q "^end " $D.log 2>/dev/null && break; kill -0 $RUNS 2>/dev/null || { echo "run.sh ended:"; tail -20 $D.log; exit 1; }; sleep 1; done; date; grep -E "^(world|rule|soul|god|end|copy) |refus|error" $D.log | cut -c1-260
R() { local a=$(date +%s); echo "\$ rule $*"; $D/rule "$@" 2>&1; echo "[exit $?, $(( $(date +%s) - a )) s]"; }
mkdir $D.mail; W="$D.mail/Rain at Six (1).wasm"; cp v2/addons/evening-rain/evening_rain.wasm "$W"; cp v2/addons/rain-hurry/rain_hurry.wasm "$D.mail/Hurry.wasm"; cp v2/addons/one-each/one_each.wasm "$D.mail/One.wasm"; head -c 100 v2/addons/evening-rain/evening_rain.wasm > $D.mail/broken.wasm
R look evening-rain; R look "$W" weather; R look "$D.mail/Hurry.wasm" pace; R look "$D.mail/One.wasm" act; R look "$D.mail/broken.wasm"; R on "$D.mail/broken.wasm" weather
R on evening-rain; R; R on rain-hurry; R on one-each; R; R off act; R off pace; R off weather; R
R on "$W" weather; R on "$D.mail/Hurry.wasm" pace; R on "$D.mail/One.wasm" act; R; R off; R
kill $(node -p "JSON.parse(fs.readFileSync('$D/run')).pid"); for i in $(seq 1 60); do [ -e $D/run ] || break; sleep 1; done; ls $D | tr '\n' ' '; tail -5 $D.log | cut -c1-200
R on evening-rain; R
echo "== the next start, which takes up what was asked for while the world was stopped"; setsid v2/tools/dev/run.sh --dir $D > $D.2.log 2>&1 & RUNS=$!
for i in $(seq 1 600); do grep -q "^end " $D.2.log 2>/dev/null && break; kill -0 $RUNS 2>/dev/null || { echo "RED run.sh ended:"; tail -20 $D.2.log; exit 1; }; sleep 1; done
R | tee $D.rule; kill $(node -p "JSON.parse(fs.readFileSync('$D/run')).pid"); for i in $(seq 1 60); do [ -e $D/run ] || break; sleep 1; done
red=0; grep -q "^weather: evening_rain, used since" $D.rule && ! grep -q "asked for" $D.rule || { echo "RED the next start did not take it up"; red=1; }
echo "== the command's own test"; node --test v2/tools/dev/rule.test.mjs > $D.test 2>&1; c=$?; grep -E "^. (tests|pass|fail|skipped) |^✖" $D.test; [ $c = 0 ] || { tail -60 $D.test; red=1; }
pgrep -af "$D" | head; rm -rf "$(dirname $D)"; echo "== DONE, red $red"; exit $red
