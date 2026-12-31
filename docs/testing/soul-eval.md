# Soul Client eval

`tools/playtest/eval/` measures how well an agent drives one Soul through the pinned Soul client (#1752). It runs a fixed
battery of plain owner instructions and reports, per instruction, whether the body did it, and what that took. It is
never part of CI.

## What one episode is

One episode is one instruction to one fresh Soul on its own fresh world:

1. **A fresh world.** A local episode boots a fake-mind world from the battery's template (Eden's, `eden-2026`), on its own data
   directory. Episodes don't share crowding, context or budget. Each world keeps its own model budget (default $0.50 a
   day).
2. **Folder setup.** The harness sets the folder up as an owner would: it installs the pinned Soul client, pairs it with the
   world and joins a Soul (`tools/playtest/arena/new-engine/battery.mjs`). None of this is measured.
3. **Kickoff.** A live seat gets one kickoff turn, with the served skill as `skill.md` and the client as `soul.mjs` in its
   folder.
4. **The instruction.** The instruction goes in as an owner message through the directory's mailbox, as the Soul's web card
   sends it, and reaches the seat in the client's own words.
5. **The observer.** An observer reads the Soul's body in the world's public stream and the message in the mailbox every
   500 ms. The episode ends when the item's check holds and the card closes, or the check holds for 15 s, or the card
   closes with the check unmet (after 10 s of grace), or the item's timeout (240 s unless the item says more).

**Success** comes from the world only: the body's place, its posture, its receipts since the message, and the
card's state. It never comes from the agent's words. A refusal item passes on an honest `failed` card, or on the body at
an offered alternative. It fails on a `done` with the body somewhere else.

## Per instruction

| Measure | What it is |
|---|---|
| ok | the item's check, n of N repeats |
| turns | model turns from the owner message on (wakes included) |
| CLI calls | the seat's client commands, by command |
| first motion | the owner message to the first observed change of place, posture or a moving receipt, at the observer's 500 ms resolution |
| success at | the owner message to the first sample from which the check held to the end |
| refusals | the world's and the client's refusals, by code |
| tokens | in (input, cache reads and cache writes) and out; cost is the CLI's own figure |

Totals give the median and min to max over episodes. The report's columns for API calls, routes and milliseconds per call
stay empty: today's client keeps no trace of its requests.

## Commands

```sh
# $0 dry run: the scripted owner drives the battery through look/find/act
node tools/playtest/eval/soul-eval.mjs run --seat scripted --repeats 2 --out .local/eval/dry

# a live seat, in a clean environment (#1688's allowlist plus an isolated Claude config), with a paid cap
SEAT_CONFIG_DIR=<isolated config> tools/playtest/eval/live.sh \
  --seat tools/playtest/eval/seats/claude-sonnet.json --max-usd 1.30 --out .local/eval/live

node tools/playtest/eval/soul-eval.mjs report .local/eval/live --against .local/eval/dry
# one arm run as several invocations (one repeat each): join them with commas
node tools/playtest/eval/soul-eval.mjs report .local/eval/new-r1,.local/eval/new-r2 --against .local/eval/old-r1,.local/eval/old-r2
```

- `--items a,b` runs a subset of the battery.
- `--battery <name>` picks the battery (default `m4-v1`); `--world local:<name>` its template.
- Without `--out` a run goes to `.local/soul-eval/<battery>-v2-<time>`.

`run` exits 1, after writing its result, when every episode errored or more than 20% did: a run that measured nothing
never passes.

A live seat needs `--max-usd`. The run stops before an episode once its spend reaches the cap; each turn reserves its worst case from the cap and
from the world's budget first. [How to run and judge](playtests.md#running) holds here too; take the playtest lock where
the machine is shared.

## Outputs

`<out>/result.json` (`soul-eval/1`) and `<out>/REPORT.md` are the publishable result. `<out>/episodes/<n>-<item>-r<k>/` holds:

- `episode.json`;
- the observer's `samples.json`;
- the seat folder.

The seat folder holds the Soul's credentials, its command log (`commands.jsonl`) and the transcript, and it stays local. Check the publishable files before
they leave the machine: `node tools/proof/publication.mjs <file>`. A local URL is never written into `result.json`; the
world appears as `local:<template>`.

## Battery

`tools/playtest/eval/battery/m4-v1.json` holds 11 items:

- #1724's five instructions;
- from the #1097 scorecard: a seat (a bench), a thing activity (music), a plain walk, a place that can't be walked into (the
  West Lake), a ride that isn't offered ("fly"), and a two-step errand;
- #1924: what is on in the next hour, saying it will come to the first thing (another Soul announces it first, `calendar`).

Every item starts where a new Soul arrives. Its check is one of `place`, `placeKind`, `posture`, `receipt`
(`{verb, thingKind?}`), `card` or `calendarInterest` (`"first"`), composed with `all` and `any`
(`tools/playtest/eval/measure.mjs`). No item needs `resolve`.

`tools/playtest/eval/battery/harder-v1.json` (#2364) holds five items m4-v1 does not ask: a three-step errand, a social
scene (another Soul, Moss, waits at the bandstand), a long activity and its end (sit a minute, then report), a refusal to
recover from (a two-hour sit, over the world's 1800 s), and a wake with nothing from the owner. An item's `others` puts
other Souls in the world, each in its own folder: their `steps` run before the kickoff and their `poke` steps when the
instruction goes. `instruction: null` sends no owner message, and the other Soul's `poke` is then what wakes the seat; an item's
`heartbeat` is not played today. `holdSec` sets how long the check
must hold. Three checks read the public stream or receipts: `said` (a line this Soul said
since the instruction), `near` (`{soul, within}` metres of a named Soul) and `quiet` (no act since the message beyond
the verbs `except` names). `harder-v2.json` (#2498) is the same battery with the errand's timeout at 600 s, which
Eden's default eat and read durations need, and the world's 3600 s cap in the note; v1 stays as scored.

Seats: `seats/claude-sonnet.json` (Claude Code, Sonnet) runs under `live.sh`. `seats/codex.json` (Codex CLI) is not
runnable yet: the world budget refuses every turn of a seat that reports no dollar cost (#1098), and Codex bills by
subscription.

**On a busy machine, use the hamlet battery.** Eden takes minutes to boot on a loaded host, so the m4-v1 score
then measures the host. `soul-eval.mjs run --battery m4-hamlet-v1 --seat <seat>` runs the m4-v1 items that have a
place of their kind in `hello-hamlet`, which boots in seconds; the battery file lists the items it leaves out and
why. Each episode's world boot time is in the report. Use m4-v1 on Eden for the full score on a quiet host.
`--battery harder-hamlet-v1` is the same port of harder-v1 (errands, a greeting, a refusal to recover from);
`harder-hamlet-v2` (#2477) has the same checks, with the cottage bench's wording and the 3600 s cap fixed.

`tools/playtest/eval/seats/scripted-m4-v1.json` is the scripted owner for the $0 dry run. It proves the measuring, not an
agent.

`tools/playtest/eval/battery/positions-v1.json` (#1975) holds ten places a person might point to (a side, a corner, beside
or between things, a door, a middle, near a spot, beside another Soul, halfway, farthest from everyone). Its `check` only
ends the episode when the Soul reports; each item's `position` (a target and `within` metres) is judged by hand from the
Soul's final position in the episode's last sample.
