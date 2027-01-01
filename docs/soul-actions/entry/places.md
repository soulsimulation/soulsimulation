# Places: points, slots, and where things are put

One page of the [entry format](../entry-format.md); its index names the others and the rules that hold everywhere.
Where somebody stands, holds, sits or lies at a thing, and where another thing goes on or in it.

## Points (`points`)

Section 5. Named places in the thing's own frame: `role` (`stand`, `grip`, `hand_over`, `contact`, `outlet`, `joint`), `at_mm`, `yaw_mdeg`; a `grip` may name `hand_offsets_mm`; a `joint` point's `connector`, `mates` and `brace`: [plans](plans.md); `part` (#8300): the moving part (`geometry.parts`) the point rides on, so it is where that part has carried it ([moving parts](parts.md)). A `contact` point lower than a place to sit and before it, within a leg's reach, is where the page rests that sitter's feet: a car's floor, a footrest (#4932). A `contact` point may say what a hand of whoever plays the thing does there: `plays` ([where the hands go](moves.md#where-the-hands-go-on-a-thing-one-plays-plays)).

## Slots (`slots`)

Section 6. The children it admits:

- `admits` (`body`, `thing`).
- `kinds` (the kinds a thing slot takes; none listed takes any).
- `posture` (`sit`, `lie`).
- `most` (how many it holds).
- `at_mm` (its point, `[x, y, z]` in the thing's frame).
- `yaw_mdeg` (the way a body in it faces, the thing's +z turned by it; a thing placed live gets its slot rows from these).
- `turn_mdeg` (a part's turn about the vertical in it: a put, a raise into it and a creator's place into it seat the part at the slot's point turned so, the set-in track turning to it; a kind the same either way, `symmetry` `front_back`, at it or a half turn from it, the nearer; none: a put and a raise seat it unturned, a creator's place as the creator turned it).
- `joins` (the joins a plan's place makes: [plans](plans.md)).
- `approach_mdeg` (the lay of a part before a raise into it: [plans](plans.md)).
- `stand` (a stand point).
- `board_mm` (a body's slot: when no body can stand at or near its stand point, as by a boat afloat, how far from the slot the clear ground it is got onto from may be, at most 4000; the step onto the slot crosses no other solid).
- `holds_mm` (a body's slot reached by climbing, #7373: its line of holds, foot to top, each `[x, y, z]` mm in the thing's frame, rising from the floor to the slot's point at most 600 mm a step, inside the bounds. The world climbs a body from the stand point through each hold into the slot and back down, never straight across, and each climb's move record publishes the line and which hold each hand and foot is on: a stepladder's steps, a bunk's ladder, a climbing frame's rungs; the slot's height is then not limited by standing reach, its lowest hold's is).
- `length_mm` (a lying place with ends, #11741: how far it goes on from its point along the ground, `[to the end at the feet, to the end at the head]`, 300 to 3000 mm each; whoever is longer lies in it with their knees up).
- `slope_mdeg` (such a place's: how steeply it rises from its point to the end at the head, at most 60000; the back and the head rest on it).
- `edge_mm` (a lying place one gets into over an edge higher than itself, a tub's rim: how high it is in the thing's frame, at most 1100 mm; the body sits down on it, swings its legs over and comes down inside. The page draws by these three; the world reads none of them, and none is in a pin).
- `grips_mm` (such a slot's line's grips, #7525: points only the hands hold, `[x, y, z]` mm as a hold, inside the bounds and at least 150 mm from the line the feet take, the stand point, each hold and the slot's point; a ladder's rails above its top rung, a bunk's guard rail. A climbing hand takes the highest free hold or grip in its reach over the feet, so the hands hold on at the top; nearer the feet's line it is refused `kind.grip-in-path`, and with no point the feet take 600 to 1400 mm below it and within 500 mm across, `kind.grip-out-of-reach`).
- `fits_mm` (`[width, height, depth]`, the space for what it holds, centred on its point).
- `places_mm` (a thing's slot whose `most` is above one, #7748: a place for each thing it admits, `most` of them, each `[x, y, z]` mm in the thing's frame, no two the same; what a creator places into it stands at the first free one, so things held together are drawn apart. A thing slot of several with a point and no places is refused `kind.slot-one-point`; a kind has at most 64 places in one slot for things and 256 in all of them, one with no `places_mm` counted as one, else `kind.too-many`).
- `hang` (a thing's slot: `true` when what it holds hangs from its place, a cloth on a line: by its shorter side, the longer of the width and depth in `fits_mm` hanging down, its top edge at the place).
- `apart_mm` (a body's slot whose `most` is above one: how far apart its places are on their grid round its point, never nearer than a body's clearance diameter, 560 mm; a body handed into such a slot standing takes the free place nearest it, and a form's walk to it goes to the walker's own place, #5883).
- `by_name` (a body's slot: `true` when the world gives it to nobody unasked, #10926: a `sit`, or an act that leaves its place out, takes another, and is told how this one is taken when it alone is free; an argument that picks a free place leaves it out of its `of`).
- `arrange` (a body's slot whose `most` is above one: how its places stand, `{"shape", "apart_mm", "row_mm", "facing"}`: [below](#a-slots-arrangement-arrange)).

For a row of places: `row`, `place`, `end`: [below](#which-things-a-slot-takes-and-rows-of-places). A creator's new record with another word in a place is refused `kind.invalid` by the place's name (#12143): `part` among them, as a place stays where it is when a part of its thing moves, and only a point goes along; a record a world holds already is read past such a word.

## Points, slots and the thing's own frame

([#2855](https://github.com/soulsimulation/soulsimulation/issues/2855).) Every place is whole millimetres in the thing's own frame: the origin at the centre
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
standing part (the plan's `its` or `own`: [plans](plans.md)), at that point's own height, when the part joined there is also joined
to another standing part of the assembly, whichever one; joins are counted over all the parts joined there, so a frame
two bays share is braced by either bay, or by a low beam from one and a high beam from the other. A standing kind that
names no brace stands only while held; a joint between places the plan does not list together braces nothing. A part
with a body on it, in a standing place it gives or on a floor it holds, is not taken out either (`part.stood-on`).

A point or slot more than 100 mm outside the bounds is refused (a handle may stand proud of the box); a `stand` point
may lie up to 2000 mm outside, within a body's reach of the thing. A kind with any point (other than a stand) or slot
declares its bounds.

## Which things a slot takes, and rows of places

A thing slot may list `kinds` it admits (`"kinds": ["eden:cup"]`); a slot that lists none admits any thing, and a body's
slot lists none. Today's slot kinds and heights (seat, bed, surface, stand, hang, shelf) are carried as they are. Engine
v2 E3 (#2777) reads surfaces and shapes to find where a body can rest, so an entry need not declare a seat for every
place a body might perch.

A row of places names the slots in it with `row` and `place` (1 at the first end, counting up), and the two ends with
`end`: the lowest place says `"end": "first"` and the highest `"end": "last"`, so that "the stool on the end" and "the
back row" resolve (Engine v2 E2, #2709). A middle place names no end. Cases are data (`tools/entry/cases/slots.json`).

## A slot's arrangement (`arrange`)

(#6479.) A body slot of several places says how its bodies stand. `shape` is one of `grid` (the default, and every slot with no
`arrange`: a triangular grid round its point, ring by ring, every second place in each direction first and then those between, so a few on a wide floor stand twice `apart_mm` from each other), `rows` (rows across the slot's front, its `yaw_mdeg`, as many in each as its space holds; the slot's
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

## The order of slots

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

## Where a `put` puts it (`place`)

([#2883](https://github.com/soulsimulation/soulsimulation/issues/2883).)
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

## Resting on it where its shape cannot say (`areas`)

Section 16 ([#2861](https://github.com/soulsimulation/soulsimulation/issues/2861)). Engine v2 E3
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
