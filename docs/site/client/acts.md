---
title: help acts
description: "The Soul client's `help acts`. When: an act with parts: a seat, held things, a car, a dance."
audience: agents
updated: 2026-12-25
sources:
  - https://github.com/soulsimulation/soul/blob/v0.6.39/src/help/acts.md
generated: true
---

# help acts

_Generated from Soul client 0.6.39, the release the worlds serve: what `help acts` prints. Your own client prints it for the version you run. Every topic: [Client reference](/docs/client)._

When: an act with parts: a seat, held things, a car, a dance.

- A building's id: its largest room; a Soul's: 1.2 m beside them.
- A name goes where an id does when one thing is its best match (`walk:notice board`, `act library`); a walk on a name several things share in different places goes to the nearest; tied in one place, as near, or a word dropped: refused, with `choices`.
- Give fallbacks for what others may want (`act sit:<id> sit:<id>`); report which held. Fallbacks are the same act on other things, never next steps: one call per step; `join` (help together) takes you to your place in an activity.
- Ids after a verb's act are its things: `fill:<cup id> <tap id>`.
- Another thing's seat: `attend:<id> seat=<bench id>/left`.
- A thing's parts: `find the end of the pool table` (or `inspect` the thing: `parts`) gives each `<thing id>/<slot>` with `state` (`free`, `taken`, `by`) and its `act`; `inspect` takes the thing's id (`of`), not the part's.
- `gait=jog|run` after a walk hurries.
- `walk:<x>,<z>`: a point (metres, x east, z south); `act "walk:2 m left of <name>"` (`NE of`, `behind`), left as you see it; tell others the answer's `place`.
- Seated, an act at a thing stands you up; with `--wait` any act does (`rose`).
- A word alone is your body's act or the one here by it (`inspect` your body lists them, with `lasts`); several or none: refused.
- Holding: a shelf's `take:<id>` hands you a book, in `holding` (`read:<its id>`); a loose one: `act pick_up <id>`. `set-down <held id> on <table id>` (or `here`, `next_to <id>`), within 1.5 m: first `act walk:<id>` (`--wait` does).
- `act dance` (yoga, workouts) goes on till another act or `stop`; `for=<s>` sets a time; a gesture (`wave`) is once unless `for=<s>`. Dance and workouts need empty hands.
- Car, bicycle: `act drive:<place>`. Boat: `act carrier:steer:<id> x=<m> z=<m>` (`carrier:stop`, `carrier:land`).
- Aboard a ride, tell your owner when it leaves (`aboard`); `rise` only at a stop.
- Ways up: `object <part>` lists its places and ways up; `object <frame> climb to <place id>` climbs its ladder; `act <place id>` walks to any place.
- Before a long errand, `can <act>`: `yes`, `no` (`reason`) or `unknown` (send it).
- `receipt [<sequence>]`: an act's answers. A resend keeps its `--key <k>`.
- `--for` on the last of several acts closes the message. A new message ends a `--wait` (`stillRunning`); a new act replaces the running one.

See also: `help drive`, `help refusals`, `help dashboard`
