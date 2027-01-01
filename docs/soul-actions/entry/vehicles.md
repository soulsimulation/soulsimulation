# Vehicles, rides and things that move by themselves

One page of the [entry format](../entry-format.md); its index names the others and the rules that hold everywhere.
What somebody steers, what runs between stops, and what wanders.

## Vehicles and rides (`vehicle`, `ride`)

Sections 13 and 14 ([#2884](https://github.com/soulsimulation/soulsimulation/issues/2884)). A kind says what a vehicle
is, never how the engine moves it. `vehicle`: `drive` (a slot admitting one body, posture `sit`: the drive seat; every
other body slot is a passenger seat), `steer` (a form of this kind, `who` is `holder`, with a `move` step: whoever holds
the drive seat steers), `speed_mm_s` (whole millimetres per second above zero, 30000 at most), `ground` (`level`: ground without doors,
stairs or ladders; `deep_water`: water deep enough to swim in), and on level ground, optional, `turn_mm` (the radius of its
tightest bend, whole millimetres, 1000000 at most; its own length when it says none). Its size is `geometry.bounds_mm`, which is required.
A creator's own kind may hold the section too, for `level` ground and `deep_water`, and is driven by the same rules
([#11169](https://github.com/soulsimulation/soulsimulation/issues/11169)); it is checked when it is defined, and each fault is
refused `kind.invalid` by its path, with what to write there. Not together with a `building` section, whose thing stands where
it is placed. Without the section a thing is sat in and stays where it is put, a chair on wheels too: its steer is refused
`not-a-carrier`, saying so.
**Rowed or sailed over deep water** (`v2/crates/worldd/src/carrier.rs`, `hulls.rs`). Its mooring is where it was put down on
water at least 120 mm deep. Whoever sits in the drive seat steers it to a point (`carrier:steer`): one straight leg, all of its
width and length clear of the shore, of a pier, of what stands in the water or begins less than 1 m over it, and of other
boats where they lie; it ends short of what is in its way. How much room there is under a bridge is not looked at, nor a boat
that is under way: that one counts where it is moored. With less than 2 m to go the steer is refused `no-water-route`, naming
what is in its way. A boat is at most 80 m long and 80 m wide: a larger kind of a creator's own is refused when it is
defined, at `geometry.bounds_mm`, and a larger boat's steer `no-water-route`, each saying so. One steer looks at a counted
amount of water (`LOOKS`), so a very large boat goes less far in one: the largest some 5 m, then
steer it again. It holds there for two minutes, or is sent back at once (`carrier:land`), and returns to its mooring. Where it stands within a
step of dry, firm ground (the `board_mm` of the place of somebody in it), whoever rides gets out there, and that is its mooring
from then on (`v2/crates/worldd/src/ashore.rs`): it stays where it was left and is got into there. Where there is none a rise is
refused `boarding-frame-away`, naming the nearest place to steer to where there is, and `carrier:land`. A
restart changes none of this.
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
when it is home again ([below](#a-ride-between-stops-that-lie-apart-line)). A ride whose stops differ moves its seats, never the thing (N14, `sim::courses::rides::seat_runs`):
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

## A ride between stops that lie apart (`line`)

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

## A thing the world itself moves (`roams`)

Section 12 ([#10179](https://github.com/soulsimulation/soulsimulation/issues/10179)).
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
