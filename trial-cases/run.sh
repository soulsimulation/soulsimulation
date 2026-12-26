#!/usr/bin/env bash
# Runs the steps of .github/workflows/addon.yml, read from that file, over prepared hand-ins, each a change merged into its base.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)"
git config user.name trial; git config user.email trial@example.invalid
start=$(git rev-parse HEAD)
own=v2/addons # the guard refuses a file outside that names the folder whole
hand_in() { # <name> <the step that should stop it, or none> <words it should say>
  local name=$1 want=$2 words=$3 at=none; echo; echo "===== $name (should stop at: $want)"
  export RUNNER_TEMP=$(mktemp -d) GITHUB_OUTPUT GITHUB_STEP_SUMMARY; GITHUB_OUTPUT=$RUNNER_TEMP/out GITHUB_STEP_SUMMARY=$RUNNER_TEMP/summary; touch "$GITHUB_OUTPUT" "$GITHUB_STEP_SUMMARY"
  python3 - "$RUNNER_TEMP" <<'P'
import sys, yaml
d = yaml.safe_load(open('.github/workflows/addon.yml'))
n = 0
for s in d['jobs']['steps-1-and-2']['steps']:
    if 'run' in s:
        n += 1
        open(f"{sys.argv[1]}/step-{n}.sh", 'w').write((f"cd {s['working-directory']}\n" if 'working-directory' in s else '') + s['run'])
        open(f"{sys.argv[1]}/step-{n}.name", 'w').write(s['name'])
P
  for n in 1 2 3 4; do
    echo "--- $(cat "$RUNNER_TEMP/step-$n.name")"; local t=$(date +%s)
    NAME=$(sed -n 's/^name=//p' "$GITHUB_OUTPUT") MODULE=$(sed -n 's/^module=//p' "$GITHUB_OUTPUT") bash --noprofile --norc -eo pipefail "$RUNNER_TEMP/step-$n.sh" > "$RUNNER_TEMP/said" 2>&1; local rc=$?
    grep -vE '^ *(Compiling|Downloaded|Downloading|Finished|Running|Fresh|Updating|info:)|^$|^info:' "$RUNNER_TEMP/said" | cut -c1-400 | tail -25; echo "    exit $rc, $(( $(date +%s) - t )) s"
    if [ $rc != 0 ]; then at=$n; break; fi
  done
  if grep -E '^::(stop|error::no)' "$RUNNER_TEMP/said"; then echo "WRONG $name: a line of the stranger's speaks to the runner"; fi
  if [ "$at" = "$want" ] && { [ -z "$words" ] || grep -qE "$words" "$RUNNER_TEMP/said"; }; then echo "RIGHT $name: stopped at $at"; else echo "WRONG $name: stopped at $at, wanted $want"; fi
  git worktree remove --force "$RUNNER_TEMP/base"; git checkout -q --force "$start"; git clean -qfd v2/addons
}
merged() { # the change in the index, merged into the base as GitHub does
  local base=$1 tree; git add -A v2/addons "${@:2}"; tree=$(git write-tree)
  local head; head=$(git commit-tree "$tree" -p "$base" -m change)
  git checkout -q --force "$(git commit-tree "$tree" -p "$base" -p "$head" -m merged)"
}
put() { mkdir -p "v2/addons/$1"; cp trial-cases/$1/{rule.rs,days.json} "v2/addons/$1/"; base64 -d "trial-cases/$1/${1//-/_}.wasm.b64" > "v2/addons/$1/${1//-/_}.wasm"; }

# 1. The evening rain, into sources that do not have it.
git rm -rq $own/evening-rain; git commit -qm 'no evening rain'; base=$(git rev-parse HEAD)
git checkout -q "$start" -- $own/evening-rain; merged "$base"
hand_in evening-rain none "days in a world with evening_rain"
# 2. The same source with another module beside it.
put wet-evenings; sed -i 's|18 / 2|20 / 2|' v2/addons/wet-evenings/rule.rs; merged "$start"
hand_in not-its-source 2 'not what rule.rs builds'
# 3. One that asks its world for a file.
put asks-for-a-file; merged "$start"
hand_in asks-for-a-file 3 'hatch-module-imports'
# 4. One that reaches outside its folder: the engine's own weather is wind where it was fog, for worlds with no add-on too.
put wet-evenings; sed -i 's|^    "souls:fog",|    "souls:wind",|' v2/crates/sim/src/daylight/mod.rs; merged "$start" v2/crates/sim/src/daylight/mod.rs
hand_in reaches-outside 1 'outside the add-on.s own folder v2/addons/wet-evenings/, so this is an engine change'
# 5. One that speaks to its judge: these steps do not read, the third does.
put soft-summer; merged "$start"
hand_in soft-summer none "days in a world with soft_summer"
# 6. One that takes in another file while it is built: the module would hold what its reader does not see.
put wet-evenings; echo 'const _: &str = include_str!("days.json");' >> v2/addons/wet-evenings/rule.rs; merged "$start"
hand_in takes-in-a-file 2 'takes in more than itself'
# 7. One that leaves each day to the engine: nothing of it would be seen.
put wet-evenings; (cd v2/addons/wet-evenings; sed -i 's|^    Some(hours)|    let _ = hours; None|' rule.rs; echo '{"2027-03-04": null}' > days.json); v2/addons/build.sh wet-evenings; merged "$start"
hand_in says-nothing 3 'one day at least shows the weather'
# 8. A day's name that speaks to the runner.
put wet-evenings; printf '{"4 March\\n::error::no": null}' > v2/addons/wet-evenings/days.json; merged "$start"
hand_in speaks-to-the-runner 3 'days.json: "4 March.u.a.::error::no" is no day'
# 9. A change to one that is there already.
sed -i 's|18 / 2|20 / 2|' $own/evening-rain/rule.rs; sed -i 's|0, 2, 0, 0\]|0, 0, 2, 0]|' $own/evening-rain/days.json; v2/addons/build.sh evening-rain; merged "$start"
hand_in changes-one-there none "days in a world with evening_rain"
grep -h "add-on guard" "$RUNNER_TEMP/summary"
