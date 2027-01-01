# How the page draws people

Where a body is, what it does and what its hands touch comes from the world. This page says how the page turns that
into a pose, and lists what the page adds of its own ([stand-ins](#stand-ins)). The rules that bind this code are
in [`apps/web/AGENTS.md`](../../apps/web/AGENTS.md). How the world's stream reaches the page is in
[The camera and the page](camera-and-page.md).

## Where it is

| What | File in `apps/web/src/people/` |
| --- | --- |
| All people of a frame: which layer runs, in which order | `humans.ts` (`HumanViews`) |
| What is kept of each person drawn, and small measures the next three share | `human-view.ts` |
| Legs, trunk and the ground: standing, lying, sitting, stairs, pedals, water | `human-legs.ts` |
| Arms and hands: reaching, holding, leaning, handles | `human-arms.ts` |
| The skin's lowest and foremost points, measured once per model | `human-surface.ts` |
| The recorded moment (a take) in, poses out; live, rewind and replay use the same path | `apps/web/src/replay/take-replay.ts` (`TakePeople`) |
| Loading the characters, one rig per person | `people.ts` |
| Bone chains, two-bone IK, the palm, the measures of a body (`BODY_MODEL`) | `rig.ts` |
| Which animation clip an activity plays | `clip-library.ts`, `gait-choice.ts`, `apps/web/src/things/own-drawings.ts` |
| Pure solvers (numbers in, numbers out, no three.js) | `posture.ts`, `stair-gait.ts`, `frame-gait.ts` |
| Things in hands | `held-entry.ts`, `held-projection.ts`, `held-hold.ts` |

The page reaches this folder through `apps/web/src/people/people-kit.ts`. The composed characters of today's Souls (body, hair,
clothes) are made in `apps/web/src/humanoid/compose.ts` from the kit in
[`apps/web/public-assets/modular/humanoid`](../../apps/web/public-assets/modular/humanoid/README.md).

## The body

- `BODY_MODEL` in `rig.ts` is an adult of 1.75 m: shoulders at 1.34 m, 0.62 m from shoulder to palm. `people/body/model.ts`
  holds the same measures for the modules still used there; `people/body/model.test.ts` pins them.
- A character is scaled once, when it is loaded, so that its shoulders stand at that height, and its arms are fitted to that
  length. A composed look may have a height of its own; its measures scale with it.
- The shoulder rises up to 5 cm for a hand well above it. The palm is a fixed point in the wrist's frame, so closing the
  fingers never moves it.
- `Foot.L` and `Foot.R` are children of the root, not of the leg, so moving the pelvis leaves the feet in place.

## Layers of a pose

Each frame starts again from the clip's own pose, so nothing adds up.

1. **Clip.** Walking plays only while the body moves over the ground, at the pace it moves. Walk, jog or run follows the
   speed, with two thresholds and a hold, so nobody flips between two gaits. Other activities pick a clip in
   `clip-library.ts`. A new whole-body movement is data: a file in `content/draws/` that names its `clip`; a creator's own
   movements come with the world (`own-drawings.ts`).
2. **Legs and pelvis**, one of: sitting; stairs; a frame, a ladder or a beam; a posture.
3. **Torso.** A bend is shared by hips, abdomen and chest, 60, 20 and 20 %.
4. **Arms.** Two-bone IK to the points the world names for the hands; without one, what the activity asks (hands on the
   thighs of one who sits). Hands in contact close their fingers. A carrier's arms go over to its hold in the 0.3 s before it
   begins, and back in the 0.3 s after it ends (`EASE_US`, `apps/web/src/v2-engine/recorded-carry.ts`); while the world says a
   hand holds the load, it is on it.
5. **Things in hand** are drawn as themselves, at the place and turn the world gives them in that hand.

**Reach.** An arm that reaches bends at least a little: the reach is held at 0.97 arm lengths, for a carrier at 0.88. What
happens beyond it is a rule in [`apps/web/AGENTS.md`](../../apps/web/AGENTS.md).

**Postures** (`posture.ts`). From where the hands must go the solver picks how far the knees bend, the torso leans, the
heels rise and whether one knee goes down: first the hands in reach, then the least effort. An activity has a style:

| Style | What it prefers |
| --- | --- |
| `knees` | squat, torso upright; a bend up to 80°; kneels only when that is not enough |
| `hips` | bend at the hips up to 100°, squat or kneel allowed |
| `up` | heels up, a bend up to 30° |
| `lean` | bend at the hips, little of the knees |
| `walk` | at most 8 cm lower and a bend up to 25° |
| `stand` | the legs stay nearly straight |

**Stairs** (`stair-gait.ts`). One tread for each step, the foot planted on the tread, at least 7 cm clear of the one
between. The gait depends only on where the body is on the flight, so going down is the same motion reversed.

**Frames and ladders** (`frame-gait.ts`). Two hands and two feet in turn, on rungs 0.35 m apart (the first at 0.25 m). It
depends only on the body's height, so climbing down is the same motion reversed.

## Limits

- No body against object check in the drawing: a squatting foot can overlap a part on the ground.
- A climber's hands and feet are not placed on the drawn rods.

## Tests

`apps/web/src/people/*.test.ts` beside the code, `apps/web/test/world-activity-poses.test.ts` for the page's
activities, `apps/web/test/humanoid-*` for the composed characters.

## Stand-ins

`AGENTS.md`: a page-side offset is a listed stand-in and never contradicts a world fact. The larger ones are listed
here. A small one (a distance, a few tenths of a second) is listed where it is drawn, in a comment that says "stand-in".

**An empty boat** drifts a little about its mooring on the page alone. When the world begins to move it, the page draws
it and its riders beside the world's place by that drift (up to 6 m on open water) and lets it go over two seconds, or a
second for each metre (`WorldEntityLayer.ts`, `setOff`): a listed stand-in, for the world says nothing of the drift.

**A body in a place of a thing** is drawn moved as that thing's own drawing moves (`drawn-frame.ts`: a boat's bob, a
see-saw's plank). It comes into that motion from the start of sitting down to its contact, and out of it from the start
of getting up to its contact, by the world's record of the move. Where one part of the thing carries the seat (the
plank), the body's feet stay on the ground the thing stands on, however low the seat goes: the shins swing out ahead.
The stand-ins: how the way in and out is eased, and where the feet are then.

**Rowing.** Whoever sits in the slot named by `vehicle.drive` of a thing with two hand levers (a boat's oars) has a hand
on each while it goes (`apps/web/src/people/levers.ts`). The entry says which: two `contact` points, each on a
part of its shape with the role `lever` and a `pivot`. The stand-in: the world says that the thing goes and from when to
when, not how it is rowed, so the stroke is the page's own, one in 2 s by the world's clock. It moves nothing in the
world; replay and a page opened late draw the same instant alike.

**Who holds on in a place** (a merry-go-round's pole, a see-saw's handle) has both hands there from when they sit until they get
up, unless a hand does something else (`seatHolds` in `apps/web/src/things/round-thing.ts`). The entry says where: two `contact` points, one to each side of
the sitter's middle as they face out of that place, over the seat and within an arm of it, each on something round that its shape draws. The
hands go with the body, so they stay there while the thing goes round or tilts, and a rider far off or out of the view is posed as seldom as
anybody seated there.

**Two who hold a hand**, side by side or face to face, have them in each other at the contact the world's record of their move names, and
until it ends (`hand-games.ts`, `facing-hold.ts`). The stand-in: the world names the moment and the partner, not the place, and it names the left hand
for both. The page puts the joined hands between the two bodies and picks which hand each gives by how they stand.

**A hand round a thing.** Where a hand steers or pulls something round (a wheel's rim, a handlebar, an oar),
`round-thing.ts` reads from the shape the entry draws which way it runs there and how thick it is, and `hand-round.ts`
lays the hand across it and closes the fingers until they touch it. The stand-in: the world names the point, not the
hand; how the hand is turned about the thing (thumb up or toward the body's middle, the wrist at most 30 degrees to the
side) is the page's. So is the lean of whoever sits too far from it to reach (a bicycle's bar): from the hips, as far as
both hands need, 40 degrees at most.

**Whoever plays an instrument** they hold (a guitar) is seen strumming it from its first to its last tick
(`apps/web/src/people/held-strum.ts`, fetched with the first such instrument in a hand). The stand-in: the world
says who holds it, in which hand and from when to when it plays, not how it lies against the player: the broad end 44 cm
below the shoulders and 14 cm to the strumming side, its face turned 40 degrees to that hip and leant back 26, the neck
rising to the other hand (`STANDS`); on the thighs of one who sits 22 and 10 cm, 46 and 43 degrees (`SITS`); and the
strumming palm 5 cm over its face (`OVER_FACE`) are the page's own. The hand that holds it stays on the grip the world
names.

**A flat load.** Where a hand in a carry is on a flat piece of its load (`plate-thing.ts` reads it from the shape the
entry draws), the piece lies about level and the arm's shoulder is under it, the palm lies flat on the underside with
the fingers open (`hands-under.ts`). The stand-in: the world names one point for a hand, at the piece's edge and half
its thickness, and neither the face it is on nor which way the palm looks; so the page moves the palm up to 9 cm in from
the edge. A load at the hip or one that stands is held as the world says it. It ends when the world gives a hold on the
thing's surface that says which way the palm faces (#11590).

**A place that hangs** (a swing, a hammock) goes to and fro with whoever is in it
(`apps/web/src/people/hanging.ts`). The entry says which: a part of its shape over the place, with the role
`hang` and a `pivot`, the height it is hung at. Two `contact` points on what it hangs by are where the hands hold on.
The stand-in: the world says who is in the place from when to when, not that it moves. The beat is that of a pendulum as
long as the part hangs, by the world's clock, so a live page, a page opened late and a replay have the same angle. It
goes less far where a thing or a body is in its way. A hand that pushes them (`push_along`) goes along: from where the
entry's point is at that end of the way, to the drawn back there.

**Lying down on something high.** Whoever lies down on something higher than the ground, or gets up from it, goes over
its edge: sits down on it, brings the legs up, lies back (`overTheEdge` in `humans.ts`). The stand-in: the world records
where the body stood, where it lies and when it took and left the place, not the edge or the way over it.

**A backpack** is off for as long as its body lies on its back (`pack.ts`): it stands on the ground beside them, where
they get up, and the near hand is drawn on it as it goes down and up. The stand-in: it is part of the look, and the
world knows neither of it nor of where it stands, so it may stand in something that is close to that side of a bed.

**A thing that is thrown** from hand to hand is in the hand of whoever has it, then in the air, then in the hand of the
next (`apps/web/src/people/thrown-hands.ts`; the entry says which part it is with a `throw` row of its looks
table). The stand-in: the world says who threw it, who has it and since when it is on its way, not which hand or how the
arm goes. Holding it at the side, drawing back, letting go, reaching for it, picking it up in 0.9 s where it lies and
letting it fall when its holder leaves are the page's own, and so is the arc, as high as the entry says. All of it
follows from the record and the moment shown, so a replay and a page opened late draw the same throw.

**A floating boat** is drawn lower than the world has it, by a third of its own hull (`gen-mesh/afloat.ts`): a stand-in,
as the world has no draught.
