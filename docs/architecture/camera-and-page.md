# The camera and the page

What the page's camera owns, what the page around it owns, and how a body that the engine (`v2/`) moves gets from the
world's stream into the picture. How people are drawn is in [How the page draws people](people.md); how Broadcast and Follow
choose their pictures is in [The automatic camera](../design/auto-camera.md). Paths are from the repository root.

## The rule

The engine owns where every body and thing is. The camera only observes: it reads positions from the frame the page
draws and moves nothing in the world. The viewer handle says so in its contract: "Commands never steer or pause the
world" (`apps/web/src/world/WorldViewer.ts`, `WorldViewerHandle`). The same rule is in `AGENTS.md` under the engine
invariants: renderers, pose adapters and cameras observe state and never own a second movement path.

## What the camera owns

The camera is the viewer's eye: its position, its aim and how it gets from one shot to the next. Nothing it does goes
back to the engine.

| Concern | Where |
|---|---|
| The three modes: `broadcast`, `manual` (orbit, or free with WASD), `follow`. A page opens on Broadcast and stays there until the viewer changes it (a world with no Souls too: Broadcast shows its town views; #7530) | `apps/web/src/camera/WorldBroadcast.ts` (`WorldCameraMode`), switched in `apps/web/src/world/LiveWorld.tsx` |
| Broadcast: what to show (a Soul, several Souls, a town view) and for how long | `apps/web/src/camera/WorldDirector.ts`, asked by `apps/web/src/camera/WorldBroadcast.ts`; [as built](../design/auto-camera.md) |
| Broadcast: filming a Soul or a scene (one path: the planner, beat by beat; the lens is chosen on the cut and stands until the next, #11216) | `apps/web/src/camera/broadcast-page.ts`, `camera/broadcast-sequences.ts`, `camera/broadcast-moves.ts`, over the planner in `camera/planner/`; indoors `camera/interior.ts` |
| Broadcast: leaving a picture with nothing to see | `apps/web/src/camera/broadcast-empty.ts` |
| Broadcast's scenes as channels: ← and →, a sideways swipe or the line under the camera button choose a scene, and Broadcast stays there until "Back to automatic" or the scene's end (#10946) | `apps/web/src/camera/scene-channels.ts`, `scene-press.ts`, `scene-stay.ts`, `scene-hold.ts`, `SceneLine.tsx`, loaded by `scenes-load.ts` |
| Broadcast: the ride shot and the town views | `apps/web/src/camera/WorldBroadcast.ts` (`riderShot`, `tourShot`), `apps/web/src/camera/WorldTour.ts` |
| Follow (the default): choosing and holding the shot round one Soul, a ride, a room | `apps/web/src/camera/follow-page.ts` over `camera/planner/` (planner, shots, subject), `camera/executor.ts`, `camera/world-facts.ts`, `camera/rides.ts`, `camera/interior.ts`, `camera/space-map/` |
| A drag or a zoom in Follow: today it hands the camera to the old Follow until Follow starts afresh; with `?steer=1` (off by default, #5389) it steers the planner instead: the hand's bearing round the Soul and distance are set at once and preferred until Follow starts afresh | `onUserInput` in `LiveWorld.tsx`, `handTakes` and `NewFollow.steer` in `camera/follow-page.ts`, `FollowPlanner.steer` in `camera/planner/planner.ts`, `HAND` in `camera/planner/shots.ts`, `steerFollow` in `camera/stream-tap.ts` |
| The old Follow (`?camera=old`): candidates round one Soul, eased to the best | `apps/web/src/camera/WorldFollow.ts` (`FOLLOW_MIN`/`FOLLOW_MAX`, `SPRING`, `DWELL`, `RIDE`), `apps/web/src/camera/WorldFollowMotion.ts`, `apps/web/src/camera/camera-spring.ts` |
| The stream handed to the camera (Follow's and Broadcast's planner, and the camera log) | `apps/web/src/camera/stream-tap.ts` |
| Manual camera: drag, wheel, pinch, keys, double-click to go into a building or out of it (`apps/web/src/camera/enter-building.ts` chooses the room, the place and the way: through an open door in the light, else by a short dark) or to land at a person's height before a place (`apps/web/src/camera/landing.ts`) | `apps/web/src/camera/WorldRtsCamera.ts`, `apps/web/src/touch/WorldTouchFree.ts`, `apps/web/src/camera/WorldNavigation.ts` |
| Manual camera: how fast the keys and the touch stick move it (walking pace at the ground, more with height over the land or an upstairs floor), its soft start and stop | `apps/web/src/camera/WorldCameraSpeed.ts` |
| Never below the ground; what may block a view (the roots a shot checks its sightline against) | `apps/web/src/camera/WorldCameraGround.ts`, `apps/web/src/camera/WorldCameraRenderRoots.ts` |
| The lens of the viewer's own camera: back to the page's 45° after Broadcast, in 0.8 s | `apps/web/src/camera/free-lens.ts` |
| Framing a named location (Explore) | `apps/web/src/camera/WorldPlaceCamera.ts`, `frameLocation` in `LiveWorld.tsx` |
| The first picture: a computer opens on the heart of the world and the camera goes from there to the first scene; a phone opens on a town view or on all there is | `apps/web/src/camera/arrival-shot.ts`, `camera/heart.ts`, `camera/first-move.ts` |
| A picture an agent asks for (a Soul's `shoot`, a creator's `look`): the camera on a named Soul, place or thing of a v2 world, on a `?shot=1` page | `apps/web/src/v2-engine/capture.ts` exposes `v2.capture` through `LiveWorld.tsx`. The [Soul client's shoot command](https://github.com/soulsimulation/soul/blob/main/src/shoot/shoot.mjs) reads it. |

## What the page owns

The page is everything round the picture. It decides *what* to look at; the camera decides *how*.

| Concern | Where |
|---|---|
| Which world's public stream feeds the picture | `apps/web/src/souls/useSouls.ts` selects the v2 reader in `apps/web/src/v2-engine/use-v2-souls.ts` for listed worlds. |
| When a v2 world's stream starts loading | with the page's first phase (`apps/web/src/start/early-entry.ts` calls `v2-engine/early-stream.ts`): the reader's worker and `/v1/scene` leave then, and `use-v2-souls.ts` takes the worker with what it has read so far |
| The list of Souls, and each Soul's id, name and take entity id | the `Souls` object `useSouls` returns (`conn.replica.souls`, filled by `use-v2-souls.ts`) |
| Selecting a Soul, and asking the camera to follow it | the card's Follow button (`apps/web/src/souls/SoulCard.tsx`, `camera.follow`), Explore's search, `follow-soul-request.ts` (the Shell asks the viewer to follow a newly approved Soul) |
| The commands the page may give the camera | `WorldViewerHandle` in `apps/web/src/world/WorldViewer.ts`: `setCameraMode`, `flyToSoul`, `selectSoul`, `canFollowSoul`, `frameLocation` and the rest. These are presentation only. |
| The camera's controls and help on screen | `apps/web/src/hud/ViewerFrame.tsx` |
| Labels, speech, cards over bodies | `LiveWorld.tsx` (labels and the speech layer, which read the same frame as the camera) |
| Whether speech is shown as subtitles or as bubbles (the camera menu's Conversation; Automatic: subtitles while Broadcast or Follow has the camera, bubbles in Free) | `apps/web/src/speech/subtitles.ts`, `Subtitles.tsx` |

## From the stream to the picture

The camera never talks to the engine. It reads the same frame of take entities that the renderer draws, and the page's
adapter turns the engine's public stream into that frame's input.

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
   chunks, the format the renderer and the camera read. Each tick carries the body's position, heading (from its motion),
   its activity (walk, idle, sit, lie or a gesture), its speed, seat height and what it holds: the world's own record of
   the thing, its place and turn in the hand (`apps/web/src/people/held-entry.ts`), so it is drawn as itself.
   `propOf` (`take-bodies.ts`) only names the pose for it. A held book's `read` form selects the two-hand reading pose
   until its run ends.
   A chunk is built only once the world is past its end, so a body is never pushed past its newest sample.
   A thing on a course (a balloon, a punt) is in the chunks too: a `vehicle` record with a `carrier`,
   under the page's id for that thing, where the replica's `courseAt` has it at each tick. The page's own layers draw
   it (the entity layer moves a god's balloon to it); the take only lets the camera follow it and frame a ride with it.
   A body in its slot rides with it, standing, activity `ride` (hands on the rim), which Broadcast scores as riding.
   What the page adds to a pose of its own is listed under [Stand-ins](people.md#stand-ins).
5. **The frame.** `LiveWorld.tsx` reads the chunks (`liveChunks`) and samples them at the depicted
   tick (`sampleTake` in `apps/web/src/replay/take/replay.ts`). It keeps the result as
   `shown.current.entities`: a position `p` and heading `yaw` for each take entity.
6. **The camera.** For each Soul, `LiveWorld.tsx` looks up its entity in that frame (`at.entities[soul.entityId]?.p`).
   For the Soul being followed, that position is the focus. Follow's planner reads it, and the
   Soul's next second, from the chunks (`camera/follow-page.ts`). The old Follow, which carries the view after the
   viewer's drag or zoom and with `?camera=old`, aims one metre above it: `WorldFollow` chooses the shot, and
   `WorldFollowMotion` carries the camera there. While its Soul rides (its activity is `ride`, or it stands in a ride
   carrier's basket), the aim tracks it without lag and `WorldFollow.riding` keeps the camera outside the vehicle: at
   least `RIDE.distance` out and between `RIDE.pitch` and `RIDE.top` above the rider, never in or under the vehicle,
   which is camera-transparent. Broadcast reads its subject's position from the same frame.

So the camera sees a body exactly where the page draws it, at the same tick. It follows the page's take entity
(`soul.entityId`, which `bridge.ts` derives from the engine's node id), never a node directly, and it needs nothing from
the engine beyond what the takes carry.

## How the page draws a world's ground and things

The entity layer (`WorldEntityLayer.ts`) draws a world's ground, buildings and things from a snapshot. A world made on
the engine has none, so `v2-engine/source/stream-scene.ts` builds it from the stream's first copy of the world: the open
ground's terrain tiles and ground palette, the waters, and each thing at its world pose with its library def, or the
world's own def, and that def's params. The layer takes it through `scene-offer.ts`. A world that was moved from the old
server and still has the files its server published (`snapshot.json`, `scene.json`; `oldViews`) is drawn from those, unless
the page is opened with `?scene=stream`. A rowing punt (on a course, no library def) is drawn by the takes as the
`rowing-punt` fixture (`takes.ts`). The page's layout falls back to a plain field (`LiveWorld.tsx`, a 404 from
`/v1/scene`). What the stream does not carry is drawn plain: params it does not have take the def's defaults, and a def
neither the library nor the stream has is drawn from the thing's solids as boxes; `window.__soulsStreamScene.plain` lists
each such case.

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
gets its state explicitly once. The layer's lights and glows go out for `on: false` or `lit: false`.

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

A load that is carried by one Soul or by several is drawn from the world's record of the carry. Each frame, live and in a
rewind, `carryPageAt` (`v2-engine/carry-page.ts`) gives the load's place and full turn and the carriers' hands at the moment
shown; nothing is inferred from travel (`take-parts.ts`).

## The next look: its switch and its record

How a world is lit and shaded is being improved in many small pieces (#9588). They share one switch and one record, in
`apps/web/src/rendering/look/`; its `index.ts` says how to add a value, a material patch or a per-frame feature.

- **Switch.** `?look=next` turns the next look on, `?look=off` turns it off, and otherwise the world's own `on` in
  `worlds.ts` decides (`LOOK_WORLDS` in `first-names.ts` says the same before that file is there). The site can switch it for
  everyone (`tools/world-launcher/look-switch.mjs`). `?look=flat` still drops today's look pass too. With it off, materials keep
  their own shaders and a frame costs one check. A computer without a graphics card (the processor draws) has what the
  phones have, which is nothing where they have no part of their own; `?look=next` still turns it on there. A `?shot`
  page can switch it, or try other values, without a reload: `window.__soulsLookNext`.
- **Loading.** The look's code is a chunk of its own, fetched only by a page that wants the look; the scene's first link
  waits up to 3 s for it, and if it does not load the page goes on without the look. `first-load.ts` and
  `first-names.ts` are the part everybody downloads, and the only files of that folder that other page code may import
  values from.
- **Record.** Every tunable has a neutral default in `groups/`, one file per feature; a world's own values, and what they
  apply to (which materials are glass, which things are lamps), are in `worlds.ts` under its world id. A value may differ
  on phones.
- **Work on the drawn picture.** A feature can also work on the finished scene (`registerLookPass`): it gives light to
  add, or says how much of the light from the sky and from bounces is left. While one wants to run, the scene is drawn in
  half-float and the tone curve comes once, at the end (`scene-passes.ts`). While none does, the page draws as it did.
  Soft darkening where things meet is the first (`groups/occlusion.ts`). Passes run on laptops and desktops only.
- **What it may cost.** A steady 30 frames a second in total at 1920x1080 on an ordinary laptop of the last three to
  four years. A phone gets no added pass, texture lookup or triangle. Cost is read with the switch off and on in one page
  run ([look proof](../testing/measuring.md#look-proof-matched-frames-and-frame-time-9590)).
- **Its size.** The look's file has its own line in `tools/test-harness/bundle-budget/baseline.json`. A pull request that
  grows it by 10% or more sets that line to what its build measures, in a commit of its own that says why.
- **Known gap.** A phone's first still picture (`early-render.ts`) is drawn without the next look, also in a world that has it
  on for phones.

## What follows from the boundary

- A body that jumps on screen jumps for the camera too. Fixes belong in the adapter (`bridge.ts`, `takes.ts`) or in
  the engine, never in the camera.
- When the world's stream goes quiet, no new chunk is built, so the picture and the camera hold the last frame. The
  page shows "This world's stream is not available right now". A reader that is behind and playing the parts it missed
  says how far behind it is as it goes, and the page shows "Catching up with this world." instead (`stream-health.ts`).
- Following a Soul needs it to have a body in the depicted frame (`canFollowSoul`). A Soul whose body the public copy
  cannot place is not followable until it can be placed again.
