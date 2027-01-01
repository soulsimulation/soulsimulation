# Size, walk boxes, and what one walks on

One page of the [entry format](../entry-format.md); its index names the others and the rules that hold everywhere.
How big a thing is, what it blocks, and how one walks on, up or through it: section 7, `geometry`.

## Keys of `geometry`

- `bounds_mm`: [width, height, depth], the box every point and slot lies in ([points and slots](places.md#points-slots-and-the-things-own-frame)).
- `solids_mm` (optional): the thing's own walk boxes, `[[cx, cz, hx, hz, yaw_mdeg, y0, y1]]` in its frame, given to what is placed of it in place of one box its bounds' size, so a thing with gaps (a rack frame's two posts) is walked through as one seeded from a model is; at most 64 of them, else `kind.too-many`; a thing placed before its kind said any gets them at the world's next start, but one that would shut off ground or a home that had a way out stays as it was, walked through, and the start names it (#12015): it gets them once a Soul has taken it up, or, where there is another way by then, from the next start that gives something else its first ones; a thing laid along a line or over an outline gets no box, as its line or outline says where it is; a kind with `stairs` and no `solids_mm` gets no box, as a seeded one has none (its ways are how it is walked); one with `floors` or `ladders` and no stair keeps its bounds box where its floors do not cover it from above.
- `tops` (optional): the tops things are set down on, as they are drawn ([below](#what-things-are-set-down-on-tops)).
- `floors`, `stairs`, `ladders` (optional): what a thing of it is walked on and up ([below](#what-one-walks-on-and-climbs-floors-stairs-ladders)).
- `deck` (optional): how a thing laid along a line is walked above the ground ([below](#what-is-walked-along-its-line-deck)).
- `border` (optional): how a thing laid along a line stands in the way ([below](#what-stands-in-the-way-along-its-line-border)).
- `doorway` (optional): a gate, the state that says whether it is open ([below](#a-gate-doorway)).
- `under` (optional, E107): `"boxed"`, the default, gives a thing with a seat, a surface or a bunk slot between a step and a body's height one more walk box, its legs' whole span up to that slot, so nobody stands inside a bench or a table; `"open"` never gives it one, for a thing whose slots hold parts that bodies work among (a rack's bay, frames and beams, a frame stand). The ground reads it from the thing (engine field 105, written where its solids and slots are), never from its kind's name.
- `clear_mm` (optional, #11864): how far round its middle the ground is no place to sit, kneel or lie down on, 1 to 2500, grown and shrunk with the thing; people still walk and stand there (a campfire's ring of stones, which is no walk box); whoever goes down near it does so a step or two further off.
- `while` (optional, #11564): boxes and floors that stand only while a state has a value ([below](#what-stands-only-in-one-state-while)).
- `parts` (optional, #8300): its moving parts, [moving parts](parts.md).

## What things are set down on (`tops`)

([#10175](https://github.com/soulsimulation/soulsimulation/issues/10175).)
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
`node tools/check/set-down/tops.mjs` measures them from the drawn mesh.

## What one walks on and climbs (`floors`, `stairs`, `ladders`)

(`v2/crates/replica/src/kinds/ways.rs`.) A part can be a floor (a plywood sheet's top), hold a stair (a flight) or be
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

## What stands only in one state (`while`)

([#11564](https://github.com/soulsimulation/soulsimulation/issues/11564), `v2/crates/replica/src/kinds/follows.rs`.) A drawbridge's deck, a portcullis, a lid, a wall that slides: boxes and flat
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
  people only, is a [gate](#a-gate-doorway), with a lock.
- A `create` can't give what it makes such a state (`effect-not-built`): it is made as its defaults say, and a form of its own
  changes it.
- A thing that has it lets a Soul through by where the boxes are, not by who the Soul is. A thing that lies where a box
  comes is not looked for, and people walk by what stands now while the page still draws the move. An undo doesn't look for
  what lies on what it takes away.

## A gate (`doorway`)

([#11141](https://github.com/soulsimulation/soulsimulation/issues/11141).) `"doorway":
"open"` names a state of the thing, a `bool` that begins as `false`: whether it stands open. Placed on the open ground
it is a doorway there, as wide as its `bounds_mm` (0.8 to 20 m), by the same edit: open, it lets everybody through; shut,
only a body with hands, which walks through as through a house's shut door; its two posts stand in the way, open or shut.
A walk through opens it and shuts it again behind the last one, as a house's door ([in passing](parts.md#in-passing), with the parts that
move). It goes where the gate is moved to and away with it. Set in what has a `border`, or that laid over it, it gets its opening there in the same edit, as
wide as the gate, unless one is there; the opening stays when the gate goes. A gate placed before its kind had the word
gets its doorway at the world's next start, and what it stands in its opening; one with a Soul in its way does at a
start that finds nobody there. In a house, or in another thing, it is a thing with a box, open or shut.

## What lies in a water (`in_water`)

([#12300](https://github.com/soulsimulation/soulsimulation/issues/12300).) Section 29, beside `geometry`:
`{"under_mm": 0 to 10000}` says that a thing of the kind belongs in water, and how far under the surface its lowest point
lies: a water lily 0, a swan 145, a koi 140. The world gives it that height where it is placed or moved on the open ground
at the height of the ground there, a row of them each by itself, and never puts it into the bed; one of another size lies as much
deeper or less deep. An edit that digs, fills, raises, sinks, moves or takes away that water moves it with the water in
the same edit, onto the ground where no water is left, and one undo takes back both. Put on dry land it stands there. A
height given on purpose, over the water or under it, stays. Not for a boat, which says `deep_water` in its `vehicle` or
`boat` among its look's tags: it lies on the surface where that is at least 120 mm over the bed, and stays as it is when the water changes.

## What is walked along its line (`deck`)

([#11070](https://github.com/soulsimulation/soulsimulation/issues/11070).)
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

## What stands in the way along its line (`border`)

([#11141](https://github.com/soulsimulation/soulsimulation/issues/11141).) A hedge, a fence or a garden wall laid along a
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
stands in (a thing whose state has an `open`; a [gate](#a-gate-doorway) gets its opening by that start), or that would shut in a
house's door or a place to sit or lie, until it has an opening. The client's `status` names it to its creator until
then. Without the word a thing is drawn along its line and walked through.
