# Moving parts, doors and locks

One page of the [entry format](../entry-format.md); its index names the others and the rules that hold everywhere.
A leaf, a lid or a hatch that turns; a door that opens in passing; who may open it.

## Parts that turn as a field changes (`parts`)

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

## In passing

([#11383](https://github.com/soulsimulation/soulsimulation/issues/11383), `v2/crates/worldd/src/passing.rs`.)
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

## A lock, and a shut gate that not everybody opens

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
