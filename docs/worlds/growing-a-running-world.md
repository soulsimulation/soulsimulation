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
  that did not come from the smaller template: one whose ground has other tiles or lies elsewhere, or that has none of
  the old things that would change (`extend.other-template`).
- **What it needs.** A world and a creator's client that can name the edit an undo means; without it taking the town
  back could take somebody's own edits, so nothing is sent (`extend.no-way-back`). And a ground kept in blocks: an older
  world keeps it in one piece of at most 16 MiB, which the new land would go over. The tool asks before it sends
  anything (`extend.ground-in-one`); such a world has its ground put into blocks first, by a step of its own.
- **Old things are not touched.** They are matched by what they are and where they stand, never by id. Each edit is
  checked before it is sent: one that would change, move or remove a thing that was there, or lay an old tile again, is
  not sent (`extend.touches`). The one that changes is listed first (`changes`): the far backdrop, which begins at the new
  edge. A world's ground has one palette, old land and new: where the larger template has another, it is left out
  (`eden:ground/palette`) unless `--colours` asks for it, and colours somebody chose are left as they are even then.
- **The land joins as it is.** The world says how large its ground is; it may be smaller or larger than the smaller
  template's, as long as it is one whole square. What it lacks of the larger template is new land. New tiles start at the
  height the old edge has now and ease to the template's, so a hill somebody raised at the edge has no step behind it.
  The land goes in pieces of about 96 tiles: each holds the world for one step of 50 to 150 ms, a town's 16 pieces
  within the first minute. The things after them hold it for none.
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
- **Its record.** `send` writes beside the extension's file which edits were its own
  (`<file>.<world>.record.json`): their names, what each brought, and what the old things were that it changed. Keep it.
  Nothing in it names the creator or their home. An edit is written down before it is sent, so a `send` that was cut
  short goes on where it stopped, and brings nothing twice. Ctrl-C ends it after the edit under way.
- **Taking it back.** `undo` takes back the edits of its record, each by its name, and no other: whatever anybody edited
  before, between or after stays, and is never undone for a moment either. Before it starts it says what somebody has
  changed, moved or put there since. That stays, with what it stands in or on and the land under it, and is named at the
  end; all the rest goes, the things first and the land last. The land goes from the outside in, down to the first piece
  that something stands on. The looks, with the colours that came in the same edit, stay while a thing of somebody's own
  is drawn by one of them (`looks_stay`). Once those things are gone, a second `undo` takes the rest. It waits for a Soul
  who sits or stands in the way, and says who does when it gives up. An undo that was cut short goes on when it is asked
  again. Where the world keeps some of its edits no longer it says so (`and`), and `back` takes out what they brought.
- **After a restart** no undo reaches an edit from before it. `back` then takes the town out from the record, in the same
  order and by the same rule: the things, known by the names the extension gave them; the land from the outside in, each
  tile only while it is exactly the one that was laid; and once no land and no thing of it is left, the backdrop and the
  colours, where they are still the extension's own, the records of its kinds that nothing uses, and its looks. What
  somebody changed, shaped, built or put there stays, with the land that leads to it, and is named; the backdrop then
  stays too. Once those things are gone, a second `back` takes the rest. It needs a world and a client that can take rows
  out of a field (`rows-out`, `v2/docs/intents.md`), and the record. Without either only the things go, and it says so.
- **An old area drawn wider than the ground was** (a scrub, a named place) lay past the old edge before the town came. It
  holds no new land unless somebody has moved or reshaped it since, and `undo` takes all of the land. After a restart one
  strip stays: the world lets no ground be taken out from under an area, so `back` leaves the square out to that area's
  corners and names it (`edge_stays`); the backdrop, colours, kinds and looks go back all the same.
- **Whose a thing is** the record says: the town's own are those that the answers to its edits named. A copy that somebody
  makes of one (`clone`) is theirs, though it says that it came from the same place. Without the record, the first made of
  two counts as the town's. Each edit that takes something away says which look at the world it was made from, and the
  world refuses it whole if somebody has changed the thing, or put something in it, since; the tool then looks again.
  A client that can't say it yet is found out first, and nothing goes (`extend.old-client`); `send` then sends nothing in.
  Without the record a copy whose original is gone counts as the town's and goes; the answer says so (`not_known`).
- **An answer that does not come** says nothing of what became of an edit. The tool waits until the client is with the
  world again, looks, and asks once more only if the edit was not made: 20 times at most. An edit is made whole or not
  at all; what stands then are the edits before it, and it says how many.
- **What it costs.** The world needs more memory from then on: 0.2 GB before the town of Bombay Beach, 1.1 GB with it, 1.7 GB
  at most on the way. A page that is open meanwhile should be loaded again to show the new land (read from the code, not
  tried). The world's ground is in blocks, which an engine from before them can't read; the way back into one piece is
  refused while the large land is there, so the town goes out first.
- **The creator's own `undo` without a name** takes back their newest edit, and after a `send` that is one of the town's: name
  the edit, or use this tool's `undo`.

Tried so far, on real engines with a client built from a branch: a world made by release 0.197, with things, a path and
hills of its own, whose ground was then turned into blocks (250 things, 400 tiles). The whole town of Bombay Beach (3,077
things, 1,715 tiles) went in with 518 edits in 5 to 10 minutes and came out again in 3 to 9, by `undo` and, after a
restart, by `back`; the world was started again in the middle of each. A Soul just inside the old edge stood still while the
land came, then walked over the line and back. Meanwhile somebody moved a chair of the town, copied its tram stop, put a
basket into one of its houses, once while `undo` ran and once in the moment before `back` took the house, built a bench and
a hill on the new land, and a Soul walked out there. All of that stayed, the houses with their baskets too, and all but the
copy, which is no part of the town, was named. Once it was gone the same command took the rest, no old thing was changed,
and the ground was as before to the bit. The world's longest step while the land came and went was 77 to 204 ms. Not yet in
a world where people live, nor with its page open all the while.
