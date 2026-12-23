# Archive and restore a world

A current creator can archive from the world page, in God Mode's **Forsake world**, by typing the exact world name and selecting **Archive world**. A directory with no archive initializer (`DIRECTORYD_PLACEMENT` unset) refuses `archive-unavailable` and changes nothing. While Souls of other people live in the world (unretired and paired for it under its name, instance or an alias, or brought over for it and not yet paired, held by another account; the operator's test Souls do not count), archive is refused `archive-others-live-here` with their count: the creator hands the world on, or waits until they have left. The creator's own Souls do not count. An offered or accepted unfinished handoff must finish or be cancelled first. A pending answer is not a completed archive: **Check archive** reads the same operation. Each ask runs that same request again on the machine's host agent, and an ask after a run that was refused is answered `409` with the name of the step that stopped it (`archive-stop-pending`, `archive-address-occupied`, ...) until a run succeeds (#7507). Every step of a run has its own deadline (a systemd command 240 s, a state read 15 s), so a run ends and the next ask says how: `archived`, or that refusal; a bare pending means only that the first run has not ended yet. The world is omitted from the public list while the operation is pending; the name and aliases stay reserved.

The existing finite placement initializer installs a root-owned restart fence, stops both the world and its gateway, verifies both stopped (inactive, or failed with no process), and publishes a named archive refusal at its known addresses. It then commits `archived` on the same conditional row as ownership. It never deletes world data, Souls, accounts, logs, checkpoints, retained history or the immutable name. An interrupted operation retains its request and can be retried.

## Operator command

On the installed Souls machine that holds the world, an authenticated root operator runs the following commands.
`<world-name>` is the world's exact name: for a restore, as the first command lists it.

```sh
node /usr/local/lib/souls/ops/archive-world.mjs list
node /usr/local/lib/souls/ops/archive-world.mjs archive <world-name>
node /usr/local/lib/souls/ops/archive-world.mjs restore <world-name>
```

### Archive

For a world its creator cannot archive, one that crash-loops for example. It is the archive the creator's button begins: the same mark on the same row, the same request, run by the same oneshot, and undone by the same `restore`. The first call only looks. It says what will happen (the world leaves the list, its addresses say archived, the world and its gateway stop, every Soul in it goes offline where it is, no Soul is retired, nothing is deleted), how many Souls live there, other people's and the creator's own, that nobody gets a notice, and how to undo it. It changes nothing and gives the command that begins it, with the number of Souls it just told, `<n>`:

```sh
node /usr/local/lib/souls/ops/archive-world.mjs archive <world-name> --confirm <world-name> --souls <n>
```

The exact name without the number is refused `archive-confirmation`. The Souls are counted again right before the row is marked: a number that is not true any more is refused `archive-souls-changed`, with the new plan and its command. A Soul that comes in between that count and the mark, a moment later, is stopped with the others and comes back with the world. The directory must be running, since only it can count them (`archive-souls-unknown`: also while it is still starting, or cannot read which world is which).

**Nobody is told.** The creator and the Souls' owners get no notice; their agents only report a lost connection. Write to the creator before you archive, and to the owners of the other people's Souls. The command gives their number, not their names.

**Before you archive a world that does not start:** it can be archived, but not restored until it starts again. A restore runs the build the world had when it was archived, and refuses a world whose pin was changed since (`archive-data-mismatch`). So a world that this build cannot start stays archived, with all its data. See "A restore that fails".

It refuses before anything changes: a wrong or missing confirmation (`archive-confirmation`); a name of no world (`world-missing`: an alias is not a world's name) or of several, or whose address leads to another world (`archive-name-several`); a world already archived (`archive-already`); an unfinished creation, handoff or restore (`archive-world-starting`, `archive-handoff-pending`, `archive-pending`; an offered handoff counts until it expires, seven days); a world whose folder is not on this machine (`archive-not-here`); one without the data a restore checks (`archive-data-missing`, with what is missing: a world that never ran far enough to write its log is one); and while a release runs (below).

**A release and this command keep apart by one lock,** `release.lock` in the worlds' root. A release holds it whole while it moves worlds, pauses new ones, rolls back or reseeds: `archive` and `restore` are then refused `archive-release-running`, and nothing has changed. They hold it shared from just before their first change to their answer, at most about seven minutes, and a release that starts meanwhile is refused `release.running` and is run again. If the command ends before the oneshot does, a release's placement still waits for `souls-place.service` itself. `archive-release-halted` means a release died in its pause of new worlds: end it first with `release.sh placement <sha> run`. `archive-release-unknown` means the lock could not be asked for. A release from 0.197 or older takes no lock, so while one of those runs, or its rollback, do not use these commands.

The command waits for its own result: at most 240 seconds for the oneshot and 90 more. When the archive has not ended it answers `archive-unfinished` with the steps that are `done`, those still `open`, and `unseen`, those it could not look at and why (`archive-command-deadline`: systemd did not say in time whether that unit is stopped). It answers the same when the supervisor's answer to the mark is lost: `marked on the world list` is then under `done` if the mark was made, and the world still runs. The row stays marked and the fence, once set, keeps the world from starting. The reason is in the oneshot's log, which the answer names. Run the same command again: it goes on with the same request, and `restore` is possible once the archive has ended.

### Restore

The command reads only fixed installed configuration. It refuses non-root execution, an occupied address, mismatching identity or missing retained data. It queues the exact conditional request into the existing placement inbox and starts only `souls-place.service`; that oneshot serializes lifecycle operations. The command waits up to 90 seconds for its own result. A pending result means retry this same command; it does not authorize a second operation or manual metadata change.

Restore uses the world's existing pin, normal world startup and existing readiness observer. The existing clock catch-up contract applies. Known addresses remain archive tombstones until advancing readiness; route markers remain reserved throughout. A failed start, probe, publication or final conditional write re-installs the fence first, stops both units and re-tombstones the route. If the final write committed but its reply was lost, containment returns that same request to pending. If the Store is unavailable, the exact protected fence remains authoritative for physical startup; retry revalidates it and resumes the same request. A containment refusal requires operator attention; it is never a successful restore. Other worlds are untouched.

**A restore that fails.** The world's row says `archived` until a restore begins and `restoring` until one succeeds. A failed restore leaves the world as an archive does: fenced, stopped, off the public list, its addresses saying archived, its data untouched. `list` shows it as `restoring`, and `archive` answers `archive-pending`. The way out of `restoring` is the same `restore` again, once what kept the world from starting is mended; it goes on with the same request. There is no step back to `archived`, and none is needed to keep the world down.

Do not remove a fence, edit the list, re-fork, reseed, rename the world or repair its log as a substitute for retrying the bounded operation.

## Restart and backup

The authoritative archive phase, request generation and captured current-owner generation are fields of the existing `world-list` object, covered by the world-directory backup. Small root-owned fences and route receipts live under the installed placement metadata directory. The fences are readable by the Souls service group and writable only by root; both existing world and gateway unit templates test their exact instance fence before starting. Supervisor direct launch also checks the fence. A known or malformed fence refuses even during a Store outage; unrelated active worlds retain their existing valid pin-cache outage behavior.

The existing private placement-backup mirror carries the saved routes, immutable identity, content fingerprints and pinned build, with no raw tokens or world content. If a root receipt is absent after backup restore, the operator command validates that mirror against the durable row, protected topology, actual retained data/build and exact current addresses before reinstalling protected metadata. A forged or mismatching mirror refuses. Keep this mirror and the normal world-directory, log/checkpoint, text and account backups together; it does not replace them.

An archive is retained data, not deletion or a retention-policy change. This runbook does not authorize production operations.
