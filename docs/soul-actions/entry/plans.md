# Plans: things built of parts, and buildings

One page of the [entry format](../entry-format.md); its index names the others and the rules that hold everywhere.
An assembly whose slots are its places, how its parts join, what its builders read while it waits, and a building's rooms.

## Plans: joins and braces

([#5431](https://github.com/soulsimulation/soulsimulation/issues/5431), design [#5415](https://github.com/soulsimulation/soulsimulation/issues/5415#issuecomment-7249327304).) An assembly is one thing made from
a plan, a kind whose slots are its places. Three keys say how its parts join; the support rule reads all three ([places](places.md#points-slots-and-the-things-own-frame)), from the world's entries by name. What an empty place waits on (`F_WAITS`) is judged with its plan's joins.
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

### The three keys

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

## What a member reads while a build waits

([#8717](https://github.com/soulsimulation/soulsimulation/issues/8717).) The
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

## A building's rooms (`building`)

Section 24. A building kind's rooms, as a template's building of it has them at its def's defaults (written by `v2/tools/import-eden/export/buildings.ts`, never by hand): its walls (`solids`), `slots`, `floors`, `rooms` (each name a key of the text table), `openings` (doorways and windows), `stairs` and `doors`, in its frame, mm and millidegrees. A place of the kind gets them in the same edit (`worldd`'s `with_buildings`, #5006). A creator's own kind may have one too (#11540): `floors`, `rooms`, `openings`, `stairs` and `doors`, its walls in `geometry.solids_mm`, checked when it is defined (`kinds::building` says the form, the limits and every refusal, `kind.building`).
