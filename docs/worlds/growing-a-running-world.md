# Growing a running world

A world made from a smaller template can get what a larger one has round the same middle (its land, roads, places and
vehicles) while it runs. `tools/worlds/extend/extend.mjs` does it as ordinary edits of the world's creator. Nothing
restarts, Souls go on with what they do, and what people have built stays as it is.

| Step | Command (`node tools/worlds/extend/extend.mjs …`) |
|---|---|
| 1. What the larger template has more | `make --name <name> --from <export> --to <export> [--about <batch>] [--without <kind>/<kind>] [--colours] --out <file>` |
| 2. What would be sent, and what is in the way | `list <file> --home <home> --creator <c_…>` |
| 3. Send it | `send <file> --home <home> --creator <c_…> [--yes <world>]` |
| Take it back before the world restarts | `undo <file> --home <home> --creator <c_…> [--yes <world>]` |
| Take it back after a restart | `back <file> --home <home> --creator <c_…> [--send [--yes <world>]]` |

The two exports for step 1 come from throwaway local worlds of the two templates (`v2/tools/dev/run.sh --facts <file>`,
then `god export`), never from the world that grows. The batch of words is `v2/tools/import-eden/export/about.ts`'s.

What it holds to:

- **Which world.** `send`, `undo` and `back --send` first name the world and say what they would do. They go on once its
  name is typed, or given with `--yes`; with another name nothing is sent (`extend.other-world`). Nor is it into a world
  that did not come from the smaller template: one whose ground reaches less far, or that has none of the old things
  that would change (`extend.other-template`).
- **Old things are not touched.** They are matched by what they are and where they stand, never by id. Each edit is
  checked before it is sent: one that would change, move or remove a thing that was there, or lay an old tile again, is
  not sent (`extend.touches`). The one that changes is listed first (`changes`): the far backdrop, which begins at the new
  edge. A world's ground has one palette, old land and new: where the larger template has another, it is left out
  (`eden:ground/palette`) unless `--colours` asks for it, and colours somebody chose are left as they are even then.
- **The land joins as it is.** New tiles start at the height the old edge has now and ease to the template's, so a hill
  somebody raised at the edge has no step behind it. The land goes in pieces of about 96 tiles: each holds the
  world for one step of 50 to 150 ms, a town's 16 pieces within the first minute. The things after them hold it for none.
- **Kinds.** A world takes things of the kinds it pins. A kind it lacks that no library entry gives, or a building that
  could not hold its floors there, comes as a kind of the extension's own (`<name>:road`); it looks the same, and
  borrows the entry of the kind it stands for, so a bus finds its road. What goes on a course of its own (a bus, a
  train) is sent whole in the last edit; `on_the_way` in the answer counts it and says why one stands. A library kind
  that the world lacks comes with a release (`extend.kind-missing`).
- **Looks.** What a template draws by definitions of its own (`define`) comes with them in one edit (`looks_of_its_own`).
  With `--colours` the palette is set in the same edit, first of all: one that the world's version has not is refused by
  name before anything stands, and comes with a release.
- **Far from the middle.** No floor or box of a thing is over 2 km across: more is refused (`edit.shape-too-large`). Where
  a road, a fence or a pier lies does not matter. Draw a longer road as two, and leave out the floors of wide painted
  ground as below.
- **One house's floors an edit.** With two new ones in an edit the world builds all its walking ground again, which
  takes a large world longer than an edit may wait. So a town of 300 houses and roads takes about 500 edits, some eight
  minutes.
- **Left out.** A template may hold things that stand in each other, as a chair within its table's parasol. An edit may
  not place those (`edit.overlaps-thing`): `make --without <what holds it>/<kind>` leaves them out and counts them. The
  same for the floors of painted ground (`--without eden:ground_paint/eden:floor`): 15 mm high, and as wide as the paint.
- **In the way.** A thing that somebody put where a road, a house or water would go is listed, and nothing is sent
  until it is moved, or `--anyway` is given.
- **Taking it back.** `undo` takes back everything, the land and the backdrop too, while the extension's edits are the
  newest and no Soul stands on the new land; it says who does. The creator's client remembers the names of its newest
  256 edits; past them `undo` goes one edit at a time and looks after each: one that was somebody's own, made while the
  extension was sent, is put back, and it stops there. An undo that was cut short goes on with `--on`. `back` knows the
  things by the names the extension gave them. It takes those away and leaves the land, since no edit removes tiles, and
  the backdrop, the looks and the records of its kinds; what somebody put in one of its houses goes with the house, so
  that is listed first.

Tried so far: two runs of a whole town (2,900 things) in a world of 249 things with four Souls, whose minds were scripted,
and nobody else editing. Not yet in a world where people live.
