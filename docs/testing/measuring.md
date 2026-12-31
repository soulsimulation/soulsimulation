# Measuring

The tools that measure Souls: what each measures, how it is run and how to read it. None of them is part of a pull
request's checks; which checks a change needs is in [testing](../testing.md).

## Timed runs

Timed runs without a model (the walk gate, the scripted Soul eval, the eval's load mode, the capacity bench's client
load, the meetup workload, the slopes tick profile) go to the `souls-timed` self-hosted runners through the manual
`timed-run` workflow (`.github/workflows/timed-run.yml`): `ref`, `command` (`walk`, `eval-scripted`, `eval-load`,
`bench-client`, `meetup` or `slopes-profile`), `repeats` (1 to 3) and allowlisted `args`. Each runner has cores of its
own and takes one job; a run records its starting load and does not start while its own cores are busy. The last four
put the world on two of the runner's physical cores and the load generator on the rest (one on a three-core runner, two
on a four-core one), the split recorded in `timed-run.json`. For those, `cores` sets a core plan instead:
`world=N` or `world=N,launcher=M` physical cores, with the load drivers on the rest. The launcher processes are then
pinned apart, as the world's are. A plan that does not fit the runner's own cores is refused before the run starts.
Each run's `cpuSplit` records the plan and each group's busy share of its own CPUs (`busy.<group>.mean` over the run,
`peak5s` its busiest 5 s). An `eval-load` artifact also carries each world's own log
(`eval-load/n<souls>-r<repeat>/server/world.log`), and `eval-load.log` names a world that exited on its own (exit code,
signal) and its resident memory every 30 s.

**`eval-load` with 100 to 500 agents: `--raw-from <k>` ([#2509](https://github.com/soulsimulation/soulsimulation/issues/2509)).** Souls 1 to k − 1 run the real client, with `serve` and a CLI call per command. Souls k and above are raw-HTTP Souls in the harness's own process:
- each joins from its own documentation-range address, 8 at a time;
- it reads the catalog and live picture once;
- it acts by catalog id with the client's retry rules (`tools/bench/capacity/meetup/client-soul.mjs`), reading each act's receipt once;
- its acts are the paced loop's, from the same seeded draws a real Soul in its place would make.

Raw Souls get no owner messages, and the report says how else they differ. Every arm reports:
- the driver's processor share (the harness, and everything on the load generator's cores);
- acts achieved against intended;
- act queue per tenth of agents by activity, busiest first, with the slow-down refusals that held an agent back.

`--souls` goes up to 500. `--shape uniform` is the paced loop. Any other shape of `tools/bench/capacity/profiles/shapes.mjs` (`everyday`, `event`) drives the raw Souls by its seeded schedule: arrivals and stays, each agent's act times and kinds, walks gathered near one named place. Without `--raw-from` a shape makes every Soul raw. The report prints what the schedule offered.

**Engine v2 benches: `command=v2-bench`.** A v2 task's timing bar (a tick time against a paired arm, say) is measured
on a timed runner rather than a loaded workstation. `args` is `--bin <name>`, a `[[bin]]` of the ref's
`v2/tools/bench/Cargo.toml`, then optionally `--` and the bench's own arguments, plain tokens of letters, digits and
`. _ = / -` only (at most 20). The job installs the toolchain `v2/rust-toolchain.toml` pins with rustup in its per-run
directory, builds the bench in release (untimed), then runs `cargo run -p bench --release --locked --bin <name> -- <args>`
from `v2/` once per repeat, on the runner's own cores as `walk` does. Each repeat's stdout (the bench's table) is in the
job summary, and the artifact `timed-run-v2-bench-<run>` holds `v2-bench-build.log`, `v2-bench-r<k>.log` and
`timed-run.json` (each repeat's exit code, wall time, CPU count and the 1- and 5-minute load at its start and end).
A bench that reads generated inputs names a prep after the bin: `--prep eden-facts` (#3185) installs the ref's
packages (no media), then, before the build and untimed, writes N1's export of Eden into the per-run directory; the bench's
arguments name it `@facts` (the walkers take their places from it; N18's labels of the old engine went with it, #7135). The prep's log is `v2-bench-prep.log`, and `timed-run.json` records each
input's size and SHA-256. N15's scene:
`gh workflow run timed-run.yml -f ref=<branch> -f command=v2-bench -f args='--bin walkers --prep eden-facts -- @facts uniform 1 1000 600'`.
To test a change to the workflow itself, dispatch with `--ref` set to its branch:
`gh workflow run timed-run.yml -f ref=agent/2697-view-tier -f command=v2-bench -f args='--bin view-tier -- 400 2' -f repeats=2`.

The runners use a dedicated, unprivileged account: the
args allowlist is not a security boundary, since a branch's own scripts run. Live-model seats and GPU work stay on a
workstation.

A counted scenario playtest (a T3 change's two repeats per arm) runs on runners in parallel instead of the workstation
lock. Declare the bar on the issue first, as for a workstation run: the scenario, `base` and candidate branches, the
items, the pass rule per cell and the load rule. Then dispatch `command=counted`, `ref` = the candidate branch,
`base` = the base branch (`main` or an `agent/<name>` branch), `repeats` = cells per arm and
`args=--scenario stair-foot`, with `runner=hosted` (the GitHub-hosted runners) or `souls-timed`:
`gh workflow run timed-run.yml -f command=counted -f ref=agent/<n>-x -f base=main -f repeats=2 -f args='--scenario stair-foot' -f runner=hosted`.
Each cell (`base-1`, `cand-1`, `base-2`, …) is its own job on its own runner, all at once. Its artifact
`timed-run-counted-<run>-<cell>` holds the files the workstation session writes: `counted/<cell>/run.json`, its log,
`<cell>.scores.json`, `<cell>.class.json` and the replay's `probe.log`. `timed-run.json` records the commit, the kit's
sha256s, and the 1- and 5-minute load at the start and end of the cell with the runner's CPU count. The kit comes from
`tools/playtest/counted/<scenario>/` at the workflow's commit, so both arms run the same bytes. The stair kit is #1367's
declared kit byte for byte. Its starting load is recorded, not gated, since the items pass or fail. Pair `base-k` with
`cand-k` and score them by the declared rule.

### Wide runner

One more timed instance, `souls-wide-1` with the label `souls-wide`, runs on the timed-runner host.
Its service is pinned (systemd `CPUAffinity=`) to the union of the CPUs of `souls-timed-3` to `souls-timed-6`: 12
physical cores, so the world gets 6, the launcher 1 and the load drivers 5. It is for the gates only: V7 (5,000 viewers)
and H1 at 5,000 or more. Dispatch `timed-run.yml` with `runner=souls-wide` and a core plan, for example
`-f runner=souls-wide -f cores=world=6,launcher=1 -f command=viewers -f args='--viewers 5000,10000'`. It takes the split
commands, which need a core plan there, and `settled`. Viewer arms above 2,000 are refused on every other runner.
- **Soft mutex.** The wide instance shares its CPUs with four narrow ones, and the start gate keeps them apart. Each run
  waits up to 5 minutes for its own CPUs to go quiet and then refuses. On `souls-wide` the gate also refuses while any
  one of its CPUs is over half busy, so a wide job does not start on top of a narrow one.
- **If they race.** A narrow job's gate sees only its own CPUs, and a wide run leaves some of them nearly idle (most of
  the world's cores), so a narrow job can start during a wide run. Both then run on shared cores and neither timing
  counts; repeat the wide run. For a gate run, keep narrow jobs off those four: remove their `souls-timed` label for the
  run and add it back after (`gh api -X DELETE repos/soulsimulation/soulsimulation/actions/runners/<id>/labels/souls-timed`, then
  `gh api -X POST repos/soulsimulation/soulsimulation/actions/runners/<id>/labels -f 'labels[]=souls-timed'`; the ids come from
  `gh api repos/soulsimulation/soulsimulation/actions/runners`).
- **Set up or change it** with `tools/ci/setup-runners.sh --count 1 --prefix souls-wide --label souls-wide --cpus-from
  souls-timed-3,souls-timed-4,souls-timed-5,souls-timed-6`, run as root on the host. Run it with `--dry-run` first: that
  prints the CPUs it read from each instance and every step, and changes nothing.
- **Remove it.** On the host, in its install directory: `sudo ./svc.sh stop && sudo ./svc.sh uninstall`. Then delete its
  `<unit>.d` drop-in under `/etc/systemd/system`, run `sudo systemctl daemon-reload` and delete the directory. Finally,
  delete the runner on GitHub (`gh api -X DELETE repos/soulsimulation/soulsimulation/actions/runners/<id>`).

## Look proof: matched frames and frame time (#9590)

`node tools/look-proof/look-proof.mjs` takes a before and an after frame of a world from fixed cameras, with the look
switch off and on, puts them side by side with labels, and prints what a frame costs on each side. It is run by hand on
a machine with a graphics card; it is not part of `ci`.

```sh
export PLAYWRIGHT_BROWSERS_PATH=<folder>                       # only if Chromium is not in Playwright's usual place
(cd apps/web && SIM_ASSETS_CDN_ENABLED=1 node node_modules/vite/bin/vite.js build)    # your branch's page, a few seconds
node tools/look-proof/look-proof.mjs --dist apps/web/dist --set day,guard --out .local/look
node tools/look-proof/look-proof.mjs --dist apps/web/dist --view glassclose --hour 16:40 \
  --values 'soft={"glass":{}}' --values 'strong={"glass":{}}'     # before, soft and strong side by side
node tools/look-proof/look-proof.mjs --set quick --before-only  # the page as released, one column
node tools/look-proof/compare.mjs .local/look-a .local/look-b   # how far two runs are apart, frame by frame
```

`--set` is `quick`, `day`, `close`, `glass`, `dusk`, `night`, `dome` (its eight cameras), `all` (at 12:00, 16:40 and
22:30) or `guard` (Eden's town and its library, which a look for another world must not change). `--view`, `--hour`,
`--tier full|phone`, `--weather`, or `--eye x,y,z --at x,y,z --fov 45`, choose more exactly; `--help` lists the rest. `--out`
gets one picture per frame, a sheet per view, `sheet-all` and `run.json`.

**A branch before its release.** With `--dist` the tool opens the world's real address and answers for the page itself:
the document and every file the build holds come from the local build, through the browser's request interception. The
world's config and clock are taken from the page the site sent; the stream, the replica and the models come from the
real servers, as for any visitor. There is no local world, server or port. Each page is a fresh browser context with no
stored state, so nobody is signed in. `--dist-before` compares two builds.

**One moment, many runs.** `--keep <dir>` saves what the page loads (its document, the world's state, kinds, models) into a
folder while a run goes on as usual; `--kept <dir>` answers later runs from there. Every clock of the page and its workers
then stands at the moment that was kept, so each run shows the same world, on any machine, and the live world is visited
once. Model files that the folder lacks still come from their real address; anything else it lacks is answered "not
there" and named. Nothing is sent and no socket is opened. It works with `--dist` as well as with the page as released.

**One page, both sides.** Where the page can flip the look (`window.__soulsLookNext`), both frames and all timings come
from one page load, off and on in turn. `--reload` loads a page for each side: slower, and the only way to see what the
look does at a page's start.

**What holds still.** The page's clock is held for every frame, landed on the same instant in every run, and the camera's
position, direction and field of view are pinned at each draw. The canvas is read in the frame that drew it, never
through the browser's screenshot. A frame is kept once two in a row are the same picture; one that never settles is
named. Within one page the dome's frames are the same to the byte with an empty look; in Eden a speck of the live world
can still change (26 pixels were seen once). Between two runs of one build the camera does not shift by a pixel; what
differs is how far the clouds (and their shadows) have drifted, a fraction of a cloud, and what the live world itself
moves: Souls, Eden's balloons and boats.

**What the times show.** `frame` is one frame from start to drawn, with the frame limit off: the page's script and then
the graphics card, one after the other, where a screen lets them overlap; it holds about a millisecond of the
measurement's own. `GPU` is the graphics card's own time for that frame, the number to hold against a budget. `script`
is the page's code. Each repeat times off, then on; the table gives the median of the repeats, the median change with its
smallest and largest, and the machine's load average before and after. They are one machine and one run each. They do not
show a first link of shaders, loading, memory, a hot laptop or a phone (`--tier phone` is the phone's page on this
machine). When other work is running, trust the change more than the two numbers, and not even the change when its
smallest and largest have different signs.

`--lock <folder>` makes runs that share the folder take turns: one browser at a time. A lock whose run was killed goes
stale after ten minutes. Read every frame before you publish it, and never commit one.

## The page with many Souls (#8116)

`node tools/bench/capacity/page/page.mjs` measures the world's page in a real browser with 12, 50, 200 and 500 Souls
walking in a local Eden, seeded and served as soul.game serves one (fake minds). It opens the page as a desktop, as a
laptop (the processor slowed twice) and as a phone (slowed four times), with the free view and with the live director
(`--cameras free,follow` adds one Soul's own link), and writes when the loading card lifts, how long bodies stand as
plain figures after it, how many bodies a frame poses, frame times, long tasks, draws, triangles, memory, the time until the
first Soul moves and a processor profile by source file, with the owner's bars marked. It needs a graphics card: a software
renderer ends the run.

The Souls first walk in from where they are seeded, for up to `--gather-sec` (900). `--hour` (12:00) is the time of day
the page shows: lamps cost at night. A page that does not arrive in five minutes is a result: its row says so, with a
picture and a profile of the wait, and a page slowed as much or more is not waited for again at that size. `--out` is a
fresh folder each time.

```sh
pnpm --filter @souls/web exec vite build --sourcemap   # names in the profile; a plain build works too
CUDA_VISIBLE_DEVICES=0 node tools/bench/capacity/page/page.mjs --out .local/page-bench
node tools/bench/capacity/page/page.mjs --souls 50 --repeats 4 --ab 'off=some=0;on=some=1'   # one change, before and after
```

## Memory over hours (#8107)

`node tools/bench/memory-flat/run.mjs --out <folder>` (Linux) runs one local world on Eden's template with everything
that serves it, 20 scripted Souls, two real Soul clients, two hosted ones and one open page for two hours, with a world
restart at minute 60, and reads each process's memory every 15 s: the world's own bytes in use less its archive's open
object (kept until it makes 64 MiB, then written), proportional set size with swapped pages for the others. The table
gives each process at minute 20 and at the end, and its slope: the least-squares line of the 5-minute medians; the
world with that object too, not judged. A process passes under 5 MB an hour and within 10 % of minute 20. A run whose
archive is not `current` from its first minutes on fails, for a world without an archiver is about 220 MB smaller, and
so does one whose open object passes 64 MiB, for a buffer past its limit is a leak. `slope.mjs <folder>` makes the
table again from a run's samples, also while it runs. Pin it to cores of its own (`taskset -c`): the
file has the machine's load beside every reading.

`--snapshots <minute>,<minute>` keeps heap snapshots, and `heap.mjs <snapshot>` names their largest holders. A run that is
judged takes none: a Node process is two to three times its size from its first snapshot on.

`client.mjs` measures one real Soul client, one after another for each client source named, idle or with `--busy <n>`
scripted Souls around it.

## Away at scale (#5888)

`node v2/tools/bench/away-scale/away-scale.mjs` measures Away with many Souls in one home: one daemon per Soul, at 5, 20
and 50 Souls, under even (`uniform`) and uneven (`event`) owner load from `tools/bench/capacity/profiles/`. Each arm has
its own fake-mind world (`worldd gateway-link`, `gatewayd --mailbox`, `directoryd`) and home. Away is switched on
through the client, with no OS job. The dispatcher runs once a tick, in its own process, as the job's launcher would.
The harness is a stub that reads each claimed Soul's brief, confirms and acks its wakes, and exits.

The table puts each arm's numbers beside the bench's `EXPECTED`:

- each daemon's memory and CPU, and the world's three programs' memory. RSS counts node's own file-backed pages, which
  every daemon shares, once per process, so a sum of RSS overstates what the daemons hold. On Linux the table also
  gives each daemon's proportional share (PSS) and private anonymous memory, and report.json a bare `node` beside them;
- the dispatcher's start to the harness's spawn, and its own peak memory;
- each owner message's send to the turn that served it;
- the prompt's and the briefs' bytes.

`--plan` prints the arms and their schedules without starting anything. On a timed runner:

```sh
gh workflow run timed-run.yml --ref main -f command=away-scale -f ref=main -f repeats=2 -f args='--souls 5,20,50 --shapes uniform,event'
gh run download <run-id> -D .local/away-scale-<run-id>   # report.json, table.md, bench.log
```

## Away on each OS's own scheduler (#5891)

`away-native.yml` runs `v2/tools/away-native/native.mjs` on hosted Linux, Windows and macOS runners: `away on` installs
the real job (systemd user timer, Task Scheduler task, launchd agent), an owner message is served by a turn the job
starts, an idle stretch (60 minutes for the proof) starts no turn while the job keeps firing, and `away off` removes the
job and nothing fires after. The Soul's daemon is a stand-in on the Soul's socket and the harness calls no model. The
tool refuses to run outside CI, because it installs a real OS job. Restart and logout survival on macOS needs a real Mac.

```sh
gh workflow run away-native.yml --ref main -f idle_minutes=60
```
