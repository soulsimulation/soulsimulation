# The entry format: a kind as data

An **entry** is one kind written as data for Engine v2 (spec [#2635](https://github.com/soulsimulation/soulsimulation/issues/2635)):
what a thing, a body's family or a kind of ground is, which state it keeps, where it can be held, stood at or sat in,
and what can be done with it. Entries live in `content/kinds/<family>/<name>.json`, where the folder only groups
them for people. The new engine reads the world's entry catalogue: `worldd seed --entries <dir>` copies entries
into the world, and `worldd serve` loads that world's `entries/` into its rules and activity kinds
([loader](../../v2/crates/worldd/src/serve.rs)). The development launcher copies `content/kinds` for a facts-backed
world ([run.sh](../../v2/tools/dev/run.sh)). Editing a catalogue file alone neither updates an already-running
world nor places an instance; a thing still needs the world's normal admission and placement path.

## Decisions of 6 Dec 2026

Group activities are data, built from the same few blocks. Binding design: the activities lane's tracker
[#6391](https://github.com/soulsimulation/soulsimulation/issues/6391).

- The blocks are role, place, arrangement, order, time, shared state, props, moves, part, talk, join and leave,
  and announcing. An activity is one entry made of them, with nothing about it in engine, client or page code, and
  the same entry runs with 2 Souls and with 20, in a small room and in a hall.
- One `join` and one `leave` for every activity (#6477). The engine's two paths (activities offered between
  bodies; things with roles played through forms) stay, and are made one only where agents and viewers meet them.
- The rack bay is one more entry plus a plan ([#6392](https://github.com/soulsimulation/soulsimulation/issues/6392)).

This page says what `format.mjs` accepts today; each key is added here in the pull request that adds it.

```sh
node tools/entry/format.mjs content/kinds      # validate every entry; prints each kind's provisional reference
node --test tools/entry/format.test.mjs        # the format's own tests
```

The validator is `tools/entry/format.mjs`. Its exported lists (`SECTIONS`, `NEEDS`, `STEPS`, `CHANGES`, ...) are the
format's whole vocabulary; this page explains them. Examples: [the kettle](../../content/kinds/kitchen/kettle.json),
[a bench](../../content/kinds/seating/bench.json), [a lecture](../../content/kinds/gathering/lecture.json).

## Rules that hold everywhere

1. **No floating-point number.** Every number is a whole number in a stated unit: lengths in millimetres (`_mm`),
   angles in millidegrees (`_mdeg`), durations in microseconds (`_us` or a field of type `duration`), rates per
   second (`<unit>/s`). The validator reads each number's source, so `1.0` is refused too.
   A number lies from -9007199254740991 to 9007199254740991, what a page and the world both hold exactly; the world
   refuses a new or changed definition with another `kind.invalid`, naming where it stands (#10434).
   What a number is, its name says, and that has a most of its own (#10440): a length (`_mm`) 100 km, one of the thing
   itself (in `geometry`, `points`, `slots`, `areas` or `crew`) 1 km, a speed (`_mm_s`) 100 m/s, a time (`us`, `_us`)
   a year, a wait in a step and a time in `_ms` or `_s` a day. A point in time (`set_us`, `from_us`, `to_us`) has none.
   How far off somebody may be (`within_mm`) is 1 mm or more.
2. **Nothing in ticks.** A key or unit that counts ticks is refused (contract T5).
3. **A relation is a link, never an id in a field.** A field cannot hold a Soul, body or node, and no value may be a
   Soul's id. Who speaks, who owns, whose turn it is: a typed link (contract T2).
4. **Human words go by reference.** Every phrase lives in the entry's `text` table and is named by its key; a string
   with a space anywhere else is refused (contract T8). A `text` state field holds a reference to words kept
   elsewhere, so they can be removed later without rewriting history: its default is `null`, and a form sets it only
   from a `text` argument (`{"arg": ...}`), never from words written in the entry or from another type. Words the
   entry's author wrote (a card, a form's label, a refusal's wording) are part of the kind and stay in `text`.
5. **Closed lists.** Owners, field types, audiences, point roles, needs, steps and changes are closed lists. The
   task that first needs a new member adds it, with its proof.
6. **No time of day and no waiting for a condition.** A `wait` step is a pause of stated microseconds. Opening hours
   and timetables are fields (SA-F16); when to act is the agent's client's business (contract T10).
7. **Written out in full.** A published entry `extends` nothing.
8. **Names and values are plain words.** The
   world refuses a new or changed definition `kind.invalid` when a key or a text in it has one of
   ``! " $ & ' ( ) * ; < = > ? [ \ ] ` { | }``, a curly quote or a line's end, or when a word in it starts with `-`, `#`
   or `~`. It names the place, the sign and a word that would do. A number below zero is fine, and so are a space, a
   capital or a `-` inside a name (`top-shelf`). Free are the texts in `text`, `looks` and `card.tags`, and those of a
   list in `geometry.parts`; a colour there is `#` and its digits. What a world holds from before is read as it was.

## Sections

Each section has a number, so one can be added without moving the others. Sections 0 to 19 are the kind's meaning
and are covered by its hash; 20 and up sit beside it under their own hash.

| # | Section | What it holds |
|---|---|---|
| 0 | `format` | `souls-entry/1` |
| 1 | `kind` | `namespace:name`. The hash is computed, never written in the file |
| 2 | `owner` | `thing`, `family` (a body's family) or `place` (a kind of ground or place) (E21, [#2791](https://github.com/soulsimulation/soulsimulation/issues/2791)) |
| 3 | `state` | Fields: `n` (a stable number), `type` (`bool`, `enum` with `values`, `int` with `unit`, `duration` in µs, `text` by reference, `list`, `schedule`, `timed`), `default`, `audience` (a rule); an `int` or `timed` value may have `min` / `max` (below); a `duration` may say `ends`: the link that names the thing it is tied to (none: it ties nothing), and what is held there (each role on that thing or a thing in it) ends when the world's time reaches it, each holder told and let out by its role's own exit form, or told why not (`souls:not-released`) (#7911) |
| 4 | `links` | Link types this kind takes part in: `n`, `from` (`soul`, `body`, `thing`, `place` or a kind), `most`, `most_per`, `per`, `audience` (below). A body's family declares `soul`, its link to its Soul |
| 5 | `points` | Named places in the thing's own frame: `role` (`stand`, `grip`, `hand_over`, `contact`, `outlet`, `joint`), `at_mm`, `yaw_mdeg`; a `grip` may name `hand_offsets_mm` (below); a `joint` point's `connector`, `mates` and `brace` (below); `part` (#8300): the moving part (`geometry.parts`) the point rides on, so it is where that part has carried it (below, "Moving parts"). A `contact` point lower than a place to sit and before it, within a leg's reach, is where the page rests that sitter's feet: a car's floor, a footrest (#4932). A `contact` point may say what a hand of whoever plays the thing does there: `plays` (below, "Where the hands go on a thing one plays") |
| 6 | `slots` | The children it admits: `admits` (`body`, `thing`), `kinds` (the kinds a thing slot takes; none listed takes any), `posture` (`sit`, `lie`), `most`, `at_mm`, `yaw_mdeg` (the way a body in it faces, the thing's +z turned by it; a thing placed live gets its slot rows from these), `turn_mdeg` (a part's turn about the vertical in it: a put, a raise into it and a creator's place into it seat the part at the slot's point turned so, the set-in track turning to it; a kind the same either way, `symmetry` `front_back`, at it or a half turn from it, the nearer; none: a put and a raise seat it unturned, a creator's place as the creator turned it), `joins` (the joins a plan's place makes: below, "Plans: joins and braces"), `stand` (a stand point), `board_mm` (a body's slot: when no body can stand at or near its stand point, as by a boat afloat, how far from the slot the clear ground it is got onto from may be, at most 4000; the step onto the slot crosses no other solid), `holds_mm` (a body's slot reached by climbing, #7373: its line of holds, foot to top, each `[x, y, z]` mm in the thing's frame, rising from the floor to the slot's point at most 600 mm a step, inside the bounds. The world climbs a body from the stand point through each hold into the slot and back down, never straight across, and each climb's move record publishes the line and which hold each hand and foot is on: a stepladder's steps, a bunk's ladder, a climbing frame's rungs; the slot's height is then not limited by standing reach, its lowest hold's is), `length_mm` (a lying place with ends, #11741: how far it goes on from its point along the ground, `[to the end at the feet, to the end at the head]`, 300 to 3000 mm each; whoever is longer lies in it with their knees up), `slope_mdeg` (such a place's: how steeply it rises from its point to the end at the head, at most 60000; the back and the head rest on it), `edge_mm` (a lying place one gets into over an edge higher than itself, a tub's rim: how high it is in the thing's frame, at most 1100 mm; the body sits down on it, swings its legs over and comes down inside. The page draws by these three; the world reads none of them, and none is in a pin), `grips_mm` (such a slot's line's grips, #7525: points only the hands hold, `[x, y, z]` mm as a hold, inside the bounds and at least 150 mm from the line the feet take, the stand point, each hold and the slot's point; a ladder's rails above its top rung, a bunk's guard rail. A climbing hand takes the highest free hold or grip in its reach over the feet, so the hands hold on at the top; nearer the feet's line it is refused `kind.grip-in-path`, and with no point the feet take 600 to 1400 mm below it and within 500 mm across, `kind.grip-out-of-reach`), `fits_mm`, `places_mm` (a thing's slot whose `most` is above one, #7748: a place for each thing it admits, `most` of them, each `[x, y, z]` mm in the thing's frame, no two the same; what a creator places into it stands at the first free one, so things held together are drawn apart. A thing slot of several with a point and no places is refused `kind.slot-one-point`; a kind has at most 64 places in one slot for things and 256 in all of them, one with no `places_mm` counted as one, else `kind.too-many`), `hang` (a thing's slot: `true` when what it holds hangs from its place, a cloth on a line: by its shorter side, the longer of the width and depth in `fits_mm` hanging down, its top edge at the place), `apart_mm` (a body's slot whose `most` is above one: how far apart its places are on their grid round its point, never nearer than a body's clearance diameter, 560 mm; a body handed into such a slot standing takes the free place nearest it, and a form's walk to it goes to the walker's own place, #5883), `by_name` (a body's slot: `true` when the world gives it to nobody unasked, #10926: a `sit`, or an act that leaves its place out, takes another, and is told how this one is taken when it alone is free; an argument that picks a free place leaves it out of its `of`), `arrange` (a body's slot whose `most` is above one: how its places stand, `{"shape", "apart_mm", "row_mm", "facing"}`, below), and for a row of places `row`, `place`, `end` (below). A creator's new record with another word in a place is refused `kind.invalid` by the place's name (#12143): `part` among them, as a place stays where it is when a part of its thing moves, and only a point goes along; a record a world holds already is read past such a word |
| 7 | `geometry` | `bounds_mm`: [width, height, depth], the box every point and slot lies in (below); `solids_mm` (optional): the thing's own walk boxes, `[[cx, cz, hx, hz, yaw_mdeg, y0, y1]]` in its frame, given to what is placed of it in place of one box its bounds' size, so a thing with gaps (a rack frame's two posts) is walked through as one seeded from a model is; at most 64 of them, else `kind.too-many`; a thing placed before its kind said any gets them at the world's next start, but one that would shut off ground or a home that had a way out stays as it was, walked through, and the start names it (#12015): it gets them once a Soul has taken it up, or, where there is another way by then, from the next start that gives something else its first ones; a thing laid along a line or over an outline gets no box, as its line or outline says where it is; a kind with `stairs` and no `solids_mm` gets no box, as a seeded one has none (its ways are how it is walked); one with `floors` or `ladders` and no stair keeps its bounds box where its floors do not cover it from above; `tops` (optional): the tops things are set down on, as they are drawn (below); `floors`, `stairs`, `ladders` (optional): what a thing of it is walked on and up (below); `deck` (optional): how a thing laid along a line is walked above the ground (below); `border` (optional): how a thing laid along a line stands in the way (below); `doorway` (optional): a gate, the state that says whether it is open (below); `under` (optional, E107): `"boxed"`, the default, gives a thing with a seat, a surface or a bunk slot between a step and a body's height one more walk box, its legs' whole span up to that slot, so nobody stands inside a bench or a table; `"open"` never gives it one, for a thing whose slots hold parts that bodies work among (a rack's bay, frames and beams, a frame stand). The ground reads it from the thing (engine field 105, written where its solids and slots are), never from its kind's name; `clear_mm` (optional, #11864): how far round its middle the ground is no place to sit, kneel or lie down on, 1 to 2500, grown and shrunk with the thing; people still walk and stand there (a campfire's ring of stones, which is no walk box); whoever goes down near it does so a step or two further off; `while` (optional, #11564): boxes and floors that stand only while a state has a value (below); `parts` (optional, #8300): its moving parts, below, "Moving parts" |
| 8 | `forms` | What can be done with it (below) |
| 9 | `closed` | The fields and children that take the container's audience until it is opened (SA-F8, [#2849](https://github.com/soulsimulation/soulsimulation/issues/2849)) |
| 10 | (referenced kinds) | Engine v2 T3's table of the kinds this one names, written by the encoder, never in the file |
| 11 | `children` | Kinds it holds as child nodes, `{kind, most}`: a sign-up sheet's slots, a board's squares (below) |
| 12 | `roams` | A thing the world itself moves: it wanders round where a creator put it (below) |
| 13 | `vehicle` | A thing a Soul sits in or on and steers (below) |
| 14 | `ride` | A set trip between stops that nobody steers (below) |
| 15 | `stock` | The things a container is known to hold, yielded when taken (below) |
| 16 | `areas` | What a kind says about resting on it, or about a named part of its surroundings, where its shape cannot (below) |
| 17 | `roles` | An activity's roles: how much each is needed and where its members may be, and its "now" line, `now` (below) |
| 18 | `motion` | How a thing moves: `{"how"}`, one of `one_hand`, `two_hands`, `pushed_by_one`, `two_souls`, `wheeled`, `fixed` (below) |
| 19 | `loose` | How long it lasts once nobody holds or owns it: `{"ever": true}` or `{"us": <microseconds>}` (below) |
| 20 | `looks` | How it looks: `model` (a look id), `table`, the looks table, `gives_off`, what comes off it (steam, smoke, sparks, drops), and `shape`: the parts of the thing, whole millimetres and millidegrees (below) |
| 21 | `text` | The words, by key |
| 22 | `card` | `text` (one line of purpose; `check` refuses one over 80 characters), optional `category` (one word), `synonyms` (a list of words), `name` (its common name, one to three words: what a thing of the kind is called when it has no title, #8036; a creator's own words for the kind come first) and `parts` (at most 12 named parts, `{name, aka, at}`: `name` and each of `aka` one to three words, `at` a point or slot of the entry; words for that part, never a node, #6449), each word a key of the text table, never the words |
| 23 | `howtos` | A short chain of this kind's forms, with its words by key |
| 24 | `building` | A building kind's rooms, as a template's building of it has them at its def's defaults (written by `v2/tools/import-eden/export/buildings.ts`, never by hand): its walls (`solids`), `slots`, `floors`, `rooms` (each name a key of the text table), `openings` (doorways and windows), `stairs` and `doors`, in its frame, mm and millidegrees. A place of the kind gets them in the same edit (`worldd`'s `with_buildings`, #5006). A creator's own kind may have one too (#11540): `floors`, `rooms`, `openings`, `stairs` and `doors`, its walls in `geometry.solids_mm`, checked when it is defined (`kinds::building` says the form, the limits and every refusal, `kind.building`) |
| 25 | `ground` | What the kind is as ground cover (#8371): `cover`, `plants` (grown over an outline: a meadow, a wood, reeds) or `ground` (laid on one: a lawn, sand, gravel), and `palettes` (optional; when given, 1 to 8 lower-case names, none twice): the ground palettes whose own ground it lays. A thing or a place, never a body's family. It sits beside the kind, so a kind that says it keeps its name. The world publishes it with the kind (`editKinds`' `ground`), and a creator's client reads it to find the cover laid in an area and the kind that lays a palette, never from a kind's name. Eden's cover kinds say it, and Eden's kind export carries an entry's `ground` into its kind's line. A creator's own kind (`define`) carries `ground` too: checked when it is defined (a bad one is `kind.invalid`, `kinds::defined`) and listed by `definedKinds` as a boot kind's is. The fact is additive: the entry check and a definition refuse a bad one (`replica::world_model::check_cover`, the same rules as `format.mjs`), but a kinds line whose section 25 does not read still loads its kind, with no cover, so a kept line of an older form never stops a world |
| 26 | `crew` | Where a load's crew stands (#9006), for a Soul's client to stand its carriers and holders where the world's own rows do: `carry_mm`, its two carriers' places (the back's, then the front's), and `hold_mm`, its two holders' to hold it standing (the left's, then the right's), each `[x, y, z]` whole mm in its own frame; `put_off_mm`, how far outside the line of a place it goes into its crew stops to put it in or take it out, across that line along the place's own axis. Carriers taken from a place it is seated in stand as far along it, `put_off_mm` off its line, outside what it is seated in; a holder stands its `|z|` off the part's plane on the side away from what the part is seated in (the side the part's middle lies from that thing's origin; within 1 mm of level with it, +z), and with a part seated in nothing on the side its own `z` says; a Soul's client does the same (`carry.mjs`, `holdSpot`, #9114), for a standard body. It sits beside the kind, so a kind that says it keeps its name; every number is whole mm within 1000000 of zero (`replica::kinds::crew`, the same rules and words as `format.mjs`). `carry_mm` is read along the part's own long axis from its middle (`p[axis] - middle`, the middle half its height when that axis is y, else 0), so each place is written on that axis. The world's own build (a crew joined once, `worldd`'s `steps::stations`) reads it too (#9070): its carriers stand as far along the part as a client's do. Across the line the two differ by design: the world stands them `put_off_mm` off the line on opposite sides (the front on its left; else across as `carry_mm` says), a client on the line while the part is not seated. A standing part's holders stand at `hold_mm`, a larger body as much farther out as it reaches more, refused `part.grip-out-of-reach` beyond a grip's reach, and the world's holding stance keeps a seated part's holders at the same places (#9091); a part with no section is carried from its own places on its line, and a frame held 0.35 m beyond its edge. It replaces the retired state fields `member_stand_mm` and `member_across_mm`. The rack beam, deck beam, timber rail, rack frame, 12 ft upright, plywood sheet, two-by-four and stair flight say it; the engine's served rows (`worldd/tests/edit_served`) and the rack-bay playtest read their places from it |
| 27 | `moves` | Movements of the kind's own, by name: how each goes and how it looks (#10933; below, "A movement of a kind's own"). It sits beside the kind in this file's provisional hash; the full name the world gives a definition covers it, as it covers the whole record |
| 28 | `reactions` | What the thing begins by itself: somebody comes near or waves, a field changes, the light, the weather, an hour (below, "Things that begin something by themselves") |

**What things are set down on** (section 7's `tops`, [#10175](https://github.com/soulsimulation/soulsimulation/issues/10175)).
`[{"top_mm", "size_mm": [x, z], "at_mm": [x, z]}]`: a rectangle `size_mm` about `at_mm` (the middle when left out) at
height `top_mm`, whole mm in the thing's own frame, square to it. All of it is drawn at that height with nothing of the
thing standing on it; a round top is given as a square inside it, one with a lamp on it as the part the lamp leaves free,
an L-shaped one as two. Where an entry states tops, a thing set on it rests on the highest one it fits wholly on, beside
what stands there, and its walk boxes are not taken for tops: a table's boxes may be its legs alone, and a bench's box
may be as high as the board on its back edge. A box that covers the whole of a top is not taken as standing on it. With
none stated, the tops of its walk boxes are used. Tops change nothing else: not what is walked through, nor what stands on
the thing already. There are 1 to 16 of them, each within the thing's `bounds_mm` but for 50 mm; a new definition is asked
for both, a kind a world already holds is not. A thing that has walk boxes of its own is still set down on the box where
one covers the top and reaches higher, since no thing's box may stand in another's; and a tilted thing has no stated top.
`node tools/set-down/tops.mjs` measures them from the drawn mesh.

**What is walked along its line** (section 7's `deck`, [#11070](https://github.com/soulsimulation/soulsimulation/issues/11070)).
A thing may be laid along a line (`place --path`): a bridge, a pier, a raised path. With `deck` the world gives it one floor
along that line in the same edit, level planks of 1 m or a little more, each at most 0.15 m over the one before, and the
page draws those planks; without it the thing is drawn along its line and walked through. `width_mm` (600 to 20000) is how
wide it is where the thing has no width of its own. From bank to bank, `rise_mm` (0 when left out) is how much higher its
middle lies than its ends, as far as the steps allow: a line of 10 m rises 0.37 m, one of 20 m 0.75 m. With `over_water_mm`
in its stead it is level, so far over the water under it, and has a bank at its first end alone; `platform_mm` gives its
other end a square platform so long and wide. The ends lie 0.12 m over the ground there. Ground and water in the way lift
the planks over them; where an end would then lie more than 0.2 m over its bank, or a bend is too sharp for the width, the
edit is refused with the place and the numbers (`deck.end`, `deck.bend`, `deck.length`, `deck.width`). The floor follows
every later change of the line, the width, the thing's place, the ground or a water under it, in the same edit, or that
edit is refused; it is not set by hand (`deck.own-floor`). A thing that stands without a floor already, from before its
kind had the word, keeps none: it is laid again.

**What stands in the way along its line** (section 7's `border`,
[#11141](https://github.com/soulsimulation/soulsimulation/issues/11141)). A hedge, a fence or a garden wall laid along a
line (`place --path`) with `border`, `{"thick_mm", "high_mm"}` (50 to 5000 and 50 to 12000), gets walk boxes along that
line in the same edit: so thick and so high whatever width it was laid with, one to each straight stretch, cut where the
ground under it rises or falls by more than 0.3 m. A Soul goes round it, and a closed ring of it lets nobody in. One no
higher than a step (0.22 m), an edging, has none and is stepped over. A gate or a way through is an opening of the thing
itself, its field 172: rows `[how far along the line its middle lies, how wide]`, whole mm, 0.8 to 20 m wide, at most 64
(`border.opening`); no box stands there and the page draws the gap. The boxes follow every later change of the line, the
openings, the thing's place or the ground, in the same edit; they are not set by hand (`border.own-boxes`), and a line
of more than 500 straight stretches or 8 km is refused (`border.length`). One may end at a house's wall or cross
another: these boxes stand in a body's way alone, never in another thing's (`edit.overlaps-thing`), so nothing refuses a
fence laid straight through a house. Laid over a Soul, or round one, it is refused as anything else is, with the Soul's
name. A thing laid before its kind had the word gets its boxes at the world's next start; one that would bury a Soul or
shut one in then stays open until a start that finds nobody there, and one that a gate without a doorway of its own
stands in (a thing whose state has an `open`; a gate, below, gets its opening by that start), or that would shut in a
house's door or a place to sit or lie, until it has an opening. The client's `status` names it to its creator until
then. Without the word a thing is drawn along its line and walked through.

**A gate** (section 7's `doorway`, [#11141](https://github.com/soulsimulation/soulsimulation/issues/11141)). `"doorway":
"open"` names a state of the thing, a `bool` that begins as `false`: whether it stands open. Placed on the open ground
it is a doorway there, as wide as its `bounds_mm` (0.8 to 20 m), by the same edit: open, it lets everybody through; shut,
only a body with hands, which walks through as through a house's shut door; its two posts stand in the way, open or shut.
A walk through opens it and shuts it again behind the last one, as a house's door ("In passing", below the parts that
move). It goes where the gate is moved to and away with it. Set in what has a `border`, or that laid over it, it gets its opening there in the same edit, as
wide as the gate, unless one is there; the opening stays when the gate goes. A gate placed before its kind had the word
gets its doorway at the world's next start, and what it stands in its opening; one with a Soul in its way does at a
start that finds nobody there. In a house, or in another thing, it is a thing with a box, open or shut.

**What stands while a state says so** (section 7's `while`, [#11564](https://github.com/soulsimulation/soulsimulation/issues/11564),
`v2/crates/replica/src/kinds/follows.rs`). A drawbridge's deck, a portcullis, a lid, a wall that slides: boxes and flat
floors that are there only while a state of the thing has a value.

```json
"geometry": {
  "bounds_mm": [3000, 3000, 18000],
  "solids_mm": [[-1400, 3000, 100, 100, 0, 0, 3000], [1400, 3000, 100, 100, 0, 0, 3000]],
  "while": [
    { "field": "down", "is": ["false"], "solids_mm": [[0, 3000, 1300, 60, 0, 0, 3000]] },
    { "field": "down", "is": ["true"], "floors": [{ "top_mm": 100, "size_mm": [2400, 6000], "at_mm": [0, 6000] }] }
  ]
}
```

- `field` names a `bool`, `enum` or `int` of the thing's `state`; `is` lists the values the row stands for, each in quotes
  as the looks table's `at` has them. A row gives `solids_mm`, `floors` or both, written as beside it. What `geometry` says
  outside `while` always stands: `solids_mm` is said there, `[]` for none. Up to 16 rows; the 64 boxes a kind may have count
  those of its rows too.
- It changes in the same entry group as the state, whoever sets that: an act, a timer, the creator's edit, an undo. The look
  is a thing of its own: draw the same move with the looks table.
- **Nobody is caught.** An act that would bury a Soul, take the floor from under one or leave one no way out is refused
  (`edit.would-bury`, `edit.would-cut-off`, `edit.in-use`, with the Soul's name) and nothing changes; so is one that would
  take the floor or the box from under a thing that lies on it (`something-on-it`). A Soul has a way out while it
  can walk to the largest open ground: a drawbridge stays down while somebody is on an island that has no other way off.
  An edit is refused in the same way. A timer refused so asks again by itself, after 2 s at first and a minute at most.
- **Who can open it again may be shut in**, by an act or a timer: a castle's gate shuts at night with its people inside.
  Each Soul inside, asleep or awake, is judged alone. It may stay when the thing has a form with `"starts": "act"` that
  brings back what stands now with plain `set`s, when it can walk, with the way shut, to every point where that form's walks
  and moves are done (0.6 m at most), and when `who` and `needs` let it (what it holds as a key, too; that it holds
  something it could put down doesn't count). A locked door that it may not undo is no way there, nor is a place it could
  leave by such a door and not come back to. Else the refusal names it and says what it lacks ("Wren would be shut in:
  the gate is opened again by `unbolt`, and Wren holds no key"). So give a gate its winch on the inside,
  and let its forms `walk_to` a `stand` point there first: a move alone reaches the nearest side of the thing, from outside
  too. A form with no
  walk, no move and no `within_reach` is done from anywhere. A Soul in there is asked the same at every further shutting that takes ground from it, so a cell's door doesn't
  shut on it when only the castle's gate opens from inside. Nor does a cell shut from inside while somebody else is
  shut in the yard who couldn't open it: the castle's winch may be in there. The world asks as it shuts, and not again when the key is given
  away, a door on the way is locked, a crate is put before the winch or an edit walls it off.
- What a form of the thing can't do: start itself again by timer sooner than every 2 s when it sets such a state,
  itself or by a reaction to what it writes.
- Not with a `building`, `roams`, `vehicle` or `ride` section, with `deck`, `border` or `doorway`, for a thing that can be
  carried, or where a stair or a ladder ends on such a floor. What should open for whoever walks through it, or for some
  people only, is a gate (above), with a lock.
- A `create` can't give what it makes such a state (`effect-not-built`): it is made as its defaults say, and a form of its own
  changes it.
- A thing that has it lets a Soul through by where the boxes are, not by who the Soul is. A thing that lies where a box
  comes is not looked for, and people walk by what stands now while the page still draws the move. An undo doesn't look for
  what lies on what it takes away.

**What a thing is walked on and up** (section 7's `floors`, `stairs` and `ladders`, racks T9 and T6,
`v2/crates/replica/src/kinds/ways.rs`). A part can be a floor (a plywood sheet's top), hold a stair (a flight) or be
climbed (a rack frame). Every length is whole mm in the thing's own frame. A thing placed of the kind gets them as a
building's are given from a world's facts: a floor child per floor, and a stair or ladder row from the ground's level to
the floor at its top. A thing whose facts give their own `floors` or `stairs` keeps those.

- `floors`: `[{"top_mm", "size_mm": [x, z], "at_mm": [x, z], "while_joined"}]`, a rectangle `size_mm` about `at_mm` (the
  origin when left out) at height `top_mm`. Like any floor it is cut back at each edge by a body's radius and a margin
  (341 mm for a standard body), so a place to stand needs about 0.9 m each way. Lying within a step of the ground it is ground cover; seated in a bay's slot it
  is a floor where it sits; carried it is no floor at all.
- `"while_joined": true` makes it a standing place. It is ground only while a part seated beside the thing in the same
  assembly (a slot of the same parent) lies under the place's middle, seen from above, with that part's top at the
  place's height, within 10 mm. A part level with the place but on another side of the thing, or one whose top is higher
  or lower, does not make it ground. Only the middle is asked: a body may still stand at the place's edge, past the
  part, so declare a place over a narrow part no larger than the body needs. It is also ground only while nothing else
  in that parent lies over it within a standing body's height (1.8 m): another part's walk box, or another part's floor
  (a sheet's top). A rack frame declares none (N14,
  [#9140](https://github.com/soulsimulation/soulsimulation/issues/9140)): between a bay's beams there is nothing under
  the feet, so its ladders lead onto the deck built on it, or nowhere. A standing place is declared only 1.8 m or more
  above the ground or the thing's floor under it, so nobody walks under a floor they cannot fit beneath; a ladder may
  still reach a lower level (a step stood on from the ladder).
- `stairs`: `[{"from_mm": [x, z], "to_mm": [x, z], "bottom_mm", "top_mm", "width_mm"}]`, a flight from its foot to its
  top. A top with no floor of the thing at its height lands on the floor it meets there (a deck's sheet), as a roof
  stair's does.
- `ladders`: `[{"face", "at_mm", "bottom_mm", "top_mm", "width_mm", "run_mm", "holds_mm"}]`, a ladder up the `front` (+z) or `back`
  (-z) face. It sits `at_mm` along x (default 0), its foot `run_mm` out from the face (default 600), 600 mm wide unless
  `width_mm` says. It is climbed up the rungs: straight up at its foot to `top_mm`, then across to the face (N14). Its
  top lands on the floor of the thing nearest it at `top_mm`; with none there, on another thing's floor its top meets
  within a step of that height, carried across past the face (a deck built on a rack frame: the 12 ft frame's ladders
  stand 0.33 m out and reach the 1.8 m beam level, 0.21 m under the deck's top), as a stair's does. With neither, it
  leads nowhere, and a Soul's client refuses a climb up it as `climb.nothing-to-stand-on`. It is climbed as any
  ladder: a track, with free hands, and drawn with hands and feet on its rungs (#5563). `holds_mm` (optional) are
  those rungs, `[[x, y, z]]` foot to top in the thing's frame, on the drawn bars; each is higher than the one below by
  600 mm at most, the first over `bottom_mm`, `top_mm` over the last under it. One over `top_mm` is for hands only.
  A saved ladder with no holds field uses the current rungs only if one ladder matches its path, direction,
  levels, heights and width (#9283). An explicit list, even an empty one, takes precedence. This also preserves
  older copies of the kind's rungs because the row does not distinguish them from custom rungs.
  With none given the first rung is 250 mm up and the next each 350 mm, on the face, whatever is drawn there.

A body on a stair or a ladder is carried along the link's line (FOR-FABLE 8). The tick's record writes its row every
tick it moves, as a walk's: `[body, pose, [link, along]]`, its place on the line (in the frame of the floor it set out
from), the link's id, and how far along the line it is, in millionths: 0 where it set out (the foot going up, the top
going down), toward 1,000,000 at the far end; the tick it lands writes its row off the link. Its node's motion samples
carry the same place at least every 200 ms, as a walk's do. On a ladder it also writes a `souls:form-move` record
(`souls:climb`, its target the link) as it steps on, with field 11, the line of its rungs and each limb's contacts, as a
climb into a place writes (`v2/docs/bodies.md`). A restart reads no row on a link: it stands the body where
its last row off the link has it.

A part with someone on its floor cannot be taken out of its bay (`part.stood-on`), and nor can a part under it
(`support.none`). The first says what is on it and the next step; a body not everyone may see is "someone", and such a
thing, or what a closed part holds, is "something". A loose thing is refused the same way while a body stands on it: a
walk to it by name is refused `no-surface`, but one to the ground under a thin sheet ends there, on it. Whoever takes it
may stand on it. The rows are in the kind's hash (section 7's keys 4 to 6).

`howtos` declares recipe metadata: a text key and an ordered chain of this kind's forms. A step may give the values its
act is sent with, `{"form": "move_white", "args": {"from": 12, "to": 28}}`: a count or duration the form
takes, or one of a choice's values; a thing, a slot or words stay the agent's (#7615). The every-act sweep
(`tools/client-eval/every-act.mjs`) sets up each act from these facts alone: a Soul per required role, the steps in order,
each by the Soul its form's `who` names, and a step's values; an act they leave unset is listed "not set up" with the
missing fact. The served v2 client has no
`how` command and does not automatically execute these chains or create waits and wakes from them. Agents use `look`
or `find <words>` to discover actual things, then `inspect <id>` for their current offers, argument descriptions and
act strings. Send a chosen offer with `act <offered-act> [<argument-id> ...] --wait`, or use
`object <id> <offer> [<name>=<value> ...]`. For a composition, choose the participants and arguments and execute each
step explicitly, checking its receipt before dependent work; if `--wait` reports it still running, use the reported
sequence with `receipt <sequence>`. Declaring a recipe does not make its full text or chain visible in these replies.
`can` is an advisory local check: `unknown` means it cannot decide locally, not that the world refused the act.
The chosen act's authoritative receipt or refusal determines what actually happened.

**A thing the world itself moves** (section 12, `roams`, [#10179](https://github.com/soulsimulation/soulsimulation/issues/10179)).
`{"within_mm", "speed_mm_s", "hurry_mm_s"?, "rest_us": [shortest, longest], "body"?}`: how far from where a creator put
it it goes, how fast it walks, how fast it gets out of somebody's way (left out: twice as fast), its shortest and its
longest rest, and the released body it is drawn with (left out: its own look). The numbers: `within_mm` 1000 to 30000,
`speed_mm_s` 50 to 1200, `hurry_mm_s` 50 to 2400, each rest 2 to 120 s (in `us`). The page doesn't yet draw such a thing by
`body` or by its kind's own parts: one whose `looks.model` names a look the page has is drawn by that, any other as a plain
round body of its size. It is a thing, never a Soul: no mind, no
owner, in no list and no count of Souls, and nobody can tell it what to do. It walks on ground a grown body may stand on,
clear of doors, stairs and places where somebody stands to use a thing. It keeps to the floor it was put on, the open
ground, a storey of a building, a flat roof or a deck, and makes way for everybody there. It is its middle that keeps as
far from a wall or an edge as a grown body's (0.34 m): one longer than 0.68 m may reach over it. Its walk is kept in its
parent's frame: where a creator moves the building, it goes along. The entry says
`geometry.bounds_mm` (no side over 1.5 m), `motion.how: "fixed"`, no solids, no slots and nothing it holds. The world
keeps its walk in fields 112 and 113 of the thing, which nobody else writes; its place in the tree stays its home, and
moving it there moves its home. Placed or moved, it is given a walk and takes its first step on it within 5 s, unless
somebody stands in its way or comes to it; many placed at once are given their walks one after another, and do not set out
together. Placed where neither its place nor the ground right beside it (0.6 m) is such ground, on a shelf, at a roof's
edge or next to where somebody stands to use a thing, it stays there and has no walk, as on anything that is under way
itself: field 112 is an empty map and field 113 says why, `{8: "souls:no-open-ground"}`. The world tries again once a minute and
whenever the ground there changes. One that walks when its floor goes, is turned against what it stands on, or sets out
stops where it is and stands there until it has a floor again: field 112 is a walk of that one place, and field 113 has the
same `8` beside the change.

**How it moves and how long it lasts loose** (sections 18 and 19, SA-F10, [#2882](https://github.com/soulsimulation/soulsimulation/issues/2882)).
Every kind of thing states both. `motion.how` is one closed list, shared with Engine v2 E5
([#2778](https://github.com/soulsimulation/soulsimulation/issues/2778)): `one_hand` and `two_hands` are carried (a cup; a chair),
`pushed_by_one` (a sofa) and `wheeled` (a wheelbarrow, a bicycle) are pushed by one Soul, `two_souls` (a bed, a long table)
by two (Engine v2 B9), `fixed` does not move. `moveBy(entry, {act, souls})` answers carry and push: a refusal names how the kind
moves (`moves_by`: "eden:sofa is pushed_by_one: it moves that way, not carried") or how many Souls it takes (`souls`).
A part the same turned a half turn about its upright (a rack frame, its beam seats on both faces) says so with an enum
field `state.symmetry` whose default is `front_back` (else `none`). A put into a slot, and a raise into one, then seat
it turned as the slot or a half turn from it, whichever is nearer to how it is held; a raise into a slot admits either
turn within 15 degrees.

Raised and lowered (#5067, `sim::activity::carry::raise`): a part whose entry names a point `foot` at its origin (role
`contact`) and whose height is its longest side is tilted up about that foot by a crew of two, from lying to standing,
and laid down again (`part:raise`, `part:lower`); `state.raise_crew`'s default is how many it takes (two when it says
none). A kind *held standing* (it states `state.hold_crew` and declares no joining link of its own: other parts join to
it, as to a frame or a bent, while a beam or a rail joins down to others) that says one of the two must say both
(#9133): the entry check refuses a `foot` contact point (`points.foot`) without an int `state.raise_crew` whose
default is 2 or more, and the reverse. One that says neither (the timber bent, until #9172) is put and carried
standing, and no crew can lay it down. A raise takes the crew its entry says (#9152), and no more than
the part has grips and places for: one foots it, one lifts at each post's top, and a third lifts the asker's post at the
grip nearest the middle of its length (the 6 m upright's four). Of the others, the one standing nearest the footer's
place foots it; each lifter has its own hold and its own line beside its post, ending a 0.5 m step behind another of the
crew that has the place on the base line, and the world walks them all as the part turns. Every one of them is named in
the part's holds on every tick; any one out of reach of its hold turns the raise back. A crew too small or too large,
one out of reach (the refusal names where it stands to reach) and two on one side in the wrong order are refused by
name (`raise.crew-too-small`, `raise.crew-too-large`, `part.grip-out-of-reach`, `raise.crew-out-of-order`); a kind that
asks for more than it has places for is refused `raise.crew-no-places`. Standing, of two holders on one end the one
whose hands were higher holds at the standing height and the other 0.4 m below. The Soul who asks is the lifter and stands beside the part's top end; the other, the footer, stands beside its base
on the other side, each 0.42 m beyond a post. The world walks the lifter beside the part at 0.4 m/s and the part turns
as far as the lifter has come, at most 0.9 degrees a tick: the foot never moves on the plan. Raised, the part stands on
its foot with its crew holding it; a crew too small, a carrier more than 0.7 m from its hold, a part not lying (or not
standing) and a lifter with no ground to walk on are refused by name (`raise.crew-too-small`, `part.grip-out-of-reach`,
`raise.not-lying`, `raise.not-standing`, `raise.way-blocked`). The stream: the take's commit (the crew's node set at the
foot, the part in its slot); `souls:carry-track` `souls:raise` or `souls:lower`; `souls:carry-grips` in that phase; one
motion sample of the crew's node a tick, its position the foot, its turn about the base line; then `souls:raised`, the
part's leave to the ground standing with the crew's node under it and `souls:carry-grips` `souls:held`, or
`souls:lowered`, the part's leave to the ground lying and `souls:carry-grips` `souls:released`. A raise's end is
tried again once a tick while the walkers' maps go stale (bodies moving near it), for up to 30 s of world time, and
never turned back for it; past that the raise stops held where it stands: `souls:carry-track` `souls:raise-held` why
`souls:map-busy`, then `souls:carry-grips` `souls:held`, the ask refused `raise.map-busy` if still open. Asked again
(`part raise` by a member of the crew), it is seated as its end would have been; `part lower` lays it down from there
(`souls:lower` why `souls:lower-asked`). A part on its way up or down never turns through a body: while one is where its
next step would pass, its own crew included, it stands still, says `souls:carry-track` `souls:raise-waits` why
`souls:arc-blocked` naming that body (field 7) once a second has passed, and goes on by itself when the body has moved
clear (its phase again, why `souls:arc-clear`); a crew that asks meanwhile is refused `raise.arc-blocked`, and a build
gives the same as its wait. After 10 s a raise turns back (`souls:lower` why `souls:arc-blocked`) and a lowering stops
held where it leans (`souls:raise-held` why `souls:lower-blocked`, naming the body) until its crew asks `part lower`
again, refused `raise.lower-blocked` while the body is still there, or `part raise`, which stands it up again
(`souls:raise` why `souls:raise-asked`). A member's leave asked while it waits is kept, its crew's
`souls:member-waiting` saying `raise.arc-blocked`, or `raise.lower-blocked` when it is stopped held, and the body, and is
answered once the part lies.
A raise whose ticks fail in a row is given up: `souls:carry-track`
`souls:raise-given-up` why `souls:raise-ticks-failed`, then `souls:carry-grips` `souls:released`, the part where its
last sample had it. Another slot named is refused `raise.not-at-slot`, a holder out of reach
`part.grip-out-of-reach`; a leave is refused `raise.under-way` until it is seated or laid down; a world started again
lays it down (`souls:world-restarted`), as any raise part way. A put's set-in waits the same 30 s, then is refused.
A part raised about its foot cannot stand loose: a creator's place of one on a surface, not into a slot and with a turn
about the vertical (or none), lies as a crew's set-down leaves it (`Load::resting`; worldd's `buildsafe::rest_as_kinds`,
E203): its middle over the place's point, its lowest side at that point's height, its front face up, its top along the
turn's +x. A place into a slot stands as the slot says; a place whose turn already lies or leans is kept as stated.

Carried together (Engine v2 B9, 0.135 C2), a load is what its entry states: it is carried along the side its grips are on,
the one on which its outermost `grip` points are farthest apart (its longest side breaks a tie; #8885), so grips at the two
ends of a level side carry a tall thing standing, its upright kept and its foot at least 50 mm off the floor, and grips up
its height lay it lengthways. The world never tilts or lays a load down to pass a door: a load too tall for a way is
refused before the lift with both heights. Its
width is the larger of its other two sides, its two outermost `grip` points along that side are where its two carriers
hold it (each stands beyond its grip, off that end of the load: below), and `state.carry_crew`'s default is how many must carry it (else
`state.hold_crew`'s, how many hold it standing: 0.135 C6, so a part one holds standing can take four to carry). A kind
whose `motion.how` is `two_souls` gives that crew a grip each, the outermost at most 0.36 m in from its ends: the check
gate refuses one that does not (rule `crew`, #8802). A kind that one alone carries or pushes may state grips and a crew
as well (#12181: a bench, a sofa): then one alone or a crew moves it, one way at a time, and a lift of what somebody has in
hand is refused `carry-held-by-one`, naming them. Before the
lift, a crew too small, a carrier more than 0.7 m from its grip, and (when the lift names where the front goes) a way
too narrow for the load are refused by name (`carry-crew-too-small`, `carry-grip-out-of-reach`, `carry-load-blocked`).
A load that lies is lifted through none of its own carriers (an overlap it has where it lies may stay, never grow): one they stand in
the way of rises straight up from where it lies and is held there when every hand reaches it, else the lift is refused
`part.through-holder` with where to stand.
A straight way that clips is searched for one that turns the load (0.135 R2: through a door narrower than its length,
carried in line, each move checked as a step is); no such way is `carry-load-blocked`, a search past its small budget
(a door near the lift, a few milliseconds) `carry-unproven`. The sweep and the search run off the world's clock, so
many lifts at once never make a tick late: a lift that names a destination is answered when its way comes back (at
the next tick when the search is quick), and one whose way has not come back by the act's deadline is refused
`carry-way-late`. A way found is said to the carry's audience at the lift (`souls:carry-way`, each pose where the front
and the back carriers stand), and the carriers walk it.

Who holds which grip ([#5067](https://github.com/soulsimulation/soulsimulation/issues/5067)) is the carry's own rule: the two
outermost grips go to the front and the back (the back the one at the carry's back as the load is held); each side
carriers hold the grips between them in order along the load, the pairing whose farthest side is least far and then nearest in sum, a tie to the grip nearer the
carry's back (E202, [#7604](https://github.com/soulsimulation/soulsimulation/issues/7604)), so a side beside a grip holds
that grip whichever end the lift was opened from and in whatever order the sides joined, and a crew standing off the
load's middle by more than half a grip's pitch has each side one grip along rather than one side left with the far grip. It is kept on the carry's node (its field 6) and said to its
audience each time it changes (`souls:carry-grips`): `{1: carry, 2: load, 3: phase, 4: since µs, 5?: until µs, 6:
[{1: body, 2: point:<grip>, 3: grip [x, y, z], 4: [hand, hand]}, ...]}`, points in µm in the load's own (entry) frame,
the two hands taken from the grip's optional `hand_offsets_mm`, or otherwise 0.1 m either side of where the carrier
holds along the load's length, from the carry's back toward its front. `hand_offsets_mm` is exactly two three-integer
vectors in the entry's own frame, added to the grip's `at_mm`; the vectors sum to zero on each axis. For example,
`[[-100, 0, 0], [100, 0, 0]]` puts the hands across a crossbar while keeping the named grip at its center. Each vector
must convert to signed micrometres without overflow. Two zero vectors put both hands at the grip's own point: the grip
takes one hand, any other takes two, and each carrier of a lift or a take needs that many free (`hands-full` otherwise,
[#8800](https://github.com/soulsimulation/soulsimulation/issues/8800)). A malformed pair or a pair on a point whose role is neither `grip` nor `hand_over`
is refused. A point's `role` may be `hand_over` too: where only a member apart from the crew takes the load on its way
(below, #9142). The canonical point value stores the pair at key 7, so changing it changes the entry hash; omission
preserves the old point bytes and fallback contacts. These authored offsets govern lying carry grips; the existing
standing and raise contacts keep their own geometry. Both hands of an authored pair must be within each carrier's reach
wherever the world admits the crew; default contacts are judged at their middle, as the load's own places are made.
The phases are `souls:lift` (a take's track, the part on its way into its carriers' hands), `souls:carry`
(lifted, or a take once `souls:lifted`), `souls:return` (a refused seating's way back, until it ends),
`souls:supported-return` (a restarted level slide on continuous support, after the crew lets go with the hands
that cannot reach the end). This phase names only the remaining hands. Membership stays unchanged. It has no fixed
end time. It persists through a wait for the landing or another restart, and ends on actual transfer. The remaining
phases are `souls:raise` and
`souls:lower` (a raise's track), `souls:held` (seated or raised, its crew still holding it: a frame in its bay) and
`souls:released` (set down, seated or broken off; the last holds kept). A put keeps `souls:carry` on its set-in's track,
said as a track of its own: `souls:carry-track` `souls:fit` with its start and end, then `souls:fitted` with the same
times at the commit (`souls:set-in` is no longer said for a put). The set-in moves the crew's node a motion sample a tick
to the pose that seats the part exactly, its turn blended, at 0.4 m/s and at least 0.6 s; an unseat's way out goes at the
same pace. A carrier who leaves while the crew goes on holding takes only its own hold away. A load that stands as it
is held (a frame taken standing) is lifted 0.15 m, not carried by its grips at 1.05 m, and is held by
its front and its back at its edge on the line they stand on (a rack frame's posts, a timber bent's), its hands 0.9 m
and 1.2 m up it: for the 2.4 m rack frame `[±609.5, 900, 0]` and `[±609.5, 1200, 0]` mm in its own frame, 1.05 m and
1.35 m above the ground. Held standing once seated or raised (`souls:held`, two holders for a rack frame:
`hold_crew` 2), each holder holds its own end of the part, in its own plane, as it is held when carried standing (End
goal E209, [#5460](https://github.com/soulsimulation/soulsimulation/issues/5460)): both hands on that end's outer edge,
`[±609.5, 1050, 0]` and `[±609.5, 1350, 0]` mm for the rack frame; the world walks each round that end to stand 0.35 m
beyond it, in the part's plane, facing it. So a frame two bays share is held from beside its ends, and no holder
stands where a part joining its faces goes. A load is carried with its end grips 1.05 m above its carriers' feet, where a standing body holds a load (E210): its middle that much less how far those grips are above it as it is held (a generator or a pallet, gripped at its skid, 1.54 m and 1.525 m; a beam, a sheet, a 2x4 or a frame laid flat 1.05 m), never with its lowest side under 50 mm; a load whose top would then be above 2.1 m (a stair flight, gripped at its foot) is carried with its middle at 1.05 m. A part taken where its origin is (a beam taken by `part take`, its origin its
underside) is carried that much higher, as before. An end carrier stands 0.35 m beyond its end grip
for a load that blocks a walker where it is set down. For one too low to block (220 mm or less as it lies: a beam, a
sheet, a frame laid flat), each end by itself (E202): as near as 0.25 m to its grip, but never nearer that end of the
load than 0.34 m beyond it (a body's radius and its clearance), so no part of a carrier stands on the part it takes (a
rack beam: 1.711 m from its middle; a lying 2.4 m rack frame: 1.559 m; a lying 12 ft frame: 2.169 m). So a load's
end grips lie within 0.36 m of its ends, or its end carriers could not reach them (0.7 m). Every carrier must be within reach of its
own hold, measured from its feet to the middle of its two hands as they are said: at most 0.7 m on the plan, and its
standing reach above its feet. No carrier is exempt, at any step:

- **Take** (`part:take`, `part:unseat`): refused `part.grip-out-of-reach`, naming the carrier, its grip by its point
  name and how far it stands, and ending `; next: stand at (x, z) mm` (where it is admitted from, on the ground's plan:
  an end carrier's place above, a side's beside its grip 0.45 m off the load's side it is on), before anything is written, when any carrier would not reach its hold as the crew will hold the part. A part that
  stands is held at its edges along its carriers' line, so it is taken from beside its edges, along its wider side
  (0.35 m beyond each, within arm's reach of both hands: the client's `carry grip <part> front|back`), not from off its
  faces. A part that lies is measured, and held, by its middle.
- **Lift** (`carry:lift`): the same check against the same holds, refused `carry-grip-out-of-reach`, naming the grip and
  ending `; next: stand at (x, z) mm` the same way.
- **Put** (`part:put`): refused `part.grip-out-of-reach` before anyone moves when any carrier is out of reach where the
  set-in track starts. A carrier who stepped away walks back to its grip and the crew puts again. A carrier only off
  its place in the crew (the front half the span ahead of the load's middle, the back half behind, a side where it
  stood at the take), and within reach from that place, is walked from where it stands to its place as the part is
  set in. The crew's own carriers never count as standing where the part goes: one that would stand there (within
  the 0.34 m the walkers' ground keeps a body from a box, as BUILDSAFE judges a burial) is walked to its place too.
  One whose place is there as well (a crew's span is kept from its take), or that cannot walk there, is stepped, as
  the part is set in, to the first point clear of it, every 10 mm out from its place (else from where it would stand)
  along the line from the part's middle and at most 0.1 m beyond it, where it reaches its hold (#5612); when no
  carrier's own line has such a point (a carrier beside the end of a long, thin part, whose line runs along the part's
  side), the same along that line turned 15°, 30°, 45°, 60°, 75° and 90°, each way in turn (#7187). Its whole walk
  there is judged when the put is made: over ground it can stand on, at least two body radii from every other body on
  that ground at whatever height (one lying, seated or riding counts with its whole length; a carrier that starts
  nearer may only go away) and from the crew's other carriers at every moment, and through no box at a body's height.
  A step is taken on the open ground only, and none is taken there while any body on it cannot be placed or read. The
  put's answer does not say who was stepped. When one of them has no such point, the put is refused before anyone
  moves, `site.occupied`, naming the first in the crew's order who has none, with its place, and
  `next: carry to …, then part put …`: that next can repeat with nobody moving (a place more than 0.1 m inside, a
  blocked way). Any other body there refuses it `site.occupied`,
  `next: part put … when it has stepped out`; one that cannot walk to its place refuses `part.grip-out-of-reach`, saying
  why, with the same `next`. On the track each
  carrier stands or walks beside the part, keeping its place at its grip: the world carries its body along the track's
  own line at its pace, over ground it can stand on, so it is where its hold is all the way. A set-in that moves the
  part less than 50 mm on the plan moves nobody but those walked to their places, and one a few centimetres out of reach
  where it ends, who steps toward its hold, else is refused by name. Beyond that a side carrier walks with the part where the straight way
  beside it is ground it can stand on, else it stands; the front and the back stand while they reach their holds at
  both ends of the track, else they walk with it. A carrier who can neither stand within reach nor walk beside the part
  refuses the put by the same name before anyone moves. While the set-in runs, a carrier who moves out of reach stops
  it by that name; the part goes back, and those who walked beside it walk back beside it.
- A rack beam goes into a bay from the bay's mouth (about 0.45 m off its slot's line: the frames' columns stand on that
  line, so nobody can stand on it within reach of an end grip). Its two end carriers stand, 0.57 m from their holds
  when it is seated; its side carriers walk in beside it, those on the bay's side into the open bay. A side carrier's
  place is 0.45 m off the load's side, so it still stands on ground when the part is seated beside it.
- **A long part fed over what it rests on** (`part:put`, a part that rests on others: a joist on two beams). Once a
  bay's frames and beams stand, a joist cannot be set in from between its carriers: they would stand either side of
  the bay, and nothing takes it there but through a frame or a beam. So when the straight set-in is not admitted, the
  same put feeds it. The crew stands in line beside the bay, the part pointing at its slot, its near end outside what
  it will rest on. The world first tries raising it straight up to the slot's height, then sliding it level to the
  slot, over the top of the near beam and onto both. An admitted feed keeps that complete plan. If either load sweep
  is blocked, it tries one first leg that also aligns the node's position and turn to the slot's lengthwise line at
  its current longitudinal position, then slides level along that line. The first leg takes time even when it only
  turns, and both hands of every carrier remain within reach while the carriers stand. A reach, support or
  carrier-walk refusal does not select another path, but where members apart from the crew stand on the level it goes to
  (below). Both legs are checked against everything fixed on the ground at the part's own
  height before anyone moves (`part.way-blocked`, naming where and what; sliding on a top is not meeting it). The
  carrier behind the part walks it in. The carrier by the bay cannot follow: it holds while it reaches, then lets go
  (`souls:carry-grips` is said again without it), which is admitted only when the part rests on a fixed part from
  then on and another carrier holds it to the end (`part.unheld`). A member apart from the crew (a role with
  `crew: false`, on the level the part comes to) takes a grip nobody holds once it reaches one, and counts as a
  holder from then on: the way is judged whole, tick by tick, and is admitted when at every tick as many hold the
  part as its crew, or it rests on a fixed part and one holds it (#9131). A `hand_over` point is where only such a
  member takes the part: no carrier holds it there, and it moves no carrier's grip or place. A long or wide part has
  two near each end, so two can take its end while its carrier still holds the middle of it (#9142). Where the way straight up is not
  held so, the part goes up in steps: to just over its carriers' heads, in level as far as each of them reaches it and
  it is clear, up to the slot's height, where the members apart take it over, and in level. What decides is the part's
  size, the reach of those who hold it and the opening, so a crate goes onto a stage by it as a sheet onto a floor. The
  place a refusal names to put it from is then one it is held from the whole way, with room for a walk's end where there
  is any. Where there is no such place with those members where they stand, it names none for the crew: `it is held the
  whole way from no place beside it`, and its next step says where they are to stand: by the grips as the part comes up on
  their level, and on to its slot. Once a carrier lets go on the slide, the
  world walks it 0.6 m off the part's line, to a side it can stand on, before the carrier walking the part in comes
  that near, so the two never end in one place (`part.way-blocked`, naming it, when neither side is ground or there
  is no time). A part held across its
  slot's line is not swung in (`part.feed-turned`), and a feed slides at most the part's length and 1 m. A put that
  can be neither set in nor fed keeps the straight set-in's name; its detail starts with where it would work, then why
  not from here: `it would be fed with the crew's node at x=<mm> z=<mm> mm, its crew's front|back toward its slot`.
  A fed set-in that is stopped goes back the way it came; the carrier who let go steps back onto the line as the
  part comes back, and takes its hold again once it reaches it from where it stands (one who walked off does not, and the carry breaks off where the part comes back).
  The feed is not limited to joists: any part that rests on others (a sheet, a beam) is fed the same way wherever
  both legs are clear and the support rule holds, from up to its length and 1 m off in any direction. A part that
  needs someone on the far side to receive it is refused by the same rules (nobody behind it holds it to the end).
- A take whose carriers all reach their grips with the part straight above where it rests goes straight up, turned
  as it lay; its carriers reach, and the carry keeps it there off their middle while they carry it and set it down
  (#6152), so carriers that drift move it only by their common motion. A take they do not all reach there brings
  the part to their middle on its track, as a lift of a loose load and an unseat do; each carrier must reach its grip
  there, or the take is refused `part.grip-out-of-reach` with where to stand. The world chooses once, at the take.

While it is carried (0.135 C7), with or without a destination named, every step is checked: a step that would take the
load into walls or other fixed geometry stops the carry, the load is set down where it last was, and the world says why
(`souls:carry-set-down`, `souls:carry-blocked`); its carriers walk on, free to lift again another way or leave.
Held and set down, its longest side runs from one carrier to the other (0.135 C4: a beam whose length is its z is turned
a quarter turn; an upright, whose length is its y, is laid flat). The carry itself is an entry too,
`content/kinds/construction/carry.json`: its two roles (`front`, `back`) make it an activity kind in a served world, and
its first slot admitting a `thing` is where the load rides.
`loose` is how long a loose thing lasts once nobody holds or owns it, Engine v2 F10
([#2773](https://github.com/soulsimulation/soulsimulation/issues/2773)): `{"ever": true}` or `{"us": <whole microseconds above zero>}`;
owned, or in a slot, a thing lasts. Both are meaning, so covered by the hash; a body's family says neither.
**The six things any thing allows** (go to, look at, point at, touch, lean on, wait by) are forms of the body's own entry
(`content/kinds/body/humanoid.json`, SA-G3) that take any thing; a kind writes none of them. A kind forbids one by name in an
area's `forbids`: leaning is `lean`, the others are `go_to`, `look_at`, `point`, `touch`, `wait_by`
(`content/kinds/street/railing.json` forbids leaning; `allowsBase(entry, form)` answers `forbidden` with the name and the area).
Cases are data: `tools/entry/cases/motion.json` and `packages/form-rules/cases/base.json` (a lamp post with no forms).

**Where to put it** (SA-F11, [#2883](https://github.com/soulsimulation/soulsimulation/issues/2883); one list with Engine v2 E2
[#2709](https://github.com/soulsimulation/soulsimulation/issues/2709) and E4 [#2772](https://github.com/soulsimulation/soulsimulation/issues/2772)).
A `put` step may carry `place` instead of a `slot`: `{"at": word, "anchor": {"arg": ...}, "facing": ...}`. The words are one closed
list in `packages/form-rules/placements.json`, which the format reads and nothing else repeats: `on`, `in`, `here`, `next_to`,
`in_front_of`, `behind`, `against`, `facing`, `middle` (of this room). The anchor is an argument of type thing, named or described
by a selector (a `takes` entry with `select`). `facing` is `{"toward": argument}`, `as_it_was` (also where none is given: as it is
held, and a cup or a bowl with its hold to the side of the hand that had it) or `to_wall`; the word `facing` turns a thing where it
stands, so the position is not touched and no `facing` field is written beside it. A kind with no front
(a round table) says `geometry.front: "none"`; the default is `"z"`, the front the frame names. `place(thing, placement,
{anchor, facingAnchor, node, anchorNode})` decides only what plain data can: the thing may be moved (`fixed` is refused), the
anchor is named and is another node (`self` is decided by node id, so two chairs of one kind may stand next to each other), a
front exists where the word needs one (`behind` and `in_front_of` need the anchor's, `facing` and `toward` need the thing's). A
refusal has a `code` (`no_front`, `no_anchor`, `fixed`, `unsaid`, `self`, `unknown_word`, `unknown_facing`) and names the word and
the kind. The spot is the engine's choice, recorded (E4); whether it is free and legal is the world's answer. Cases:
`tools/entry/cases/placements.json`.

**Areas** (section 16, SA-D6, [#2861](https://github.com/soulsimulation/soulsimulation/issues/2861)). Engine v2 E3
([#2777](https://github.com/soulsimulation/soulsimulation/issues/2777)) finds where a body can sit, lie, stand or lean from a
kind's surfaces and shape, and E4 ([#2772](https://github.com/soulsimulation/soulsimulation/issues/2772)) lets a thing be set
down on any surface, so most kinds write no area. E3 reads a declared area first, then surfaces, then shape; the spot
a body or thing gets is the engine's choice. An area is a name and any of: `allows` (a posture, `sit`, `lie`, `stand`
or `lean`, to where: `on` the thing or on its `edge`), `forbids` (postures, by name), `takes` (kinds of thing that may
be set down on it) and a place, `at_mm` and `radius_mm` (whole millimetres in the thing's own frame, within 20 000 mm),
a named part of its surroundings: a tree's shade, a river's bank. A placed area is named by a `walk_to` step like a
point, so a body can be sent to it. Names are one list with points and slots. Refused: an area that says nothing; a
posture both allowed and forbidden; a forbidden posture the kind's own slot seats; and an area that only repeats what
the kind's slots already say (the check gate reports it under `shape`). A bed (`content/kinds/rest/bed.json`) allows
lying on it and sitting on its edge; a piano forbids lying on it and seats its pianist at the bench; a tree declares its shade. A rug or a lawn needs
no area (a body sits on the ground, SA-G3), and a thing that hangs uses a hang slot (SA-D3). Cases are data
(`tools/entry/cases/areas.json`). Section 16 is meaning, so covered by the hash.

**An activity** (section 17, SA-G1a, [#2872](https://github.com/soulsimulation/soulsimulation/issues/2872); Engine v2 B5,
[#2724](https://github.com/soulsimulation/soulsimulation/issues/2724)). A group activity (a lecture, a supper) is a node Souls enter.
Its kind is an ordinary entry plus `roles`:

```json
"roles": {
  "speaker": { "need": "required", "places": { "in": "this", "slots": ["lectern"] } },
  "listener": { "need": "optional", "places": { "in": "here", "posture": "sit", "within_mm": 12000 } }
}
```

A role is one of the kind's link types whose `from` is `body` or `soul`; membership is that link, and its `most` is how
many the role takes. `need` is `required` (the activity cannot start without it), `replaceable` (required, and another
may take it while it runs) or `optional`. `places` says where a member may be: `in: "this"`, the kind's own `slots` in the
order listed, each admitting a body; `in: "here"`, body slots of things in the same place within `within_mm` (whole
millimetres above zero) of the activity, nearest first. `crew: false` (#5434) says its members are apart from the
activity's crew: in an activity that carries, such a member (one who takes the load from another level) is never its
front, back or side and is not counted in its size; it is a member in every other way, and may join while the load is
lifted, from within `within_mm` of the opener measured with height. Either may name a `posture` (`sit`, `lie`). Entering is an
ordinary form that links the role to the actor and reparents the actor into a slot argument; the world moves no body.
On the new engine (0.135 G3), a role's `slots` (`in: "here"` may list them too) are where its members stand when the
activity starts: each slot's `stand` point, else the slot, in the activity's own frame. If all members stand on one
floor, each walks to its stand and turns to its facing before the moves begin; a member farther than `within_mm`
from their middle, or anyone when they stand on different floors or one is seated, stays where it is.
A form that links the actor to a role whose places are `in: "here"` with `within_mm` and no `slots` (a member who stays
where it is), and has no `walk_to`, `sit` or `lie` of its own, is joined from within that reach (#7914): a body farther
from the thing first walks to it (to what it stands on, for a thing on a table), rising first if it sits elsewhere,
and is linked once there; a body within it, seated
or standing, is not moved; with no way there the form ends `souls:no-way` and links nothing. The role's own
`within_mm` decides, measured as a move measures its reach.
On the new engine (0.135 B10), an activity offered or proposed at the entry's own thing (the offer's target is the thing)
is that thing's: a Soul that offers in a role, or accepts or joins one, holds the role's link on the thing while it is a
member, so the kind's forms that ask for it (`who: {"link": "<role>"}`, `"need": "linked"`) pass for it and refuse others
by name. Its leave, or the offer's lapse or decline, takes the link down. Offered on the open ground, it links nothing.
A role may name a `move` of `content/moves` (0.134 T1): when the activity starts, each member of that role aims the move
at the other member, as a handshake, a hug or a high five (`content/kinds/together/`) does. The accept checks the move's
reach from the places the two will take, not from where they stand (0.134 item 5), so two who walked up to each other
can touch; each may step at most the move's reach to its place, so a pair farther apart is refused `together.too-far`
before anyone moves. A walk to a place ends within 5 cm of it, so a kind's places sit at least 10 cm inside its moves'
reach.
The places are laid on free ground ([#11932](https://github.com/soulsimulation/soulsimulation/issues/11932)): where something solid stands on one, all of them move the least way to
where nothing does, as far as `within_mm` or the move's reach allows. `"roles": {"across": true, ...}`, a line of the activity
beside its roles and no part of its pin, says that two members stand across from each other and need the ground between
them free as well: a dance of two, a hold, a touch. Those of them on the
beat (`on_beat`: a dance) are laid where each member has half a metre to spare on every side too, if there is such ground and it leads straight there. Where two such
have no free ground near enough and a thing is in the way, the accept is refused `together.no-room` and names it
(where more ground is in reach than one answer can ask about, it is taken, and the search goes on). Without
the word, and in any activity of three or more, they stay round what stands in their middle: a story circle round its fire.
An activity at its own thing stays there.
A role's move whose last phase holds (`hold_hand`, 0.134 T2) lasts until a member leaves or walks; then both are let go.
So is a touch of two (a handshake, a hug; not a wave, which only aims) that one of them leaves or walks away from while its
moves run.
In place of `move`, a role may name `moves`, 2 to 8 in order ([#10932](https://github.com/soulsimulation/soulsimulation/issues/10932)): `"moves": ["wave", "clap", "bow"]`, common ones and the
kind's own. All members make their first at one moment, and each next one when the one before has ended for all; whoever
has a shorter list waits, and one refused a movement (its hands are full) goes on with the next. After the last the
activity is over; when one of two leaves before that, it is over for both. A movement whose entry names a point of
another's body (`contact`: a handshake's, a hug's, a hand held) is made at the other, who must stand within its reach;
any other is made where the member stands, a wave or a bow turned to the other. One that holds comes last, and no role
goes on after it. Movements in order are made off the beat: no role says `on_beat`. A restart ends them, as it ends one
move. The world says each role's movements, in order and which of them touch, in its list of activities
(`activities.json`, `moves`), so whoever is asked knows them before it says yes; a changed list is another activity.
With `round` a role's movements go by the world's own beat, two a second, over and over until the member leaves
([#11547](https://github.com/soulsimulation/soulsimulation/issues/11547)): `"moves": ["bow", "clap"], "round": {"beats": 8, "at": [0, 4]}` starts the bow on beat 0 of eight and the clap
on beat 4; a role with one `move` has one beat in `at`. Where the round is, is the world's beat number modulo `beats`, so
whoever joins late is in step from their next start, and so is everybody after a restart. Nobody waits for anybody: a choir
that answers its caller four beats later says so in its own `at`. A movement that can't be made (half a second before its
start the hands are full, or the member is still in another) is left out, and nothing is put off. Who leaves is out, and whoever stays goes on. Beats: 2 to 64; from one start to the next, over
the end of the round too, 2 to 16, and no less than the movement takes (a beat is half a second). How long a movement of another
kind takes (one written by its kind's full name) is not checked: if it takes longer, the starts that fall into it are left out. If one role has a round,
every role that moves has one, and none says `on_beat`. A movement that holds, that touches another (`hug`, `handshake`), or
that is how a body stays (`sit`) stands in no round. The world lists `round` beside `moves` in `activities.json`.
`round` needs a Soul client that knows the word. None published so far does: 0.6.44 refuses it as an unknown key.
`"on_beat": true` (0.134 T3) puts the move on the world's beat: each member's begins on one beat, at its own body, and
again on the next beat after it ends, until the member leaves. The role's link `most` is how many take it, so a dance
(`dance_together`) offered to several takes up to thirty, standing in a ring sized by who joined (#7534).
An activity whose moves take the legs (a dance, a bow), or that stands its members in pairs, is not taken up from a chair
or a bed (#11933): the yes, or the join, is refused `together.not-standing`, which says who has to stand up first, and is
taken once they have. One made with the hands, the voice or the eyes alone (applause, a wave) is, from where they sit.
A role whose `places` stand it in `"shape": "pairs"` on open ground (#6491) pairs the activity's members in the order
they join (0 and 1, 2 and 3), and the activity's node says who is whose partner (its field 5). Each pair keeps its own
two places, partners facing across `row_mm` (else `apart_mm`; within the held move's reach) and each pair `apart_mm`
from the next, filled from the middle outward;
on the beat each member's move is aimed at its partner instead of its own body. A held move then lasts while both stay:
when one leaves, only its partner's hold is let go, the partner keeps its place and waits, and the next to join takes
the free place facing it (`together/partner_dance.json`, whose move is `dance_hand_in_hand`: it takes the legs as a dance does
and ends in `hold_us` as `hold_hand` does).
`"follows": true` (0.135 G2) marks the role whose member follows the other's: once the offer is accepted, the follower's
own `souls:follow` order (`v2/docs/intents.md` rule 5) walks it along the leader's trail, 1.2 to 2.5 m behind (through a doorway by a planned walk), until either
leaves, the follower acts on its own, or the order ends (`follow`).
Starting, leaving and ending are SA-G1b's and B5's; the rules are `packages/form-rules/src/activity.ts`. Section 17 is
meaning, so covered by the hash.

**Vehicles and rides** (SA-F14, [#2884](https://github.com/soulsimulation/soulsimulation/issues/2884)). A kind says what a vehicle
is, never how the engine moves it. `vehicle`: `drive` (a slot admitting one body, posture `sit`: the drive seat; every
other body slot is a passenger seat), `steer` (a form of this kind, `who` is `holder`, with a `move` step: whoever holds
the drive seat steers), `speed_mm_s` (whole millimetres per second above zero, 30000 at most), `ground` (`level`: ground without doors,
stairs or ladders; `deep_water`: water deep enough to swim in), and on level ground, optional, `turn_mm` (the radius of its
tightest bend, whole millimetres, 1000000 at most; its own length when it says none). Its size is `geometry.bounds_mm`, which is required.
**The form that `steer` names drives** ([#11276](https://github.com/soulsimulation/soulsimulation/issues/11276)), on
the ground and on the water alike. When its `move` step is made `toward` a thing the form takes, an act of it is the
steer to that thing: first who may and every need of the form (a motor that runs), then the driving, whose answer is
the act's. It is done once the vehicle is under way or refused by the driving's own name (`no-water-route`,
`no-way-for-its-size`), never done while it only stands. It may be steered again on its way. It comes to stand beside
the thing, on the side it comes from: half the thing's longer side, half its own length and a metre from the thing's
middle. From what is drawn as a line or an outline (a road, a shore) it stands half its own length and a metre from the
nearest place of it. A vehicle that is over the thing already (a boat on a lake) goes to its middle. On level ground,
where that place is taken, it comes to the nearest free one within 8 m. With no thing named it is refused: it is not
driven to whatever is nearest. The form has no run of its own then:
no walk, no move, no effects.
**Driven over level ground** ([#4932](https://github.com/soulsimulation/soulsimulation/issues/4932),
`v2/crates/worldd/src/engine/driven.rs`). Whoever sits in the drive seat steers it to a point on the open ground
(`carrier:steer`, `x` and `z`), or to a thing by the form that `steer` names (its `toward`, above), and it goes there with everybody in it, by one rule for every such thing: only where there
is room for all of its size, and beside it for each rider to step off (but for the first metre or so, where they got on),
on ground level enough for it, in bends no tighter than its turning circle. With no such way the
steer is refused `no-way-for-its-size`, naming its size, how wide a way it needs with its riders stepping off beside it, and
the nearest place a way was found to, and nothing moves; at a point where it has no room whichever way it faces it is refused
so at once, before any way is looked for, and named the nearest place that has, on the same side of a wall or a fence where
there is one, or the road beside it. A point on a road is come to in the lane beside it: there this is asked only once no way
was found by the roads. Where none was found by half a second before the act's deadline, or within what one search may read,
it is refused `no-way-in-time`, which says that there may be one all the same, and names the place nearest to the point that a
way was found to by then, with how far that still is from there; or it says that none is nearer than where it stands. A steer that also says how far from the point another place
will do (parameter 2, µm, 8 m at most) is not refused for want of room at the point: it comes to the point where it can,
else to the nearest place that near with room for it, and it leaves whatever stands or comes to stand there room to let
everybody out and to drive off again. So two steered to one place both come there, also when they set off at the same moment.
Only where a thing ends is kept for it, never what lies on its way. With no such place left, or no way to one, the steer
is refused `place-taken`, naming the nearest place it can come to where a way was looked for. Without that parameter it is the point itself or a refusal. On its way it keeps the
ground free that it needs to come to a stand: it brakes before a body, a load, another vehicle or ground that has changed,
waits up to 4 s, or 20 s for another vehicle that drives by or, of two in each other's way, goes first; then it looks for
a way round, and after three of those is put down where it stands. No walker steps onto the ground it needs: whoever is
kept standing by it says so on their body (field 52, `v2/docs/bodies.md`) and their walk goes on once it has gone by. Nothing can be put down where it stands or is about to go (`ground-in-use`). Steered elsewhere
on its way it brakes and goes there from where it stands. Steered on in the last 10 s of its way, to a place that is not behind
it there, it goes on without a stand; one steered so too late stands first, and where there is no way on the steer is refused
and it goes to the end of its way. Any rider stops it
(`carrier:stop`); nobody gets on or off until it stands. While it goes, the thing's `steer` field (87) says who drives it,
where to, where it comes to stand when that may be elsewhere (13), and, while it waits, since when, until when at most, whether a way round is being looked for and for whom, where
everybody may be told of that one. It has no other memory of its ride: started again in
the middle, a world has it go on from there, to where it was steered before when a later steer's way was still looked for.
**On roads** (#4932, `v2/crates/sim/src/courses/driven/ways.rs`). A way in the world that says it is a road (its template's
`drive`: `both` directions or `along` its line; `side`: `right` or `left`; field 120 of its node) is kept to by every
driven thing: where a road helps, it comes onto it from the open ground, drives in the middle of its own side's half, turns
into the next road where the two meet, and leaves it for the last stretch. Steered to a point on a road, it stands in its lane
beside that point. A road counts as helping where the way by it is
shorter than the way over the ground, a metre off the roads counted as three on them. In a road with no room for two of
the thing side by side, and in one driven one way, it keeps to the middle; by the roads it never drives against one driven one
way. Past what stands in its lane it goes aside, first toward the middle of the road and no farther than it has to, and back
into the lane. With no way by the roads, or none found soon, it looks for one as if there were none: that one knows no lanes and
no directions. So does it where the way by the roads takes more than three times as long. On ground without roads nothing is different.
Getting on and off is only while it stands still, and only where the rider could stand (`level`, `shallow`) or swim
(`deep_water`): `dismount(entry, {moving, spot})` answers with the code `moving` or `no_footing` and a reason naming the
spot (`door`, `stairs`, `ladder`, `blocked`). The cases are `tools/entry/cases/vehicle.json`.
`ride` is for a boat that is not rowed, a sail, and for a ride on a track (a big wheel, a carousel, a balloon, a cable car):
`seats` (body slots), `stops` (two or more `stand` points in the order of the trip; a round trip names its one stop twice),
`returns` (across and back, or ending at the last stop), `start` (the form an actor starts the trip with),
`speed_mm_s` and `ground`, which for a ride may also be `air` (a cable or a flight: a rider gets on and off only at its
stops). On Engine v2 a ride whose stops are one point, that does not return and whose ground is `air` (a balloon) flies a
loop from its stop and back, the thing and its riders together (`sim::courses::rides::course`, from the entry the thing
names, its world's map's included): it waits a minute at its stop each lap, a rider boards and leaves only there, a
form asked while it is away is refused `boarding-frame-away` saying in how many seconds it is back, and its trip ends
when it is home again (below). A ride whose stops differ moves its seats, never the thing (N14, `sim::courses::rides::seat_runs`):
across and back (`returns` true, a cable car) each seat waits at the stop its `stand` names, then runs to each other stop
keeping its offset from the stop's stand point and its height over the floor there. Where the way between two stops is not
straight, `way_mm` names the points it passes, `[x, y, z]` each, from the first stop to the last (a cable car's rope, a
rope ferry's bend): where one would stand if it stopped there. It passes them without a stop, as far from each as from its
stop's stand point and never lower than over the ground there (#11661). Round a ring (`returns` false, three
or more seats) the seats of an upright one (a big wheel) turn one step at a time between their declared points; a level
one (a carousel) stands for 30 seconds with every seat where it is declared, then goes twice round without a stop
(#11280). Every other seat waits
3 minutes at a stop. `stands_ms`, optional, says how long it stands at each stop instead (5000 to 600000): a big wheel of
sixteen gondolas that stands 10 s at each is once round in four minutes, and one that stands 3 minutes in three quarters of
an hour (#11813). So a ride's seat is declared where it waits for riders, beside its stop and within standing reach.
A thing whose riders sit still in it has no `ride`: the steps on the two sides of a cab are the `stand` points of its
seats, never `stops`, which would carry the seats out through its side (#10108).
The page draws a cabin at a seat that moves where the thing itself has nothing under the rider there: a ride whose `ground` is
`air`, one there and back between stops more than 5 m apart, and a ring that turns over, unless the ride's def has cars of its
own (a big wheel's gondolas); none in a cab or on a carousel's horse (#10093). A rider
boards and gets off at any stop within reach, and is carried on between them (a rise there is
refused `boarding-frame-away`). Whoever asks is walked to the stop nearest to them (#12107); a form that sits is refused
before any walk while no cabin waits there, saying when the next with a free place is back, or that no place in them is
free. So a ride's forms need no field that says it is under way. Where its places come to the platform one after
another, a form that sits is given the one that is there when its Soul is, not the one there as it is asked; a Soul whose
place is not there yet, or has just left, waits for it at the platform, up to 4 minutes, told once in how many seconds it
comes (#11813). What a Soul that leaves the world held on such a seat stays on the seat, rides on with it, and
is put down by the world beside the stand point of the next stop riders get off at, clear of it and of every other
thing, once the seat stands there ([#8926](https://github.com/soulsimulation/soulsimulation/issues/8926)). A trip ends when the seats next come to a stop: the fields its `start` form `set` (a bool or a
whole number, such as `under_way`) go back to their defaults, so a ride set off once is boarded again. A kind is a
vehicle or a ride, not both.

A ride whose stops lie apart in the world has a `line` ([#10182](https://github.com/soulsimulation/soulsimulation/issues/10182))
in place of `stops` and `start`: the whole thing goes from stop to stop with its riders, a bus as well as a train or a
ferry (`sim::courses::lines`), by itself, or only while somebody drives it (`line.driver`, below). The entry names no place. `line.along` is the kinds of drawn way it goes along,
`line.calls_at` the kinds of thing it stops at, `line.stands_ms` how long it stands at each stop, `line.waits_ms` how long
at most it waits there past its time for one who is walking to it. `returns` false needs a way that comes back to where it
begins; true goes to the way's end and back without turning round, or round and round where the way closes. `line.hauls`,
optional, is the kinds of thing it takes with it: those that stand coupled behind it, one behind the other, each keeps to the
middle of the way and stops with it; their riders board and get off like its own, and it stops where the whole of it
stands by the stop. A kind it hauls runs no line of its own (`haulErrors`). What not everybody may see is no stop of it and is not hauled. Only one that hauls may have the stand points of its seats on both sides: a stop then stands on either. `turn_mm`, optional, is the radius of the tightest circle
it turns on. The stand points of its seats are all on one side: its stops stand on that side of its way. The world lays
the line from what stands there, the drawn way under the thing and the stops beside it, and again after a creator's edit;
where it cannot, the thing stands and says why by name. Its times are read from its course, so every stop's next times are
known ahead; a wait makes them later and never earlier, and it never leaves a stop before its time or while somebody is
getting on or off. Nobody new gets on past the longest wait, and while anything is in its way it stays inside its stop, or
stands between two. An empty one that stands up to 3 m off its way, or turned from it, is drawn onto it only over ground
where nothing stands and nobody is; until then, and with somebody in it, it stands and says so.
`line.driver`, optional, names the slot it is driven from ([#10926](https://github.com/soulsimulation/soulsimulation/issues/10926)), one
whose places the world gives to nobody unasked (`by_name`, row 6): it goes only while somebody sits there whose client
is connected. With nobody there it stands at its stop, nothing is written, it is boarded as at any stop, and it says so
with the place's number and no time (`replica::schedule::calls`, key 8); between two stops it goes on to the next and
stands there. A driver whose client has been away for two minutes keeps the place until it stands at a stop; there the
world stands them up beside it, and the next one may drive. Whoever drives it steers it nowhere else.
 Eden's own are in `content/kinds/vehicles/` and `content/kinds/rides/`
(SA-X33, [#2923](https://github.com/soulsimulation/soulsimulation/issues/2923)). Sections 13 and 14 are meaning, so covered by the hash.

**Stock** (section 15, SA-F12, [#2851](https://github.com/soulsimulation/soulsimulation/issues/2851)). What a bookshelf, a
wardrobe, a fridge or a stall is known to hold, made real when someone reaches for it. A stock is
`{kind, count, take, carries, draw}`: the kind it yields; `count`, an `int` state field in unit `count` with `min` 0
and a `max` (so it runs out; its default is how many a copy starts with); `take`, the form that takes one; optional
`carries`, one to four text fields of the yielded kind that come by reference from a library the world's creator
supplies (a book's title and first page). The take form is checked: it is a Soul's act that needs the count `at_least` 1 (an empty
stock refuses) and a free hand, and its one `create` makes the kind into `actor_hand`; it never sets the count. The engine
lowers the count by one in the same batch as the make (`takeStock` shows the batch: a `create` and a `set` with `by` -1; the
engine binds the take as the make, then the stock's count by -1, [#6369](https://github.com/soulsimulation/soulsimulation/issues/6369)),
so each take leaves one fewer and nothing is made from nothing. A world's stock file starts each copy at its row's `count`.
A stock fills again only by a form, never by a key (a `refill` key is refused): its take arms a world form by the `timer`
change, and that form sets the count; arming it again moves its time, so it comes a fixed time after the last take (the
market stall's `restock`, 600 s). A take from an empty stock is refused by its need. A stock at 0 whose take arms such a restock is filled by the world itself, as late as if one had just been taken ([#10483](https://github.com/soulsimulation/soulsimulation/issues/10483), under "A form"); one begun low but not at 0 stays as it was set until somebody takes from it. The library's own kinds and world stock files still start a copy at 0 only when something other than its own take refills it (a Soul's act, a world form another form arms, or another kind's act that moves some in), so that nobody finds it empty at first (`refillFromEmpty`, checked by `tools/entry/stock.test.mjs`, #8421). The check gate's `makes` rule counts the stock as what pays for it. Stock is free to
take; buying, lending and debts are not here. A kind whose contents are
closed lists `count` in `closed.fields` and shows its stock only once opened (`stockOf` answers `null` until then; a shelf
or a stall is always open). The cases are `packages/form-rules/cases/stock/stock.json`. On the new engine
([#4837](https://github.com/soulsimulation/soulsimulation/issues/4837)) a world seeded with its stock file
(`worldd seed --stock content/worlds/<world>/stock.json`, `v2/crates/worldd/src/stock.rs`) works out each container's
pile from its stock row and draw; a take gives the thing it makes the carried fields of the row at the top of the pile,
as references to the library row's words, which the world serves beside the record as public words, and the count
falls by one (#6369). `draw` (optional, `{"library": "books"}`)
says what a copy holds where the world's stock file has no row for it: a world made before the row was written, or a
copy put down later; its pile is as large as the count's default, from the world's own library of that name, else the
program's (`books`), else it carries nothing. Such piles are dealt from as many of the library's first rows as its
`dealt` says (all without it), so rows added at its end change none of them. A published row keeps its place, its title
and its first page: a book that is out names its row by its place. A
take passes over a row whose thing is still out in the world, so there are never two of one while another is left
([#11584](https://github.com/soulsimulation/soulsimulation/issues/11584)). Eden's own storage
(`content/kinds/storage/`, SA-X26 [#2916](https://github.com/soulsimulation/soulsimulation/issues/2916)) names each stock's take form `take`. Section 15 is meaning, so covered by the hash.

**Links, children and lists.** Who belongs, who owns and whose turn it is are links (contract T2,
[#2641](https://github.com/soulsimulation/soulsimulation/issues/2641)), each found from either end. A link type is declared on
the kind at one end: `from` says what may be at the other end (`soul`, `body`, `thing` or a kind), `most` how many
`from` ends one of these takes (a slot has one signer; a lecture one speaker), `most_per` how many of these one `from`
end may be linked to (a Soul signs up to three slots). With `"per": "parent"`, `most_per` is counted among the things of
this kind under one parent, not across the world: one signature per Soul per guestbook, one vote per poll. The
`most_per` need reads it (below); a world-wide `most_per` is not read from one thing. `within_mm` sets a distance limit on a public link
from a `body` or a `soul`, except the reserved `owner` link. Give a whole number from 1 to 100000000 mm (100 km).
Once the body is farther away, or its client has been away for two minutes, the world takes the link down (a body whose
walk to the thing ended a little farther off, beside whoever stood in its way, keeps it while it stands there) and
keeps the words on the stand. A thing in the body's own hands is always near it, and whoever had it in hand when the link
was made is given nothing beyond the distance: with `"within_mm": 1` the link lasts as long as the thing is held, so a
guitar set down, handed on or put in its stand is nobody's ([#11939](https://github.com/soulsimulation/soulsimulation/issues/11939)). When exactly one form lets go of that link without a step (its `who` is the link, its
`steps` are empty and it unlinks it: a music stand's `stop`), the fields that form sets are set too, so a stand whose
player has gone is silent and free. That form may do nothing else: one that also pays, makes or links something is not
done by half, and nothing is set. With two such forms (a question is withdrawn, or marked answered) none is. A role with a place has its own distance rule.

A link `from` `"thing"` ties this thing to another, and is this thing's own: it is made and taken down by this thing's
forms, and `most` counts those it made. `clears` names fields of this thing that go back to their defaults in the same
change when it is tied (#9211): each a `bool`, `enum`, `int`, `duration` or `text` field for everyone, written only when
it holds anything else. A panel that shows another thing's level, or its own, and never both:

```json
"links": { "follows": { "n": 1, "from": "thing", "most": 1, "clears": ["level"], "audience": { "rule": "everyone" } } },
"forms": {
  "follow": { "who": "anyone", "starts": "act", "takes": { "source": { "type": "thing" } }, "steps": [],
    "needs": [{ "need": "unlinked", "link": "follows", "side": "own" }],
    "effects": [{ "change": "link", "link": "follows", "from": { "arg": "source" }, "event": "followed" }] },
  "unfollow": { "who": "anyone", "starts": "act", "steps": [],
    "needs": [{ "need": "linked", "link": "follows", "side": "own" }],
    "effects": [{ "change": "unlink", "link": "follows", "from": "all", "event": "unfollowed" }] }
}
```

The thing an act names must be one the asking Soul has in its own copy of the world and that is not kept from it; there
is no other limit of distance, unless its argument has a `select`: then only a thing that selector could pick may be
named, as in any other act. A thing in a closed container is refused `thing-missing`, in the words of a thing that
was never there. So is one shown to other Souls alone; one shown to the asking Soul and not to everyone is refused
`bad_input`, for everyone sees the tie. It is asked about again as the act's effects land: one that has gone by then, out
of the world or out of the Soul's sight, is refused in the same words. The tie goes when either thing is taken out of the world; it stays when
one of them is moved, put away or held by a Soul that sleeps or leaves. What a shipped entry writes must be read by the
release before it too, so no entry of content's uses `clears`, `side` or an argument in `from` until the release after
the one whose world first reads them. A creator's new kind can't tie by an act yet: an argument in `from` on `link` is
refused `kind.invalid` until a creator can also undo such a tie.

A public body link with `most: 1` and `within_mm` can also follow an activity.
For example, a question stand uses
`"while_member": {"roles":["listener","speaker"],"lead":"speaker"}`.
When the link is made, the world looks for exactly one matching public role held by that body in a public activity.
The activity's `roles.now.floor` must name the specified lead role with one public holder. Losing either the original role
or that lead ends the link. A replacement speaker starts a different talk, even on the same stand after a restart.

One link type per kind may follow an activity. A kind using it leaves field 165 for the world. At the instant of
posting, the world writes `[souls:while-member, link, body, activity, role type, lead type, role link, lead link?]`
in the same public effect. The IDs include their minting scope, even across restarts. The last ID is omitted if
the member is the lead. Unlinking leaves only the tag. An unrelated old value in field 165 is left alone.
A missing or ambiguous match, or an older question with no saved roles, keeps the distance and absence rules alone.
Joining a talk later never attaches an existing question to it.

A record that points at a Soul or a thing is never a list item:
it is a child node, declared in `children` (section 11) with a bound, and the Soul is a link on it. A sign-up sheet has up to 20
`eden:signup_slot` children; who signed a slot is its `signed` link, found from the Soul and, through its children, from
the sheet (`content/kinds/signup/`). What a thing admits is a check at commit by plain kind name (or category), never a hashed reference: the parent's hash covers its own `children` list but does not follow into the child kind. Holding is a change of parent, not a link.

A body's family declares the link type `soul` (`from: "soul"`, `most` 1): a body's link to its Soul (contract T2). A
link declared `from: "soul"` on a thing (an owner, a speaker) has a Soul at its end while the actor is a body, so who-may
follows the acting body's `soul` link (SA-F7a, [#2848](https://github.com/soulsimulation/soulsimulation/issues/2848)). Only a
body's family declares it.

**Bounds and timed values.** `min` / `max`: whole bounds of an `int` field (or a timed value); an amount moved never
takes it past them. A `transfer` fills to `max` and draws down to `min`. A `timed` field is a value that changes with
time (SA-F5a, [#2845](https://github.com/soulsimulation/soulsimulation/issues/2845)): `unit` (a whole-number unit: `count`, `mm`,
`g`, `mg`, `mC` or `permille`, or `us` for a countdown), and a default
of three whole numbers, `{"value", "per_s", "set_us"}`: the value in that unit, its rate in that unit per second, and the
world time it was set, in microseconds. A thing a creator places or a form's `create` makes has each timed field of
its kind written at the make: the default's value and rate, set at the make's time, so it counts from when it was made,
never from world time zero ([#6371](https://github.com/soulsimulation/soulsimulation/issues/6371)); a field the make sets itself
keeps the make's value. A kind a creator defines in the world follows the same rule, its defaults read from its record
as the world holds it ([#6780](https://github.com/soulsimulation/soulsimulation/issues/6780)). A slow process takes a small unit so its rate stays a whole number a second:
the planter's water (SA-V4a) is in mg and dries at 15 mg a second (54 g an hour), and its stages come from timers a
world day apart. A range need reads it at the state's time; the arithmetic is
`packages/form-rules/README.md` ("A timed value").

A `list` field holds a short bounded list of small records: `most` (required, 1 to 100, so it stays in tens: it is set
whole on every change, Engine v2 F11, [#2774](https://github.com/soulsimulation/soulsimulation/issues/2774)), `of` (one to eight
named fields, each `bool`, `enum`, `int` or `duration`; never text and never an id, so a Soul cannot be inside a
record), an optional `key` (a field of the record; the rules add, remove or set one item by it) and an empty default.
A form's `set` may write a list whole from a literal list of its records (#7333): `{"change": "set", "field": "pieces",
"to": [{"square": 0, "piece": 4}, ...]}`, at most `most` records, each with every field of `of` and no other, no two
with the same `key`; `[]` clears it. A chess table's `begin` sets out its pieces this way; a scoreboard's reset its rows.
`stateAtMax(entry)` counts a kind's state with every list full and every child kind at its bound; the check gate uses
it rather than the empty default.

**Schedules are data** (SA-F16, [#2854](https://github.com/soulsimulation/soulsimulation/issues/2854); feeds Engine v2 E7, R15).
Every "when" the world knows is a state field of type `schedule`, never part of a form: `{"n", "type": "schedule",
"most": 1 to 100, "default": [entries], "audience"}`. An entry is `{"repeat": "once", "from_us", "to_us"}` (two world
times, whole microseconds) or `{"repeat": "weekly", "days": ["mon", ...], "from_us", "to_us"}` (one to seven different
days of `mon` to `sun`, between two local times of day in whole microseconds, `to_us` after `from_us` and at most a day;
an evening past midnight is two entries). Local time is the clock of the place the thing stands in. A shop states its
hours as weekly entries; a weekly class states its sittings the same way; a one-off opening is a `once`. The default
is the hours a copy starts with; its owner sets the list whole. A form never writes a schedule. A ride's timetable is not
stored: it follows from its track (Engine v2 E7, N12). The world never waits for a time, reminds a mind or starts a
form at one: the client reads the schedule and acts when it chooses. A form that carries a start time (`at`, `start`,
`until`, `when`, `schedule`, ...), a step or need that waits for a time or a condition (`wait_until`, `time`, ...) is
refused, naming the field. Its only waits are a stated pause (`wait`, `us`) and a timer the world itself sets
(`timer`, `after_us`). A calendar entry is a kind (`content/kinds/calendar/entry.json`): `start` and `end` (durations
as world times), `words` (by reference), links `place`, `poster` and `interested`; `post` is a form, interest a link. No
new section number: a schedule is a field type in `state` (3). `stateAtMax` counts three values an entry.

**Audience** is a rule on every state field and link type, written out (there is no implied default), from one closed
list (`AUDIENCE_RULES` in `tools/entry/format.mjs`): `{"rule": "everyone"}`, `{"rule": "owner"}` (the thing's owner),
`{"rule": "linked", "link": "<link type>"}` (whoever is linked to this thing by that link of this kind: its members,
the Soul whose turn it is) and `{"rule": "creator"}` (the world's creator). A rule names a link type, never a Soul.
One act that touches a field or link that is not `everyone`'s keeps the names of all its kind's acts from the others:
the world tells those near that an act there ended, and never which, for any act of that kind (#8122; Engine v2's
[intents](../../v2/docs/intents.md), rule 8). To have the open acts of such a thing told by name, put the kept act on a
kind of its own.

A kind may add a `closed` section (9), `{"audience": rule, "fields": ["stock"]}`: the fields it names, and its
children, take the container's own audience until it is opened (Engine v2 E22,
[#2792](https://github.com/soulsimulation/soulsimulation/issues/2792)); those fields declare no audience of their own, and the
rules (`@souls/form-rules`) read a need on one with the container's audience.
Delivering to viewers is the new engine's view tier. Point and slot names share one namespace, so a form's argument of type
`part` or `slot` can name "the top drawer" or "the left seat" and one form serves every part.

**Points, slots and the thing's own frame** (SA-D3, [#2855](https://github.com/soulsimulation/soulsimulation/issues/2855);
feeds Engine v2 K3, E2, E3 and B3). Every place is whole millimetres in the thing's own frame: the origin at the centre
of its footprint on the ground, x to its right, y up, z to its front. `bounds_mm` is [width, height, depth], so x runs
from -width/2 to width/2, y from 0 to height, z from -depth/2 to depth/2. A thing carried in the hand
that has no walk box is kept clear of others by this size when things are set down, unless it is 50 mm high or less or
is there to sit or lie on (#9948): state it as large as the thing is drawn. A point is a name, a `role` (`grip`, `contact`
for a button or switch, `outlet` for a spout, `stand` for where a body stands, `joint` for a connector), a position and
an optional `yaw_mdeg`: at a `stand` point the way a body faces there, 0 too; at one that says none it faces the thing
(#11930). A `joint` point is where a part joins another (Engine v2 B17,
[#3338](https://github.com/soulsimulation/soulsimulation/issues/3338)): it names its `connector` kind and the kind it `mates`
with (a rack beam's `beam_end` mates with an upright's `beam_seat`); no other point names either. The joint itself is a
link (section 4), never a parent: a beam seated between two uprights is a child of its bay
(`content/kinds/construction/`). The kind that declares the joining link bears on the kind it names, which stands; a
kind whose link names a kind that itself bears rests on it, a tier up, and needs as many of those held up as the link's
`most` (a shade cloth on its two rails, `content/kinds/carpentry/`). This goes as deep as the kinds say: a joist whose
link names a beam, a sheet whose link names the joist, a tread whose link names its flight. A part is held up when it
is held by its crew or joined to enough held-up parts of the kinds its link names; a joint to any other kind holds
nothing up (a sheet joined to a beam rests on nothing), and a part with something resting on it is not taken out
(`support.none`, naming what would be left). A standing part stands while its crew holds it, or once it is braced
(End goal E201, [#5423](https://github.com/soulsimulation/soulsimulation/issues/5423)): every brace its kind's join points name
is joined at `brace_levels` or more different heights. A join counts for the brace of the join point it mates on the
standing part (the plan's `its` or `own`, below), at that point's own height, when the part joined there is also joined
to another standing part of the assembly, whichever one; joins are counted over all the parts joined there, so a frame
two bays share is braced by either bay, or by a low beam from one and a high beam from the other. A standing kind that
names no brace stands only while held; a joint between places the plan does not list together braces nothing. A part
with a body on it, in a standing place it gives or on a floor it holds, is not taken out either (`part.stood-on`).

**Plans: joins and braces** (End goal E301, [#5431](https://github.com/soulsimulation/soulsimulation/issues/5431); design E101,
[#5415](https://github.com/soulsimulation/soulsimulation/issues/5415#issuecomment-7249327304)). An assembly is one thing made from
a plan, a kind whose slots are its places. Three keys say how its parts join; the support rule reads all three (E201,
above), from the world's entries by name. What an empty place waits on (`F_WAITS`) is judged with its plan's joins.
A put into a place, and a creator's place into one, makes every joint the plan lists between that place and a filled
one, whichever of the two lists it (E209), so the finished assembly is joined the same whatever order it is filled in;
joins named by hand (`--joins`) stay as named. The world writes an assembly's facts, `F_WAITS` and the filled places
whose standing parts are braced now (`F_BRACED`, field 150) and what keeps each filled place filled (`F_KEEPS`, field
160: the filled places whose parts would no longer be held up if its part left; an empty list, it may leave now), in
the same part as each change to what fills it, right after a creator's edit that places it or changes what fills it,
and at its start. A part taken up from rest outside an assembly records where it lay or stood (`F_ORIGIN`, field 161,
`[pose]` on the part), once: set down on the way and taken again, it keeps its first; laid back there (its support and
slot, the same way up, within 0.1 m on the plan), its origin is `[]` again.

A plan with `children.build` admitting one `mars:carry_activity` can use the joined members of its assembly
to place parts. The carry's `member_steps` defaults to `assembly`. A carry on open ground still waits for its
members' commands. A place's optional `approach_mdeg` selects the lay before a raise, independently of
`turn_mdeg`. Omit it or use 0 for the usual lay. Use 180000 for the opposite lay of a front-back symmetric part.

Such a build waits for its others as long as somebody is in it ([#10038](https://github.com/soulsimulation/soulsimulation/issues/10038)).
One that nobody joined is gone after the time its kind states, 60 s for a carry. It ends when the last one in it leaves.
A member whose client has been gone for two minutes is taken out by the world, so one who joined alone and went away
leaves no build behind. A carry on open ground that has not started is gone after its kind's time, whoever is in it.

**What a member reads while a build waits** ([#8717](https://github.com/soulsimulation/soulsimulation/issues/8717)). The
build's activity node carries the reason in field 162. The event `souls:member-waiting` reports the reason
when it changes, and every member of the activity is told it wherever it stands
([#9545](https://github.com/soulsimulation/soulsimulation/issues/9545)). An empty record means it is not waiting.
A crew whose member asked to leave and must wait is told the same way, on the crew's own activity: once for each reason,
again when someone else has been in the way for three seconds, so a crowd that walks through is not said, and once more
when another member's wait has ended ([#9563](https://github.com/soulsimulation/soulsimulation/issues/9563)). An empty
reason ends the wait of the leaves in field 9 and of no other.

After seven seconds on the same unanswered search, `member.checking-room` says the crew is checking where
it can stand to fit the part. This progress notice carries only fields 2 and 3. It names no obstacle and starts
no refusal timer. The build clears it when work resumes or replaces it with the reason the part cannot go in.
A crew already reporting a refusal keeps that reason while it checks again.

| Field | What it holds |
|---|---|
| 2 | the name of the notice or refusal, such as `site.occupied` or `part.way-blocked` |
| 3 | the reason in words, with ids when a blocker can be named |
| 4 | what the refusal was tested against: 0 what is at rest, 1 a body. Absent when the refusal states neither; it is never read out of the words |
| 5 | the body in the way, with 4 = 1. On the event, the name `souls:somebody` when a member may not see it; the node then has no 5 |
| 6 | the thing in the way, with 4 = 0, where it is one thing |
| 7 | 1 when that thing can be carried away, with 4 = 0. Absent otherwise |
| 8 | the planned place number for an interrupted delivery, on the event and on the node when kept |
| 9 | on the event of a crew, the bodies whose leaves wait for this reason, or waited for it when the reason is empty. Absent when there are none |
| 10 | how many more members the build's next step needs, on the event and on the node ([#10180](https://github.com/soulsimulation/soulsimulation/issues/10180)). Absent, with 4, when it has enough and some are busy |

A body inside a closed container is never named: the outermost such container is, as the thing in the way. What a
member may not see is in neither the fields nor the words, which say "somebody" or "something" there. Nor is anything
private but a member's own body, whoever owns it: others near read the event, and a build's wait is on its node.

The world waits 10 s for a thing that cannot be carried away and 60 s for anything else, counted from the first refusal
for that cause, and at most 60 s over all causes. Both start again when the crew brings the part nearer. A put that is
let begin and then turned back counts the same, and once the time is up it is asked one last time. Then the world sets
the part down and the words begin "place N is passed over until": the thing is moved, or the body has moved, or a minute
has passed when the reason names no thing. A member who joins also has the place
tried again.

A second failed delivery to the same empty place produces `souls:member-waiting` on the build. Its reason is
`souls:carry-blocked` or `souls:carriers-apart`. Only set-downs by the world before a fit count. A different wait
already on the build stays on its node. The build can try the place again when the obstacle moves, a member
joins or a minute passes.

For interrupted deliveries the node keeps the cause and the place without identities. The event can give more
detail while the obstacle is public. A known solid has field 4 set to 0 and its id in field 6. When the crew
gives up a walk to its working place, the event can identify a bystander in field 5 with field 4 set to 1.
The build checks access again before announcing a passed-over place after other work.

`member.place-unreachable` with 4 = 1 says a body (5) stands or sits on a builder's working place, or stands in the way
to it. The builders have nothing to do for it: the place is tried again once that body has moved, or a minute on. Where
the ground leads nowhere (a wall, a chair or a box there), it is tried again once that ground has changed, a Soul named as sitting there has moved, or a member joins or leaves.

- **A place's `joins`**: `[{"to": <place>, "own": <join point>, "its": <join point>}]`, the joins its part makes: `to` is
  another place of the same plan, `own` this part's join point and `its` the other part's. Each pair is listed once, on
  the place whose kind declares the joining link (a beam lists its two frames). `its` is required toward a kind whose
  join points name braces, and names a point with a brace. A part that rests on another meets it along a length (a joist
  on beams, a sheet on joists, a flight on a beam), so its joins name the place only.
- **A join point's `brace`**: on a `joint` point of a standing kind, the name of the brace a join there counts toward,
  the kind's own (a rack frame's seats say `left` or `right`, its two posts).
- **`state.brace_levels`**: an `int` field, at how many different heights each brace must be joined; absent means 1
  (`mars:rack_upright_12ft` says 2).

The format refuses, by path: a `to` that is no other place, a `brace` on a point that is no joint point, a
`brace_levels` below 1; and, with the kinds loaded (`joinErrors`, which `node tools/entry/format.mjs` runs over the files
it is given): an `own` or `its` that is no joint point of a kind the place admits, two named points whose connectors do
not mate, and a join toward a kind with braces that names no `its`, or an `its` that names no brace.
`node tools/entry/plan.mjs` writes the library's rows of deck bays (`mars:deck_row_2`, `mars:deck_row_3`) from numbers
(bays, deck height, stair) and every plan's `looks.shape`: a flat mark on the ground where each standing part's foot
goes, and an outline round every place's footprint; `--check` says whether the files are as it writes them.

A point or slot more than 100 mm outside the bounds is refused (a handle may stand proud of the box); a `stand` point
may lie up to 2000 mm outside, within a body's reach of the thing. A kind with any point (other than a stand) or slot
declares its bounds.

A thing slot may list `kinds` it admits (`"kinds": ["eden:cup"]`); a slot that lists none admits any thing, and a body's
slot lists none. Today's slot kinds and heights (seat, bed, surface, stand, hang, shelf) are carried as they are. Engine
v2 E3 (#2777) reads surfaces and shapes to find where a body can rest, so an entry need not declare a seat for every
place a body might perch.

A row of places names the slots in it with `row` and `place` (1 at the first end, counting up), and the two ends with
`end`: the lowest place says `"end": "first"` and the highest `"end": "last"`, so that "the stool on the end" and "the
back row" resolve (Engine v2 E2, #2709). A middle place names no end. Cases are data (`tools/entry/cases/slots.json`).

`looks.shape` is the parts of the thing the look gate draws (`node tools/entry/look.mjs`): `shapes`, `round`, `palette`,
`tags`, in whole millimetres (a polygon's points too), with an angle in whole millidegrees and a part's `scale` and
`glow` in permille. The format has no floating-point number and `look.mjs` converts to metres and fractions only when it
draws; a text, list or schedule field changes no part, so it is not drawn. Each of `shapes` is one part of the shape
language a page draws by (`packages/form-rules/shapes.json`, there in metres): `kind` (`box`, `rbox`,
`wedge`, `cyl`, `cone`, `capsule`, `sphere`, `ring`, `torus`, `arch`, `lathe`, `extrude`, `loft`, `sweep`), `at`
`[x, y, z]` (every part has one; y is up), and the kind's own keys: `size` `[x, y, z]` (a box), `r` and `h` (a
cylinder, axis up, centred; `r2` its top), `profile` `[[radius, y], …]` (a lathe, revolved about +y from `at`),
`polygon` `[[x, z], …]` and `h` (an extrude), `segments` (round parts' sides), `arc`. Any part may take `yaw`, `pitch`
and `roll` (millidegrees), `scale`, `tint` (a key of `palette`, `{"<key>": "#rrggbb"}`), `material`, `glow` and
`role`: the part's name in the model, which a `looks.table` row names as its `part` (below: the kettle's cap is
`"role": "lid"`, and a row moves the `lid`). In a creator's kind any name will do (letters, digits, `_-.:/@`, 64 at
most) that a row names; one that no row names is fixed, unless it is of the closed list (`KIT_ROLES`). `round` beside `shapes` rounds every box's edges; `tags` say what the
thing is to the gallery (a tag it skips draws nothing, and the gate says so). `content/kinds/kitchen/kettle.json` is a short
example. A part's lengths are at most 1 km and its `scale` ten times (10000), else the world refuses a new or changed
definition `kind.invalid`, naming where the number stands (#10471). One exception (#5766): `faces`, a list
beside `shapes`, each a flat face that shows one text field as a slide (the first line its title, up to five short lines
below, a line ending at a line break or a `|`, plain text only, capped on the page): `{"shows": "<text field>", "at": [x, y, z], "width", "height"}` in mm, its
centre and size, with optional `pitch`/`yaw` (millidegrees), `lit` (it glows while it shows words), `bg`/`ink` while it
does and `off`, its colour while the field is empty. The page draws it with the sign mesh; a change of words redraws the
face alone, never the thing. The lecture's screen (`slide`) and the hall board's page (`page`) are the first.
**A face that follows** (#9130): `"shows": {"link": "<link>", "field": "<text field>", "else": "<own text field>"}` shows
that text field of the thing at the end of the display's own link (a link `from` `"thing"`, `most` 1, for everyone, which
the display owns), and, while the link names nothing, its own field `else` (left out: off). One rule for every screen,
television, board and sign. Nothing is copied: the words are kept once, on the source, so a change costs one field
write however many displays follow, and who may change them is the source's forms (`who`); a display has no form that
writes its source. What a display follows is its link: a creator ties it (a `link` op, as a calendar notice is tied to
its place). Each reader resolves the link in its own copy of the world, so a display never shows what its reader may
not see: a source in a closed container, or a field that is not for everyone, is not in that reader's stream and
neither is the link, and the face is off. So that such a reader never sees old words instead, a display's own words are
never written while it follows: each form that sets `else` to words needs the link unlinked (`kind.face-own-while-linked`),
and whoever ties the link clears them first. A source that is moved keeps its followers (the link is by id); one that
is removed takes its links with it. The stream lists a link at both its ends without a direction, so the page reads none
(`apps/web/src/v2-engine/followed-text.ts`): a display with words of its own draws those, and one without draws the
words of the one linked thing that has some. That is one hop only: a display that follows a following display finds
no words there (`display.source-follows`), and a loop finds none anywhere. Two arrangements show the wrong
thing, both only when a creator ties a display that still holds words of its own (the tie does not clear them): that
display goes on drawing its own old words and not its source's; and a source of a kind that can itself follow, while
it is empty, draws those old words of its follower. Clear a display before tying it. A `field` the source's kind does
not have, or has but not for everyone, is found only on the page (`display.no-such-field`, the face off): the entry
check cannot know what kind a link will name. Because the world counts a link at both its ends, the `unlinked` need
also refuses a followed display its own words: two displays of one kind cannot mirror each other until the tie is
cleared. The stream's link row carrying its owner, and a need that reads one end, would lift all three (#9211). The check refuses by name a link the entry does not have (`kind.face-no-link`), one of
`most` above 1 (`kind.face-link-many`), one not from a thing or not for everyone (`kind.face-link-not-thing`,
`kind.face-link-not-public`), and an own field that is missing or not text (`kind.face-no-field`,
`kind.face-field-not-text`). The television and the projector screen follow by `follows` and show a source's `slide`;
`signage/wall_display.json` is a wall of lit panels that does the same, `signage/lit_sign.json` a lit sign whose
keeper alone writes its own words.
A shape tagged `beat` (#6220, the dance floor and the dance hall) keeps time on the page while its bool field `playing`
is true: its `wheel` part turns once every 8 s and its `light` parts pulse once every half-second beat, both a pure
function of world time (`apps/web/src/gen-mesh/vocab-look.ts` `beatAt`); when `playing` is false they rest.

**A face that shows one slide of a deck** (#9129): `"shows": {"field": "<text field>", "slide": "<int field>"}`. The
text field holds a deck, its slides in order with a line `---` between them (on one command line a line ends at `|`,
so ` | --- | `), at most ten; the int field (unit count, min 0, the same audience as the text) says which slide is
shown, 1 the first. 0, or a text without that line, shows the text as one slide, so a kind's older "show one slide"
form keeps working on the same field. The count is the thing's own fact: a face of another thing that follows this
field (#9130) draws the same slide, with nothing copied and nothing declared on the display. A count past the deck's
end draws an empty face, never another slide. Refused by name: `kind.face-no-slide-field`,
`kind.face-slide-not-count`, `kind.face-slide-audience`, `kind.face-slide-differs` (two faces of one deck by two
counts). The world keeps words by reference and never reads them, so it does not count a deck's slides: the form that
prepares a deck takes the count as an argument (the lecture's `prepare_deck deck=<text> slides=<n>`; a count above
the field's max is refused `out-of-range`), and its forms turn the slide by needs on int fields alone (`shown`, and
`slides_left`, the slides from the one shown to the end), each refusal with words of its own (`says`). A deck is one text,
so at most 2,000 bytes: ten slides of a title and three short lines fit. The deck is one text for its audience:
from the moment it is prepared every Soul that reads the field, and the public stream, hold all its slides, also
those not yet shown. A kind whose later slides must stay unseen needs one text per slide, each written when it is
shown; a talk's deck is not such a secret. A text put up by a one-slide form that holds a line `---` shows its first
part only.

A slide may name one picture by a line `picture: <id>`, an id of `content/library/pictures.json` (with or without
its `picture:` prefix; rows are only appended). The page draws it beside the words; each row is a file the site's build
already serves, so nothing a Soul types is loaded as an address, and nothing is uploaded. An id that is no row draws no
picture and stays on the face as the line the speaker typed (`slide.picture-unknown` on the page); the world does not refuse it when the
deck is prepared, because it does not read the words. `node tools/entry/deck.mjs <file> [count]` reads a deck ahead
of sending and names what is wrong (`deck.picture-unknown`, `deck.count-differs`, `deck.too-many-slides`,
`deck.too-long`, `deck.empty`, `deck.picture-twice`). The rule and the list are that one library file (its `deck` and its
rows), and each world serves them to its clients after its entries (`souls-slides/1`, #9218).

**A face that draws a live board** (#8654): `"shows": {"board": {...}}` draws, from what the thing publishes, who has
the turn and how a game stands, so that someone watching can tell. The board has up to three parts and reads nothing
else: `"turn": {"link": "<link>", "says": "<text key>"}` names the one holder of a link of `most` 1, or
`{"field": "<enum field>", "says"}` the holder of the link the enum's value names (every value names a link of `most`
1: `white`, `black`), with an optional `"while": {"field": "<enum field>", "is": "<value>"}` when the turn means
something only then; the words under `says` hold `{name}` ("{name}'s turn"). `"rows": [{"says": "<text key>",
"field": "<int field>"}]`, one to four, each its words and a number. `"list": {"says": "<text key>", "link": "<link>"}`
names a link's holders, the one that has the turn marked. `"idle": "<text key>"` is the title while nobody has the turn.
A board is seen by everyone who sees its face, so every field and link it names must be for everyone:
`kind.board-not-public` names the one that is not (a hand of cards, a hidden score), and the page reads no such field
even from an entry that was never checked. Further refusals by name: `kind.board-no-link`, `kind.board-no-field`,
`kind.board-turn-many`, `kind.board-turn-not-links`, `kind.board-turn-no-name`, `kind.board-row-not-number`,
`kind.board-no-words`, `kind.board-empty`, `kind.board-differs` (an entry has one board; a second face, its other
side, shows the same one) and `kind.board-field-name`. A name is the holder's body's as the page names it
(its public name, or the page's own "Soul <n>" until that arrives), put in as plain words; a holder whose body the
reader's stream does not hold is not named, and then the turn's line is left out: the idle words are drawn only when
nobody has the turn. A board hung over a table declares `geometry.solids_mm`, or the world takes the whole footprint
as solid up to the board's top. The page keeps the board's words under the key `board`
and draws them as any slide (`apps/web/src/v2-engine/board-words.ts`); a display that follows (`"field": "board"`)
shows the board of the thing it is linked to. The world does nothing for a board: it is drawn from fields and links
already published. The card table and the chess table carry the first two.

**What a thing holds, laid out** (#9293): `looks.shape.laid` beside `shapes` draws the records of one list field, each in
a cell of a grid and as its value says, so a game's pieces stand where the world has them:
`{"field": "<list field>", "cell": "<int of a record>", "look": "<int of a record>", "columns": 8, "first": [x, y, z],
"column": [x, y, z], "row": [x, y, z], "looks": {"pawn": [<shapes>]}, "values": {"1": {"look": "pawn", "tint": "ivory"}}}`.
Cell `n` is column `n mod columns`, row `n / columns`; `first` is the middle of cell 0 and `column` and `row` the steps
to the next, in mm. A look is one to eight shapes as in `shapes`, from the middle of its cell, with no `role` and no
`when`; `values` says for each number of `look` which look it has, in which colour of the palette, and an optional `yaw`
(millidegrees). A record whose number is not listed is not drawn. The world's list is the only source: a record that
leaves one cell and stands in another slides there, one whose cell was taken goes when the other arrives, and a page that opens in
the middle of a game draws the list as it is. The field must be for everyone (`kind.laid-not-public`); further refusals
by name: `kind.laid-no-list`, `kind.laid-no-number`, `kind.laid-no-look`, `kind.laid-no-tint`. A public `laid` list uses its entry’s own shape, even when a library model has the same name.
The world’s bound revision decides which field the page reads and how to draw it. The chess table is the first.

**The code hatch** (SA-F9, [#2850](https://github.com/soulsimulation/soulsimulation/issues/2850); Engine v2 F8
[#2823](https://github.com/soulsimulation/soulsimulation/issues/2823), T9 [#2663](https://github.com/soulsimulation/soulsimulation/issues/2663)).
A form may carry one `hatch`, for the rare thing no declared form can say (whether a chess move is legal, which step of a
lamp's pattern is lit). It is not a section: it is a key of the form, so the kind's hash covers it. It holds no code:

```json
"hatch": { "module": "prov-1220<64 hex>", "reads": [{"field": "pieces"}, {"field": "turn"}, {"arg": "from"}, {"arg": "to"}],
           "steps_most": 20000, "answers": "verdict", "why": "why_chess" }
```

`module` is the hash of the function's WASM module; `reads` is every field (a bool, enum, int, duration, timed value or
list) and every `count` or `duration` argument the function may see, and nothing else; `steps_most` is the meter, from 1 to
1 000 000; `answers` is `"verdict"` (the form can be done only if the function says yes), `{"field": <name>}` (its whole
number answer is that field's new value) or `{"fields": [<name>, ...]}` (a verdict, and with a yes it writes these
fields' new values, a list's records among them, in place of the form's own sets of them: the chess table's moves answer
`pieces`, `en_passant` and `castling`); `why` names a text entry, told to the Soul with
the refusal when the function says no (`hatch-said-no`), as a need's `says` is: what the act asks for, in at most 240
bytes (the chess table's names `promotion` and its values) (#10154). The function is
pure: no I/O, no clock, no randomness, no float, the same bytes in Node, the browser and the new engine. The check gate
(rule `hatch`) refuses a hatch that reads fewer than two things, or only bool fields with a verdict (a declared form's needs
say those), and a kind with more than four. It prints the number of hatches in the kit, and marks an entry that names one
`waiting_for_engine` for the old engine. Engine v2 runs it: `worldd seed --entries` ships every `.wasm` beside the
entries into the world's `hatches/`, loaded by its hash; the chess table's module is `content/kinds/games/chess_move.wasm`,
whose source and build script are `v2/crates/sim/tests/hatch/chess-move` (#7333). Cases for the two known uses are data
(`tools/entry/cases/hatch.json`).

### Where the hands go on a thing one plays (`plays`, #12041)

Whoever the link `player` names while the state `music` is not `silent` is drawn playing the thing. Where their hands go, and
what they do there, the entry says with `contact` points that have a word `plays`:

| `plays` | The hand |
|---|---|
| `press` | the fingers come down on it from above: a key, a button |
| `pluck` | the fingers go into the strings; beside a hand that holds the neck, they go across them |
| `hold` | the hand is closed round it: a neck, a tube |
| `strike` | the flat hand comes down on it: the skin of a drum |
| `beat` | a stick comes down on it, one in each hand: a bar, a gong. The page draws the sticks |

- One such point is for both hands. Of two, the left hand takes the one further to the player's left, and a neck above the
  strings. Of more, each player's hands take the two nearest to that player.
- The points are in the thing's own frame and go with its size. Whoever stands before it at +z looks toward −z and has their
  left at −x; whoever sits in a slot that faces +z has their left at +x.
- A hand gets 750 mm from the middle between the shoulders, a stick 1000 mm. The shoulders are 1340 mm over the feet of one who
  stands and 500 mm over the slot of one who sits. A point nobody gets to from a `stand` point or a `sit` slot is refused, and so
  is `plays` on a kind without `player` and `music`.
- Whoever stands to play has to get to the `stand` point, or their hands miss: no arm makes up for 300 mm. It takes two things.
  A body fits there: at least 375 mm from the thing's box, as the library's keyboard has (the harp: 400), and as far from
  whatever else stands there; nearer, the world puts them on the next free place, to one side (with a bench 200 mm from the
  harp's place: 200 mm, once 1000). And a `move` follows right after the `walk_to`, at a point straight before them (the
  harp's `touch`): the walk then ends within 50 mm of the point, without it within 300. Whoever sits is in the slot.
- A kind without `plays` is drawn as before. The page draws an instrument of its own in the hands only for a kind whose name has
  a word such as `guitar`; hide the one your shape draws meanwhile (`when`, as the library's guitar stool does), or use another name.

A harp one stands at, whole:

```json
{
  "format": "souls-entry/1",
  "kind": "my:harp",
  "owner": "thing",
  "state": {"music": {"n": 28, "type": "enum", "values": ["silent", "calm"], "default": "silent", "audience": {"rule": "everyone"}}},
  "links": {"player": {"n": 1, "from": "soul", "most": 1, "within_mm": 1000, "audience": {"rule": "everyone"}}},
  "points": {
    "player": {"role": "stand", "at_mm": [0, 0, 700]},
    "strings": {"role": "contact", "at_mm": [0, 1150, 80], "plays": "pluck"}
  },
  "geometry": {"bounds_mm": [300, 1700, 600]},
  "forms": {
    "play": {
      "who": "anyone", "starts": "act",
      "needs": [{"need": "state", "field": "music", "is": "silent"}, {"need": "unlinked", "link": "player"}],
      "steps": [{"step": "walk_to", "point": "player"}, {"step": "move", "move": "touch", "at": "strings"}],
      "effects": [
        {"change": "link", "link": "player", "from": "actor", "event": "took_up_playing"},
        {"change": "set", "field": "music", "to": "calm", "event": "played_calm"}
      ]
    },
    "stop": {
      "who": {"link": "player"}, "starts": "act",
      "needs": [{"need": "state", "field": "music", "not": "silent"}],
      "steps": [],
      "effects": [
        {"change": "set", "field": "music", "to": "silent", "event": "stopped_playing"},
        {"change": "unlink", "link": "player", "from": "actor", "event": "stepped_away"}
      ]
    }
  },
  "motion": {"how": "two_souls"},
  "loose": {"ever": true},
  "looks": {
    "model": "look:harp",
    "table": [{"do": "sound", "sound": "tune", "mood": "calm", "mode": "loop", "field": "music", "at": {"calm": 700}, "reach_mm": 12000}],
    "shape": {
      "shapes": [
        {"kind": "box", "at": [0, 60, 0], "size": [300, 120, 560], "tint": "wood"},
        {"kind": "box", "at": [0, 890, -240], "size": [70, 1560, 70], "tint": "wood"},
        {"kind": "box", "at": [0, 1650, -60], "size": [60, 80, 430], "tint": "wood"},
        {"kind": "box", "at": [0, 870, 80], "size": [5, 1500, 5], "tint": "string"},
        {"kind": "box", "at": [0, 870, 20], "size": [5, 1500, 5], "tint": "string"},
        {"kind": "box", "at": [0, 870, -40], "size": [5, 1500, 5], "tint": "string"},
        {"kind": "box", "at": [0, 870, -100], "size": [5, 1500, 5], "tint": "string"},
        {"kind": "box", "at": [0, 870, -160], "size": [5, 1500, 5], "tint": "string"}
      ],
      "round": 0, "palette": {"wood": "#8a5a33", "string": "#e6d9a8"}, "tags": ["music"]
    }
  },
  "text": {"card": "A harp one stands at.", "music": "music", "strings": "strings"},
  "card": {"text": "card", "category": "music", "synonyms": ["strings"]}
}
```

### A slot's arrangement (`arrange`, #6479)

A body slot of several places says how its bodies stand. `shape` is one of `grid` (the default, and every slot with no
`arrange`: a triangular grid round its point, ring by ring), `rows` (rows across the slot's front, its `yaw_mdeg`, as many in each as its space holds; the slot's
point is the front row's first place, each row is filled from the slot point's column, then from its middle outward,
and each next row is `row_mm` further back; a row of eight is centred when the slot's point is half a pitch off the
space's middle), `line` (one behind another from the slot's point, its head) and `pairs` (two lines
`row_mm` apart, filled two by two as a row is, the two of a pair face to face). `apart_mm` spaces places
along a row or line (else the slot's own `apart_mm`, else a body's clearance diameter); `row_mm` spaces rows and the
two of a pair (else `apart_mm`); neither is ever under 560 mm. On open ground (a role's `places` shape, #6481) a ring or rows also grow to
the room the world keeps between the bodies who joined (`Size::room_mm`, #7081), so a shape of larger bodies stands wider; one that closes up after a leave moves off the leavers, who stay where they stood, until each place keeps that room from them (#7111). `facing` is `front` (the default but for pairs: each
faces the slot's way, its `yaw_mdeg`), `centre` (toward the middle of the slot's space), `partner` (pairs only, their
default) or the name of one of the entry's points, which each place faces. Every shape is laid along the slot's front
(`yaw_mdeg`), whatever its places face. The first place is always the slot's point (a slot whose point has no room holds one body). The places' order is the
fill order: a body seated into the slot takes the lowest free place, so 2 stand together in a 40-place audience's front
row; a form's walk to a standing slot is sent to the lowest free place and the body is handed into the place it walked
to (#5883), so standing bodies fill in the same order, wherever they come from. A body in a place is held turned by its
place's facing less the slot's `yaw_mdeg` (`PlaceAt::turns`, #6774), so rows face their stage and pairs each other;
the page draws that turn once its standing-slot rule reads it (a body in a slot is drawn facing the slot's way). Every place
keeps its clearance inside the slot's space (`fits_mm`, else the thing's footprint), as a grid's do. The places come
from one function, `replica::arrange::places`, which also gives each place's facing (millidegrees, a slot yaw's
sense). Example: `content/kinds/hall/audience_floor.json`, 40 standing places in rows of eight facing its `stage`.
A running world whose slot is arranged otherwise by a release keeps its entry while something is in that slot (`kept:
entries.slot-narrowed`), and gets the release's other entries.

## A form

```json
"switch_on": {
  "who": "anyone",
  "starts": "act",
  "needs": [{ "need": "state", "field": "water", "not": "empty" }, { "need": "within_reach", "point": "button" }],
  "steps": [{ "step": "move", "move": "press", "at": "button" }],
  "effects": [{ "change": "timer", "form": "boiled", "after_us": 150000000, "event": "boil_started" }]
}
```

- **Its name**, and each argument's in `takes`, is one word an act is sent with: a small letter first, then small letters,
  digits and `_`. A definition with any other is refused (`kind.invalid`).
- **Its words** are `who`, `starts`, `takes`, `needs`, `steps`, `effects`, `stage`, `stages`, `hatch`, `ends` and
  `either_way`. A new definition whose form has another word is refused `kind.invalid`, naming the word and the nearest right one, and so is
  a form that would do nothing: it has no step, effect, stage, hatch or `ends` (#11112). A form with `stages` (each its own
  `steps` and `effects`, its effects only a `set` with a `to`) has no steps, effects, hatch or `ends` beside them, and its
  `stage` names the `int` field that counts the stages done; a form a timer starts has none. A kind a world already
  holds is read as it was.
- **who** may: `anyone`, `holder`, `world` (a form a timer starts, and only such a form), or `{"link": <type>}`.
- **starts**: `act` (a Soul's act) or `timer` (set by a `timer` change).
- **ends** (#6929, optional): a key of the text table, why the thing's activity is over once this form's effects are
  written (a dance floor's `stop_the_music`: `the_music_stopped`; a timer's world form: its time is up). The world
  tells every holder of one of the entry's roles, each at its own body and caused by this form's act:
  `souls:activity-ended {1: the thing, 2: <namespace>:<key>, 3: souls:leave}`, the reason and the one command each
  sends next, its `leave` of the thing. It releases no one: each member leaves by its own leave, as ever. Only an
  entry whose roles are its links may say it.
- **either_way** (#11808, optional): `true` on an act of two walks, to one end of the thing and to the other (a bridge's
  `cross`): it is walked from the end the walker comes to and ends at the other, so asked again it goes back. Where the
  far end is an area it ends on the ground past it (#11970), or by that end where nobody can stand there. Without it
  the two walks keep their written order, as a round or a procession wants.
- **takes**: named arguments, typed `slot`, `part`, `thing`, `text`, `duration`, `count` or `placement` (one of the
  placement words below, chosen when the form is done; a `put` step's `place.at` may be such an argument). A `slot` or `thing` may
  be described with `select`: a candidate set (`of`: `things` or `free_slots`, optional `kind`, one kind or a list of
  them, optional `has`, a state field name: only things whose entry declares that field, such as a pitcher's pour
  `into` with `"has": "water"` (#8585), `in`: `this`, `here`, `parent` or `held`), an `anchor` (`me`, `this`), an `order` (`nearest`, `furthest`) and a `rank` (1, 2, ... or
  `last`), the same closed list as Engine v2 E2 ([#2709](https://github.com/soulsimulation/soulsimulation/issues/2709)).
  A `count`, a `duration`, a `value` or a `field` argument may state the value it has when the act leaves it out,
  `"promotion": {"type": "count", "default": 0}`: a whole number, zero or more, or one of its `of` (#10154). The world
  and the rules (`@souls/form-rules`) then judge and run the act as if it had given that value, so a plain chess move
  is `from` and `to`. Only a form that `starts: act` may state one. One that states none, and that no `select`
  chooses, must be given: `arg-missing` names it. A world of 0.197 or before reads the entry, passes over `default`
  and asks for the argument as it did.
  A `thing` may state one value, `"default": "me"`: left out, it is the body of who acts, so a `sit_down` with no `spot`
  is done where the Soul is (#11272). A `select` may stand beside it, for a world of 0.201 or before: that one passes
  over `me` and picks by the `select`. Any other thing is chosen by a `select` alone.
  A `slot` may be given by its name or by its full id, `<thing id>/<slot>`, as the world prints it. One of the asked
  thing itself is the same slot either way: same posture, same choices, same refusals (#11452). One of another thing is
  for a form whose `select` looks elsewhere (`in` `here`, `parent`); a form that takes the thing's own slots refuses it
  `slot-unknown` and says whose slot it is.
  A body's slot left out, asked by a body already sitting or lying in one of those slots of the thing by a form whose
  one posture step is a sit or a lie, is that body's own slot, and the form is done where it is: no rise, no second
  link (a sleep asked by a Soul lying in the bed, #7193); `slot_free` counts that place as free to it.
  So is a seat it has on another thing, when the form seats it in a place of other things (`in: parent` or `here`) and
  it can take part from there: no farther than the `within_mm` of the role the form links it to, and not facing away
  (#11308). With a role that says no distance, it is given its own seat when that is the one the select would choose. Else it
  gets up for a free one; with none free, or its own seat asked for by name, it is refused `place.not-from-here`. A
  seat that moves (a boat's) never counts: it would carry the member off.
  A `thing` argument the act leaves out is bound by its selector when the act commits (#3914): `in: this` the
  thing's own children, `here` those of the node the actor is in, `parent` those of the thing's parent, `held` what
  the actor holds (#7638: a guitar put back on its stand, a thing put in a bin), never the thing, the actor or a body; by squared distance from the anchor, ties by id; then the rank. None qualifying is
  refused by name: `none_selected` in the rules (`@souls/form-rules`), `thing.none-selected` from the world.
  A `thing` the act names is held to the same conditions as one the world picks: its selector's `in`, `kind` and `has`,
  asked before anything of the act is done, again as a walk to a seat ends, and again as the effects land if it was moved
  since. Otherwise it is refused by name with the next step: `thing.none-selected`, or `held-by-another` when it is in
  another's hand. One the actor names and can't see is `thing-missing`; one the world picks by itself needs not be seen
  (a search of a closed stump finds what is in it). A `kind` the selector does not list, such as one a creator defines, is
  right by name where the form's use of the thing says what it has to be: a form that only moves an amount into it takes
  any that declares that field, and one that only puts it into a place, or takes it out of this thing into the hand,
  leaves its kind to the place's own list. A form that does anything else with it (draws an amount out of it; `remove`:
  a log on a fire), or nothing, takes the kinds it lists and things that borrow the entry of one (a creator sets the
  thing's field 27 to that kind; the refusal says so). `here` is judged where the act takes the actor, so a thing a step
  walks to is near however far off it is when asked. A thing shown to the actor alone may be named, though the world
  never picks one. An argument only the steps name (a point to turn to) is not limited so. The world asks this; the rules
  (`@souls/form-rules`) do not yet.
  A thing slot's `fits_mm` (width, height, depth) is the room it has. A put, or a thing made into it, is refused
  `child-not-admitted` with both sizes when the thing's `geometry.bounds_mm` does not stand in it upright, as it is or
  turned a quarter. It is asked only of a slot that names no `kinds`: one that names them takes them whatever their size,
  and the entry check says so as advice (`place-names-larger`). A thing that stands in a smaller slot already stays, and
  can be taken out. A creator's own placing, in an edit, is not asked. A place open upwards states 1200 mm of height,
  whatever its rim's: what stands in it may stick out. The world asks this; the rules (`@souls/form-rules`) do not, so a
  test over every shipped case does (`tools/entry/room.test.mjs`).
  A put, or a thing made into a place, is refused `place-blocked` when something loose on the same thing lies where it
  would go, with what lies there and the next step (take it away, then ask again) (#9806). What stands in a slot is not
  loose, and what the Soul could not take away itself bars nothing: a thing no hand carries, one that needs more hands
  than its body has, one private to someone else. In a slot of several places (`places_mm`) it goes to the first free one
  where nothing loose lies in its way, whoever's that is; only with something in the way at each is the first free one
  judged so (#10329). A set-down with no spot named goes to the middle of a top, so a slot there is
  barred by the first cup set down: put a slot beside the middle where the top is also a place to set things on. The
  world asks this; the rules (`@souls/form-rules`) do not.
  A thing no hand carries (`motion.how` other than `one_hand` and `two_hands`) comes into a hand only by a form that
  needs `moves` by `push` for it; any other form is refused `moves_by`.
  A `slot` argument the act leaves out whose selector is `free_slots` `in` `this` and that no body takes (a rack's
  stand) is bound after the things: the free slot its selector ranks, by the slot's own point; none free is
  `place.none-free`. A thing so chosen that the form puts into such a place with no take first (a bicycle wheeled in)
  must be held or within reach, else `out-of-reach` by its name, before any walk (#7196). Within reach is measured from
  the slot's stand point. A walk may end 300 mm from its point: where the thing would be out of reach from there, the
  walk ends on the point, or as much nearer the thing as the put needs, never more than those 300 mm (#8799). A slot whose kinds do not
  take the thing the form puts there is passed over; when none of them takes it, `child-not-admitted` (#8745). So is
  one where something loose lies in the way; when no other is free, `place-blocked` (#9806).
  One whose selector is `free_slots` `in` `here` or `parent` and that no body takes (a board's patch a held sheet is
  mounted in) is bound after the things too: of the things its selector ranks, none private to someone else, carried
  by a body or inside a closed container the Soul may not see in, the first with a free place whose kinds take the
  thing, and that thing's such slot nearest the anchor; two things that rank the same go to the one whose stand point
  is nearer the body, else `arg-ambiguous`; none is `thing.none-selected`, whose words say whether the places that take
  it are taken or none takes it. What is put there is checked again as for a place the caller names (#8745). A place
  the form walks to is taken first when the act's own thing and the thing put, where the body does not carry them, are
  within reach from its stand point in the same way; else one they may be reached from beside, walked to at a spot that
  reaches them where the world finds one, and judged at the put; when there is none, the act is `out-of-reach` before
  any walk, with the distance and what to bring nearer (#8799). An act on a thing inside a closed container the Soul
  may not see in, or one that names such a thing or a place of one, is refused `thing-missing` before anything is
  judged or walked, in the words a thing not in the world gets: the same near and far, with a way there or none, held
  or not (#8878). A bare act word never tries, names or counts such a thing; a set-down (or a put that names a place)
  by one, a crew's lift, take or goal naming one, and an activity proposed or offered at one get the same answer, as
  does an id that never was (#8901). The same rule is asked again when such an act commits: a set-down, a held crew
  act run again or a lift whose way came back, naming a thing shut away since it was asked, ends `thing-missing`, with
  nothing moved and what is in hand kept (#8921). So are the rest (#8920): hiding is asked before whose a thing is, so
  a private thing the Soul may not see is `thing-missing`, never `object.private`; a join, a start and an accept of an
  activity or offer in such a container, a crew's put, raise, lower and unseat naming such a part or place, a prepared
  lift or take whose load was shut away before it was written, and a set-down whose check refused it, get that answer
  too. A crew's step at a private thing gets the same answer as one Soul's: a lift, a take, a put, a raise and a goal
  that name a thing, a site or a part private to somebody who is not in the crew are refused `object.private` as they
  are taken in, before anything moves, with what is private and a next step. An owner who is in the crew at that moment
  has said yes to it, for this crew alone: each crew at a private site needs its owner in it. What a crew itself holds
  its members may always set down, lower, turn or unseat where they stand, whoever's the place is; a part whose owner
  has left the crew they set down, and put in nowhere. A sit by kind never binds, names or counts a seat on such a thing, and a queue for one is `order-target-gone`, as
  for an id not in the world. Letting go is never asked of one who has a part in it: a member's leave, set-down or
  turn, a decline by one who was asked, steering by one aboard, a cancel, and a holder's lower or unseat of the part
  its crew holds. Anyone else who asks one of these of such a thing is answered `thing-missing`, as for an id that
  never was; and a leave (a form that hands the actor's body out, or one only for who holds a link, `who: {"link"}`,
  that takes that link down; and that links the actor to nothing) is done also when its thing leaves the world while it
  runs, without what it would change on that thing (#9728); and an offer that ended with its withdrawn kind is `kind-withdrawn` only to a body it asked (#8969).
  A thing given to an act that its effects move, remove, tie to, or pour from or into is asked whose it is like the act's
  own thing, both as the act starts and as its effects land: `object.private`. A place to sit or lie on is asked before
  the body is handed into it, so a refused one leaves the body on its feet. One's own body and what it holds are one's
  own, whoever's the place is; a thing in the hand marked as another's is put down or passed on, not used up. Letting go
  is never refused for whose a thing or a place is: a set-down of what is held, getting up from a place, and a leave.
  Anywhere a point, slot or value is expected, `{"arg": <name>}` uses an argument. Two more types are a **choice from
  the form's own closed list**, `of`: `field` (two or more of this kind's state fields, of one type) and `value` (two
  or more values). A `set` or a `state` need may name a field argument as its `field`, and a value argument as its
  `to`, `is` or `not`: every choice is checked against every field it may meet, and the rules refuse an act whose
  choice is not in the list (`bad_input`, `not_a_choice`), so a form never writes a field it does not name. A `slot`
  argument may list its choices too, one or more slots of this thing (`of`, #7036: a role's own places): another
  slot is refused the same way, and one left out is chosen among them. A `part` argument may list its own too, one or
  more points, slots or placed areas of this thing (`of`: a shared meal's six bowls): another place is refused the
  same way, and one left out is `arg-missing`, as with no list. A field
  argument used as a place (`walk_to`, a move's `at`) needs a point, slot or placed area of the same name for each
  choice. A pruning shrub's one `prune` takes `{"shoot": {"type": "field", "of": ["left_low", ..., "right_high"]}}`
  and sets `{"field": {"arg": "shoot"}, "to": false}`; a sand garden's `brush` takes a `cell` (field) and a `pattern`
  (value, `along` or `across`). A refusal of a need compared with a value argument names as its fix the same act with
  another choice of that value (brush the other way); another choice of a field is another act, never a fix.
- **needs**: `state` (a field `is` or is `not` a value, or an `int` or `duration` field `at_least` and/or `at_most`
  a whole number), `slot_free`, `within_reach` (of a point, or of a `thing` argument), `held_by_actor` (this thing,
  or `{"thing": {"arg": ...}}`), `moves` (`{"thing": {"arg": ...}, "by": "carry" | "push"}`: the thing's kind moves
  that way by its section 18 `motion.how`; carrying takes as many free hands as it says, a push by one body is refused
  for `two_souls`; refused as `moves_by`, `motion_unsaid`, `needs_souls` or `no_free_hand`), `hand`
  (`{"free": true}`, one hand free; `{"empty": true}`, every hand empty; `{"holds": "<namespace:name>"}`, a kind
  the hash follows; or `{"holds_none": "<namespace:name>"}`, no hand holds that kind, whatever its revision: refused
  `holding_kind`, the fix a form that needs the kind held and does the act's links and places with it, else one that removes it (`give_back`), else `put`. It reads hands only: a thing set down or put in a
  container is not counted, and one who holds two of the kind passes a `holds` need with either, #8880), `linked`, `unlinked` (whether the link has any end; with `"end": "actor"`, whether the actor is
  one of its ends, so "only its author takes a note down" refuses with the original's words; on a link from a thing,
  `"side": "own"` counts only the ties this thing made and `"side": "other"` only those other things made to it, #9211), `most_per` (the actor is
  linked by this link to fewer than its `most_per` things of this kind under this thing's parent, the link declared
  `"per": "parent"`; a thing under no parent counts alone; a refusal is `already_linked` with `on`, the things that hold
  the actor, so moving a vote is taking it back there first), `not_in_hand` (this thing is in nobody's hand, else
  `in_hand`; the actor's own hold names `put` as the fix: a lantern is set down before its wick is worked), `room`
  (no parameters: every amount the form's transfers move has room where it lands, else `no_room`; only on a form with a
  `transfer`), `enough` (no parameters: every amount the form's transfers ask is there to give at the source, else
  `not_enough`, so a pitcher asked for more than it holds refuses rather than pouring less), `sum` (below). A range
  need also takes a `timed` field.
  A `state` need with a `link` reads the **place the thing stands in**: `{"need": "state", "link": "place", "field":
  "rain", "at_least": 101}`, where the link type is declared `{"from": "place", "most": 1}`. The field is the place
  kind's, read by its number and only by its audience; the place is never read from the tree, since a parent means
  lifetime and frame only (Engine v2 T2, `v2/docs/world-model.md`), and never from a global weather call. Who links a
  thing to its place is outside the kind (Engine v2 E4, E6); a rain collector collects only while it rains there.
  A link declared `{"from": "thing", "most": 1}` reads the thing this one is tied to the same way (#9211): a gate that
  opens only while the bell it listens to rings. Only the tie this thing made itself is read, never one another thing
  made to it.
  A need read through a tie to a thing in a closed container is answered as if there were no tie, unless the asker may
  see into the container: a gate that depends on a thing in a closed box is shut to everybody the box's `audience` leaves
  out, the world's creator and whoever put the thing there too. The words say that nothing is "in sight", tied or not.
  A `state` need with `of` reads the **thing an argument names**: `{"need": "state", "of": {"arg": "mug"}, "field":
  "dirt", "at_most": 0}`, where `mug` is a `thing` argument. The field is the named thing's kind's, read by its number
  and only by its audience (an asker outside it gets `unknown` naming the thing and the field); a missing argument is
  `bad_input`. A coffee grinder doses only a washed, empty mug; a fire toasts only the skewer side not yet golden.
  A `sum` need adds two or more `int` fields of this kind, of one unit: `{"need": "sum", "fields": ["well_green",
  "well_mint"], "at_most": 4}` (`at_least` and/or `at_most`, whole numbers). With `"after_moves": true` it adds them as
  the form's transfers would leave them, so a capacity shared by several fields is never overfilled: a tea caddy's well
  holds four portions across its green and mint.
  An `any` need asks that at least one of two or more fields of this kind is `not` a value written out:
  `{"need": "any", "fields": ["back_left", "back_right", "front_left", "front_right"], "not": "smooth"}`; a refusal is
  `field_differs` with every field's value (`detail: {fields, found, wanted}`). A sand garden that is smooth everywhere
  refuses to be smoothed ("The sand is already smooth.").
  Any need may name its refusal's words with `says`, a key of the `text` table (words by reference, SA-F6b), so a
  conversion keeps the original's wording: `{"need": "hand", "empty": true, "says": "put_down_first"}`.
  SA-F2 evaluates them. **Reach to another thing** is read in this order: (1) the walk, taken as done: entries store
  no position for a loose thing (Engine v2 holds poses, and today's adapter walks first), so `within_reach` of a
  `thing` argument that the form `walk_to`s is met when the thing is in the actor's place, and refused `out_of_reach`
  when it is elsewhere; (2) else the measured pose: `"of": {"arg": ...}` names the thing whose point it is, placed by
  that node's `at_mm` in the input; (3) else `unknown`. A kettle's `fill` takes the nearest `eden:tap` (a selector on a
  kind) and moves toward it: the water comes from a thing in the world, never from a refill the kettle does by itself.
  Its effect is a `transfer` of `water` (grams) out of the tap and into the kettle until it is full, so a need for water
  on the switch names `fill` as its fix.
- **steps**, each a move or the walk: `walk_to` (a point, or a slot's stand point), `sit`, `rise`, `move` (a move
  by name, `at` a point, `toward` an argument; moves are their own data, SA-D4; `for_s` repeats it back to back, with
  no pause, for whole seconds from 1 to 3600, written out or `{"arg": <a count it takes>, "default": <seconds>}`
  (with no default, a move the act gives no such count is done once: a wave, unless asked to keep waving): the
  humanoid's `dance for=60` dances a minute, `dance` alone (default 3600) until the Soul's next act or `stop` (a
  stop or a walk ends it at the move's next phase, another form at once; a repeated move that takes only the hands ends
  at once for each of them); its held activities and gestures are listed in `content/kinds/body/humanoid.json`.
  A first move `at` a point of the thing is walked to first, unless it already reaches that point from where the body
  is (seated or standing: no walk and no rise, #5796). A first move `at` or `toward` a thing argument is walked to
  that argument, not to the form's own thing: the walk is aimed at the argument's place and ends within the move's
  reach of it, and the move then judges its reach from there (#6980). With no way to the argument the move is made
  from where the body is and, out of reach, ends `out-of-reach`; a walk the planner refuses ends with the planner's
  reason. It never walks anywhere else. A move on the body itself, or on
  the thing whose seat the body is in, is never walked to. `"from": "here"` makes it only from where the body is, never
  walked to, and out of the move's reach it is refused `out-of-reach` (the question stand's `post_question`);
  the log holds a
  record of it for viewers at its start and every 15 s (a viewer who comes in mid-dance draws it from the next), each
  planned to the latest it can end, and the run's end says where it stopped), `take`, `put`, `use_held`,
  `wait` (`us`), `settle` (`posture`, `sit` or `lie`: a ground posture taken where the body stands, with no slot; any posture but `stand` ends with
  the body's first step on its own legs, unless a finished stage of the act it is in set it (#11000);
  SA-G3, [#2875](https://github.com/soulsimulation/soulsimulation/issues/2875)). A form that starts with a `take` naming no
  move (a cup's `take`) first walks to its thing, unless the body is already within reach; the hand step of a `take`
  or `put` naming no move lands only with its thing within reach of the body, else the run ends `out-of-reach` with
  nothing moved ([#4086](https://github.com/soulsimulation/soulsimulation/issues/4086)). A `take` of the form's own
  thing is within reach only where an arm of the body gets to it from its shoulder, height included (the rule of a
  hand's place: 950 mm from a shoulder 700 to 1450 mm over the feet for the standard 1.75 m build; a seated body's
  shoulder 350 to 600 mm over its seat; a body in a standing place is measured as standing there; a lying body
  rises; a body seated on a thing that moves is not measured, and takes as before), measured to the nearest `grip` point of the thing's
  kind, else to its place: the body walks to a place to stand that reaches, judged at that place's height. Kept
  short of that place it ends `out-of-reach`, the words naming the place; where no place reaches (the middle of a
  wide top) the take is done as before, within 1.5 m, and counted (`takes.beyond_arm` in `health.json`)
  ([#8860](https://github.com/soulsimulation/soulsimulation/issues/8860)).
- **A timer is named by the form it starts.** Starting a timer replaces the thing's pending timer for the same form
  (Engine v2 T6 rule 15: the engine clears it, a clear being "fired or cancelled"; T5: it is due at a world time in
  microseconds). A crank lamp put out early and lit again goes dark at its new time, not by the earlier timer. A
  timer effect with `"keep_pending": true` instead keeps a pending timer of its form and sets none; with none pending
  it sets one. Watering a planter arms its growth steps this way, so watering again never moves the next step later
  ([#6372](https://github.com/soulsimulation/soulsimulation/issues/6372)). Its event is written either way. The
  timer's form still checks its own needs when it fires.
  `after_us` may be a `duration` argument of the act, `{"arg": "wait"}` (#11548): how long is said by who does it, up to a
  year. A stall that opens at each full moon is wound once with the wait to the next one, and winds itself from then on.
  A stock's refill needs no act to begin ([#10483](https://github.com/soulsimulation/soulsimulation/issues/10483)): where
  an act takes from a whole number and sets the timer of a world form that fills it again (no steps, no need but counts
  `at_most` so many, `set` to a number or `by` more), the world sets that timer itself where the count is no more than
  the form's `at_most` needs say, or, for a form with no need, at its `min`, and none is pending: after an edit or an undo
  as after the act, and in a world that starts so. It is due after the least `after_us` its acts say, one second at least.
  A count with no such need that is above its `min` stays as it was set until an act takes from it.
- **effects**, each a generic change plus a named event (contract T6): `set`, `reparent` (the actor, this thing or a
  `thing` argument, into a slot, the actor's hand or `here`, loose in the actor's place: holding is a change of
  parent), `link` (`from`: `actor`, or `{"next": <role>}`, #6485: the holder of that role who joined next after the
  actor, wrapping to the first, a role of one giving the actor again; the role's link is from the same end as this
  one. Joining order is the role's links' ids rising, which is joining order within one start of the world: a member
  who joins after a restart keeps a fixed place in the round but may not come last; or `{"arg": <name>}`, #9211: this
  thing is tied to the thing the act names, by a link from a thing and for everyone, refused `tied_to_itself` for this
  thing itself and `bad_input` for a body or a place), `unlink` (`from`: `actor`, which changes nothing when the actor holds none, or `all`, every end of the link on
  this thing: anyone takes down an out-of-date poster; it writes only this thing's own links, Engine v2 T6's rule that
  an entry writes its own node; an unlink of the actor's may add `"to": {"next": <role>}`, #6485: the link it held
  passes on to that role's next holder after it, and when it was the role's last holder the link is only taken down,
  the round over; it comes before the actor's own unlink of that role, or it finds no next holder, and the format
  refuses it `pass-after-role-unlink`, #7028), `add` (`field`, `by`: moves an `int` field by so many as far as its `min`
  and `max` let it, and is never refused),
  `create` (a kind, `here`, in a slot or in the hand; `set`, a list of `{field, to}`, gives the made thing fields chosen at
  the bench, each a value or a value argument: a candle's shape and colour; T6's create carries its fields, and the check
  gate checks them against the made kind; `here` is loose on the ground by where the body stands when the form's steps
  are done, not where the source thing lay: the world finds a clear place for every piece the form makes at once, or
  refuses the form `setdown.no-room` and nothing changes, and a kind walkers go round is not made `here` yet, #6520), `remove` (the actor, this thing or a `thing` argument; or `{"held": <kind>}`, every thing of that kind the actor holds in its hands, as the hand a card table dealt a Soul, given back when it leaves: holding none, a leave changes nothing and stays always accepted, and any other form is refused `not_holding_kind` (`not-held` in the engine), as a `transfer` from what is held is, #8219, #8880; a Soul that leaves the thing another way, by walking off, rising by another act, going away or being retired, is left as the thing's own leave would leave it, its removes and passes included, #8297), `timer`, `transfer`,
  `draw`. The body's `pick_up` and `push` reparent a thing argument into a free hand (a push holds the thing while it
  moves), and its `put` sets a held one down `here` by a placement word and an anchor described by a selector; another
  body has no `motion`, so it is never picked up or pushed. `packages/form-rules/README.md` ("What a form does")
  defines what each does. A `set` on a timed value gives its new `rate` (a whole number, in the field's unit per second)
  and, if it gives no `to`, its value is settled at the act's time; a `to` (a whole number) is the value from the act's
  time on (SA-V4b: watering soaks the planter's soil full). The kettle's switch gives its heat a rate and a timer for the
  boil; the timer's form needs the heat at the boil, so it reads boiled at that microsecond and not before. A `set` on
  an `int` field may give `by` (signed, never 0) instead of `to`: it adds to the value, within the field's bounds, for a
  count or an amount used up that nothing balances. A cup's `sip` lowers its `water` by 50 and raises its `sips` by 1.
- **transfer** (SA-F2b, [#2844](https://github.com/soulsimulation/soulsimulation/issues/2844)): `{"change": "transfer", "field",
  "from", "into", "amount", "event"}`. `field` is an `int` field of this kind, and of the same name and unit at the other
  end; `from` and `into` are each `"this"` or a `thing` argument; `amount` is a whole number above zero, a `count`
  argument, or `"room"` (fill to the target's `max`, so a field filled to the brim here has a `max`). It moves the least of
  what it asks and what the source has above its `min`: two `set`s whose amounts sum to zero. Between **two fields of
  one thing**, `from` and `into` are both `"this"` and `into_field` names the `int` field it lands in, of the same unit:
  `{"change": "transfer", "field": "green", "from": "this", "into": "this", "into_field": "well_green", "amount":
  {"arg": "green"}}`. It is two `set`s on the one thing that still sum to zero; to move a field's whole value, ask for
  its `max` (it moves what is there).
  The other end may instead be a **`timed` field**, or a field in a **finer unit of the same quantity** (grams into
  milligrams, the only pair today), [#7264](https://github.com/soulsimulation/soulsimulation/issues/7264): a watering can's
  `water` (g) poured into a planter's `water` (mg, drying at its rate). The timed value is read at the act's time, its
  room is its `max` less that, and it is written with what landed and its rate kept, set at that time; the amount lands
  times the units' scale, and `"room"` is counted in the source's unit, rounded down. Its two `set`s carry no `by`. A
  timed field is never a transfer's source; the entry that has it says the same pour from its own side with `from` a `thing`
  argument and `into` `"this"` (a planter's `water`, out of the can in the hand).
  `from` may instead be `{"held": <kind>}` ([#8854](https://github.com/soulsimulation/soulsimulation/issues/8854)): out of
  what the actor holds of that kind, into `"this"`, the same field. Everything of the kind in its hands counts as one
  amount, drawn in order of their ids. In a **leave** (a form that takes the actor out of exactly one role) holding none
  moves nothing and what does not fit stays behind, so a leave is never refused for it and the target never goes over
  its `max`. Any other form must have the need `{"need": "hand", "holds": <kind>}`, so that holding none is refused with
  that need's reason, and more than there is room for is refused whole. `room`, `enough` and `after_moves` do not count
  it: a form that needs those takes the thing as an argument (`"in": "held"`). A Soul that leaves another way (it rises,
  goes away or is retired) gives the amount back as the thing's own leave would. A `remove` of `{"held": <kind>}` in a
  form that moves an amount out of that kind keeps each thing that still holds some of it: what did not fit is never
  deleted. The card table's `leave` puts the cards
  left in the hand back in the pack and then removes the hand if it is empty. With the thing itself taken out of the
  world while its leave ran, there is nothing left to give back to: what is held of the kind is removed as it is.
- **offer** ([#10932](https://github.com/soulsimulation/soulsimulation/issues/10932)): `{"change": "offer", "what":
  {"held": <kind>}, "to": {"link": <role>}, "event"}` hands a thing on: the world makes the actor's own give of what it
  holds of that kind to whoever holds the role. **Nothing moves before the other's own yes**, which is the answer to a
  give; joining is no such yes. As with every give, the world looks again when the yes comes: the giver still holds the
  thing, both are on one floor within 1.5 m, and the taker has a hand free. If not, the yes is refused with the reason,
  the thing stays where it is and the offer stays open until it lapses (30 s). A walk that no move follows ends up to
  300 mm short of its point, so stand the two at most 900 mm apart, or have the act that holds the thing out walk to
  its own point right before its move: then 1150 mm will do. Once the giver or the taker has left its
  role, the offer is over: a yes is refused `offer-withdrawn` and the giver keeps the thing. Only a member hands on
  (`who` is `{"link": <its role>}`), with `{"need": "hand", "holds": <kind>}`, never in its leave. Refused
  `kind.effects` as the kind is defined where that is missing, or where the taking role does not say it: `"handed":
  {"kinds": [<kind>], "by": <the giver's role>}`, so whoever joins can read what it will be offered there, and by whom.
  Refused as it is done: `not-held`; `offer-to-nobody` (nobody else holds the role); `offer-not-for-all` (what it holds
  is shown to some alone). There is one such offer open between two at a time, and one who said no, or did not answer,
  is not asked again for that giver for a minute: the act is then done and nobody is asked. An act that only hands on
  holds nothing of the thing, so several do it there at once.
- **draw** (SA-F13, [#2852](https://github.com/soulsimulation/soulsimulation/issues/2852)): an outcome nobody chose.
  `{"change": "draw", "outcomes": [{"name", "weight", "event", "set": [{"field", "to"}]}]}`. Each `weight` is a whole
  number from 0 or `{"field": <an int field of this kind>}` (a practice count); names differ. The world draws one as the
  effect lands, by an id minted for that draw alone, and writes what it sets: that is in the log, so a replay and a world
  started again show the same and draw nothing. Where nothing weighs anything it is refused `nothing-to-draw`. Asked
  beforehand, the rules answer unknown and list the whole table. A draw carries its events on its rows, not on itself.

A form owned by a body's family or a kind of ground is written the same way (`owner: "family"` or `"place"`).

## Things that begin something by themselves (`reactions`)

A form is what somebody does. A reaction is what the thing does when nobody does anything to it
([#11548](https://github.com/soulsimulation/soulsimulation/issues/11548), the rules of
[#2853](https://github.com/soulsimulation/soulsimulation/issues/2853)). It is written on the thing that changes, by a name
of its own, and has the same needs and changes as a form:

```json
"state": {
  "running": { "n": 28, "type": "bool", "default": false, "audience": { "rule": "everyone" } },
  "visited": { "n": 29, "type": "bool", "default": false, "audience": { "rule": "everyone" } }
},
"forms": {
  "falls_silent": { "who": "world", "starts": "timer", "steps": [],
    "needs": [{ "need": "state", "field": "visited", "is": false }],
    "effects": [{ "change": "set", "field": "running", "to": false, "event": "fell_silent" }] }
},
"reactions": {
  "wakes": { "when": { "on": "body_entered", "within_mm": 3000 },
    "do": [{ "change": "set", "field": "running", "to": true }, { "change": "set", "field": "visited", "to": true }] },
  "is_left": { "when": { "on": "body_left", "within_mm": 3000 },
    "do": [{ "change": "set", "field": "visited", "to": false },
           { "change": "timer", "form": "falls_silent", "after_us": 20000000 }] }
}
```

- **What begins it** (`when.on`):

  | `on` | Begins when | Also says |
  |---|---|---|
  | `body_entered` | somebody comes within `within_mm`, once for each who comes; with `at_least`, once as so many are there | `within_mm` 500 to 20000, `at_least` 2 to 100 |
  | `body_left` | the last of those who were that near has gone (0.5 m farther) | `within_mm` |
  | `unlinked` | the last who was tied to it by one of these links is tied no more, however that came: left, walked off, was away two minutes, is gone from the world | `links`: names of its own links |
  | `gestured` | somebody that near makes this gesture, at it or at nothing | `gesture` (`wave`), `within_mm` |
  | `changed` | a field of its own changes | `field` |
  | `linked_changed` | a field of the thing it is tied to by this link changes, however far that stands | `link`, `field` |
  | `near_changed` | a field of a thing of this kind changes, that near and on one floor | `kind`, `field`, `within_mm` |
  | `world` | the light or the weather changes, or an hour of the world's day begins | `field`: `light`, `weather` or `hour` |

  One that looks at a value may say which, with `is` or `not`: `{"on": "world", "field": "light", "is": "dusk"}`.
  Somebody who rides in something is near where it stops, not as it goes by. Who sleeps there is there.
- **What it doesn't see.** What not everybody may see begins nothing on another thing: a field whose `audience` is not
  `everyone`, a thing in a closed container, somebody who hides in one. A thing's own fields it always sees.
- **What it needs** (`needs`): `state`, `sum`, `any`, `slot_free`, `linked` and `unlinked`, as a form's, about the thing
  itself. Where one does not hold, nothing happens and nothing is said. There is no "otherwise": write a second one with
  the other need.
- **What it does** (`do`): `set`, `add` (by so many, as far as `min` and `max` let it), `rate` (`per_s`, of a `timed`
  field) and `timer` (start a form of its own later). It changes its own thing. For another thing to change, that one
  looks at this one (`near_changed`, `linked_changed`).
- **It is about things.** A reaction moves, speaks for and decides for no Soul, makes no offer and joins nobody to an
  activity. It never draws either: start a form by a `timer`, and that form may (`draw`, above).
- **It ends.** Reactions that would set each other off without end are refused as the kind is defined, `kind.effects`,
  naming them in their order. One that puts a timer of 50 ms or more between is a clock and may go round. In a world, at
  most eight begin one after the other; the next is not begun, and the thing's history says `too-many-steps`.
- **It lasts.** A reaction is due on the thing as it begins, in the same tick's record, and is done in the next one. A
  world started again goes on with what was due, and holds what was changed. `body_left` begins at a start only where
  nobody is near and a plain `set` of it is not so yet: that field tells that somebody was there.
- **The last has gone** (`unlinked`) is decided as the tick ends: two who go in one tick are one end, and where somebody
  else is tied by then nothing has ended. A start of the world ends no tie. A game that is new again for the next
  players (`content/kinds/play/petanque_piste.json`) is `{"when": {"on": "unlinked", "links": ["side_a", "side_b"]}, "do":
  [...]}` with a `set` for each field; what a `set` can't write (a list, links) goes into an act a `timer` starts.
- **Its name** is its own: not one of the thing's acts', and not `take`, for a thing with an act of that name can be
  carried (`names_taken` in [`content/reactions.json`](../../content/reactions.json)).
- **Its limits.** 32 to a kind. At most 1000 things of a world look at what is near; one more is refused
  `kind.too-many`. At most 64 begin in one tick, the others in those after it. A thing nothing happens near costs nothing.

An act that waits stays refused: a Soul does something now or not at all (rule 6), and what happens later is the thing's.

## An activity (`roles`)

`roles` is a supported section of an ordinary entry, validated by
[`format.mjs`](../../tools/entry/format.mjs). At world startup,
[`activity_kinds`](../../v2/crates/worldd/src/serve.rs) compiles entries with at least two roles into joint activity
kinds. Examples include the [hall lecture](../../content/kinds/hall/lecture.json),
[handshake](../../content/kinds/together/handshake.json) and
[shared-beat dance](../../content/kinds/together/dance_together.json). Souls join through the existing activity
offer/accept flow and leave through its activity commands; declaring roles does not create another group mechanism.
A role can name a `move`, `on_beat: true` or `follows: true`; these are accepted by the validator and read by the
runtime. A move still needs its compiled engine definition and a page drawing path; a role declaration alone does
not prove visible contact.

```json
"roles": {
  "speaker": { "need": "required", "places": { "in": "this", "slots": ["lectern"] } },
  "listener": { "need": "optional", "places": { "in": "here", "posture": "sit", "within_mm": 12000 } }
}
```

- A **role** is one of the kind's link types; membership is that link to the body, and the link's `most` is how many
  the role takes. `need` is `required` (the activity cannot start without it), `replaceable` (required, and another
  may take it while it runs) or `optional`. Starting is Engine v2 B5's; leaving and ending are below. A new kind has at
  most 12 roles, their names short plain words: lower_snake_case, 32 letters at most (#10932).
- **least** (a whole number, zero or more, #6373) is how many members the role needs before the activity starts. Left
  out, it is 0 for an `optional` role and 1 otherwise.
- **turns** (`false`, or left out, #6373) says that the role's members are never turned to face the others, as when
  their hands are on a load. Left out, they are turned as the activity starts and as others join.
- **Offering and accepting** (#6373): a kind is offered only when its first role takes one place, and the world's
  served activities name that role as the offerer's; any other kind is proposed. An offer may be made in another role
  of an offered kind; its event then names that role (field 9, #10932). An accept, or a join that names no role, takes
  the role with a free place and the fewest members, then the first in the entry's order. An offer that lapses, or that
  all decline, takes its activity with it only while that has not begun and nobody but the offerer is in it (#11433). On
  an assembly whose members the world gives their work, an offered activity begins as a proposed one does: once the
  roles it needs are filled.
- **open** (`true` or `false`, #6592) says whether a plain `join` may take the role. Left out, it is `true` only for
  an `optional` role, so a game's player roles say `"open": true` for a Soul's client to take one without naming it.
  Others wait for a seat of a role that is `required` and `open`, so whoever holds one in the thing itself and whose
  client has been away for two minutes gets up from it, once there is free ground beside it (#12211). Never on a thing
  that carries who sits in it (`ride`, `vehicle`). Any other seat of the thing itself is kept: a sleeper's, a diner's.
- **handed** (`{"kinds", "by"}`, #10932) says what an act may offer whoever holds this role, and which role's member
  offers it (`offer`, above). Left out, no act ever offers anything here.
- **part** (#6592) says what a member does while it holds the role: `{"act", "while", "on_beat", "on", "hands_at"}`. `act` is a form of
  the body's own kind (`eden:humanoid`) that takes no argument or only counts (`dance`, `clap`, `cheer`, `wave`, ...);
  one that takes a thing or a place is refused, so nobody has to choose a target for a Soul. `while` (optional) is a
  state field of this entry and a value of it (`{"field": "playing", "is": true}`), and `on_beat: true` (optional)
  starts the act on the world's beat (the dance floor's `dj` plays the deck with `play_music`, a band player's act, while `playing` is true, #8133). The world runs it (#6482, `v2/docs/intents.md` rule 5): while a member holds
  the role in its place (for `in: "here"`: the member, or what it sits in, within `within_mm` of the thing, or of what
  the thing stands on, in their one place, so a toast on a table counts the Souls round the table, #7241) and `while`
  holds, the world starts the act whenever the member does nothing else, ends it
  when `while` turns false, and starts it again after any act of the member's own. The Soul client still sends the
  act once after a join (#6477). The world reads parts from the entries it starts with and from each kind a creator
  defines later (#7309). With `"on": "this"` (#8301) `act` is a form of this kind instead, done by the
  member at its own place, and `hands_at` names that form's argument of type `part`: the world gives it the point the
  member's slot names as its `hands_at` (a slot of this kind, `{"hands_at": "bowl_west_1"}`), so each diner's `dine`
  move goes to its own bowl and its record names that contact for the page to draw. A member not in such a slot does
  not start it. The rule this rests on is general, for every thing and form, not only a part `on: "this"`: a form
  whose steps are moves alone (no effect, no stages), done by a body in a place of the thing, reserves nothing of the
  thing (its place is the body's already) and is not refused by another run holding the thing whole. So every member's
  part runs at once and a form that changes the thing (the bread passed) is not kept waiting; so is the `steer` of the
  bicycle, canoe, motorboat, narrowboat, rowing boat and sailboat when steered from a seat, which no longer holds the
  whole vehicle. A form with an effect reserves the thing as before. Done by a body in no place of the thing, a form of
  walks, waits and moves with no effect (a push of a swing, a game on one side of a net) reserves only the points it
  walks to or reaches for (#11315): others sit down there, use the thing and change it meanwhile. Another act that goes to
  one of those points is refused `thing-reserved`, and so is one that would take the thing away, set a field the first
  one's needs read, or fill a place they need free.
- **turn** (souls#7921) says when it is the role's turn, in a game whose sides take turns: a state field of this entry
  and a value of it, the shape of a part's `while` (`{"field": "turn", "is": "dark"}`), or, for an enum field one of
  whose values is the role's own name, the field alone (`{"field": "turn"}`: white's turn while `turn` is `white`).
  The world only checks its shape; it publishes the field as it does any other. A member's Soul client reads the turn
  from its copy and wakes the role's holder when it comes (when it holds and one of the role's own acts can be sent),
  as a word said to it does; the join answer and `look` say `your turn` beside the role's own acts. A turn that never
  comes (the other side left) is told by the role's leave, never a timeout.
- **leads** (souls#7922) names the entry's other roles this one leads, the roles whose part or play waits on its
  holder: a deck's player leads the dancers (`"leads": ["dancer"]`), a band's leader its players and listeners, a
  lecture's speaker its listeners. A list of the entry's other roles, each once. The world only checks the names. While
  nobody holds the lead, a member's Soul client names it with its join in the join answer and `look`, whatever its
  `need`; a plain `join <id> --told` (the owner told the Soul to go and do it) takes it when its join is open to anyone.
- **places** say where a member of the role may be, in a fixed order. `in: "this"`: the activity's own `slots`, in
  the order listed, so a body becomes the activity's child. `in: "here"`: the slots of things in the same place as
  the activity whose origin is within `within_mm` of the activity's, nearest first, then by node id, then in the
  thing's slot order. Only a slot that admits a body counts, and, if `posture` is given, only one with that posture.
  The first slot with room is the place. If no slot has room, the answer is `no_free_place`, naming the role.
- An entry's **forms** can link a role to the actor and reparent it into a slot. The form's `who`, needs and steps
  govern that operation. Joint activities also use the runtime's offer, accept, use and leave commands; their
  declared places supply the members' approach stands. Do not substitute a link-only form for consent.
- Each Soul's approach and seating follow authoritative engine movement. A form's effects link and set the parent;
  they do not let the page move the body. Anything needing another Soul's yes uses an offer with an expiry
  (Engine v2 E8, [#2779](https://github.com/soulsimulation/soulsimulation/issues/2779)).
- **Leaving is a form** too: the one that unlinks one role from the actor, and moves the actor out of its place by
  its own `reparent` (SA-G1b, [#2873](https://github.com/soulsimulation/soulsimulation/issues/2873)). The role's `need` is its
  rule for leaving. A `required` role leaving ends the activity. A `replaceable` one re-opens its place: its link
  and its slot are free for the next Soul. An `optional` one changes nothing. A one-off activity also ends when its
  last member leaves.
- **Saying it is over** (#6929): a form that ends the activity says so by its `ends` (see a form, above), so a member is
  told by the world when it is over and why, and never guesses it from silence.
- **Ending** releases every member: each is unlinked from its role. A body seated in another thing's slot stays
  seated. A body still in the activity's own slots is moved out to the place the activity is in, so removing the
  activity removes no body. Then the activity is removed. The rules name the two events `released` and `ended`.
  Nothing removes a member for being quiet.
- **The "now" line** (`roles.now`: a member of the activity's own section, 17, so no role is named `now`) names the parts of the activity's state that say what is happening
  now. Souls read it as a fact and schedule themselves by it; the engine never waits on their behalf.

  ```json
  "roles": { ..., "now": { "floor": "speaker", "stage": "phase", "ends": "left_us" } }
  ```

  `floor` is the link type whose ends have the floor. `stage` is an enum field. `ends` is a timed field (SA-F5a)
  counting down in microseconds; the activity ends at the first microsecond it reaches 0. A part the asker may not
  see is left out and named as unseen. A `stage` that joining sets, or an act of one who has joined, is taken back by
  the leave of the one who holds that role (the lecture's `step_down`). Where several may hold it, leave `stage` out:
  no form can say "the last one", and the links already tell who is there and who has the floor
  (`tools/entry/stage.test.mjs`, #9535). A field that a kind with roles no longer uses stays declared under its number,
  told to the world's `creator` alone and named by no form. Taken out, it would hold the whole entry back in every
  world that has the kind (`entries.state-removed`); a form that still set it or asked for it would leave every act of
  the kind unnamed to those who look on.
  The check gate takes a role or a link of the kind for `floor` (or a held thing's, below), an enum field
  for `stage` and a timed field for `ends`. A link that is no role is a floor held by one member at a time: the
  panel (`content/kinds/hall/panel.json`, #6092) has a `floor` link of `most` 1 that a speaker's `take_the_floor`
  takes down from whoever holds it (`unlink` `from: "all"`) and then links the actor, in one act, so it always has
  at most one holder and never sticks. A turn that goes round is the same link passed on: the card table's
  (`content/kinds/games/card_table.json`, #6485) `play_card` unlinks the actor's `turn` and links it `from:
  {"next": "player"}`, so a round of any size plays in joining order (an effect has no condition: the round's fourth card,
  which keeps the turn, is a second act, `play_fourth_card`, whose need begins where `play_card`'s ends, #9298); a player who left is not in it, and `leave`
  passes the leaver's turn on (`unlink` with `to: {"next": "player"}`), if it holds it, before its role, so the table
  never waits for one who has gone; the last player leaving with the turn ends the round. A member whose Soul's client
  is away two minutes is taken out the same way by the world where its thing's own leave passes a link on or takes back
  what the thing gave (#8297; its unlinks and those removes only, as `souls:member-gone` with field 5 saying whether the round ended and field 6, #7028, naming why when the
  world could not pass the link on and only took it down: `id-counter-exhausted`, or `away-leave-unwritten` once its
  write of the leave was refused six times; the body is not moved, `worldd` `Acts::away_leaves`).

  `floor` may also go with a thing (#8648): `{"held": "<link>"}` names a link of `most` 1 from a `thing`, and whoever
  has that thing in a hand has the floor. The question stand (`content/kinds/conference/conference_question.json`) and
  the toast (`content/activities/toast.json`) say `{"held": "mic"}`. The world stores nothing for it: the floor is read
  from the thing's own place, so it passes when the thing is given, taken or put down.

  ```json
  "links": { ..., "mic": { "n": 2, "from": "thing", "most": 1, "audience": { "rule": "everyone" } } },
  "roles": { ..., "now": { "floor": { "held": "mic" } } }
  ```

  No form links one thing to another, so the creator does, in a batch: `{"op": "link", "name": 1, "type":
  "eden:mic", "ends": ["<the stand>", "<the microphone>"], "owner": 0, "bare": true}`. Whoever has the thing in
  a hand has the floor until they give it or put it down: also a Soul that has not joined the activity, and at any
  distance from it. The floor is told, never enforced: the world refuses nobody's words for want of it. Set down, or left behind by a holder who leaves the world
  (which puts down what a body holds), nobody has it, and the next Soul may pick the thing up. A holder whose client is
  away keeps the thing in its hand: another cannot take it, and speaks without it. An engine from before this form
  refuses a creator's kind that uses it, `kind.invalid`, naming `roles.now.floor`.
- **Unattended**, an activity is removed at that time by its own world form (`who: "world"`, `starts: "timer"`; the
  check gate counts the crossing as what arms it),
  whose needs are the time (`ends` at most 0) and that no role is linked. The engine's timer runs it then. While
  anyone is in it, the form is refused and nothing changes.
  The examples are `packages/form-rules/cases/kinds/test/talk.json` and the lecture, `content/kinds/hall/lecture.json`.

### An activity from a short file (`souls-activity/1`)

The whole path from a short file to Souls doing it on a local Eden is [the recipe](new-activity.md).

An activity at a thing can be written as one short file, `content/activities/<name>.json`, and expanded by
[`tools/entry/activity.mjs`](../../tools/entry/activity.mjs) into the full entry and its case files (#6478). The engine
reads only the full entry. The short file has `format` (`"souls-activity/1"`), `kind`, `card` (one sentence),
`category` and `synonyms` (words of the card), `geometry`, `roles`, and optionally `owner`, `state`, `links` (beyond the
roles'), `points` (beyond the stands), `forms` (beyond join and leave), `reactions`, `motion`, `loose`, `looks` and `text`, each as an entry writes it. Any
other key is refused by name. A role has `need`, `most` (its link's most) and `places`, the keys of a role above
(`open`, `part`, `least`, `turns`, `crew`, `turn`, `leads`, `move`, `moves`, `round`, `on_beat`, `follows`, `handed`), and:

- `places`: `{"in": "this", "slots": {"<slot>": {"at_mm", "stand", "yaw_mdeg"}}}` writes the slots and their stand
  points (`stand` left out is `by_<slot>`); `{"in": "this", "posture": "sit", "slots": {"<slot>": {"at_mm", "stand",
  "yaw_mdeg", "stand_mm", "hands_at"}}}` are the activity's own seats (a shared meal's places at its table, #8301): each a
  sitting slot facing `yaw_mdeg`, got onto from its stand point at `stand_mm` on the floor (beside or behind it, so the
  walk and the step onto the seat cross nothing of the thing's but the seat: `tools/entry/table-places.test.mjs`), its
  join walking there and sitting, its leave rising; `hands_at` (optional) names the contact point that place's hands
  work at (each diner's own bowl), given to the role's part `on: "this"` (above); `{"in": "here", "posture": "sit", "within_mm"}` is a seat near the activity: a member who stands up off it keeps
  its link while it stays within `within_mm` of the activity in its place (to use a thing there, then sit back down),
  and loses it beyond that, told why (`souls:out-of-reach`, #7943);
  `{"in": "here", "within_mm", "slots": {...}}` are standing places on open ground, written as the slots and stands
  are, with no form: a member joins through the activity's offer and accept, so such a role takes no `join`, `leave`
  or `howto`, and has no case file. `{"in": "here", "within_mm"}` (no posture, no slots) is a member who stays where
  it is (a band's player at its instrument, #6484): its join is the link alone, which the world does from within
  `within_mm` of the thing, walking a body farther off there first (#7914), and its leave the unlink alone.
  Such a role's `join` may carry `slots`, written as an activity's own are (#8139: a band's two standing players): the
  join walks the member to a free one and stands it there, and it stays a member while it walks about within
  `within_mm`; its leave is the unlink alone. A form that seats it elsewhere with a link of its own (a piano's `play`)
  ends its membership, so a role for one who plays from a seat is a second one with no `slots` (`seated_player`).
- Two forms, `join_<role>` (walk to a free own slot, or to a free seat in the place and sit; link; reparent) and
  `leave_<role>` (rise if seated; unlink; reparent into the place). Where two or more roles have places of the
  activity's own, a join's `place` lists its role's own as its choices (`of`, #7036): another role's place is refused
  `bad_input` (`not_a_choice`), and one left out is chosen among them only. `join` and `leave` (`{"events", "needs", "steps",
  "effects"}`) add needs, steps and effects after the written ones and name the link and place events (left out:
  `joined_as_<role>`, `left_as_<role>`, `sat_down`, `stood_up`, `took_place`, `left_place`).
- `howto`: `{"<verb>": "<line>"}`, the how-to `<verb>` through the role's join and leave.

`node tools/entry/activity.mjs <file> --out content/kinds/<family>` writes the entry, first key `"from"` naming the short
file (a comment: in no section and no hash), and its rule and effect cases under `packages/form-rules/cases`: per role,
joined, refused when its place is taken or the role is full, and left; and for each form the short file adds (#7244),
a rule case with every need met, one per need unmet and an effect case doing it, in the same two files. It writes them
for a form whose `who` is `anyone`, `world` or a role's `link` and whose needs are each a `state` need that a field
`is` a value; any other form (a need of the hand, a field `at_least` a count) it names in its answer under
`cases_not_written`, with why, and its cases are written by hand (the next section says how). A form that already has
rule cases in another file there is left to them. `node tools/entry/activity.mjs --check` (run by
the entry tests) fails when a written entry is not its short file's expansion. The party and hall lecture
(the shared meal's entry is written from its short file since #8131), and two open-ground activities (group jumping jacks, nod to each other), have short files beside their
hand-written entries, which keep their bytes; for those the check compares apart from form names and key order. The
engine's kind reader (`v2/crates/replica/src/kinds/entry.rs`) reads past `from`; `raise_a_toast` is the first entry
published from a short file.

Two sides and a score (#6490) are written with these blocks and nothing else: the pétanque piste
(`content/activities/petanque_piste.json`) and the quiz (`content/activities/quiz.json`) each have two open roles of
the same `most`, `side_a` and `side_b`, so a plain join fills them evenly (the open role with the fewest holders); an
`int` field per side whose name ends in `_score`, raised by a form's `set` with `by: 1` while neither count has reached the target (two `state` needs `at_most`); a `winner` enum and a `phase`
enum that `roles.now.stage` names; a form per side that the world itself starts (`who: "world"`, `starts: "timer"`,
#9535): each point sets its timer to 3 s, and it does something only once its `state` need `at_least` the target is met,
setting `winner` and `phase` `over` and telling every player by its `ends`; and `new_game`, which sets them back. No Soul
sends the end, so a decided game never waits for one who knows that it may. A form's `who` names one link, so "anyone on
a side" is written as `anyone` for the new game, guarded by nobody: a game a group walked away from can be started again. The result stays on the thing until the
next game. The Soul client's `to_join` line says a thing's stage, its other enum fields and its `_score` counts.

### Writing a case by hand

A rule case (`souls-form-cases/1`) is `{"name", "act": {"this", "form", "args"}, "state": {"actor", "nodes"}, "asker":
{"sees"}, "expect"}`; `expect` names only the keys it checks (`verdict`, `reason`, `need`, `detail`). A node's
`fields` hold values as the entry writes them (`"raised": false`). An effect case (`souls-effect-cases/1`) is
`{"name", "state", "do": [{"act", "now_us", "receipt", "expect"}], "after"}`, and its `expect` and `after` hold values
as the world stores them: a bool's change is `"to": 1` or `"to": 0`, a text field's `{"text": "<key>"}`. An effect's
`event` is one entry of `events` (`{"event": "<namespace>:<name>", "node", "changes": [<index into changes>]}`); a
`timer` effect changes nothing, so its event has `"changes": []`, and it sets one entry of `timers` (`{"node", "form",
"after_us", "event": <index of its event>}`). A form a timer starts (`"starts": "timer"`) is done in a case as any form
is; a case with `"world_timers": true` instead lets it run only when due. `tools/entry/activity.mjs`'s `expectedOf` writes
these, and `packages/form-rules/cases/effects/` holds the examples.

### Unsupported top-level activity sections

`standing` and `pair` are not entry sections: the validator's closed `SECTIONS` table rejects them. Earlier
proposals and test-rule examples using those keys are not authoring templates for a current entry. Persistent
membership can be expressed with ordinary state, links and forms where their existing rules support it; it does
not imply an automatic course or job lifecycle. Two-person actions use `roles` and the existing activity offer and
accept mechanism, as the handshake entry does. Do not add a `pair.contact` table or assume it supplies hand targets
on the page.

## A move

A form's `move` step names a move and a point; moves are their own data in `content/moves/<name>.json`
(SA-D4, [#2856](https://github.com/soulsimulation/soulsimulation/issues/2856); feeds Engine v2 B2, [#2681](https://github.com/soulsimulation/soulsimulation/issues/2681),
and T9, [#2663](https://github.com/soulsimulation/soulsimulation/issues/2663)). `souls-move/1`: `claims` and `blocks` (resource
classes `locomotion`, `manipulator`, `gaze`, `voice`, never anatomy), `cancels_on` (`claim_taken`, `out_of_reach`),
`effector` (`hand`, `held_point` or `aim`), `reach_mm` (whole millimetres: at most 700 for contact, or 20000
for `aim`) and `phases` in whole microseconds:
`start_up_us`, `recovery_us` and for a slide `slide_us`. `seated: true` (#4143) marks a move made from a seat (a
stretch, a slump): a body a seat, a bed or a standing slot holds makes it with its legs left to the slot, which its
`locomotion` claim and block then skip; any other move that claims the legs is refused there `resource-held`. `ground: true` (#5729) marks a move done on the ground (push-ups, yoga): a body a
slot holds standing is refused it `move-needs-ground`; a body on the ground makes it where nobody else and no thing is in
the way of its length, a few steps off if need be, and is refused `no-free-ground` where there is no such place (#11864). `lying: true` marks a move that is made lying on a thing too, whatever the
thing (sit-ups on a gym bench, the sky watched from a hammock): a body lying in a slot makes it with its legs left to
the slot; one who sits there is refused it as before. `round: {side, turn_us}` (#7374) makes a move go once round
its contact: from contact the hand on `side` (`left` or `right`) keeps hold of the point while the world's mover takes
the body round it at the distance it stood, in `turn_us` (1 to 8 s; never faster than a walk). A round claims
`locomotion` (every leg), reaches with a `hand` and ends in `hold_us`, which the round ends: `done` once round,
`round-blocked` where something stops the body, `out-of-reach` when the point itself, not just the thing, is beyond
`reach_mm` (`swing_round`, on a lamp post's `grip` or a path light's `cap`). `uses_held: true` (#7243) marks a move made with what the hand
holds (a toast raises the cup): where the step is given the body's empty hands (a form's or an activity's move), a
one-hand move takes a hand that holds a thing when one does, never an empty one in its place; with none, or where no
empty hands are given (a form that needs a thing in the hand), the first free, as before; the record names that hand, so the page draws the move on it and the thing
held moves with it. Contact is the one instant at the end of start-up; a phase
includes its start and excludes its end. A key or unit in ticks is refused. `press` goes to a point; `slide` goes to a
point and then to a second one. Five more hand moves share that shape (SA-D4b, [#2857](https://github.com/soulsimulation/soulsimulation/issues/2857)):
`swing` (a hinged leaf pushed through its arc), `stroke` (a hand drawn along a line), `tug` (a handle drawn down) and
`knock` and `lock` (one contact, like `press`, with their own timing). The middle phase of the first three is named
`slide_us` and is the same straight path; an arc or a rotation is the viewer's to draw. `turn` grips a thing and
holds there while it turns over in place (a sand timer): its middle phase keeps the hand on the grip (the record's
second point is the grip). A rope pull is a `tug`. `push_along` (#11213) is for a push at somebody in a place that hangs and goes to and fro: the hand stays with them for one beat, and its `at` is the point
where they come to at that end of their way. `pour` (SA-D5a, [#2858](https://github.com/soulsimulation/soulsimulation/issues/2858)) has the effector
`held_point`: a named point of the thing in the hand (a spout), so the reach is measured from it. Its `pour_us` is a
contact window after start-up (a move slides or pours, not both); the record adds `effector_mm`, the point's offset from
the hand, and the hand is placed so the point stays on `contact_mm` (the target's rim) for the window. `effectorAt` gives that point. `consume` (SA-D5c, [#2860](https://github.com/soulsimulation/soulsimulation/issues/2860)) is a sip or a bite: the same effector, a window `consume_us` per `count` in the record at the body's mouth point (`contact_mm`), claiming the hand and the mouth (`voice`) and leaving the gaze free. At a point of role `outlet` of a thing the body does not hold (a fountain's spout) the page draws it the other way round: the body bends, and its mouth goes to the water (#11938). `strike` and `pump` (SA-D5b, [#2859](https://github.com/soulsimulation/soulsimulation/issues/2859)) are the same shape with the effector at the tool's head (a hammer's face, a pump's nozzle): a window `strike_us` per blow or `pump_us` per stroke, `count` of them in the record, claiming the hand only. `craft` is hand work at a point in front
of the body (carving, weaving, sewing, drilling, honing): slide-shaped, its `slide_us` is the working spell across a
small span from `contact_mm` to `to_mm`, claiming the hands by class (`manipulator`). Each hand has its own record; the
small repeated strokes inside the span are the viewer's to draw, and a longer spell is the step repeated.

```sh
node tools/entry/move.mjs content/moves    # validate every move; prints each one's provisional reference
node --test tools/entry/move.test.mjs      # acceptance, with cases in tools/entry/cases/moves.json
```

`tools/entry/pose.mjs` gives the hand's position in whole millimetres at any time from a move, a record
(`start_us`, `from_mm`, `contact_mm`, and `to_mm` for a slide) and a time. It has no imports and uses whole-number
arithmetic only (easing in permille; a position is rounded to the nearest millimetre, halves away from zero, Engine v2's
rule for positions, T4 [#2971](https://github.com/soulsimulation/soulsimulation/issues/2971); progress, a count, rounds down), so Node and a browser build give the same position. It does not check reach or
move the thing's frame into the world's: the caller passes world positions. This is the authoring diagnostic's
pose helper, not the page's rig. The native move loader accepts `hand` and `held_point` as its held-resource effector,
and `aim` as a non-contact target ([Move::from_entry](../../v2/crates/replica/src/moves.rs)). That declaration and a
sheet do not supply the page with actual hand targets: generic press/touch and take/put contact, including crew
hand feeds, still need their stream-to-page integration and final-draw validation.

### How a move is drawn

The page draws a move from its drawing file, `content/draws/<move>.json` ([#6486](https://github.com/soulsimulation/soulsimulation/issues/6486)):
page data beside the catalog, read by no engine, so it changes without a new move hash or a world upgrade. It is one of

- `{"pose": "<id>", "whole_body": bool, "loop": bool, "seated_ok": bool, "pair": bool}`: a pose the page already has,
  by its id (`POSE_IDS` in `mars/viewer/app/engine-view/activity-poses.ts`);
- `{"keys": [{"at_permille": n, "hands": [[x, y, z], [x, y, z]] | null, "lean_mrad": n, "look_mrad": n, "hop_mm": n}], "loop": bool, "whole_body": bool}`:
  a new pose as data. Each key is at a thousandth of the move's own length (its phases, a held last one left out);
  each hand's goal is from its shoulder (forward, outward, up) in whole millimetres, or `null` to leave that arm to the
  base posture, in every key or in none (so a hand with goals starts and ends at its first and last key, seated or
  not); values are eased from key to key. Its activity id is `keys:<move>`, so it never hides a pose. A drawing with a
  goal for the right hand alone is drawn on the hand the world records. Keys are refused for a move that touches a
  point the world publishes (its `contact`, a `held_point`, or a form that makes it `at` a point of a thing): that
  move is drawn by a pose that goes there;
- `{"hold": true}`: drawn as a hand hold with the member it reaches (`hold_hand`). Beside a `pose` and its flags the body does
  the pose and the one hand stays with that member's (`dance_hand_in_hand`);
- `{"clip": "<name>", "mode": "loop" | "once", "fit_us": n, "body": "stand" | "seat"}`
  ([#8128](https://github.com/soulsimulation/soulsimulation/issues/8128)): a library clip the rig carries, a whole-body
  animation as data. `clip` must be one the humanoid kit's manifest lists for every frame
  (`mars/viewer/public/modular/humanoid/kit.json`, each frame's `clipNames`); `loop` repeats it, `once` plays it from the
  move's start and holds its last frame (`fit_us`, only with `once`: stretched to end that long after the start);
  `body` says where it is drawn, standing or on a seat, and the body's own posture is drawn anywhere else. Its activity
  id is `clip:<move>`; it takes no pose flags (it is whole-body, loops by its mode and may overlay a seat when its body
  is a seat's). Where the world publishes a hand point the clip is not played: the hand goes there.

`whole_body` lays out the whole body (it never overlays a seat; `seated_ok` defaults to its opposite); `loop` repeats
keys for as long as the record runs, and for any drawing draws one record on until the next cycle's begins (a dance on
the beat), where a one-shot pose is not repeated by it; `pair` marks a move that touches another body. Where the world's record
names a target and a contact, the hand goes there: a drawing never overrides a published contact. A move with no
drawing file draws nothing.

**The cost of a new move** is two files and a page build, no page code: `content/moves/<name>.json` (and its line in
worldd's list, `v2/crates/worldd/src/moves.rs`, which a test holds to the folder), and `content/draws/<name>.json`
naming a pose the page has, keys for a new one, or a clip the rig carries. `node tools/entry/draws.mjs` (run by the web build) validates the
drawings and writes the page's table, `apps/web/src/v2-engine/draws.generated.ts`; `--check` says whether it is current.

### A movement of a kind's own (`moves`)

A creator who misses a movement writes it into the kind that uses it ([#10933](https://github.com/soulsimulation/soulsimulation/issues/10933)):
no new move file, no page build. `moves` is a table of 1 to 16, by name. Each is a move as above without `format` and
`move`, and beside it `draw`, how it looks:

```json
"moves": {
  "salute": {
    "claims": ["manipulator"], "blocks": ["manipulator"], "cancels_on": ["claim_taken"],
    "effector": "hand", "reach_mm": 700,
    "phases": { "start_up_us": 500000, "recovery_us": 900000 },
    "draw": { "keys": [
      { "at_permille": 0, "hands": [null, [60, 20, -600]] },
      { "at_permille": 300, "hands": [null, "brow"], "curl_permille": [0, 0] },
      { "at_permille": 700, "hands": [null, "brow"], "curl_permille": [0, 0] },
      { "at_permille": 1000, "hands": [null, [60, 20, -600]] } ] }
  }
},
"forms": { "greet": { "who": "anyone", "starts": "act", "needs": [], "effects": [],
  "steps": [{ "step": "move", "move": "salute" }] } }
```

- **Named by its kind.** A step (`move`) or a role (`move`, `moves`) of the same record names it plainly. The world stores and
  shows it as `<the kind's full name>/<name>` (`mine:board@1220…/salute`), and another kind may write that name to use
  it. The full name holds the hash of the record, so a changed movement is another one and the past keeps its own. A name
  is a small letter, then small letters, digits and `_`, at most 40, never a common move's nor `sit`, `lie` or `rise`.
  The kind's own name is at most 80 letters, as every record of the movement holds it.
- **One body, where it stands.** No `contact`, `round`, `ground` or `hold_us`, and no step makes it `at` a point of a
  thing unless its keys say `"point"` (below). `effector` is `hand` (at most 700 mm) or `aim` (at most 20 m); a role's movement
  that is not aimed is made at the member itself, not at another. `seated` and `uses_held` are as above.
- **On the way.** One that claims no `locomotion` is made while its Soul walks, when its act is sent during the walk, and
  the walk goes on to its own end, as with a common wave ([intents.md](../../v2/docs/intents.md) rule 10). One that claims it ends the walk.
  It takes two acts: to rock a baby on the way home, a Soul walks, then does the baby's own `rock`, a movement with
  `uses_held` and `loop` under a step with `for_s`. The rocking ends by its own time, also when the walk is over before.
- **Drawn by keys or by a clip.** `{"keys", "loop"}`: the keys above, 1 to 64, at least 100 ms apart, and beside their
  values `side_mrad` (a lean to the side, + to the right), `feet_mm` (how far each foot stands from the middle) and
  `curl_permille` (`[left, right]`, how far each hand is closed, 1000 a fist). Or `{"clip", "mode": "loop" | "once",
  "fit_us", "body": "stand"}`, a clip of the list in [content/own-moves.json](../../content/own-moves.json). A pose built
  into the page is not open to it: to use one, name the common move.
- **A hand at the Soul's own body** ([#11059](https://github.com/soulsimulation/soulsimulation/issues/11059)): in a key, in
  place of a hand's three numbers, `"brow"`, `"mouth"`, `"heart"` or `"hip"`, the hand's own side of it. The hand is laid flat there, palm to the body,
  and is open unless `curl_permille` closes it. The page finds the
  place on each body, and it goes along when the body leans or bows its head. Between a word and numbers the hand goes from
  the one to the other. Never another body's: that needs the other's own yes.
- **A hand to a point of the thing** ([#11060](https://github.com/soulsimulation/soulsimulation/issues/11060)): in keys next
  to each other, for one hand, `"point"` in place of its numbers: `"hands": [null, "point"]`. The step names the point, as
  for a common move: `{"step": "move", "move": "ring_wide", "at": "rim"}`; one that names none is refused, and so is a role.
  The first such key is the contact, at the end of `start_up_us`; the hand comes to it from the key before, rests on the
  point until the last such key and goes on to the key after. `effector` is `hand`, without `loop`, and the step has
  no `for_s`: write the step again for each time. The point's `role` is `contact`, or it rides on a moving part: at
  any other place the act is done and no hand is drawn going there. An argument may choose the point when its type is
  `part` or `field`. As for a common move, the Soul first walks up to the thing; the world measures to the point or to
  the thing's nearest side, whichever is nearer, and farther than `reach_mm` is refused `out-of-reach`. So keep the
  point at a height an arm comes to: at the foot of a tall thing the hand only reaches toward it. Only a point of the
  kind's own thing: another kind cannot use such a movement by its full name.
- **What it draws, it claims:** `manipulator` for a hand, `gaze` for `look_mrad`, `locomotion` for the lean, the hop, the
  side lean and the feet, all three for a clip. One hand drawn is made with that hand when it holds nothing, else with
  the other; with both drawn (or a clip) both must be empty, else the act is refused `hands-full`. One with
  `uses_held` is made with what the hand holds, as a common one is. A body without hands (a floating head) is refused
  `resource-missing`, as for a common move of the hands.
- **A hand is kept within the arm's length, not out of the body.** A goal inside the chest, the belly or the head is drawn
  as written: before the chest, give a hand about 150 mm forward or more.
- **The limits** are numbers in one file, `content/own-moves.json`: a hand at most 700 mm from its shoulder, lean -60 to
  550 mrad, head -200 to 450, side 280 either way, hop and feet 320 mm, half a second to a minute in all. The world asks
  them of a new record wherever it is defined, and refuses it `kind.invalid`, naming the value and the limit
  (`v2/crates/replica/src/kinds/own_moves.rs`); a world has at most 512, counted over the newest revision of each kind
  (`kind.too-many`). A kind whose movement another one names is not removed (`kind.in-use`).

`node tools/entry/own-moves.mjs <entry.json>` makes the same check in the same words, and `format.mjs` runs it on every
entry; both and the world are tested against `packages/form-rules/cases/words/own-moves.json`. The page checks the
numbers again before it draws (`mars/viewer/app/engine-view/own-drawings.ts`).

**Only a kind defined in a world brings movements.** A kind of `content/kinds` or `content/activities` does not: the world
reads no `moves` there and would leave the whole kind out. `tools/entry/own-moves.test.mjs` refuses one that has them. Such
a kind uses a common move, and a new common move is a file of `content/moves` ([new-activity.md](new-activity.md)).

## The looks table

`looks.table` is a list of rows that say how a thing looks in each state, with no code: a state `field`, a `part` of
the model and what to do to it (`do`): `rotate` (millidegrees, about an `axis`), `slide` (millimetres along an `axis`),
`scale` (permille, one axis or all), `show` (1 or 0), `glow` (permille), `tint` (a colour) or `pick` (no part: which
of several parts a choice shows). Three more kinds draw a thing's own moving picture from a field (SA-D2): `steam` (permille
of a plume leaving the part, so a kettle steams only above the level its range states), `flame` (permille of a flame
burning on the part, 0 is out), `grow` (a plant's stage in permille of a stage, 0 seed to 4000 fruiting; a value with no
amount draws no plants) and `wilt` (permille of how far those plants hang, 0 fresh to 1000 wilted; the planter's falls as its
water runs out, `content/kinds/garden/planter.json`). The part
is a role of the model (the closed list of roles of the shape language, the one the look gate draws with), not the
thing's name. A plant draws on plant roles (`stem`, `leaf`, `bloom`, `fruit`, `root`, and `shoot.1` to `shoot.6`
for shoots that go one by one), raked sand or soil on `furrow.1` to `furrow.4`; a thing's further amounts beside `fill` on `fill.2` to `fill.5`, a part that slides along a guide on `slide`, one a hand turns or swings to clamp or lock on `handle`; never on a creature's limbs (`arm`,
`wing`, `ear`, `leg`), which creature gaits move. The amount comes from `at` (field value to amount, for a bool or enum) or from
`range` and `to` (a whole-number field, linear between its ends, clamped; a fractional field is carried in permille). A
`rotate` whose `to` is whole turns apart, with no `over_us`, goes on turning beyond its range.
A row whose `field` is `@time_of_day` follows the world's own clock in place of a state field: whole seconds since
midnight, 0 to 86399, the hour the sun stands by, so every clock agrees, for every viewer and after a reload. It is for
`rotate` and `slide`, with `range` and `to`. A clock's hands are two such rows and no state: the hour hand over
`[0, 43200]`, the minute hand over `[0, 3600]`, each `to` `[0, -360000]` about the axis that comes out of the face, with
the hands built pointing at twelve. A `timed` field counts from when the thing was made instead: a stopwatch, a mill.
`over_us` makes a part take that long to get there. Part names and look ids use letters, digits and `_ - . : / @`
only, so Engine v2's encoding accepts them. `looks(input)` in `packages/form-rules/src/looks.ts` is the one plain
function that turns a table, a state and the time since it changed into each part's placement, in whole numbers; its
cases are `packages/form-rules/cases/looks/`. Collision shapes never follow looks: what stands in the way in
one state and not in another is said in `geometry.while` (above). How far a row moves or stretches a
part has no limit in the format: the page draws it, and the page's own grids are cut at the world's extent.

A `throw` row says that a part goes from hand to hand (#12206): a frisbee, a ball. The state says it all: `field` is a `timed`
field, the time since the throw; `thrown_by` and `held_by` name two enum fields whose values are places, the one it was thrown
from and the one it goes to and stays at. `range` is `[leaves, arrives]`: at which values of the field it leaves the hand and is in
the other's. `lies_mm` gives, for every such place, where it lies while nobody stands there, `[x, y, z]`, within 1.2 m of where a
player stands; `arc_mm` how high it rises over the straight way (0 when left out). The act that throws sets all three fields: the
two places, and the time `to` 0 with a `rate` (a `unit` of `us` with 1000000 is real time); it needs the time to have come to the
end of `range`, or it could be thrown on before it arrives. An act that only takes it up
from where it lies sets `held_by` alone, once that time has come. The page draws it in the hand of whoever stands at the
place, in the air between, or on the ground, and moves the arms of those two; it is the same for whoever looks at that
moment later. The part is built about `[0, 0, 0]`, its shapes' `pivot` too: the page puts it where it is.
`content/kinds/play/frisbee.json` is one.

A `sound` row says what is heard (SA-D7). `sound` is one of the page's own synthesised set (`sound-plan.ts`: water, bell, hum,
chime, kettle and the rest) or `tune`; there are no audio files. `mode` is `loop` (default) or `once`. `reach_mm`, how far it
carries, is required on every sound row. It is driven by a `field` (`at` or `range` + `to` give the loudness in permille, 0 is
silent, so the sound stops when the field says so) or by a named `event` (with `level`, permille; played once when it comes). The page hears an
event by the change its effect makes, so only a `set` effect's event sounds, `by` or to a number, true or false: not one to
a word or an argument, nor a timer's, a transfer's or a draw's, nor one of two that make the same change and sound
unlike (#10095).
A `tune` row names a tune by id (`tune`) or a mood tag (`mood`, which picks one from `content/tunes/tunes.json` by hashing the
thing's id). The mood `dance` is the page's dance track instead (#8133): a kick on every beat of the world's, a clap on
the second and fourth, the bass and a melody, heard while the row's field is true, as the dance floor and the dance hall
say (`{"do": "sound", "sound": "tune", "mood": "dance", "field": "playing", ...}`); the page finds a floor by this row,
never by its kind's tags or name. A thing that carries sound to another place names the `link`. The function answers with what is heard
(`sounds` on the part, or on `@self` when the row has no part): which sound, loud how, reaching how far, and the microseconds
since the state began. A tune is notes, `[midi, start step, steps long]` over steps of `step_us`, repeating; which notes sound in
a window of world time is `tuneNotes`, a pure function of time, so every viewer, live or in replay, is at the same point of it.

```json
"table": [
  { "part": "fill", "field": "fullness", "do": "scale", "axis": "y", "range": [0, 1000], "to": [1, 1000] },
  { "part": "drawer", "field": "open", "do": "slide", "axis": "z", "at": { "true": 280, "false": 0 } },
  { "part": "needle", "field": "@time_of_day", "do": "rotate", "axis": "z", "range": [0, 3600], "to": [0, -360000] }
]
```

## What a thing gives off

`looks.gives_off` is a list of at most 8 rows, for a thing drawn from shapes and for one with a model of its own alike. A
row says what comes off, from which spot, and, if it isn't always the same, by which field:

```json
"gives_off": [
  { "like": "steam", "from": [180, 240, 0], "out_mm_s": [300, 100, 0], "field": "heat", "range": [80000, 100000], "to": [0, 1000] },
  { "like": "smoke", "from": [0, 4200, 0], "color": "#8a7f78" },
  { "like": "sparks", "from": [0, 950, 0], "field": "struck", "at": { "true": 1000, "false": 0 } },
  { "like": "drops", "from": [0, 2550, 1000], "over": [2900, 0] }
]
```

`like` is `steam`, `smoke`, `sparks` or `drops`: how one of them looks and moves, and what every value left out is. `from` is
the spot, `[x, y, z]` in millimetres in the record's own frame (as `looks.shape`), at most 3 m outside the thing's own size with
the patch it comes off. All else may be left out: `over` `[x, z]`, a patch around the
spot it comes off (a bath's water, an eave's edge); `part`, the role of a part the spot moves with; `amount` in permille, or a
`field` with `at`, or with `range` and `to`, as in the looks table; `color` (by day; it darkens with the evening) and `glow`
in permille, a light of its own; `size_mm`, how large one is as it leaves; `spread_mm`, how far they wander apart; `rise_mm_s`,
up, or below 0 down (drops and sparks fall by their own weight, and with a speed given keep to it: petals, bubbles);
`out_mm_s` `[x, y, z]`, thrown this way at first; `lasts_ms`, how long one is seen. By its speed and time one goes 60 m at most.

Only the page draws it: nobody gets wet, warm or burnt by it, and nothing catches fire. A drop stops on the first thing
under its spot, a roof, a tree or a table (the page looks there for the first 64 such rows; the others' drops fall to the foot of
their thing). The ground stays dry under it. Smoke and steam go with
the world's wind. Each puff's place is worked out from the world's time, so a still, a look back and every viewer show the
same, also of a thing that is gone now or stood otherwise then. A thing in a hand gives nothing off while it is held. A phone draws
half as many of each, a page that shows hundreds of such things fewer of every one, and where thick smoke would cover the picture
many times over, the rows that cover most show fewer, denser puffs. A row that can't
be read is left out and the rest is drawn; the check of a record (`tools/entry/format.mjs`) names the row and the reason
before it is sent. The plain rules:
`packages/form-rules/src/gives-off.ts`; the drawing: `apps/web/src/fx/given-off.ts`.

## The hash, provisional

A kind's reference is `namespace:name@hash`. The hash these tools print is SHA-256 over a
canonical JSON form of the meaning sections (keys sorted, sections by number, no spacing) behind the purpose label
`souls/kind/provisional/1`, written `prov-1220<digest>` (multihash code and length, then the digest). A kind it
refers to (one it creates, or a selector's `kind`) is covered by that kind's own hash; kinds that refer to each
other in a circle are refused by name. Looks, words, card and how-tos have their own beside hash, so a better
picture or a fixed typo never renames a placed thing. Reordering keys changes neither hash.

**The provisional hash is not the one a world names a kind by**: that is `souls/kind/1`, over the kind in Engine v2's
encoding ([ids](../../v2/docs/ids.md)). Nothing may store the provisional one as permanent, which
is why entries name each other by `namespace:name` and the tool resolves the hash.

## The check gate

```sh
node tools/entry/check.mjs kitchen        # one family (a folder of content/kinds); no argument checks them all
pnpm entry check kitchen                  # the same
node --test tools/entry/check.test.mjs    # one fixture per rule
```

One JSON line per file, then a summary; exit 1 if any entry has a finding. A finding is `{rule, form, field, path,
reason, fix}`: the rule broken, where, and the smallest change that passes. The format's own refusals are reported
under the rule they break; the rest are checked on top (`tools/entry/check.mjs`, `RULES`).

| Rule | Broken by | Format already refuses |
|---|---|---|
| `exact` | a float or a count in ticks | yes |
| `targets` | an argument whose selector picks the wrong list, or that nothing uses; an act's count no how-to step gives a value, no `of` lists and no `default` states, or its thing or slot with no `select` and no `of` (#8533: an agent has nothing published to send; a body's own moves and a duration are the agent's) | partly (closed selector lists) |
| `makes` | a `create` that pays for nothing in its own form (a stock's take is paid by its count, lowered by the engine) | where it appears (`into`) |
| `engine-names` | a name using a word of today's engine | closed lists of steps, needs, changes |
| `no-waiting` | a timer form that arms itself, a time of day in a name | `wait` is stated microseconds |
| `bounded` | a link without `most`; state, links, forms or parts over the budget (`BUDGET`: 32 forms, 48 for a body's family, which cannot be split) | slots and lists carry `most` |
| `way-out` | a form no sequence of forms can reach (a chain of needs with no start), or a form for its holder on a thing that offers no way to hold it (no take; for a vehicle, no drive seat a body can take) | no |
| `moves` | a thing says neither how it moves nor how long it lasts loose | no |
| `crew` | a thing whose `motion.how` is `two_souls` says no `state.carry_crew`, has fewer `grip` points than that crew, or has its outermost grips not apart along one of its sides (the side they are farthest apart on is the one it is carried along, #8885), or more than 0.36 m in from its ends (#8802). The kinds that stood so when the rule came are listed in `tools/entry/cases/no-crew-grips.json`; a kind that gets its grips leaves the list | no |
| `card` | no card, or a card whose purpose text is over 80 characters | no (a card that is given must name a text entry) |
| `no-labels` | a mood word in the card | no |
| `refs` | a kind that is not loaded, or kinds in a circle | no |
| `hatch` | a hatch that reads fewer than two things, or only bool fields with a verdict; a kind with more than four (above) | no |
| `shape` | anything else the format refuses | yes |
| `slot-order` | a new slot written before one worlds already have, or a listed slot removed, renamed or moved (#9497). A new slot goes at the end (below, "The order of slots") | no |
| `drawn` | a part of `looks.shape` whose `role` is not in the shape language's closed list of roles (`KIT_ROLES`), which the library's kinds keep to; and a shape a page would not draw as it is written, in `looks.shape` or `geometry.parts` (`tools/entry/shapes.mjs`): the whole kind would stand there as a plain box, or the shape without that field | no |
| `reach` | a place of a slot a form puts a thing at or takes one from that no stand point, slot `stand` or seat of the kind brings within 950 mm of the shoulder (700 to 1450 mm above the feet, the standard 1.75 m build), or that is above the standing reach; or put or take forms in a kind that names no stand point or seat. It is the world's own rule (`v2/crates/sim/src/slots/hand_places.rs`, `place-out-of-reach` at run time), mirrored in `tools/entry/reach.mjs` | no |

An entry that passes may also have `warnings`, of the same shape: true of a correct entry, worth a look, never a refusal
(`WARNINGS`). **`part-any-place`** names an act whose argument of type `part` lists no choices (`of`), on a
thing with more than one sort of place: an agent is offered them all, seats, points and areas alike. **`place-names-larger`** names a slot whose `kinds` include one larger than its `fits_mm`.
**`place-holds-one`** names a place for several bodies (`most`) on a thing taller than a body reaches (2060 mm) with no
`fits_mm`: a gondola of a big wheel is not the wheel's whole box, so without a room of its own it lets one in. The room is
centred on the place's point, where the first one sits, and the next one sits 560 mm beside it: two side by side need
1680 mm across and 560 deep (`[1680, 1200, 560]`).
**`slot-renumbered`** names a kind whose slots a release did renumber (the band, below).
**`stands-still`** names an act that leaves a Soul standing for ten seconds or more with no move of its own: everybody
sees it do nothing. Give the time to a move that lasts (`craft` with `for_s`, at a contact point), and end with a short
`wait`, so that the effects still come at the end. Where standing still is what the act is, let the Soul look at
something first (a `move` `look` before the `wait`); one that sits or lies is not named. Nor is one that reads: it looks
at the point where the thing keeps its `stock`, a hand goes there, the `wait`, a hand goes there again. The page draws a
book taken out, read and put back (of a stock of books; of another it draws the hands alone). The library's own acts that
still stand are listed in `tools/entry/cases/stands-still.json`; an act that gets its moves leaves the list.
**`seat-holds-thing`** (#9210): an act that gives the body a place on the thing and also changes the thing (an amount
moved, a thing made or taken away, a timer, a link passed on) holds the whole thing from the walk to it until it ends,
so of four Souls who set off for one card table together three were refused. An act that only takes the place holds that
place alone. So does one that also takes from a count (`set` with `by` below 0) and makes a thing into the actor's own
hand, with a `keep_pending` timer that fills the count again (#10388: the meal's cook and its ladle, a ticket with a
place in a queue), when its own `state` need says `at_least` what it takes: its needs are asked again in the tick it
takes, so of two at the last one, one gets it and the other is told. Without that need, or in a form that begins with a
rise, it holds the whole thing. An act that takes no place and only joins (links its actor) may take from a count in the
same way (#12207: a guest at a toast and its glass), so several who are asked at once walk up together. Its leave has no
steps, takes the role down and gives back or removes what it was lent (`transfer` and `remove` of `{"held": ...}`): that
holds nothing and waits for nobody, also while others walk up. Give the count a `max` above its `default`, so that there
is room for what comes back after the timer has filled it. By decision, a
counted stock taken from so no longer keeps the whole thing for who is on the way to it. The way out for the rest: let
the act only seat the Soul, and make the change in an act of its own, offered to whoever sits there (the card table's
`sit_in`, then `draw_a_hand`).

While a body is still on its way to a place it only takes, an act by another at the same thing goes ahead unless it
could make that walk end wrong (#9214): it moves, takes or removes the thing, takes or fills that place or one the
walker's act needs empty, or writes a field or a link that the walker's act needs or writes. So a leader calls a tune
while the listeners walk to their seats. What an act needs of the thing's fields and links is decided when it is asked,
again as its walk ends, and once more as its effects land if another has changed it since (a walker who sat down, a
member who left); if it no longer holds, the act ends with the need's own reason and nothing of it done. So a bed is not
made over a Soul who lay down in it meanwhile. A `slot_free` need of a place the act does not take itself is asked again
the same way: a chair is not pushed in under a Soul who sat down on it meanwhile. A leave is never refused so. Two
shapes are not asked again as their effects land: a form with `stages`, and one whose first step is `rise`, which counts
as a leave also when it goes on to change the thing.

A state field that no form of the kind sets to some declared value is taken as set from outside, so a need on it is not
a dead end (the kettle's water is filled by something else). A field or value argument stands for each of its choices,
so a `set` through one reaches each field it lists, with each value it lists.

### The order of slots

A slot's number is its place in the entry (1, 2, ...), and the world records a body or a thing in it under that number.
So **write a new slot at the end**. Written before an existing one, it gives the old ones new numbers, and a world where
somebody or something uses one of those keeps its old entry (`entries.slot-renumbered`, #9497).

`tools/entry/cases/slot-order.json` lists each kind's slots in order: those of release 0.197, and each added since. The
check gate holds an entry to it (`slot-order`). A slot added at the end passes. Then run `node tools/entry/slot-order.mjs`,
which adds it to the list (a new kind's slots too), and commit the list with the entry; a test fails until it is there.
An entry written from a short file gets this order from `tools/entry/activity.mjs`: the listed slots first, then the new
ones, whatever role they are for.

A slot that no release has shipped (the entry's file at the newest `v*` tag does not name it) may still be moved, renamed
or removed: correct the kind's line in the list by hand. No test can check that edit, so say it in the pull request.

A shipped slot that is removed or renamed is held in the same way (`entries.slot-removed`): a world where somebody sits
in it, a thing lies in it, a crew is on its way to it, or a thing stands with a list of its own places that names it,
keeps its old entry and gets none of its later changes. Somebody who sits there holds it until the first release after
they are up; a thing's own list holds it for good. In a world made from a template it is the same: a change that gives
the kind another hash reaches it too. `worldd entries plan` says who holds what. So leave the slot in, or give the
changed thing a kind of its own. If the removal is meant all the same, correct the line by hand and say in the pull
request which worlds stay behind.

The band is the one kind a release has renumbered with every slot kept. 0.197 put two places before `at_the_stand`,
which went from number 1 to 3, so worlds that had the band before kept their old one. `renumbered` in the list says so,
and the gate warns of it (`slot-renumbered`). Its order stays as it is: worlds made since have the new one. Removals are
older: 0.155 to 0.168 removed or renamed slots of 16 kinds (the dance floor, the sailboat, eleven group activities,
...), before this rule; the list begins after them.

## Moving parts

A thing may have parts that turn as a field changes: a door's leaf, a gate's, a lid, a hatch (#8300). Each is named in
`geometry.parts`: `{"field": <a state field>, "axis": "y", "pivot_mm": [x, y, z], "edge_mm": [x, y, z], "turn_mdeg":
{<value's words>: <millidegrees>, ...}}`. It turns about the vertical through `pivot_mm` by the millidegrees its
field's value names (`"true"` or `"false"` for a bool, the number for a whole number, the name for an enum; a value it
does not name: no turn), the sign as three.js turns `rotation.y` (−90000 carries +x onto +z). `edge_mm` is its far edge
at rest, from the pivot's side: how far the part sweeps. The looks table must turn the part the same way (a `rotate`
row on the part's name about y, of the same field, with the same turns, its shapes turning about the same pivot); the
entry gate refuses it otherwise.

A point with `part` rides on it: the world measures to it where the part has carried it (a door's handle on its open
leaf), and so do both rule engines (`replica::kinds::parts::posed`). A move at such a point publishes where the hand
touches, at contact and at the move's end (its record's field 12, `replica::moves::Touch`), and the page puts the hand
there.

Opening never moves a part through a body. A move a form makes at its own thing, whose form changes the part's field,
starts only when no body stands where the part would sweep, its body's radius about it. The actor in the swing walks
clear of it first (its approach is aimed out of the sweep); a body that cannot, or another Soul standing there, has the
move refused `in-the-swing`, naming who stands in the way and a step that works (where to stand, or to wait until the
other stands clear). The world never pushes or moves a body for it.

The same holds whatever turns the part. It is checked again as the effects land, a long form's stage effects
included, and for a timer's world form, which has no body of its own. A creator's edit that sets the field while a
Soul stands in the swing is refused `edit.in-the-swing`, naming the Soul (BUILDSAFE: refused, not repaired). The page
draws the turn over its looks row's `over_us` after the field changes. Until then a walk sent to end in the swing is
refused `in-the-swing`, with the time to walk there again, when the body would be there before the turn is over; from
farther off it sets out. The places offered to stand clear are places the body can stand on and walk to, so by a door in
a wall they are on the body's own side of it.

**In passing** ([#11383](https://github.com/soulsimulation/soulsimulation/issues/11383), `v2/crates/worldd/src/passing.rs`).
A door that stands in a doorway, and a gate that is one (`geometry.doorway`), opens for whoever walks through. The world
sets the field that opens it so early that the leaf is drawn open before the body comes where it sweeps, and sets it back
0.7 s after nobody is in it, in its sweep or on the way to it. Whoever sets out right beside it stands until it is drawn
open. One that a form or an edit opened stays open. An act on one that stands open in passing is answered as on a shut one when it
needs it shut (told to open it, a Soul may walk through it on the way): opened so, it stays open. One that needs it open
finds it open until that act is done. The entry has the last word: where the forms that set the field are
not for `anyone`, or one of their `needs` but the actor's reach does not hold just then (a `holder` as it would shut),
the world leaves it as it is, and the walk goes through all the same, but for a lock (next). It opens through no other body
that stands or sits in its
swing: after a second whoever walks goes through it shut, and so does everybody behind, until that one has gone.

**A lock, and a shut gate that not everybody opens**
([#11442](https://github.com/soulsimulation/soulsimulation/issues/11442),
[#11541](https://github.com/soulsimulation/soulsimulation/issues/11541), `v2/crates/worldd/src/locks.rs`). The forms
that open such a door or gate say who walks through it while it is shut, in the library's records and a creator's own:
whoever could do one of them now. For those it opens and shuts in passing; it stops everybody else. No kind and no
field is named:

| The forms that open it | Who walks through it shut |
|---|---|
| `"who": "anyone"`, and their needs hold | everybody |
| none | everybody: its record says nothing of it. One that another thing opens (a lever) says so with a form of the `world` that opens it |
| `"who": {"link": "owner"}` | its owner |
| `"who": "world"` (a timer, something that happens) | nobody |
| wait for a `state` that does not hold, a yes or no or a name (`"locked", "is": false`) | whoever may set that field so: the `who` of the forms that do, and a need `{"need": "linked", "link": "keeper", "end": "actor"}` |
| wait for a number (`"rung", "at_least": 3`), a key in the hand, a thing at the other end of a link | nobody, until the act is done |
| change another field of it too (the last of three bells), or open it in one of their `stages` (a portcullis wound up) | nobody, until the act is done |

The `owner` is whoever god mode's `own` gave the thing to, or the nearest thing round it that is given to somebody
([#11537](https://github.com/soulsimulation/soulsimulation/issues/11537), `who_may::owner_by_mark`): whoever has the
house has the doors that stand in it (one on the ground outside is given by itself), and given to another they are that
one's at once. That holds wherever an entry's `who`, or a need of its links, names the `owner`; where nothing is given
to anybody its links count. A thing with a form that makes its `owner` link (a locker that is claimed) is theirs who did
it, in anybody's house.

A lock stays locked behind whoever it lets through, and one that `anyone` may undo stops nobody. On the way out it
stops nobody: with every locked door shut, outside is the part of the map that reaches the rim of the ground on the
most sides, and among equals the one with the most open ground. Everybody may go through a lock toward it, so nobody is
shut in, behind two locks or in a yard with a locked gate either. Whoever it stops goes round by another way, or their
walk is refused `walk.door-locked`, which names the door and says the words the need `says`: write there what to do. A
door locked while somebody is on the way to it is met there: they are planned again from it at once, round by another
door, or told. One who is in the doorway goes on. An open door stops nobody.
