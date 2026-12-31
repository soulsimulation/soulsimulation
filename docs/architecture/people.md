# Renderer poses

Code: `mars/viewer/app/engine-view/`: `humans.ts` (per-person tick snapshots, layer order, arms), `rig.ts` (bone
chains, two-bone IK, palm), `stair-gait.ts`, `frame-gait.ts`, `posture.ts`, `prone.ts` (pure solvers),
`items.ts` / `components.ts` (item meshes, in-hand attachment), `take-replay.ts` (`TakePeople`, shared by the studio
and the Lab). Lab presets include `meal`, `hand-up`, `body`, `prone`, `prone-forks` and `year-build-2022`.
The Lab browser proofs were retired in #6402. The Souls page's current adapter has its own
[activity pose tests](../../apps/web/test/world-activity-poses.test.ts).

Renderers only read the world. Every pose is a deterministic function of the engine's tick history and the entity
id (template, legs-crossed variant, which knee kneels); nothing feeds back. The Lab `probe()` hook in the `body`
preset is a renderer-only measurement tool.

## Rig and body fit

Quaternius CC0 `animated-{casual,punk,woman}.glb` with Idle, Walk and Wave clips. `Foot.L/R` are children of Root
(baked IK targets), so moving the pelvis leaves the feet in place. Once per loaded template (`people.ts`):

- **scale** so the shoulder joints stand at 1.34 m (`BODY_MODEL`, [body-model.md](body-model.md));
- **arms**: UpperArm and LowerArm lengthened by one factor per side so shoulder → palm = 0.62 m (skin stretched
  along the bone axis only);
- **shrug**: the shoulder rises up to 5 cm when the hand is ≥ 0.5 m above it;
- **palm**: a fixed point in the wrist frame, so closing the fingers never moves it.

`poses.spec.ts` "body model" asserts the measured rig against `BODY_MODEL` within 2 cm.

## Layer order (every frame, from the restored clip pose)

1. **Clip**: Walk iff ground speed ≥ 0.08 m/s (`human.speed` when published, else the position delta), blended over
   0.2 s; Walk rate = speed / clip speed (≥ 0.35).
2. **Legs and pelvis**, one of:
   - **sit** (`sit`, `sit-down`, `stand-up`, and `eat`/`serve` over a `sit` base): hips 0.09 m above the seat, feet by
     leg IK, 0.4 s blend; about half the people cross their legs (id hash);
   - **stairs** (on a usable `stairs` link): tread-by-tread gait;
   - **frame** (climbing a frame, on a frame stance or beam);
   - **posture** (crouch, hip bend, heel raise, one-knee kneel).
3. **Torso bend**: pitched at Hips / Abdomen / Torso by 60 / 20 / 20 %.
4. **Arms**: engine hand points (`human.hands`), else the grip slot of `human.grip`, else seated hands, warm hands
   toward a fire, frame holds or beam balance. Free arms on a torso bent > ~30° hang. Arms in contact curl the fingers.
5. **Items in hand** ride the rendered palm (`components.attachHeld`).

## Stairs

`flightOf(link)` takes the treads from the link path. Feet alternate one tread per step; a foot is planted for
u ∈ [k − 0.7, k + 0.5] and swings to k + 2, with ≥ 7 cm clearance over the tread between. The gait is a pure function
of the body coordinate u, so descending is the same motion reversed and the cadence is locked to the tread pitch. The
pelvis is lowered just enough for both legs to reach. `stairs.spec.ts` asserts soles on the tread at every plant.

## Handling postures

Per tick the solver picks `{drop, bend, rise, kneel}` minimizing, in order: hands beyond 0.92 arm lengths, hands jammed
closer than 0.4 arm lengths, then effort. Styles by activity:

- `knees` (crouch, lift, carry, hold): squat first, bend ≤ 80°, kneel only when needed;
- `hips` (reach_down, take, lay, set_down, item reach, serve): bend ≤ 100°, squat or kneel allowed;
- `up` (reach_up, walk-load, push): heels up, bend ≤ 30°;
- `walk`: drop ≤ 8 cm, bend ≤ 15°.

The one-knee kneel puts the hips above a knee on the floor; which knee is fixed per person. The result approaches its
goal at a bounded rate (≤ 0.55 m / 1.6 rad / 6 cm per 0.4 s); take replay solves each frame without the blend.

**Reach honesty.** Full contact within 1.02 arm lengths, fading to none at 1.25; beyond that the arm hangs. Bone lengths
never change. `bones()` reports per arm: shoulder, palm, target, contact and palm error.

## Rack structure

`frame-gait.ts` gives a context from `human.on` and the activity:

- **Climbing** (`climb-up` / `climb-down` on a `climb:` link or a frame stance): the climber faces the frame and runs a
  two-hand, two-foot ladder cycle (rungs at 0.25 m, then every 0.35 m), a pure function of body height.
- **Frame stance**: both soles on the bracing node; free hands on the column and the bracing; holding a load the person
  turns on the rod toward it, up to 100°.
- **Beam walk**: arms out for balance, short steps (Walk weight halved, cadence ×1.8).

## Prone receiver

`prone.ts` + `humans.ts` read `human.activity` (`lie-down`, `prone-wait`, `prone-reach`, `push-up`, `kneel-up`, then
`stand_with_load`), `human.hands`, `human.proneYaw` (the lying body's axis) and `human.phaseK` (0–1 within the engine
phase). One rise coordinate r (0 lying, 1 on the knees, 2 kneeling up, 3 standing) follows `phaseK` but never runs
ahead of the load. The body turn is the engine's `angleDelta(pose.yaw, proneYaw)`. A per-tick grid solve chooses torso
pitch and a small slide back along the deck so the hands reach; a hand on the deck lies flat. Takes recorded without
`proneYaw` / `phaseK` fall back to a renderer search and each phase's end pose.

## Items and eating

Bowl, cup, plate and pot are lathe-turned vessels; the spoon is a handle and small bowl. A food disc follows
`contents.fraction`. `in-hand` items ride the holder's palm with the catalog grip offset; `resting-on` and `ground`
items render at their engine pose. The spoon aims at the bowl when low and at the lips when raised. Near the engine's
mouth landmark the palm target shifts slightly so the spoon reaches the rig's lips.

## Take replay

`HumanViews.setFrame` (random access, posture solved without the blend) → `render` → `components.attachHeld`. Per frame:
recorded `hands`, `baseActivity` and `on`; component phase, support and connections from the frame, not the final
state; stairs from the base scene's usable links plus the construction contributor over the frame's components.

## Approximations

- Wrists keep the clip rotation (except a flat prone hand); one closed-hand curl for every grip.
- No side lean, stepping or torso twist; hands far to the side or behind the body hang.
- No body-versus-object collision in the renderer (a squatting foot can overlap a part on the ground).
- Climbing rungs are not IK'd to the drawn bracing rods; beam walking has no foot placement on the flange.
- The posture blend lags the engine's hand points by up to 0.4 s.

## Body model

`engine/body/model.ts` exports `BODY_MODEL`, the only place the engine says where a person's hands can be. It models a
~1.75 m adult and equals the renderer's rig (the Quaternius templates scaled to 1.75 m; [poses.md](poses.md)). Heights
are above the feet (`pose.p`), horizontal distances from the body axis. Anything outside is refused with a diagnostic,
never interpolated. `engine/test/body-model.test.ts` pins the values and checks the model is internally consistent.

### Constants

| Constant | Value | Used for |
| --- | --- | --- |
| `height` | 1.75 m | — |
| `shoulderHeight` | 1.34 m | landmarks, posture bands, rest hands |
| `shoulderHalf` | 0.15 m | shoulder points (items) |
| `armLength` | 0.62 m | every reach envelope |
| `shrug` / `heelRaise` | 0.05 / 0.06 m | band tops |
| `overheadReach` / `overheadMax` | 2.00 / 2.06 m (heels up) | standing reach: hand-up, solar, aloft fastening, beam seats, paint |
| `lowReach` | 0.5 m | lowest paint band |
| `reachDownBelowFeet` | 0.5 m | kneeling at an edge: hand-up receivers, solar, aloft |
| `maxHorizontalFromFeet` | 0.8 m | the kneel rule, station reach |
| `edgeReach` | 0.5 m | hands beyond the edge a receiver kneels at |
| `tableReach` | 0.6 m | items on a table |
| `seatedDrop` | 0.45 m | landmarks while seated |
| chest / mouth | 1.22 m (+0.08 fwd) / 1.58 m (+0.15 fwd) | bowl and spoon hands |
| rest hand / carry hand | 0.72 m up, 0.18 out / 1.00 m up, 0.16 out, 0.28 fwd | default and carrying hands |

**Posture envelopes** (`posture.*`): a shoulder band above the feet × a horizontal lean, plus the arm.
`postureGap(posture, feet, hand) ≤ 0` means inside; the envelope is convex, so a straight hand path between two
inside points stays inside.

| Posture | Shoulders above feet | Lean |
| --- | --- | --- |
| `upright` | 1.22–1.45 m | 0.20 m |
| `crouch` | 0.50–1.45 m | 0.35 m |
| `bentOver` (kneeling over an edge) | 0.07–1.45 m | 0.35 m |
| `painting` | 0.82–1.45 m | 0.35 m |

### Prone receiver

`BODY_MODEL.prone`: a receiver lying on their stomach at a deck edge to reach down, then getting up without letting
go (push-up, knees, feet). Used only where kneeling cannot reach. Station S (`pose.p`) is `back` = 0.35 m behind the
lip; the lying body turns at most `turnMax` = 45° off the edge normal and tips its chest over the lip up to
`tipMax` = 60°. `reachDown` is 0.73 m below the deck and `edgeReach` 0.45 m beyond the deck outline. Exact
heading-aware geometry: `proneFrame`, `pronePoints`, `proneReachGap`; the per-tick invariant uses the bounding
cylinders `posture.prone`, `pushUp`, `kneelUp`.

### Reach rules

| Rule | Value | Diagnostics |
| --- | --- | --- |
| standing reach (hands, or a load's underside, above the floor) | ≤ 2.06 m | `handup.too-high`, `lift.hands-out-of-reach`, `solar.too-high`, `paint.out-of-reach`, `reach.too-high` |
| reach down kneeling at an edge | ≤ 0.5 m below the feet | `handup.too-high`, `solar.too-low` |
| reach down lying prone | ≤ 0.73 m below the deck, ≤ 0.45 m beyond it, the body past the lip clear | `handup.too-high`, `handup.no-receiver-station`, `handup.rise-blocked` |
| kneel rule at a hand-off | hands ≤ 0.8 m from the feet, ≤ 0.5 m beyond the edge | `handup.receiver-reach` |
| posture envelope | hands within 0.62 m of the shoulder band + lean | `handup.giver-reach`, `solar.no-station`, `paint.out-of-reach` |
| station reach | part ≤ 0.8 m horizontally from the station | `….out-of-reach` |

Consumers: `construction/handup.ts`, `construction/invariants.ts`, `construction/solar.ts`, `construction/aloft.ts`,
`construction/access.ts`, `construction/rules.ts`, `work/paint.ts`, `items/body.ts`, `items/model.ts`.
`construction/stance.ts` and `construction/liftcrew.ts` keep a few rules of their own (lift-over apex, ground hand
distance).

### Hands and takes

Hand-up hands travel from the rest hands to the grip with a smoothstep during `crouch` and `reach_down`; afterwards
they are on the part. `test/hands-check.ts` enforces `hands.teleport`: a hand point moves ≤ 0.25 m per tick. The take
recorder stores `hands` (integer mm), `baseActivity`, `on`, `speed` and `contents`; `sampleTake` decodes them
([takes-and-plans.md](takes-and-plans.md)).

### Approximations

- The envelope is a cylinder plus an arm, not IK; shoulders are one cylinder, not two joints.
- `reachDownBelowFeet` 0.5 m is one number for three templates that reach 0.35–0.54 m; the smallest template's arms
  hang for points 0.35–0.5 m down.
- Band proportions come from two of the three templates.
- The prone rise uses cylinders about S; arms are straight segments; the head is a ball.
- Release is not blended in the engine (the renderer blends hands back over 0.4 s).

## Stand-ins

An empty boat drifts a little about its mooring on the page alone. When the world begins to move it, the page draws it
and its riders beside the world's place by that drift (up to 6 m on open water) and lets it go over two seconds, or a
second for each metre (`WorldEntityLayer.ts`, `setOff`): a listed stand-in, for the world says nothing of the drift.
A body in a place of a thing is drawn moved as that thing's own drawing moves (`drawn-frame.ts`: a boat's bob, a
see-saw's plank). It comes into that motion from the start of sitting down to its contact, and out of it from the start
of getting up to its contact, by the world's record of the move. Where one part of the thing carries the seat (the
plank), the body's feet stay on the ground the thing stands on, however low the seat goes: the shins swing out ahead.
**Stand-ins:** how the way in and out is eased, and where the feet are then.
Whoever sits in the slot named by `vehicle.drive` of a thing with two hand levers (a boat's oars) has a hand on each
while it goes (`mars/viewer/app/engine-view/levers.ts`). The entry says which: two `contact` points, each on a part
of its shape with the role `lever` and a `pivot`. **A stand-in:** the world says that the thing goes and from when to
when, not how it is rowed, so the stroke is the page's own, one in 2 s by the world's clock. It moves nothing in the
world; replay and a page opened late draw the same instant alike.
Where a hand steers or pulls something round (a wheel's rim, a handlebar, an oar), `round-thing.ts` reads from the shape
the entry draws which way it runs there and how thick it is, and `hand-round.ts` lays the hand across it and closes the
fingers until they touch it. **A stand-in:** the world names the point, not the hand; how the hand is turned about the
thing (thumb up or toward the body's middle, the wrist at most 30 degrees to the side) is the page's. So is the lean of whoever
sits too far from it to reach (a bicycle's bar): from the hips, as far as both hands need, 40 degrees at most.
Whoever plays an instrument they hold (a guitar) is seen strumming it from its first to its last tick
(`mars/viewer/app/engine-view/held-strum.ts`, fetched with the first such instrument in a hand). **A stand-in:** the world says who holds it, in which hand and from when to
when it plays, not how it lies against the player: the broad end 44 cm below the shoulders and 14 cm to the strumming
side, its face turned 40 degrees to that hip and leant back 26, the neck rising to the other hand (`STANDS`); on the
thighs of one who sits 22 and 10 cm, 46 and 43 degrees (`SITS`); and the strumming palm 5 cm over its face
(`OVER_FACE`) are the page's own. The hand that holds it stays on the grip the world names.
Where a hand in a carry is on a flat piece of its load (`plate-thing.ts` reads it from the shape the entry draws), the piece
lies about level and the arm's shoulder is under it, the palm lies flat on the underside with the fingers open
(`hands-under.ts`). **A stand-in:** the world names one point for a hand, at the piece's edge and half its thickness, and
neither the face it is on nor which way the palm looks; so the page moves the palm up to 9 cm in from the edge. A load
at the hip or one that stands is held as the world says it. It ends when the world gives a hold on the thing's surface that
says which way the palm faces (#11590).
A place that hangs (a swing, a hammock) goes to and fro with whoever is in it (`mars/viewer/app/engine-view/hanging.ts`).
The entry says which: a part of its shape over the place, with the role `hang` and a `pivot`, the height it is hung at.
Two `contact` points on what it hangs by are where the hands hold on. **A stand-in:** the world says who is in the place
from when to when, not that it moves. The beat is that of a pendulum as long as the part hangs, by the world's clock, so a
live page, a page opened late and a replay have the same angle. It goes less far where a thing or a body is in its way.
A hand that pushes them (`push_along`) goes along: from where the entry's point is at that end of the way, to the drawn back there.
Whoever lies down on something higher than the ground, or gets up from it, goes over its edge: sits down on it, brings the
legs up, lies back (`overTheEdge` in `humans.ts`). **A stand-in:** the world records where the body stood, where it lies and
when it took and left the place, not the edge or the way over it.
A backpack is off for as long as its body lies on its back (`pack.ts`): it stands on the ground beside them, where they get
up, and the near hand is drawn on it as it goes down and up.
**A stand-in:** it is part of the look, and the world knows neither of it nor of where it stands, so it may stand in something
that is close to that side of a bed.
A thing that is thrown from hand to hand is in the hand of whoever has it, then in the air, then in the hand of the next
(`mars/viewer/app/engine-view/thrown-hands.ts`; the entry says which part it is with a `throw` row of its looks table). **A
stand-in:** the world says who threw it, who has it and since when it is on its way, not which hand or how the arm goes.
Holding it at the side, drawing back, letting go, reaching for it, picking it up in 0.9 s where it lies and letting it fall when
its holder leaves are the page's own, and so is the arc, as high as the entry says. All of it follows from the record and
the moment shown, so a replay and a page opened late draw the same throw.
