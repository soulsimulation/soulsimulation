# Carrying, raising and handing parts

One page of the [entry format](../entry-format.md); its index names the others and the rules that hold everywhere.
How a thing moves when somebody moves it, by one or by several, and how long it lasts when left.

## How it moves and how long it lasts loose (`motion`, `loose`)

Sections 18 and 19 ([#2882](https://github.com/soulsimulation/soulsimulation/issues/2882)); `loose` is `{"ever": true}` or `{"us": <microseconds>}`.
Every kind of thing states both. `motion.how` is one closed list, shared with Engine v2 E5
([#2778](https://github.com/soulsimulation/soulsimulation/issues/2778)): `one_hand` and `two_hands` are carried (a cup; a chair),
`pushed_by_one` (a sofa) and `wheeled` (a wheelbarrow, a bicycle) are pushed by one Soul, `two_souls` (a bed, a long table)
by two (Engine v2 B9), `fixed` does not move. `moveBy(entry, {act, souls})` answers carry and push: a refusal names how the kind
moves (`moves_by`: "eden:sofa is pushed_by_one: it moves that way, not carried") or how many Souls it takes (`souls`).
A part the same turned a half turn about its upright (a rack frame, its beam seats on both faces) says so with an enum
field `state.symmetry` whose default is `front_back` (else `none`). A put into a slot, and a raise into one, then seat
it turned as the slot or a half turn from it, whichever is nearer to how it is held; a raise into a slot admits either
turn within 15 degrees.

## Raised and lowered

(#5067, `sim::activity::carry::raise`.) A part whose entry names a point `foot` at its origin (role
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

## Carried together

A load is what its entry states: it is carried along the side its grips are on,
the one on which its outermost `grip` points are farthest apart (its longest side breaks a tie; #8885), so grips at the two
ends of a level side carry a tall thing standing, its upright kept and its foot at least 50 mm off the floor, and grips up
its height lay it lengthways. The world never tilts or lays a load down to pass a door: a load too tall for a way is
refused before the lift with both heights. Its
width is the larger of its other two sides, its two outermost `grip` points along that side are where its two carriers
hold it (each stands beyond its grip, off that end of the load: [who holds which grip](#who-holds-which-grip)), and `state.carry_crew`'s default is how many must carry it (else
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

## Who holds which grip

The carry's own rule ([#5067](https://github.com/soulsimulation/soulsimulation/issues/5067)): the two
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

## While it is carried

With or without a destination named, every step is checked: a step that would take the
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

## Where a load's crew stands (`crew`)

Section 26. Where a load's crew stands (#9006), for a Soul's client to stand its carriers and holders where the world's own rows do: `carry_mm`, its two carriers' places (the back's, then the front's), and `hold_mm`, its two holders' to hold it standing (the left's, then the right's), each `[x, y, z]` whole mm in its own frame; `put_off_mm`, how far outside the line of a place it goes into its crew stops to put it in or take it out, across that line along the place's own axis. Carriers taken from a place it is seated in stand as far along it, `put_off_mm` off its line, outside what it is seated in; a holder stands its `|z|` off the part's plane on the side away from what the part is seated in (the side the part's middle lies from that thing's origin; within 1 mm of level with it, +z), and with a part seated in nothing on the side its own `z` says; a Soul's client does the same (`carry.mjs`, `holdSpot`, #9114), for a standard body. It sits beside the kind, so a kind that says it keeps its name; every number is whole mm within 1000000 of zero (`replica::kinds::crew`, the same rules and words as `format.mjs`). `carry_mm` is read along the part's own long axis from its middle (`p[axis] - middle`, the middle half its height when that axis is y, else 0), so each place is written on that axis. The world's own build (a crew joined once, `worldd`'s `steps::stations`) reads it too (#9070): its carriers stand as far along the part as a client's do. Across the line the two differ by design: the world stands them `put_off_mm` off the line on opposite sides (the front on its left; else across as `carry_mm` says), a client on the line while the part is not seated. A standing part's holders stand at `hold_mm`, a larger body as much farther out as it reaches more, refused `part.grip-out-of-reach` beyond a grip's reach, and the world's holding stance keeps a seated part's holders at the same places (#9091); a part with no section is carried from its own places on its line, and a frame held 0.35 m beyond its edge. It replaces the retired state fields `member_stand_mm` and `member_across_mm`. The rack beam, deck beam, timber rail, rack frame, 12 ft upright, plywood sheet, two-by-four and stair flight say it; the engine's served rows (`worldd/tests/edit_served`) and the rack-bay playtest read their places from it.
