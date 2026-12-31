# The director: several Souls from one long-lived session

One owner keeps several Souls alive in one world for days or weeks from a single agent session. How it works is built
and taught by the Soul client itself: `help director`, `help director-turn`, `help director-together` and
`help director-notes` ([soulsimulation/soul](https://github.com/soulsimulation/soul), `src/help/`). This page keeps what
was decided and the one design that is not built yet.

## Decided

- **One home, one listener, one director**, and the default is a dispatcher with a fresh, short-lived helper per Soul
  turn. **Abandoned: a long-lived helper per Soul that holds its own listener.** Its context grows for days, it dies with
  the session and cannot be brought back, and five listeners repeat what one does. **Not the default: one session that
  carries all Souls in its own context**; it stays as the fallback where the harness has no helper agents.
- **Souls coordinate through the world, not through the director.** Calendar items, invitations and speech. The
  director may give one Soul its owner's wish; it never writes a script of acts for several Souls. A scene that must hit
  its marks to the second is a scripted take, and that is another tool (`tools/film/launch-video/scene.mjs`).
- **Film afterwards, from the world's history.**
- **Reflexes, on the owner's yes.** A Soul may accept a named kind of offer from a named cast-mate with no turn. The
  owner allows this per pair and kind. It is never offered for Souls outside the cast: near is not consent.
- **Any fresh session that reads the home is the director.** Its notes are a file in the home. A crash, a full context
  or a closed laptop loses nothing.

## One copy of the world for several Souls (#6444)

A measurement and a design of 28 December 2026: an owner asked for fifteen Souls. Not built, but for its first step:
`find`'s index is let go after ten minutes with no search. Measured on a local world of the whole Eden template (10,427
rows, 503 kinds), one home, fake minds, with the client's
[shared.mjs](https://github.com/soulsimulation/soul/blob/main/tools/client-eval/director/shared.mjs).

Each Soul has a process and a copy of the world of its own, about 320 MB. About 6 MB of that is the Soul; the rest is the
world, held again.

**The deciding measurement: two Souls on one copy, against two processes.** `reads` is a model: one saved copy, loaded
once, and each Soul's `look` made from it by the client's own readers. It has no socket and no sync. Two runs, 40 looks each.

| Souls | A process each: memory | One copy: memory | `look` p50 / p95, separate | One copy, one after another | One copy, all at once | Longest hold of the loop, one copy |
|---|---|---|---|---|---|---|
| 2 | 593 to 595 MB | 304 to 317 MB | 12 / 15 ms | 12 to 13 / 15 to 16 ms | 22 to 24 / 28 to 29 ms | 45 to 72 ms |
| 5 | 1.5 GB | 320 to 333 MB | 12 to 13 / 15 to 16 ms | 12 to 13 / 16 to 20 ms | 36 to 39 / 63 to 73 ms | 82 to 127 ms |
| 10 | 3.0 GB | 351 to 356 MB | 13 / 16 to 17 ms | 13 / 17 to 18 ms | 70 to 74 / 121 to 135 ms | 125 to 245 ms |
| 15 | 4.4 to 4.5 GB | 383 to 388 MB | 12 / 15 ms | 12 to 13 / 17 to 18 ms | 95 to 97 / 176 ms | 183 to 233 ms |

One more Soul on the same copy costs 6 MB in the model. `look` is as fast as in its own process, until several Souls
ask in the same instant: then they stand in line. **A trap:** the client's readers keep their last result for one kinds
object. With a kinds object for each Soul, two Souls undid each other's work at every look: 21 ms instead of 12. Souls of one body kind must be given the same object.

**Three ways compared, at fifteen Souls**

| | Memory at 15 | What one crash takes down | Effort (estimates) | The constraint at risk |
|---|---|---|---|---|
| (a) One process, one thread, one copy; each Soul a part of it | about 0.6 GB; 0.9 GB as two processes of up to eight (estimates: 320 to 385 MB, and 12 to 16 MB for each more Soul) | An error in one Soul's part: that Soul, if caught at its edge. Memory run out or a fault in Node or the library: every Soul of the process, which starts again from the saved copy in about 1 s | about 29 h | "one Soul's crash does not stop another" |
| (b) A process a Soul, the immutable part shared as bytes | about 4.3 GB (estimate: at most 38 MB saved for each Soul after the first) | One Soul | 15 to 20 h, and a library build with shared memory | none, but it does not reach the goal |
| (c) One process, a thread a Soul, each with its copy | 3.4 GB looking, 3.8 GB walking (measured) | A thrown error: one Soul. A fault in Node or the library: all | about 8 h | the same as (a), for a quarter of the saving |

(b) saves little because what is large is JavaScript objects (decoded records, rows, index), and neither a mapped file
nor a `SharedArrayBuffer` can hold those: only the library's 33 MB and the kinds' 5 MB are bytes. Reading everything
from bytes would mean writing every reader again. (c) works today with almost no change, but each thread decodes the
world again. It also cannot start in a home whose path is long: the socket is then reached with `process.chdir`, which
a thread may not call. A fourth way, a process for the world that small Soul processes ask, was set aside: `daemon.mjs`
reads the copy's rows directly in 94 lines, and each would become a wait.

**Recommended: (a), with the number of Souls in a process as a setting.** With 1 it is today's client. The proposal is 8:
fifteen Souls are then two processes and about 0.9 GB instead of 4.8 GB, a fault takes down at most eight, and a ninth
Soul is never refused, it starts the second process. One thread for all fifteen is not proposed at first. Walking all at
once they would need between about 10 s and 55 s of it a minute (both estimates): the loop time counted, 1.4 s for the
world's frames once and 0.6 s for each Soul, and all CPU counted as if it were the loop's.

**How it is built**

- **A world part, one a process and world:** the copy, its sync and the entries applied to it, the rows, the kinds, the
  search index, and the saved copy's writer.
- **A Soul part, one a Soul:** its login, its own gateway socket, its Unix socket and lock, intents and receipts, events,
  queue, listener, wakes, plan and schedule. Commands, names and `--soul` reach the same Unix socket as today.
- **One saved copy on disk per world and home.** Today there is one per Soul (11 MB each in Eden, in its runtime
  folder): the issue took it to be shared already. One process writes it, under a lock; any may read it.
- **A Soul reads the shared copy only while it is that Soul's own view.** The world keeps some things from some Souls:
  what is in a closed container, and fields with an audience ([audience.md](../../v2/docs/audience.md), rule 3). The
  fifteen copies had equal roots each time they were read, but that is this world on that night, not a rule. So each Soul
  goes on receiving its own stream. One Soul's stream feeds the shared copy, and an entry is readable by another Soul
  only once that Soul's own stream has brought the same entry. A Soul whose stream or roots differ leaves for a copy of
  its own at once, and may come back when its roots are equal again.
- **An error stays in its Soul.** Every callback of a Soul part runs under that Soul's name; an error that nothing
  caught ends and restarts that part alone. When the process itself ends, each Soul's state is on disk as today: an
  intent's sequence is written before it is sent, and nothing sends it twice.

**Tasks.** Ceilings in agent-hours, 29 h. T1 to T4 change nothing an owner sees. T3 and T4 were sized by their
`let`s alone: count again before either starts, and split it if it does not fit its 4 h.

| Task | What | Ceiling | Must not break |
|---|---|---|---|
| T1 | The world part in a file of its own, still one Soul a process | 4 h | Entries applied and compared as now; `status`'s counts; `look`'s time |
| T2 | One saved copy per world and home, one writer | 3 h | A damaged or foreign file is set aside, never read; a Soul whose view differs never reads another's |
| T3 | The seven files beside `daemon.mjs` hold one Soul's values in an object, not in the module (17 `let`s; with bound references about 147 names) | 3 h | Every command's answer |
| T4 | `daemon.mjs`'s own state (73 `let` lines, about 113 variables, and about 68 constant maps, sets and lists) in a Soul part that can be made twice; no `process.exit` inside it | 4 h | The order of a stop: last writes, lock, answer; no intent sent twice |
| T5 | The rule of whose view is read: feeder, take-over when it leaves, a Soul's leaving and coming back | 4 h | No Soul reads what the world keeps from it, tested with a closed container and a field with an audience |
| T6 | The host: takes a Soul on, lets one go, starts the next process at the limit; errors kept in their Soul | 4 h | `quit` stops one Soul; one login, socket, queue and listener a Soul; two chats with different Souls (#6438) |
| T7 | Upgrade, Away, `cast` and `doctor` know a process of several Souls | 3 h | The upgrade's hand-over loses nothing (#6436); the automation contract, word for word |
| T8 | Proof at fifteen in Eden, then the setting goes from 1 to 8 | 4 h | The switch waits for: under 1.2 GB; `look` p95 under 0.5 s with all asking at once; one Soul's error and one process killed, with nothing lost |

**The size at which it is worth building:** from ten Souls of one home in one world, because #6437's ten still started
and answered in about 4 s on 2.1 GB and #6207's five ran their live hour without it, while at today's 320 MB each ten
take 3.1 GB and fifteen 4.8 GB, nearly all of it the same world.

Not measured: the shared copy with real sockets and sync (T8), a world with something hidden from some of the Souls,
Linux and Windows, and a process that has run for days.
