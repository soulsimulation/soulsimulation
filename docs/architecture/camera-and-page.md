# The camera and the page

What the old page's camera owns, what the page around it owns, and how the camera follows a body that the new
engine (`v2/`) moves. This records how things are; it builds nothing. Release 0.133, task R7. Paths are from the
repository root, and line numbers are anchors at the commit that added this file.

## The rule

The engine owns where every body and thing is. The camera only observes: it reads positions from the frame the page
draws and moves nothing in the world. The viewer handle says so in its contract: "Commands never steer or pause the
world" (`apps/web/src/WorldViewer.ts`, `WorldViewerHandle`). The same rule is in `AGENTS.md` under the engine
invariants: renderers, pose adapters and cameras observe state and never own a second movement path.

## What the camera owns

The camera is the viewer's eye: its position, its aim and how it gets from one shot to the next. Nothing it does goes
back to the engine.

| Concern | Where |
|---|---|
| The three modes: `broadcast`, `manual` (orbit, or free with WASD), `follow`. A page opens on Broadcast and stays there until the viewer changes it (a world with no Souls too: Broadcast shows its town views; #7530) | `apps/web/src/WorldBroadcast.ts` (`WorldCameraMode`), switched in `apps/web/src/LiveWorld.tsx` |
| Broadcast: what to show (a Soul, several Souls, a town view) and for how long | `apps/web/src/WorldDirector.ts`, asked by `apps/web/src/WorldBroadcast.ts`; as built in `docs/design/auto-camera.md` |
| Broadcast: filming a Soul or a scene (one path: the planner, beat by beat; the lens is chosen on the cut and stands until the next, #11216) | `apps/web/src/camera/broadcast-page.ts`, `camera/broadcast-sequences.ts`, `camera/broadcast-moves.ts`, over the planner in `camera/planner/`; indoors `camera/interior.ts` |
| Broadcast: leaving a picture with nothing to see | `apps/web/src/broadcast-empty.ts` |
| Broadcast's scenes as channels: ← and →, a sideways swipe or the line under the camera button choose a scene, and Broadcast stays there until "Back to automatic" or the scene's end (#10946) | `apps/web/src/scene-channels.ts`, `scene-press.ts`, `scene-stay.ts`, `scene-hold.ts`, `SceneLine.tsx`, loaded by `scenes-load.ts` |
| Broadcast: the ride shot and the town views | `apps/web/src/WorldBroadcast.ts` (`riderShot`, `tourShot`), `apps/web/src/WorldTour.ts` |
| Follow (the default): choosing and holding the shot round one Soul, a ride, a room | `apps/web/src/camera/follow-page.ts` over `camera/planner/` (planner, shots, subject), `camera/executor.ts`, `camera/world-facts.ts`, `camera/rides.ts`, `camera/interior.ts`, `camera/space-map/` |
| A drag or a zoom in Follow: today it hands the camera to the old Follow until Follow starts afresh; with `?steer=1` (off by default, #5389) it steers the planner instead: the hand's bearing round the Soul and distance are set at once and preferred until Follow starts afresh | `onUserInput` in `LiveWorld.tsx`, `handTakes` and `NewFollow.steer` in `camera/follow-page.ts`, `FollowPlanner.steer` in `camera/planner/planner.ts`, `HAND` in `camera/planner/shots.ts`, `steerFollow` in `camera/stream-tap.ts` |
| The old Follow (`?camera=old`): candidates round one Soul, eased to the best | `apps/web/src/WorldFollow.ts` (`FOLLOW_MIN`/`FOLLOW_MAX`, `SPRING`, `DWELL`, `RIDE`), `apps/web/src/WorldFollowMotion.ts`, `apps/web/src/camera-spring.ts` |
| The stream handed to the camera (Follow's and Broadcast's planner, and the camera log) | `apps/web/src/camera/stream-tap.ts` |
| Manual camera: drag, wheel, pinch, keys, double-click to go into a building or out of it (`apps/web/src/camera/enter-building.ts` chooses the room, the place and the way: through an open door in the light, else by a short dark) or to land at a person's height before a place (`apps/web/src/camera/landing.ts`) | `apps/web/src/WorldRtsCamera.ts`, `apps/web/src/touch/WorldTouchFree.ts`, `apps/web/src/WorldNavigation.ts` |
| Manual camera: how fast the keys and the touch stick move it (walking pace at the ground, more with height over the land or an upstairs floor), its soft start and stop | `apps/web/src/WorldCameraSpeed.ts` |
| Never below the ground; what may block a view (the roots a shot checks its sightline against) | `apps/web/src/WorldCameraGround.ts`, `apps/web/src/WorldCameraRenderRoots.ts` |
| The lens of the viewer's own camera: back to the page's 45° after Broadcast, in 0.8 s | `apps/web/src/camera/free-lens.ts` |
| Framing a place or a named location (Explore) | `apps/web/src/WorldPlaceCamera.ts`, `framePlace` and `frameLocation` in `LiveWorld.tsx` |
| The first framing on arrival | `apps/web/src/viewer-arrival.ts` |
| A picture an agent asks for (a Soul's `shoot`, a creator's `look`): the camera on a named Soul, place or thing of a v2 world, on a `?shot=1` page | `apps/web/src/v2-engine/capture.ts` exposes `v2.capture` through `LiveWorld.tsx`. The [Soul client's shoot command](https://github.com/soulsimulation/soul/blob/main/src/shoot/shoot.mjs) reads it. |

## What the page owns

The page is everything round the picture. It decides *what* to look at; the camera decides *how*.

| Concern | Where |
|---|---|
| Which world's public stream feeds the picture | `apps/web/src/useSouls.ts` selects the v2 reader in `apps/web/src/v2-engine/use-v2-souls.ts` for listed worlds. |
| When a v2 world's stream starts loading | with the page's first phase (`apps/web/src/early-entry.ts` calls `v2-engine/early-stream.ts`): the reader's worker and `/v1/scene` leave then, and `use-v2-souls.ts` takes the worker with what it has read so far |
| The list of Souls, and each Soul's id, name and take entity id | the `Souls` object `useSouls` returns (`conn.replica.souls`, filled for v2 at `use-v2-souls.ts` line 81) |
| Selecting a Soul, and asking the camera to follow it | the card's Follow button (`apps/web/src/SoulCard.tsx`, `camera.follow`), Explore's search, `follow-soul-request.ts` (the Shell asks the viewer to follow a newly approved Soul) |
| The commands the page may give the camera | `WorldViewerHandle` in `apps/web/src/WorldViewer.ts`: `setCameraMode`, `flyToSoul`, `selectSoul`, `canFollowSoul`, `framePlace`, `frameLocation` and the rest. These are presentation only. |
| The camera's controls and help on screen | `apps/web/src/ViewerFrame.tsx` |
| Labels, speech, cards over bodies | `LiveWorld.tsx` (labels and the speech layer, which read the same frame as the camera) |
| Whether speech is shown as subtitles or as bubbles (the camera menu's Conversation; Automatic: subtitles while Broadcast or Follow has the camera, bubbles in Free) | `apps/web/src/subtitles.ts`, `Subtitles.tsx` |

## How the old page's camera reads the new engine's bodies

The camera never talks to the new engine. It reads the same frame of take entities that the renderer draws, and the
v2 adapter turns the engine's public stream into that frame's input.

1. **The stream.** A served v2 world writes its public stream as files under `views/`. The page's inline config
   names that folder (`__simConfig.v2Stream`), which switches `useSouls` to `useV2Souls`.
2. **The reader.** `apps/web/src/v2-engine/bridge.ts` starts the stream's reader in a worker
   (`apps/web/src/v2-engine/source/worker.ts`, on the replica WASM). For each part it played, the reader posts the changed nodes,
   every motion sample, what was said, and the move records (`source.ts`, `PartRec`).
3. **Bodies in the world frame.** The bridge places each body's samples in the world frame, composing parents and
   slots (`Bridge.sample`). It records a seat or bed posture (`take-bodies.ts`), held things, speech
   (`take-speech.ts`) and gestures (`take-gestures.ts`). A body in a frame the public copy cannot place is hidden,
   never moved.
4. **Takes.** `apps/web/src/v2-engine/takes.ts` (`chunkOf`) turns those samples into one-second `mars-take/4`
   chunks, the format consumed by the retained page renderer and camera. Each tick carries the body's position,
   heading (from its motion),
   its activity (walk, idle, sit, lie or a gesture), its speed, seat height and hand prop. A single-Soul held thing
   has the body as its native parent; the adapter currently selects a stand-in prop from its kind name
   (`take-bodies.ts`, `propOf`), rather than carrying the exact object's shape and hand-slot pose through the take.
   A held book's `read` form selects the two-hand reading pose until its run ends. A crew-carried load has the
   carry node as its native parent, in nobody's hand slot (`v2/crates/sim/src/activity/carry/mod.rs`).
   `take-parts.ts` draws that load separately; `chunkOf` does not yet feed the carriers' hand targets or grip frames.
   Neither parenting relationship alone proves final-draw contact.
   An empty boat drifts a little about its mooring on the page alone. When the world begins to move it, the page draws it
   and its riders beside the world's place by that drift (up to 6 m on open water) and lets it go over two seconds, or a
   second for each metre (`WorldEntityLayer.ts`, `setOff`): a listed stand-in, for the world says nothing of the drift.
   A body in a place of a thing is drawn moved as that thing's own drawing moves (`drawn-frame.ts`: a boat's bob, a
   see-saw's plank). It comes into that motion from the start of sitting down to its contact, and out of it from the start
   of getting up to its contact, by the world's record of the move. Where one part of the thing carries the seat (the
   plank), the body's feet stay on the ground the thing stands on, however low the seat goes: the shins swing out ahead.
   **Stand-ins:** how the way in and out is eased, and where the feet are then.
   A chunk is built only once
   the world is past its end, so a body is never pushed past its newest sample.
   A thing on a course (a balloon, a punt) is in the chunks too (0.135 K4): a `vehicle` record with a `carrier`,
   under the page's id for that thing, where the replica's `courseAt` has it at each tick. The page's own layers draw
   it (the entity layer moves a god's balloon to it); the take only lets the camera follow it and frame a ride with it.
   A body in its slot rides with it, standing, activity `ride` (hands on the rim), which Broadcast scores as riding.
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
5. **The frame.** `LiveWorld.tsx` reads the chunks (`liveChunks`, line 763) and samples them at the depicted
   tick (`sampleTake` in `mars/viewer/engine/take/replay.ts`). It keeps the result as
   `shown.current.entities` (line 951): a position `p` and heading `yaw` for each take entity.
6. **The camera.** For each Soul, `LiveWorld.tsx` looks up its entity in that frame (`at.entities[soul.entityId]?.p`,
   line 995). For the Soul being followed, that position is the focus (line 1019). Follow's planner reads it, and the
   Soul's next second, from the chunks (`camera/follow-page.ts`). The old Follow, which carries the view after the
   viewer's drag or zoom and with `?camera=old`, aims one metre above it (line 1054): `WorldFollow` chooses the shot, and
   `WorldFollowMotion` carries the camera there. While its Soul rides (its activity is `ride`, or it stands in a ride
   carrier's basket), the aim tracks it without lag and `WorldFollow.riding` keeps the camera outside the vehicle: at
   least `RIDE.distance` out and between `RIDE.pitch` and `RIDE.top` above the rider, never in or under the vehicle,
   which is camera-transparent. Broadcast reads its subject's position from the same frame (line 990).

So the camera sees a v2 body exactly where the page draws it, at the same tick. It follows the page's take entity
(`soul.entityId`, which `bridge.ts` derives from the v2 node id), never a v2 node directly, and it needs nothing from
v2 beyond what the takes carry.

## How the old page draws a world from the new engine's stream (0.135 W2)

A moved world's ground, buildings and things are drawn by the entity layer (`WorldEntityLayer.ts`) from the snapshot its
old world published (`snapshot.json`, `v2/docs/cutover.md`). A world with no such snapshot (one made on the new engine),
or any v2 world opened with `?scene=stream`, is drawn from its stream alone: `v2-engine/source/stream-scene.ts` builds the
layer's snapshot from the stream's first copy of the world (the open ground's terrain tiles and ground palette, field 103, so a
Mars camp's floor is desert and not the default grass; waters; and each imported
thing at its world pose with its library def, or the world's own def, which the open ground keeps once (import-eden's field 102),
and its def's params, field 19), and the layer takes it through `scene-offer.ts`. A rowing punt (on a course, no library
def) is drawn by the takes as today's `rowing-punt` fixture (`takes.ts`). A floating boat is drawn lower than the world
has it, by a third of its own hull (`gen-mesh/afloat.ts`): a stand-in, as the world has no draught. The page's layout then falls back to a plain
field (`LiveWorld.tsx`, a 404 from `/v1/scene` on a v2 page). What the stream does not carry is drawn plain: from a world
imported before W3 (no field 19), a def's params beyond a building's size and storeys take the def's defaults; a def
neither the library nor the stream has (a world imported before field 102) is drawn from the thing's solids as boxes, and
`window.__soulsStreamScene.plain` lists each such case.

A thing placed while the world runs (a creator's, or one a Soul makes) is drawn by `creator-kinds.ts`: by a creator's
own kind, else the def the world's own things of its kind have, else the library def named like its kind, else its
entry's own shape (`looks.shape`, in its state: the parts its `when`s pick and its looks table moves), else a box the
size its entry gives (`take-parts.ts`, from `source/kind-bounds.ts`, which the build fills from `content/kinds`; the
shapes come in one data file beside the bundle, `KIND_LOOKS_URL`, fetched once, and replace the boxes when it lands).

A building plan is not drawn for viewers (#5508). A kind is a plan when a place in its entry's slots lists `joins` that
name another place of the same entry (`plan-entry.ts`); its name and tags play no part. Its marks, its frame and its
bounds box are left out, and the parts in it are drawn in their places. A plan with its own model or kit parts
(`geometry.parts`) is still drawn. The frame, marks or box is drawn as usual while the creator has God Mode's Build open,
because Build picks a thing by what is drawn (`CreatorKinds.showPlans`).

A thing's state (a fire lit or out, a lamp on or off, a door open, a basket's fruit) is its node's kind state fields,
by number. `world-state.ts` names them by the thing's entry (`kind-state.json`, a second data file the build writes
from `content/kinds`: each kind's fields, numbers and defaults; a field the node never set is its default) and gives
them to the thing's def by the def's own keys (`drawnState`: a key the def has; a burning or running bool by the def's
own name for it, so an entry's `lit` is an older def's `on`; a lamp's `level` as its `on`). Each change is one
`world-diff` the layer applies when the picture reaches the part that made it. A thing drawn from the stream holds
no state, and its looks read a missing key differently (a kit part's `when: on` hides, a light shines), so each thing
gets its state explicitly once. The layer's lights and glows go out for `on: false` or `lit: false`. The world starts
the way today's world was captured: import-eden seeds each thing's entry fields from the exported state (a lamp that
was on is on, a burning fire is lit), so the page does not darken an imported world.

A click on a thing or a sign opens its card, in the panel a Soul's card uses (`ThingCard.tsx`; `thing-facts.ts` has what
it says). The mouse finds the thing by the entity id on what is drawn, and by `EntityInstancer.copyAt` for one of many
copies in a single mesh; that id is the stream's node (its origin, or `entityId` of its id). The card says the name its
creator gave it, else its kind's; the one line its entry has for people (the text its `card.text` names: `kind-cards.json`, a data file the
build writes from `content/kinds`, fetched with the first card; a creator's own kind is read from its definition in the
stream); its creator's description; and the words on it in full, as plain text. An entry's words show only where they
stand open to read (a face shows them; or it has no face and its look is tagged as a sign, board, notice, note, poster or
page): a letter's or a closed book's do not. The card leaves the camera and the followed Soul as they are, a drag opens
nothing, and a tap on a phone that follows a Soul still only lets the camera go; there a long touch opens the card. The card
opens `CLICK_PIVOT_DELAY_MS` after the click, and the next press takes it back (`WorldHover.click`), so a double-click and a
double-tap fly as before. The name and ring under the mouse show for a thing of at most a person's size, a sign, or a thing
with places to use. The card stands over a Soul's card, which comes back when it closes (`thing-panel.ts`), and never takes
the account panel's place.

A crew-carried load rides the carry node's motion samples. `take-parts.ts` samples its position for the requested
page time and passes it through `creator-kinds.ts` and `world-state.ts`. This currently runs on the 200 ms poll in
`use-v2-souls.ts`, followed by the entity layer's ordinary world-diff easing (`WorldEntityLayer.ts`); it is not yet a
per-frame load pose on the bodies' clock. Its turn is inferred from travel rather than a consumed full sampled
quaternion. A lifted or set-down load keeps its old record until the page reaches the end of that part. The page's
rewind draws a carry from its own window's record of the holds (`history-feed.ts`): the load, the carriers' hands, and the
way the world has each of them turned (`pastCarries`, `carry-page.ts`). Live and in a rewind a carrier's arms go over to
its hold in the 0.3 s before it begins, and back in the 0.3 s after it ends (`EASE_US`, `recorded-carry.ts`); while the
world says a hand holds the load, it is on it. The camera must not hide what is left of these gaps.

## The next look: its switch and its record

How a world is lit and shaded is being improved in many small pieces (#9588). They share one switch and one record, in
`apps/web/src/rendering/look/`; its `index.ts` says how to add a value, a material patch or a per-frame feature.

- **Switch.** `?look=next` turns the next look on, `?look=off` turns it off, and otherwise the world's own `on` in
  `worlds.ts` decides. No world has it on. `?look=flat` still drops today's look pass too. With it off, materials keep
  their own shaders and a frame costs one check. A computer without a graphics card (the processor draws) has what the
  phones have, which is nothing where they have no part of their own; `?look=next` still turns it on there. A `?shot`
  page can switch it, or try other values, without a reload: `window.__soulsLookNext`.
- **Loading.** The look's code is a chunk of its own, fetched only by a page that wants the look; the scene's first link
  waits up to 3 s for it, and if it does not load the page goes on without the look. `first-load.ts` is the part
  everybody downloads, and the only file of that folder that other page code may import values from.
- **Record.** Every tunable has a neutral default in `groups/`, one file per feature; a world's own values, and what they
  apply to (which materials are glass, which things are lamps), are in `worlds.ts` under its world id. A value may differ
  on phones.
- **Work on the drawn picture.** A feature can also work on the finished scene (`registerLookPass`): it gives light to
  add, or says how much of the light from the sky and from bounces is left. While one wants to run, the scene is drawn in
  half-float and the tone curve comes once, at the end (`scene-passes.ts`). While none does, the page draws as it did.
  Soft darkening where things meet is the first (`groups/occlusion.ts`). Passes run on laptops and desktops only.
- **What it may cost.** A steady 30 frames a second in total at 1920x1080 on an ordinary laptop of the last three to
  four years. A phone gets no added pass, texture lookup or triangle. Cost is read with the switch off and on in one page
  run ([look proof](../testing.md#look-proof-matched-frames-and-frame-time-9590)).
- **Its size.** The look's file has its own line in `tools/test-harness/bundle-budget/baseline.json`. A pull request that
  grows it by 10% or more sets that line to what its build measures, in a commit of its own that says why.
- **Known gap.** A phone's first still picture (`early-render.ts`) is drawn without the next look. It matters only once a
  world has it on by default.

## What follows from the boundary

- A body that jumps on screen jumps for the camera too. Fixes belong in the adapter (`bridge.ts`, `takes.ts`) or in
  the engine, never in the camera.
- When the world's stream goes quiet, no new chunk is built, so the picture and the camera hold the last frame. The
  page shows "This world's stream is not available right now". The quiet-world bug, where a world's last line does
  not arrive (lane C), sits on this same path. A reader that is behind and playing the parts it missed says how far
  behind it is as it goes, and the page shows "Catching up with this world." instead (`stream-health.ts`).
- Following a Soul needs it to have a body in the depicted frame (`canFollowSoul`). A Soul whose body the public copy
  cannot place is not followable until it can be placed again.
