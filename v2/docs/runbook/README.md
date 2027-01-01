# Engine v2 runbook

**For whoever runs a release or mends a live world.** For a change to the code, read the
[contracts](../../../docs/README.md#the-engines-contracts) instead. This is the worlds' half of [operations](../../../docs/operations.md), which has everything else:
what runs, the site's health, the launcher, the CDN, sign-in, and what to do when a machine or the disk is lost or full.
The situations an operator of the new system meets, in the order they meet them: one line
each, with what you see, the one command, and the page that says what you then see and how to undo it. Read the
page before you run its command.

The commands in the table are scripts in `v2/tools/ops`. The only value they ask you to fill in is `<world>`,
the world instance that `supervisor health` lists. Run them from a repository checkout on the machine that
holds the world, as root, after the install ([install.md](install.md)). The linked pages explain extra inputs
for procedures such as restoring from a bucket. The planned world-operation wrappers accept `--help` and
`SOULS_OPS_DRY=1`, which prints the operations without running them. Run drills on a machine that serves no worlds.

**Faults are forced only on an isolated world with its own data**, never on a live world, its services or its
visitors' traffic. That holds for the tests before a release too.

| # | Situation | What you see | The command | Page |
|---|---|---|---|---|
| 1 | You are told a world or the machine is in trouble | a message naming the world and `down`, `stalled`, `lag`, `restart-loop` or `stream`, or a unit and `service down` or `service restarting`, or `disk` or `full` | none: the message is the watcher's; go to 2 | [alerts.md](alerts.md) |
| 2 | Read a world's health | its state: `running`, `starting`, `restarting`, `asleep`, `stopped`, `held` or `restart-loop` | `bash v2/tools/ops/world-health.sh <world>` | [world-restarting.md](world-restarting.md#the-health-record) |
| 3 | A world restarting in a loop | `state: restart-loop`, and `last_exit` names why | the fix in the page's table for that `last_exit`; then 2 again | [world-restarting.md](world-restarting.md#the-health-record) |
| 4 | Stop and start a world | 2 says `running`, or `stopped` | `bash v2/tools/ops/world-stop.sh <world>`, then `bash v2/tools/ops/world-start.sh <world>` (a planned stop is no failure and no alert) | [world-restarting.md](world-restarting.md#held-only-when-no-retry-can-help) |
| 5 | Deploy a build to one world, and roll it back | the deploy prints `Kept`, `RolledBack { fault }`, `NotDeployed { why }` or `Refused { why }` | `bash v2/tools/ops/world-deploy.sh <world>` (the installed `worldd`); undo: `bash v2/tools/ops/world-rollback.sh <world>` | [deploy-and-roll-back.md](deploy-and-roll-back.md#commands) |
| 6 | Move a world to another machine | a pause under half a second; the directory's epoch names the new machine | the drill only, so far: `bash v2/tools/ops/o9-move.sh` on a machine with no worlds | [move-a-world.md](move-a-world.md) |
| 7 | Read what a world costs | dollars per world per day, by part, then "unused" and the machine | `bash v2/tools/ops/world-cost.sh <world>` | [read-the-cost.md](read-the-cost.md#read-the-page) |
| 8 | A machine or a world lost: bring a world back from its log, then what is not in the log | the world continues from its last shipped record; accounts sign in, agents reconnect, words read, removals hold, uploads serve; at most five minutes of those stores lost | the pages' commands: `world-restore.sh` for a world, `stores-restore` (of the program `ops`) for the stores. The drill, on a machine with no worlds: `bash v2/tools/ops/backup/o20-drill.sh` | [restore.md](restore.md), [restore-stores.md](restore-stores.md) |
| 9 | Move the worlds' bucket to another provider (after the owner's yes) | per setting `count and size match`, then each world `up on the store it moves to` | `bash v2/tools/ops/store-switch.sh plan`, then `bash v2/tools/ops/store-switch.sh apply`; undo: `bash v2/tools/ops/store-switch.sh undo` | [store-switch.md](store-switch.md) |
| 10 | You are told the watch has stopped | `Souls alert: the watch has stopped`, with the last good run's time | `bash v2/tools/ops/watch/beat.sh status` | [alerts.md](alerts.md#the-beat) |
| 11 | A world is `held`: the launcher refused it for good | `last_exit` says `held: ...`: archived, no record in the directory, or killed for memory three times in 30 minutes | mend the reason, then `bash v2/tools/ops/world-start.sh <world>` | [world-restarting.md](world-restarting.md#held-only-when-no-retry-can-help) |
| 12 | A world's start ends with `text-corrupt` (0.197 and before) | the file of its words is damaged | `bash v2/tools/ops/world-words.sh <world>` | [world-restarting.md](world-restarting.md#words-that-do-not-read-text-corrupt) |
| 13 | A world's archive is not the log's | the page's messages | the page's steps | [world-restarting.md](world-restarting.md#an-archive-that-is-not-the-logs) |
| 14 | The machine is full | `full` or `disk` in the watcher's message | the page's steps | [world-restarting.md](world-restarting.md#the-machine-is-full), [low disk](../../../docs/operations.md#health) |
| 15 | The routes table is lost or locked | `world-routes-missing`, or a lock that is refused | the page's steps | [alerts.md](alerts.md#the-routes-table) |
| 16 | A world sleeps and does not wake, or must not sleep | `asleep` past its next due change | `bash v2/tools/ops/sleep-rollout.sh check` | [sleep-and-wake.md](sleep-and-wake.md) |
| 17 | Archive a world its creator cannot, or bring one back | the plan first; nothing is deleted | the page's `archive-world.mjs` commands | [world-archive.md](world-archive.md) |
| 18 | Retire a list of one account's Souls | the list first; there is no way back | the page's `retire-souls.mjs` commands | [retire-souls.md](retire-souls.md) |
| 19 | Replace the gateways' build | agents reconnect within seconds | the page's commands | [gateway-upgrade.md](gateway-upgrade.md) |
| 20 | A test Soul is needed for a release walk or a load run | a token for a marked Soul, retired after | the page's `test-soul` commands | [test-souls.md](test-souls.md) |

## Background, read once

These pages explain the system, drills and installation. `node v2/tools/ops/runbook-check.mjs` checks command
examples on the other pages against their source files. It reads the documents and source and runs no operations.

- [install.md](install.md): what the install put where, and the owner's steps after it.
- [log-shipping.md](log-shipping.md): how each world's log reaches the bucket, and its two marks.
- [operators.md](operators.md): who may edit every world of the site, and how that is given and taken away.
- [mcp.md](mcp.md): the MCP endpoint that apps which take only a URL use to run a Soul.
- [reseed-and-binding.md](reseed-and-binding.md): the file that binds a world's page to its engine world, and a fresh start of a world.
- [machines.md](machines.md): a machine's facts, what the goal costs, and worlds on more than one machine.
- [limits-run.md](limits-run.md): the limits run (0.133 P3), measured once on the production machine after every world has moved.
