# The automatic camera as built

How the page's two automatic cameras, Broadcast and Follow, choose and film their shots, for whoever has to change them.
Checked against the code of 27 December 2026; code wins where they differ. A name in capitals is a constant in the file
named beside it. Paths without a folder are under `apps/web/src/`. The camera only observes: it reads the frame the page
draws and moves nothing in the world ([the camera and the page](../architecture/camera-and-page.md)).

## What the owner decided

- **One lens a shot.** It is chosen on the cut and stands until the next one. No vertigo effect (the camera moving one
  way while the lens goes the other).
- **Pace follows what happens.** A still scene changes its picture often, an eventful one keeps it longer.
- **Follow stays as it is.** A change for Broadcast goes behind `direct`, the planner's word for Broadcast's frames.
- **Pictures and the owner's eye decide**, never numbers alone. Numbers choose what is worth filming.

## From the world to a picture

Broadcast runs in each page, from the drawn frame and the world's public facts. The world publishes nothing for it and
nothing goes back. Its seed is the time the page loads (a take may give one), so two viewers see different cuts.

1. `v2-engine/source/` reads the public stream; `camera/stream-tap.ts` hands the same messages to the camera.
   `camera/world-facts.ts` keeps activities, rides, floors and who does what since when (`camera/happenings.ts`). `camera/space-map/` keeps what is solid.
2. `LiveWorld.tsx` calls `WorldBroadcast.sample` each frame. Only bodies a Soul plays are filmed (`isSoul`, `withSouls`),
   and one whose figure is not loaded yet waits (`camera/broadcast-opening.ts`: `FIGURE_WAIT` 20 s, `FIGURE_ALONE` 3 s).
3. For each half second of the world's time the director chooses: a Soul, several Souls, a ride or a view
   (`camera/directors/newsroom.ts`). Until the page has the world's facts, and while it plays the past, `WorldDirector.ts` does.
4. `WorldBroadcast.ts` picks the path (`ROUTE`): the planner for Souls, the ride shot, or the tour for a view.
5. For Souls, `camera/broadcast-page.ts` (`BroadcastStage`) asks `camera/broadcast-sequences.ts` for the beat: whom, how
   large, which move. `camera/planner/planner.ts` finds a place for it on the space map and `camera/executor.ts` carries
   the camera there, by a move or a cut.
6. `Lens` (`broadcast-sequences.ts`) sets the lens on the cut; `camera/broadcast-moves.ts` adds the pan.
7. `broadcast-empty.ts` looks at what is drawn. A picture with nothing to see is left, and the director is told.
8. The framing goes into the rundown, which is the director's memory.

| Also | Where |
|---|---|
| Rooms: where the camera stands, how wide it looks | `camera/interior.ts` (`INTERIOR.direct` is Broadcast's, the rest Follow's) |
| A move round a group, where it has room | `broadcast-tracking.ts`, asked by the first beat (`SEQUENCES.round`) |
| The views: named places, an aerial over each cluster of Souls, the world itself | `camera/broadcast-views.ts`, settlements in `camera/places.ts` |
| The moves over a view | `WorldTour.ts`, `broadcast-horizon.ts` |
| The ride shot | `WorldBroadcast.ts` (`riderPose`, `RIDER_DISTANCE` 14 m) |

## Whom the director chooses

`camera/directors/newsroom.ts`, numbers in its `RULES`. `camera/directors/scenes.ts` says what goes on, from the world's own
facts and with no list of kinds.

- **Lively or still.** A scene is lively while somebody in it speaks, walks, rides or moves with more than their eyes, or
  something begins or ends there, and for 8 s after (`silent`). Everything else is still, whatever its Souls have joined.
- **A lively scene** is stayed with for 25 to 60 s (`stay`), and left for its end or for one worth clearly more.
- **A still scene** is left 8 to 13.5 s after anything last happened in it (`still`), and after 6 s (`least`) as soon as
  another is lively. One that comes to life on screen is stayed with from then on.
- **A pause in a talk** is no end of it, on screen or elsewhere: a talk goes on for 20 s after its last word (`pause`), 30 s
  where nobody else does anything (`answer`). The next line is waited for, with another of them in front after 8 to 13.5 s.
- **Several talks at once:** the one that has been silent longest speaks next. The camera goes there after a line, once it
  has stood for 8 to 13.5 s, or where a line has just begun, so it is there before the next one. A talk whose answers come
  at once is stayed with.
- **A slow talk beside other work** is one stay, however many pictures its pauses have. When its time is up it is left just
  after a line for who works or dances elsewhere, and come back to before the next one.
- **Nobody is left in the middle of a line**, but for something worth twice as much (`big`), or 100 s into the scene (`last`
  and `ends`: 90 and 10 s).
- **A ride** has one long picture. It is left after its time like any other scene, also for people who only stand or sit;
  with nobody else there it goes on from another side.
- **Next** comes a lively scene, first one where a line has just begun, then the talk silent longest, then one in which something
  happens at that moment; several Souls before one, but who has
  done something for four minutes unseen before a group seen already. The draw is seeded, among scenes nearly as good as the best.
- **Nothing lively anywhere.** Souls not seen for a minute, a view now and then, the same Souls from another side
  (`camera/directors/side.ts`). Never the same picture twice in a row.
- **The viewer's own Souls** come first only where two scenes are as good as each other.
- **How it is covered.** The whole group, then from near who speaks or acts at that moment, then the whole group again
  (`stays` in `camera/broadcast-sequences.ts`). A picture from near that shows no face is not made. While something goes on
  a picture of several stands 30 s, and up to 4 s more till a line is over (`STANDS`, `PAUSE` in `camera/directors/lively.ts`);
  a side already shown is not gone back to for a minute.
- **Before a cut** to other Souls the new picture is looked at against what is drawn, about 1 ms a frame for at most 0.3 s
  while the old one stands (`BEFORE` in `WorldBroadcast.ts`). One that something covers is not taken.

### The director before it

`WorldDirector.ts`, four times a second: `?director=today`, and wherever the page has no facts of what it shows.

- **Worth.** A paired gesture 10.5, a conversation 10 (12 within 10 s of a line), a talk circle or a presentation 9, a
  game, a dance together, a ride or an arrival 8.5, speaking alone 7, doing something 6, resting in company 4, walking
  1.5, idle 0.5, asleep 0.3 (`activityScore`, `candidates`). Something new gets 4 more. Under `LANDMARK_SCORE` (2.5)
  nothing is going on, and views and turns begin.
- **Draw.** A seeded draw among those within `BAND` (20 %) of the best; who, where and how was shown in the last `NOVELTY`
  (90 s) weighs less.
- **Holds.** `MIN_HOLD` 8 s to `MAX_HOLD` 24 s, a conversation 12 to 36 s, a view `LANDMARK_HOLD` 14 s; a first framing at
  most `HOLD_LIMIT` 28 s. No cut within `MIN_CUT` (6 s) of the last, whatever made it.
- **No repeats.** No return to the same Souls within `RETURN` (120 s; the viewer's own 60 s) unless something new
  happened, no third shot in one 20 m place (`PLACE_RUN`). A bound gives way only when nothing else is left (`allowed`).
- **Rides** take at most `RIDE_SHARE` (25 %) of a minute.
- **The viewer's own Souls** are a lean in the draw, never a lock (`MINE_LEAN`), with a look at each every `MINE_EVERY`
  (180 s) and at most `MINE_CAP` (35 %) of the air time.
- **Opening.** A view for `OPENING` (7 s); skipped at night when Souls are there, and by day when no Soul awake is near
  the view. A phone films its first built picture instead (`firstShot` in `WorldBroadcast.ts`).
- **Nobody doing anything.** Views, and after each a walker's turn (`castTurn`). By night, or in a world with one view, a
  Soul who stands idle has a turn too (`idleTurn`), a sleeper only when nobody there is awake (by day at most one every
  `SLEEPER_EVERY`, 28 s). By night only views with a Soul within `VIEW_NEAR` (30 m) are shown, if any has one.
- **Never nothing.** While somebody awake is there, something is shown (`always`). A choice nothing films for `STAGE_WAIT`
  (3 s) is dropped for the next.

`?director=stories` puts Souls together first (`camera/broadcast-interest.ts`, `camera/broadcast-events.ts`): activities
and forming crowds, then a Soul and a thing it changed, then a thing alone; 60 to 70 % of the air time for the first
(`FLOOR_LOW`, `FLOOR_HIGH`), and no view while Souls act. `?director=today` has none of these.

## How a choice is covered

`SEQUENCES` in `camera/broadcast-sequences.ts`. W is the whole group, M a Soul at 25 to 60 % of the height, C head and
shoulders.

| Several Souls | Seconds | One Soul | Seconds |
|---|---|---|---|
| establish: W, or a move round three or more | 6 to 10 | soul: M | 8 to 14 |
| medium: M, a pan across them | 8 to 14 | act: C, once it does something | 6 to 10 |
| close: C on who speaks or acts, to the end of the line | 6 to 10, at most 30 | thing: W, with what it uses, from another side | 8 to 14 |
| cutaway: C on a listener | 4 to 6 | place: W, what the change lit or opened (stories only) | 5 to 8 |
| angle: M, from another side | 8 to 14, then the close again | | |

A step whose facts do not hold is skipped, never waited for. The table still names push-ins and pull-outs; they open at
the size they would have ended on, and only the pan is made. On a still medium, a walker is travelled with (beside, before
or behind it, as there is room), and a Soul that stands may get one slow arc round it (`trajectory`, `TRAJECTORY` in
`camera/broadcast-programme.ts`).

## Rules that bind

| Rule | Held by |
|---|---|
| The lens stands from cut to cut. The one exception: a wide lens brought into a room closes, at 2.5° a second | `Lens`, `ZOOM.soft` in `camera/broadcast-sequences.ts` |
| Within a shot the distance stays 0.7 to 1.6 times that at the cut, never under 2.2 m | `KEEP.least`, `most`, `near` in `camera/planner/planner.ts` |
| Round a Soul that stands the camera stands: no move over 0.6 m but out of a bad picture, to a close, or as a beat's one arc, at most 0.45 m a second | `KEEP.rest`, `pace` |
| A beat that wants another picture gets a cut 20 s after the last one; 30 s where something goes on; 45 s where two or more faces are seen as well | `KEEP.still`, `KEEP.stay`, `FACES.stay` |
| A bad picture is left early: the Soul too large or too small for 1 s, 6 s after the last cut; under a third of the size asked for 6 s, 8 s after it | `KEEP.big`, `tiny`, `wrong`, `gap`, `dim`, `dimGap`, `small` |
| A picture with no face for 4 s is left for one with a face, 11 s after the last cut (20 s where something goes on) | `FACES.gone`, `again`, `lively` |
| Nobody stands before the Soul a shot is about | `FRONT` |
| Nothing drawn stands close before the lens where a shot begins | `OPEN` |
| Souls out of the camera's reach (about 17 m) are cut to, not travelled to | `REACH` |
| People fill 20 % of a wide's height, 27 % where something goes on, 42 % of a medium, 80 % of a close | `SHARES` in `camera/broadcast-moves.ts` |
| Once over 35 % of the last 30 shots are wides or views, a group's wide is taken as a medium | `WIDE_CAP`, `WIDE_WINDOW` in `camera/broadcast-wides.ts` |
| No framing past 25 s without a new beat; three or more Souls whole every 40 s | `SEQUENCES.hold`, `whole` |
| In a room: at eye height (1.55 to 1.9 m), at most 5 m off, a lens of at most 58° | `INTERIOR.direct` in `camera/interior.ts` |
| Left as empty: nobody to be seen (4 s); something near fills the frame, the Soul is hidden, or a blank wall (2 s); a cover before the Soul (3 s). But for the first, not filmed from that place again for 60 s | `EMPTY` in `broadcast-empty.ts` |
| That look costs rays, so it runs only while the page keeps time (95 % of its pictures within 33 ms) | `PACE` in `broadcast-empty.ts` |
| A view's next move glides only where it begins under 40 m away and under 65 % of the way to its target; else a cut | `NEAR`, `NEAR_SHARE` in `WorldTour.ts` |
| One cut clock for every path | `cutClock` in `WorldBroadcast.ts` |

## Channels, subtitles and the viewer's own camera

- **Channels** (`scenes-load.ts` loads `scenes.ts` once the world stands). Every Soul is in exactly one scene
  (`scene-channels.ts`). While Broadcast runs, ← and →, a sideways swipe, or the line under the camera button and its list
  go to another scene (`scene-press.ts`, `SceneLine.tsx`), and Broadcast stays there (`scene-stay.ts`, `scene-hold.ts`)
  until "Back to automatic", or 8 s after the scene has ended (`BACK_AFTER_MS`). A shot is held 15 to 60 s there (`HOLD`).
- **Subtitles** (`subtitles.ts`, `Subtitles.tsx`). Automatic shows them while Broadcast or Follow has the camera and
  bubbles in the free one; the choice is in the camera menu.
- **Taking over.** A drag, a zoom or any other move key gives the viewer the camera where it stands (`WorldRtsCamera.ts`).
  Its lens goes back to 45° in 0.8 s (`camera/free-lens.ts`). What a press meets is what a drag turns round; a double click
  goes there (`camera/landing.ts`) or into the building (`camera/enter-building.ts`).

## Follow

Follow films one Soul the viewer chose, with the same planner and rig in its own instance (`camera/follow-page.ts`).
About 240 candidates a decision are scored on the space map, a successor is always ready, and a shot is left before it
fails. It makes at most two cuts a minute, 8 s apart (`MOTION.cutsPerMinute`, `cutGap` in `camera/executor.ts`). `KEEP`,
`FACES`, `FRONT` and `OPEN` do not touch it. A drag or a zoom hands the view to the old Follow (`WorldFollow.ts`) until
Follow starts afresh.

## Switches in the address

| Switch | What it does |
|---|---|
| `?director=today` | the director before the present one (above); to compare the two |
| `?director=stories` | that one with Souls together first (above) |
| `?shots=timetable` | Broadcast covers a choice by the older timetable, with zooms (`camera/broadcast-programme.ts`) |
| `?empty=keep`, `?empty=off` | an empty picture is measured and kept; or not looked for at all |
| `?camera=old` | the old Follow only; Broadcast is the same |
| `?steer=1` | a drag or a zoom in Follow steers the planner |
| `?camera-small=high` | the high view comes first in a small room |
| `?camera-seed=<text>` | the planner's seed, which breaks ties (not the director's) |
| `?camera-log=1` | keeps the camera log (`camera/log.ts`) and 20,000 frames of costs |
| `?camtrace` | records what the camera did in answer to the viewer's hand (`camera-trace.ts`) |
| `?track=<file>` | a planned camera track, or a named camera (`WorldShotTrack.ts`) |

## Measuring and filming a change

A page keeps `window.__soulsRundown` (one record a framing), `__soulsBroadcastCuts` (each change), `__soulsBroadcastCost`
(ms a frame), `__soulsBroadcastEmpty` (what the look at the picture found) and `__soulsBroadcastLog` (what was refused,
and why).

```sh
# the tests beside the file you change, then the types
node --test apps/web/src/camera/broadcast-sequences.test.ts && pnpm typecheck
# a busy half hour of a local Eden with scripted minds, as a recording
node tools/camera-reel/busy/busy.mjs a --out .local/busy/A
# many viewings of a recording in Node, no browser: who was shown, when, for how long
node tools/camera-reel/replay/recording.mjs --history .local/busy/A/world/world/history --from <ISO time> --minutes 10 --pkg <replica package> --out .local/busy/A.rec
node tools/camera-reel/replay/contest.mjs --rec .local/busy/A.rec --name "Eden, busy A, 16 Souls" --out .local/busy/contest --directors today --code "mine=<checkout>"
# the same minutes on film, one picture every 2 s, and two directors as A and B without their names
node tools/camera-reel/films/film.mjs --recording .local/busy/A --from 0 --to 90 --hour 12:00 --out today.mp4
node tools/camera-reel/films/film.mjs --recording .local/busy/A --from 0 --to 90 --hour 12:00 --query director=stories --out stories.mp4
node tools/camera-reel/films/sheets.mjs --film today.mp4 --out sheets --cuts
node tools/camera-reel/films/pair.mjs --first today=today.mp4 --second stories=stories.mp4 --out pair
# one staged scene and its rundown's numbers
node tools/camera-reel/run.mjs --scene broadcast-live-eden --variants new
```

The guides: [recordings](../../tools/camera-reel/busy/README.md), [viewings](../../tools/camera-reel/replay/README.md),
[films](../../tools/camera-reel/films/README.md), [staged scenes](../../tools/camera-reel/README.md).

- The replay draws nothing: walls in the picture, backs and empty pictures show only on film. The whole score is a hint.
- `film.mjs --build <built page>` films another build. `pair.mjs` takes two directors of one build only; films of two
  builds are looked at side by side, by eye.
- A film is kinder than live: a steady 32 pictures a second, nobody signed in, no interface in the picture.

## On the way

Not in main; an issue number is no promise.

- A world opens on its heart (#11376), and the camera travels once, slowly, from there to the first scene (#11377).
- The director `newsroom`: it stays while a scene develops and cuts for a reason (#10945). The owner has approved its
  pace; it is to become the default, and the switches of those that lost go (#10948).
- The camera on whoever speaks (#10938, second part).
- Outdoors, one good place for a group that stands or sits together (#11109).
