# What a Soul can stand on and climb

One model covers every place a body stands and every way between two of them: a cottage's stair, a rack's second
storey, a stage, a rink. The engine reads all of it from facts a kind or a building gives (floors, links, holds,
joints). No rule names a kind. This page says what the parts are and where each is read. The fields themselves are in the
[entry format](../soul-actions/entry-format.md).

## Terms

| Term | What it is |
|---|---|
| **Floor** | A surface a body stands on. It belongs to a thing (a storey, a deck, a sheet's top) or is the open ground |
| **Link** | The only way from one floor to another: a doorway, stairs, a ramp, a ladder, a step |
| **Crossing** | A body going along a link, by that link's move, from one end to the other |
| **Hold line** | The holds a body climbs from the floor into a place (a stepladder's top), not onto a floor |
| **Support** | What keeps a part of an assembly up: the crew that holds it, or the parts it is joined to |

A walk leaves a floor only by a link: the floor's edge is cut away, so nobody walks off it.

## Where a floor comes from

Every kind of the library may hold a floor, in every world (`v2/tools/import-eden/src/lib.rs`), so a building placed on
empty land has its storeys, and a floor from another world's file is taken in. A kind that a creator defines may hold one
when its record declares one. A building placed under a build claim comes without its storeys, and the answer says so.

Each floor is cut for each body size (`v2/crates/sim/src/ground/mod.rs`): what is left is where the middle of that body
may stand. Every edge is cut back by the body's radius and a 60 mm margin, and so is the ground around each box that
stands between 220 mm and 1,800 mm above the floor. For a standard body (radius 280 mm) a floor needs about 0.7 m each
way to leave any place, and about 0.9 m to be comfortable. Heights below 220 mm are called a step.

| Source | How it is declared |
|---|---|
| A building's storeys | Its facts: `building.floors`, `rooms`, `openings`, `stairs` and `doors` in the kind's entry (most are under `content/kinds/places/`), written by `v2/tools/import-eden/export/buildings.ts` and given to a building placed live by `v2/tools/import-eden/src/placed.rs` |
| A floor on any other kind | `geometry.floors` (`v2/crates/replica/src/kinds/ways.rs`): a rectangle at a height, in the thing's own frame. A creator's own kind gets a floor only by declaring this |
| A seated part | The same `geometry.floors`. A plywood sheet lying on the ground is ground cover, seated in a bay it is a floor at that height, and carried it is no floor (`v2/crates/sim/tests/deck_floor.rs`) |
| Ground cover | A floor with no room that lies within a step of the open ground (a path, a lawn, a pier). It is part of the open ground, and a body stands on its top |
| A low, wide box | On open ground with terrain, a box whose top is over 10 mm and up to 220 mm high, at least 560 mm wide each way, of a thing that cannot be carried (`v2/crates/sim/tests/walkable_tops.rs`). A narrower one, or a load, is walked round, or stepped over when it is no higher than 110 mm |

A floor marked `while_joined` is a **standing place**: it is a floor only while a part seated in the same assembly lies
under its middle, that part's top at its height, with a standing body's height clear above it (`braced` in
`v2/crates/sim/src/ground/scene.rs`).

## Between two floors

`v2/crates/sim/src/links/mod.rs` reads every link, and `v2/crates/sim/src/routes/mod.rs` joins them into routes. A link
whose ends do not both stand clear is not crossed, and says why (`link-end-off-ground`, `link-too-narrow`,
`link-ends-apart`).

| Link | Move | Needs | Where it comes from |
|---|---|---|---|
| Doorway | `souls:walk` | hands, to open a shut door | A building's openings; a gate standing on the open ground |
| Stairs | `souls:stairs` | legs | A building's `stairs`; `geometry.stairs` |
| Ramp | `souls:walk` | legs | A building's `stairs` rows of kind `ramp` |
| Ladder | `souls:climb` | free hands and the climb ability (`link-needs-hands`, `link-needs-climb`) | A building's `stairs` rows of kind `ladder`; `geometry.ladders`, the rungs up a thing's front or back face |
| Step | `souls:walk` | legs | Derived: the open edge of a floor within a step of what lies beyond |
| Wade, swim | `souls:wade`, `souls:swim` | the ability | Derived: a shore of the open ground |
| Boarding | `souls:walk` | legs | A moving frame at one of its stops (`v2/crates/sim/src/links/boarding.rs`) |

- A floor with no room whose top is one to two steps high gets a tread along its open edges, so it is stepped onto. A
  higher one is reached only by stairs, a ramp or a ladder, its own or one that lands on it; a walk to the top of one
  with none is refused `walk.top-too-high`.
- The top of a flight or a ladder with no floor of its own to land on lands on another thing's floor within a step
  of its height. That is how a rack frame's rungs reach the deck built on it.

## Climbing into a place

Some places are climbed into rather than stood beside, as the top of a stepladder is. Their slot declares
`holds_mm`, foot to top, and may declare `grips_mm`, which only hands take. The world moves the body through each hold
into the place and back down (`v2/crates/sim/src/slots/holds.rs`), and the move's record says which hold each hand and
foot is on and when. `content/kinds/carpentry/ladder.json` is the one kind that
declares them today; an upper bunk could, and does not.

## What holds an assembly up

An assembly is a kind whose places admit a standing kind and a bearing one. A stand that holds frames is storage, not an
assembly. `v2/crates/sim/src/structure/mod.rs` checks every change to an assembly before it applies. Each part must be:

- **held** by at least the crew its kind asks for (`hold_crew`);
- or, for a part that stands (a frame, a post), **braced**: each brace its kind names is joined at `brace_levels` or
  more different heights, each time to a part that is also joined to another standing part;
- or, for a part that rests on others (a beam, a joist, a sheet), **joined** to as many held-up parts as its link's
  `most`.

A change that would leave a part hanging is refused `support.none` or `support.holders`. A part that
somebody stands on, or that a thing was left on, is not taken out: `part.stood-on`.

## The whole-body check along a link

A link is judged by its two ends. Whether a whole body fits all the way between them is a second check
(`v2/crates/sim/src/links/swept.rs`): a link it refuses is `link-no-room`. **It is off** (`WHOLE_BODY` in
`v2/crates/sim/src/links/mod.rs`), so today a body on a stair, ramp or ladder can pass through something solid beside
or across it. With it on, the body itself needs the room, without the 60 mm of clearance a floor is cut back by, and
a floor never loses its last way: where every link to it is refused, one stays open
(`v2/crates/sim/src/links/last_way.rs`). Tests ask for the check by name (`Building::read_with_room`,
`Town::new_reading`). What is left before it is turned on:
[#9127](https://github.com/soulsimulation/soulsimulation/issues/9127).

A body that finds itself where it cannot stand, because the ground changed under it, walks out in a straight line to the
nearest place it can, at its own speed (`v2/crates/sim/src/unstick/mod.rs`). With no place in reach it waits.

## Three examples, one model

| | Floor | Way up | Held up by |
|---|---|---|---|
| **A rack's second storey** (`content/kinds/construction/deck_bay.json`) | The tops of its seated plywood sheets | A ladder link: the rungs on a face of the 12 ft upright. Or a stair flight joined to the deck | Sheets on two-by-fours, on beams, on braced uprights |
| **A stage** (`v2/crates/sim/tests/raised_floors.rs`) | Its top, a floor with no room | A stairs link: its own steps, for a top 940 mm up. One no higher than 440 mm gets treads | Nothing to check: it is one thing, not an assembly |
| **A rink** (none on main; this is how one would be made) | Ground cover inside its rail | A doorway link: the gate in the rail, as in a fence | Nothing to check: it lies on the ground |

## Known splits

These are places where one idea has two forms today. Each is recorded, with the issue that owns it where there is one.

| Split | Today | Owner |
|---|---|---|
| Two ways to write the same facts | A building writes `building.floors` and `building.stairs`, as the importer's rows. Any other kind writes `geometry.floors`, `geometry.stairs` and `geometry.ladders`. The importer turns the second into the first (`way_rows` in `v2/tools/import-eden/src/lib.rs`), so the engine reads one form | None: recorded, no change proposed |
| Two kinds of climb | A climb into a place publishes the holds each hand and foot takes. A climb up a ladder link publishes only the link and how far along it the body is | [#5563](https://github.com/soulsimulation/soulsimulation/issues/5563) |
| A standing place no kind has | `while_joined` is read by the engine, and no kind under `content/kinds` declares it, so nobody stands on a frame at beam level. Between a bay's beams there is nothing under the feet; the first sheet laid is the first floor up there | [#9140](https://github.com/soulsimulation/soulsimulation/issues/9140) |
| Two answers to "is there room on this link" | The two ends, which is what worlds use, and the whole body, which tests ask for by name | [#9127](https://github.com/soulsimulation/soulsimulation/issues/9127) |
