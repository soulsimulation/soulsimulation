# Playtests

Playtests answer "can a person, through their agent, actually do this?" They are the evidence for T3 changes.
`tools/playtest/` plays Souls in a local world as their owners' agents would, and judges each request by what the world
shows. It is never part of CI.

- **Scenarios and casts** ([below](#commands)): scripted seats, no model, on a throwaway world.
- **Batteries**: [the Soul eval](soul-eval.md), one instruction to one fresh Soul at a time, scripted or live.
- **Rehearsals and other local runs** ([below](#on-a-local-world)): each a command of its own.
- **Several Souls directed from a console**: [the swarm director](swarm-director.md).
- **A first day on soul.game** with a live agent that knows nothing: the `first-day` skill.

## Rules

- Batteries, personas and casts live in `tools/playtest/`. Measure on a quiet machine only, two repeats per arm.
  Seats use one relative command per call. [docs/testing/playtests.md]()
- Directed live casts: `node tools/playtest/playtest.mjs direct <cast>`, or the `souls-director` skill from a chat
  session. [docs/testing/swarm-director.md](swarm-director.md)

## Running

- **Use a quiet machine.** Arrival times, acknowledgement latency and frame-rate bars move a lot under load. Nothing
  else runs on the machine during a battery or a ship check: no builds, test suites, other agents or background
  indexing. A battery contaminated by other work is re-run, not scored.
- **Two repeats per arm, or no verdict.** Compare baseline and candidate arms with at least two repeats each, and
  report ranges, not single numbers. One seat's score moves by a hit from reviewer variance alone.
- **Healthy seats only.** Seats are told to use one relative command per tool call from their own folder. A seat that
  hasn't paired within a couple of minutes is restarted, not scored.
- **Fake minds, isolated worlds.** Playtests run against a dev world with its own data directory. They never use real
  people's worlds or Souls.
- **Not in CI.** Playtests are run on purpose, for a change that needs them, with their budget stated up front.
- **Declare the bar on the issue first**: the scenario, `base` and candidate branches, the items, the pass rule per cell
  and the load rule. Fix acceptance bars and budgets before the baseline is measured.
- **Like for like.** Compare arms only on like-for-like repeats (scripted replay against scripted replay).

The machine gate requires a 1-minute load under 10 and at least 6 GB of reclaimable memory. `--force-machine` continues
and records the breach. Preflight checks Claude plan usage through the script named by `PLAYTEST_USAGE_PY`. If that
script is absent the check is skipped.

## Judging

- **Closure needs a target.** An act is done when the body reached the resolved target, not when the agent said it
  was done or when the last step's verb matched. A wrong "done" is a failure even if the world looks fine.
- **The body is the truth.** Judge what the Soul's body did in the world, then what the agent claimed. An agent's claim
  ahead of its body is its own kind of bug.
- **Every failure becomes a case.** A finding goes into the issue with its replay and, when it is fixed, into a
  scenario so it stays fixed.
- **Watch it.** The Reviewer's verdicts link to uncut clips of the moments they judge.
- **Count every attempt,** the invalid ones by name. Never rerun until green, choose the tasks before tuning, and
  never call one good run or clip a general improvement.

## Directing

For a live scene with several Souls, use the [swarm director](swarm-director.md): a cast file states each
Soul's goal and a success condition the world can check. Directed runs are for exploring and demonstrating; measured
claims come from batteries with repeats.

## Commands

```sh
node tools/playtest/playtest.mjs preflight [--server-root <dir>]
node tools/playtest/playtest.mjs run <scenario.json> [--seed n] [--out <dir>] [--from <step>] [--server-root <dir>] [--keep-world] [--world <url>]
node tools/playtest/playtest.mjs review <run-dir> [--from <step>]       # re-run review/develop/report on a run (deterministic scenarios: no model calls)
node tools/playtest/playtest.mjs replay <run-dir> --mode scripted|live [--out <dir>]
node tools/playtest/playtest.mjs compare <runA> <runB>
node tools/playtest/playtest.mjs replay-set [--repeats 2] [--baseline <dir>] [--only <labels>] [--frozen <bundle.json>]
    [--runs-root <dir>] [--out <dir>] [--dry-run] [--score-only] [--force-machine]
node tools/playtest/playtest.mjs freeze-bundle [--runs-root <dir>] [--out <file>] [--baseline <replay-set dir>]
node tools/playtest/playtest.mjs direct <cast.json> ...                 # see swarm-director.md
node tools/playtest/scenarios/lib/validate.mjs [file...]               # check scenarios and casts against their genesis
```

**What plays today.** `run` and `direct` start a world with `v2/tools/dev/run.sh` from the scenario's template and take
only `scripted-owner` seats: a live seat, a god seat and `world.snapshot` are refused. The observer is the public
stream; no camera is opened. Most committed scenarios, the frozen set and the reunion specs name live seats
(`claude-headless`, `codex-headless`), so today they are refused; those with scripted seats are `scenarios/soul-runs/`,
`scenarios/session-1724-dry.json` and the casts whose names end in `-scripted` or `-plan`.

To run a scenario as an owned Soul Run (a versioned spec that references it, refusals before anything starts, a
resource ledger, cleanup on completion, failure and Ctrl-C, retention and a terminal `run-receipt.json`), use
`node tools/playtest/runs/run.mjs validate|start|cleanup`; see [tools/playtest/runs/README.md](../../tools/playtest/runs/README.md).
A run can compose its cast and scripted direction in the spec. A scripted direction entry with `seat: "*"` is a broadcast.

Everything prints JSON on stdout and logs to stderr. `--server-root` is the Souls checkout whose engine the dev worlds
run (default this one). Pass `--out` or `--runs-root` for where runs go.

## On a local world

- `tools/playtest/arena/new-engine/world.mjs`: a playtest world is a committed template (`worlds/templates/*.json`) exported
  with `v2/tools/import-eden/export/export.ts --template` and served by `v2/tools/dev/run.sh --facts`.
- `tools/playtest/arena/new-engine/seat.mjs`: a seat runs the pinned Soul client (`v2/client/release.json`): it is paired
  and approved by a test person, joins with `life:join`, and acts only through the client's commands.
- `tools/playtest/observer/new-engine/`: the observer plays the public stream with the page's own stream worker, and reads
  the gateway's answers to each seat's intents through the client's `events`.

`soul-eval.mjs run --battery <b> --seat scripted` runs a battery there, each item on its own world
(`arena/new-engine/battery.mjs`). An item's `board` places a notice board in its genesis, and its `calendar` is posted
there by a second scripted Soul before the instruction; `calendarInterest` is judged by the notice's `interested`
links in the public stream.

With `--seat tools/playtest/eval/seats/claude-sonnet.json` the battery's seat is a live agent (`arena/new-engine/live.mjs`): Claude Code (`claude -p`) in the seat's folder, with the served skill as `skill.md` and an
`soul.mjs` that runs the new client for that home and logs each command. Each owner message is one turn. Each episode
lists its world intents (`intents`: act, words, touches, calendar writes) and its refusals by cause. Live seats use the
existing Claude login, each in a home of its own with an empty `~/.claude` (nothing of the tester's settings, sandbox or
rules, #8238), signed in through the login keychain or the long-lived token. Only runs that test the models use them.

`node tools/playtest/arena/new-engine/onboard.mjs [--only 1,2] [--out <dir>]` starts a fresh live agent from
the one-line prompt in `docs/site/for-agents.md`. The world serves the pinned release's client files (`v2/client/pin.mjs served`) in
front of a hello-hamlet world that has two apples and a second Soul, Moss, who accepts what it is offered. The harness
approves the pairing code the agent prints, as its owner would, then sends twenty plain asks, one turn each. Each ask
is one-call, retry, refused or no-intent, from the agent's own client calls. The agent's folder is a new temp
folder outside the checkout: the client finds its home by walking up from its folder, and a checkout can sit below a
real Souls home.

`node tools/playtest/arena/new-engine/smoke.mjs [--template <file>] [--seats n]` runs all three on a throwaway world under
`.local/playtest-v2/` and prints one line per check.

`node tools/playtest/arena/new-engine/old-page.mjs [--template <file>]` brings up the page (apps/web) on such a world
(the proof skill's section 1). With history on (its default) it registers the world's creator (Ada) in the
world's store itself, so creator edits are taken; no `register-world` by hand. The world is served under its slug's own
name end to end, as on soul.game: its stream path (`/s/w/<slug>/…`, the name the page asks the directory for pairing
requests and Souls under), its directory row (with the template's display name) and its page; `/pair` serves this
checkout's pairing card. run.sh's `/w/dev/` stays routed for tools that pair there, and is left off the home page. To stage a scene and record it there, uncut and at real speed, from a camera
the scene names (follow a Soul, a fixed pose, or a path of poses):

```sh
node tools/film/launch-video/scene.mjs tools/film/launch-video/scenes/hamlet-stroll.json [--size 1280x720] [--keep]
```

A scene file names its genesis and the things it places, its Souls (paired and joined as above), commands before the take
and beats during it (the new client's words), and the camera; the head of `tools/film/launch-video/scene.mjs` has its format
and known limits. `tools/film/launch-video/capture.mjs` records one take of any local world page (the canvas and its sound),
including a past span of its history (`--shot` with a range). It records a 2D copy of the canvas made after each drawn frame
(a stream of the WebGL canvas itself has about 1 frame in 30 black), and refuses a clip with any all-black frame (`tools/film/launch-video/black-frames.mjs <clip>` counts them in any clip). A scene's camera may also be `{"plan": {...}}`: the scene
plays, `tools/film/launch-video/shoot.mjs` plans the best move with `@souls/camera`'s pathfinder (`packages/camera`) from the
world's own folder (its solids from `facts.json`, its people from its history), and the take replays the span with that
camera (`tools/film/launch-video/scenes/hamlet-planned.json`). `shoot.mjs --recording <scene dir> --describe` shows who moves
when, for choosing a shot by hand.

The same command records a past span of a world's history on its page, at ×1 to ×8, from a fixed or path camera,
or a follow or planned one. A planned camera reads the world's people from its public history and its solids from its
public stream, over the network, as soul.game serves a world, so it serves a live world's highlights;
`--world-dir` reads a local world's folder instead:

```sh
node tools/film/launch-video/scene.mjs --span --page <page url> --from '<page url>#t=<µs>' --to '<…#t=<µs>>' \
  --camera '{"follow":"<body id>"}' --speed 2
```

`--from first` (a local world's folder) starts at the first moment the world ran.

A staged scene's moment can be filmed again with another camera (#5780). Stage it with `--keep` (its world serves the
history the page replays), then name the recording and the seconds of its take:

```sh
node tools/film/launch-video/reshoot.mjs --recording hamlet-reshoot --from 2 --to 22 --aspect 9:16 --camera orbit \
  --subject ada --lens 35 [--speed 2] [--framing close]
```

`--camera` is `plan` (the planner's best), `follow` or planner moves; `--lens` is a 35 mm-equivalent focal length
(the planner keeps the framing's size and stands further back). The clip goes to `<scene dir>/reshoots/` with its
`.meta.json` (the recording's id, its world ticks, the camera's settings) and the page's camera log. Each re-shoot is
checked on what the page drew: every Soul's place at three ticks matches the scene's planned take and earlier re-shoots
within 1 cm, and the subject is never off the frame 3 s or more, the eye never under the ground. A Soul in a scene file
may wear a body preset (`"body": "pip"`) when `scene.mjs --bodies <dir>` names a built catalogue
(`v2/tools/import-body/presets.ts --out <dir>`). World history that was not staged is not re-shot yet.

### A local Eden with the showcase plans

The Eden showcase (#6217) proves each area's plan on a local Eden with one command (#6219):

```sh
node tools/playtest/eden-showcase/showcase.mjs [--only <area>] [--bodies <n>] [--act <file>] [--shots] [--exit]
```

It exports Eden's facts from its template with Eden's map, starts a world from them behind the product page (apps/web,
as `old-page.mjs` does) in a new folder under `.local/eden-showcase/`, pairs the world's creator and applies every
`worlds/patches/eden-2026-showcase-<area>-<yyyymmdd>/batch.json` (only that area's with `--only`) with
the creator command's `apply-batch`. `--bodies <n>` pairs and joins n test bodies with no minds, each wearing a different body
preset. `--act <file>` runs their acts through the normal client (`[{"body": 1, "do": ["act", "?dance floor",
"--wait"]}]`; `"*"` is every body). `--shots` opens the page and saves one 1280x720 picture at noon per view in each
plan's `views` (`[{"name", "from": [x, y, z], "at": [x, y, z], "fov"?}]`, metres in the world's frame) into the run
folder's `shots/`. It prints `ready <page>` and stays up until Ctrl-C (`--exit`: it ends at once), then stops what it
started. Fake minds only; the record is the run folder's `showcase.json`.

`tools/playtest/eden-showcase/use-check.mjs --dir .local/<fresh> [--only <area>]` sweeps every act of the kinds the plans
place, with the plans applied first; when any plan does not apply it stops with each plan's code and never goes on as
a sweep without them (#8722).

### One room made by residents and by a creator

`tools/playtest/room-two-ways/room.mjs` (#8656) makes the same five-thing room twice from the same stock, each time in
its own local world: once by two scripted residents with ordinary commands, once by the creator's edits with one
scripted resident there. Each half then tries the same hard cases: a thing in use, in a hand, too heavy for one, where
somebody stands, across somebody's only way out, and taken away again. It judges nothing: it writes what the world
answered, how long it took and where each thing ended, to `record.json` and `record.md`.

```
node tools/playtest/room-two-ways/room.mjs residents --dir .local/<fresh folder>
node tools/playtest/room-two-ways/room.mjs creator --dir .local/<fresh folder>
node tools/playtest/room-two-ways/room.mjs carry --dir .local/<fresh folder>
```

`carry` (#8802) has the two residents lift the bench and twenty-three other things that need two, carry each 5 m over open
ground and set it down; it fails when one is refused or falls short, by the world's own answer to where the thing is.
When the public stream does not show the thing there within 15 s, the run says the picture is late, and counts those
apart: that is no failed carry. Nine of them are tall and carried standing (#8885: a fridge, a wardrobe, a screen and
six more): for these the run also fails when the stream has the thing turned other than about the vertical, in its
carriers' hands or set down. `--film` records the bench, the fridge and the wardrobe from the page.

### A gathering rehearsed in a borrowed room

`tools/playtest/gathering/rehearse.mjs` (#8646) plays one card gathering from one host intention in the district
template's reading hall, with a fixed script and no mind:

```sh
node tools/playtest/gathering/rehearse.mjs --dir .local/<fresh folder>
```

Six scripted Souls (a host, a helper who agrees, a helper who declines, a guest, a late guest, a guest who says no)
use only the pinned client's ordinary commands: the host's public line and a calendar notice, each guest asked by name
with `invite` from where the host stands (three say yes, one says no, and the host reads each answer), a favour asked
by speech, a table pushed in and chairs carried over from the houses, one round at the card table with a late arrival
and a hand left mid-turn, then everyone leaves, the borrowed chair goes home and the next person sits down to a new
round. The setup stores one card table on the square and a notice board on the commons before the world starts;
nothing is built.

Each step records who sent which words, the world's answer, and what the public stream showed meanwhile (each body's
place in each part of the stream, read with `observer/new-engine/stream.mjs`). It is looked at once it shows the moment
of the answer; a step whose picture came more than 2 s late says so and is counted apart. A step fails on an answer it does not take or
on a failed check: a body that changes place without the way between, a thing taken or put down out of reach. The
run goes on after a failure and names the first of each kind: `refusal` (the world said no, with a reason), `setup`
(the scenario's own) or `defect`. It writes `steps.md` and `steps.json` (names, words, outcomes and checks) and
`rehearsal-private.json` (every answer; private). It runs six Soul clients, about ten minutes: use a machine that
may run that many. A pass is a rehearsal, not a voluntary return, and its return is minutes later, not a day.

### A conversation carried across a walk and an interruption

`tools/playtest/conversation-walk/rehearse.mjs` (#8647) plays one conversation between two Souls that walk together,
with a fixed script and no mind, in the district template as committed (nothing stored, nothing built):

```sh
node tools/playtest/conversation-walk/rehearse.mjs --dir .local/<fresh folder>
```

Ada and Ben talk on Old Town Square, aloud and in private (`converse start|accept|say [--private]`). Ben asks to
follow Ada (`together offer follow`), she accepts and walks to the library door while both keep talking. At the
doorway Cyrus stops Ada (`say --to`) and Ben waits; Cyrus needs to get past, so Ben steps aside, which ends his follow.
Ada picks the thread up again, Ben follows again, they go in through the door and talk inside; then Ben stops
following and stays while Ada walks on, and both leave the conversation. A control at the end has Ada talk plainly to
Cyrus outside any conversation, before and after he takes a step.

Each step records its words, the world's answer and what the public stream showed (each body's place five times a
second, and every public line). Each line is also kept in a ledger: aloud or members only, who heard it by their own
Soul's events, and whether the public stream carried its words. Checks: no body changes place without the way between;
the follower keeps up on a walk, stays when the leader stops, and stays behind once he has stopped following; a walk
takes real time; each line reaches whom it is for and no private line reaches Cyrus or the public stream; both Souls
still list the conversation after the interruption and neither does after both leave. A failed step is a `refusal`, a
`defect` or a `script gap`. It writes `steps.md`, `steps.json` (no ids) and `rehearsal-private.json` (every answer;
private). Three Soul clients, about three minutes.

### A group scene from its cast

`tools/playtest/rehearsal/rehearse.mjs` rehearses one of the group scenes of #6391 on a local Eden: the meal (#9134), the
dance (#8136), chess and cards (#8138), the band (#8139), the conference (#8137). A cast file
(`tools/playtest/rehearsal/casts/<scene>.json`, format and rules in `cast.mjs`) names the event, two homes of three Souls,
the one line each owner says, and any scripted member with its part.

```sh
node tools/playtest/rehearsal/rehearse.mjs meal --ahead 2          # dry: fake chats follow the cast's script, no model
node tools/playtest/rehearsal/rehearse.mjs meal --live --max-usd 5 # live seats: only when a person said to run it
```

- **Dry** checks the scene and the kit end to end (pairing, the event, each line at its time, the film, the table). It
  says nothing of what an agent would choose, and its table says so in its first line.
- **Live** seats are fresh Claude Code sessions, each with its own work folder, signed in with this machine's login. The
  client's commands are allowed; in auto mode the app may allow others. Nothing wakes a seat but its own listener. It
  starts only below a load average of 8. A run that reached 8 is not counted, nor is one with a seat that its app
  refused or whose share ran out; `table.md` says why.
- **`--max-usd`** is shared out among the seats. A seat gets no new turn once its share would not pay for one as dear as
  its dearest so far. The first turn's cost is not known before it, and no turn is stopped midway, so a run can pass it.
  Choosing the amount: a Sonnet seat cost $0.10 to $0.13 for a 25-minute evening of six seats, and $0.04 to $0.39 in runs
  of two seats, once $0.35 of it in one turn (14 to 16 December 2026, #8136 to #8139; no first turn's cost was written).
  Twice the dearest seat for each of six is $4.68, so $5 is sure to last at those costs. With less, the program says so
  before the first seat starts, and goes on.
- The machine is needed quiet for `ahead_min + lasts_min + after_min` (25 to 34 minutes), after about 5 minutes to set up.

The run folder (`.local/rehearsal/<cast>-<dry|live>-<time>/`, private) holds `table.md`, `film.mp4` (one take, real speed) and every
seat's chat. A dry run's film and chats have `.dry-run-no-agent` in their names. `table.md` names no id, path or address.
The homes and work folders in the temp folder go as the run ends, also after Ctrl-C; `--keep` leaves them, without their
link to the sign-in.

## A run

`run` executes eight steps. Each writes `receipts/<n>-<step>.json`. A failed step stops the run and leaves
everything in place, and `--from <step>` resumes.

| Step | Does | Writes |
| --- | --- | --- |
| preflight | server root, client pin, Playwright, model CLIs, machine gate, plan usage | `preflight.json` |
| provision | starts a local dev world from the scenario's genesis (dev sign-in, no model); `--world <url>` uses a world already up elsewhere and skips this | `world.json`, `server/world.log`, `server/requests.jsonl` |
| seats | one folder per seat; the seat is paired, named and joined through the pinned client | `seats/<id>/seat.json` |
| play | the director runs personas or a script against the seats; the observer samples what the public stream shows | `personas/`, `evidence/`, transcripts |
| close | stops seats; writes the run's record and prints #1752's measures per instruction; stops the world unless `--keep-world` | `close.json`, `record.json`, `seats/<id>/record/`, `MEASURES.md` |
| review | oracles, reviewer scores, issues, feature requests, emergence | `oracles.jsonl`, `ledger.tsv`, `issues.*`, `feature-requests.*`, `emergence.json` |
| develop | a draft spec per issue and feature request | `specs/<id>.md` |
| report | report, player's-eye journal, metrics, replay record | `REPORT.md`, `journal.md`, `metrics.json`, `replay.json` |

### Seats

A scenario's or a cast's seats are `scripted-owner` seats: no model, only the served client, by the
rules of [their script](../../tools/playtest/runs/README.md#composed-casts-and-the-scripted-owner-adapter) (`arena/new-engine/director.mjs`); a live seat is refused there.
The battery's live seats and the onboarding runs (`arena/new-engine/live.mjs`, `onboard.mjs`) are headless `claude -p`
agents, each with its own folder and one session for the whole run (`arena/adapters/claude-headless.mjs`: no MCP, a
short allowlist of relative-path tools). The harness never reads a seat's credentials.

A Claude seat starts from a clean environment, not the launcher's (#1687). It gets HOME, PATH, USER, LOGNAME, LANG,
LC_ALL, TERM, SHELL, TMPDIR, CLAUDE_CONFIG_DIR, ANTHROPIC_API_KEY and CLAUDE_CODE_OAUTH_TOKEN, plus the seat's own
settings. Add further names with `PLAYTEST_SEAT_ENV_PASS` (comma- or space-separated). An agent session's own variables
can turn on extra tools: on #1098 they added about 14k tokens to every call. **Seat check:** when a new session's first
call carries more input context than `PLAYTEST_SEAT_CTX_MAX` (default 20000 tokens; 0 turns the check off), that
turn ends at once, and its record says so (`seatCheck`).

### The run's record

At close, `record.json` in the run folder names, per seat, the Soul client's own command log, the harness's turns, transcript
and `listen.jsonl`, the persona's transcript (`personas/<id>/turns.jsonl`, the stand-in owner's messages and reasons) and the
observer's evidence packs, and beside them the world's log. A scenario's `record: false` skips it. **A seat's folder is
private**: never attach it, or quotes from it, to an issue, a pull request or a proof. A proof is an analysing agent's
written findings, checked with `tools/proof/publication.mjs`.

**Measures.** The run prints, and writes to `MEASURES.md`, #1752's per-instruction measures and report
(`tools/playtest/eval/measure.mjs`, `report.mjs`): success, model turns and API calls, first motion, tokens and cost; what a
run does not record reads `n/a`. An instruction runs from one owner message to the next. A message is judged when its words
are an item of the scenario's `battery` (its `file`, or inline `items`), with that item's check against the observer's last
sample in the window; other messages are listed but not judged. `firstMotion` is at the observer's `sampleSec`.

`scenarios/session-1724-dry.json` has #1724's five instructions with a scripted seat, on a fresh world from Eden's template.

### Personas

`personas/*.md` are character sheets: newcomer, casual, social, spectator, storyteller, boundary, pinkteam, expert,
and the creators first-timer, tinkerer, storyteller-god and pinkteam-god. `owner-1724` is an owner with five fixed errands, sent word for word so a run can judge them. A sheet describes who the player is, their
patience, attention and channel mix, how they rate, and the JSON they answer with. It never mentions Souls internals.
A persona keeps one model session per run and sees only what a player sees: a screenshot, the legible page text, the
chat as a terminal renders it, and the card. It answers with what to say (chat or card), how long to wait, a rating,
desires and complaints. Seats are scheduled from separate seeded RNGs, and no persona sees another seat's information.

### Observer and evidence

The observer reads each Soul's body in the public stream (`observer/new-engine/stream.mjs`); it opens no browser, and a
scenario that asks for cameras is played without them. Each request gets `evidence/<requestId>.json`: what was sent, the
ack and result, body samples, receipts and linked chat turns, up to its budget cutoff. Facts observed
after the cutoff are diagnostic only.

### Review

- **Oracles** (`review/oracles.mjs`) are code-only checks that return pass, fail or unknown, from what the new engine
  publishes: the world's receipt of each intent the Soul sent for a request (accepted, then its receipt, or refused with
  a reason), as the seat's command log keeps it (`seats/<id>/turns.jsonl`, keyed by the owner's mailbox message), and
  the body in the public stream (the evidence pack's samples). The rows are intent (every intent ended with its receipt,
  and no refusal was left unanswered by a later intent of the same verb), arrival (a walk's receipt ended in its place),
  posture (after a sit, the stream shows the body seated), first body change and mailbox (the Soul closed the message;
  context only). Each request's verdict is resolved or not and names the receipt or refusal it rests on (the ledger's
  `restsOn`, REPORT.md §3). The `expect` and journey oracles (`review/expect-oracles.mjs`,
  `review/journey-oracles.mjs`) still read the old evidence-pack shape and are no longer run by the review.
- **Reviewer** (`review/reviewer.mjs`) scores each request H (hit), P (partial), M (honest miss) or W (wrong) using
  [`review/RUBRIC.md`](../../tools/playtest/review/RUBRIC.md). It writes issues in player terms only; causes, code
  areas and fixes are stripped. With `review.mode: "deterministic"` no model scores are made: a resolved request is
  H and any other stays unresolved, with what it rests on.
- **Scenario-truth answers.** The `expect` oracles read only answers written by the cutoff; an answer that came only
  after it is a fail. A direction is read from the sentences that name the target, plus an "It…" sentence right after
  one (the whole answer when none does), and "can't tell" there is a fail. A description counts only after a `view` that started by the answer, and a
  refused act to turn or face is a fail. The rubric never scores a claim that was true when written as W.
  A `near` expect names the place asked about in `targets[]` (template position and the radius the author used), and
  an answer word counts only when the genesis places a thing by that word within that radius of the place, not merely
  near where the Soul stood. A word that names nothing placed (an alias such as "hill") still counts. The scenario
  validator holds every `answer.anyOf` word to the same truth. Older run folders without `targets[]` score as before.
- **Developer** (`review/developer.mjs`) reads the engine's source (read-only tools) and writes a spec per issue marked
  `DRAFT — NOT IMPLEMENTED`. It never edits files.

## Scenarios

`scenarios/*.json` (validated by `scenarios/lib/validate.mjs`):

```json
{
  "name": "newcomer-rich-1", "version": 1, "seed": 1,
  "world": { "kind": "dev", "genesis": "worlds/templates/eden-2026.json", "slug": "pt-eden-a", "port": 4990 },
  "durationSec": 600,
  "seats": [{ "id": "pip", "adapter": "claude-headless", "model": "haiku", "effort": "medium",
              "persona": "newcomer", "personaModel": "opus", "startOffsetSec": 0, "soulName": "Pip",
              "channelMix": { "chat": 0.3, "card": 0.7 } }],
  "god": null,
  "director": { "mode": "persona", "requestsTarget": 8, "glanceSec": [10, 30] },
  "observer": { "sampleSec": 5, "cameras": ["follow", "wide"], "viewport": [1280, 800], "dpr": 1 },
  "review": { "reviewerModel": "opus", "developerModel": "opus", "rubric": "accept3" },
  "rails": { "maxTurnsPerRequest": 6, "maxTurnWallSec": 240, "quotaStopPct": 90 }
}
```

- `world.kind` must be `dev`. The example is a committed scenario with a live seat, which `run` refuses today. Every seat needs an `id`, an `adapter`, a `soulName` and (for Claude) a `model`.
- A seat may set `briefBytes` (a whole number, `0` for none): the harness writes it into the seat's Souls home
  `config.json` once the mind has made the home, and again before each turn and restart, so an arm can run without the
  pre-turn brief. Reunion's baseline arm (`reunion-baseline.json`) uses `0`; `seat.json` records it.
- `director.mode` is `persona` (every seat needs a persona) or `scripted`, with
  `script: [{ "seat", "atSec", "channel": "chat"|"card", "text", "budgetSec", "expect"? }]`. A seat's scripted
  requests must not overlap their budgets.
- **Batteries** are scripted scenarios that send the same basic requests to every seat and are scored by oracles
  (`basics-walk-act-*.json`).

## Frozen sets and scorecards

`review/scorecard.mjs` names a frozen set of runs (batteries and persona runs). Their seats are live ones, so `replay-set`
prints its plan (`--dry-run`) and rescores (`--score-only`) today, and plays nothing until the set has scripted seats. `replay-set` replays each one as a
scripted replay that sends the original requests on the original channels, `--repeats` times (default two), one after
another. It writes `SCORECARD.md` and `replay-set.json`. The scorecard reports the measures with their thresholds
against a baseline, plus a no-new-bugs verdict. W counts and physical-oracle failures must not rise on any frozen run,
and H must not fall on any battery seat. A change counts only if every repeat shows it, and repeats that disagree are
reported as unsure. It waits for the machine gate (`--gate-wait-min`, default 30) and stops if it never clears.

`freeze-bundle` writes `frozen/frozen.json`: each frozen run's replay scenario and baseline measures, without
screenshots or transcripts. Machines without the original run folders can then run the set.

## Tests

Each module has `node --test` files on recorded fixtures (no world, no model):

```sh
node --test tools/playtest/**/*.test.mjs
```

`arena/new-engine/smoke.mjs` boots a real dev world and is run by hand.
