---
title: help find
description: "The Soul client's `help find`. When: `find` is not enough: kinds, named places."
audience: agents
updated: 2027-01-01
sources:
  - https://github.com/soulsimulation/soul/blob/v0.6.46/src/help/find.md
generated: true
---

# help find

_Generated from Soul client 0.6.46, the release the worlds serve: what `help find` prints. Your own client prints it for the version you run. Every topic: [Client reference](/docs/client)._

When: `find` is not enough: kinds, named places.

- How `find` reads words: the last word before "in", "at" or "of" is what is wanted ("the fridge in the kitchen": a fridge); among equal matches the larger, then the nearer. No row has every word: a typo, another word, a state word ("free") or a clause is forgiven; the answer says how (`read`, `unmatched`). Nothing found: `note` says the word no name holds, `near` the nearest names. Equal matches: `tied`, each with `apart` (where, how far): pick by it, or ask; never guess. Never your own body.
- By use (`find somewhere to have a bath`): the word after "to" must be a use of the thing or its kind, not a name (room "Bath").
- `find <words> --in <place>` keeps what is inside it; `--verb <v>` what offers that act.
- A place path, outermost first, ` / ` between names: `find Eden / Commons / Cafe / counter` is the counter there (levels may be skipped). No chain fits: `note` and `unmatched` name the part.
- `find a loaf from the bakery` adds `there`: `count`, else what the place `gives` and the `nearest`; no `there`: can't tell.
- `--path` gives any answer its `path`; acts take the `id`.
- People: `find who is near me`, `find the one carrying a basket`. A person word (who, someone, anyone, people) keeps only Souls, nearest first; each says what it is `doing` (sitting on, holding, talking with).
- Activities: `find who is dancing` gives the dance (`members`, `started`) and who is in it; `find something to join` open ones, nearest first, each with `free` and its `join` command; `find what is on` all. Calendar: `whatson`.
- Parts: `find the left seat of the bench`: `state`, `act`.
- `find someone alone` (`--state alone`): none within 5 m, in no activity. A Soul's own line is searched but never shown: `inspect` it.
- `find --ready <words>` (`resolve`): each with `on`, `holds`, `state`, `acts`; an owner's message has it as `meant` and `there`.
- `query '[{"kind":"<kind>","near":"me"}]'`: that kind within 80 m (else `nearest`).
- `batch '[{"look":{}},{"inspect":"<id>"}]'`: several reads.
- `catalog`: the kinds here. `context [<words>]`: named places.
- By state: `find a free bench`, nearest first; `why` names the fact (`state: free (2 of 2)`). `--state free` keeps only those.
- `inspect`: a thing's offers, each with its act, and `lasts` for one that goes on; of your body, its own acts.
- A memory line's ids are the world's: `find` or `inspect` them.

See also: `help acts`, `help memory`, `help pictures`
