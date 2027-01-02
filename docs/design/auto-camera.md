# The automatic camera as built

How the page's two automatic cameras, Broadcast and Follow, choose and film their shots, for whoever has to change them.
Checked against the code of 30 December 2026; code wins where they differ. A name in capitals is a constant in the file
named beside it. Paths without a folder are under `apps/web/src/`. The camera only observes: it reads the frame the page
draws and moves nothing in the world ([the camera and the page](../architecture/camera-and-page.md)).

## What the owner decided

- **One lens a shot.** It is chosen on the cut and stands until the next one. No vertigo effect (the camera moving one
  way while the lens goes the other).
- **One scene at a time.** Broadcast follows one eventful scene, what its people do and say, for 45 to 120 s, the longer the more social
  it is. Other angles inside it are fine. It does not try to show every conversation.
- **Follow stays as it is.** A change for Broadcast goes behind `direct`, the planner's word for Broadcast's frames.
- **Pictures and the owner's eye decide**, never numbers alone. Numbers choose what is worth filming.

## From the world to a picture

Broadcast runs in each page, from the drawn frame and the world's public facts. The world publishes nothing for it and
nothing goes back. Its seed is the time the page loads (a take may give one), so two viewers see different cuts.

1. `v2-engine/source/` reads the public stream; `camera/stream-tap.ts` hands the same messages to the camera.
   `camera/world-facts.ts` keeps activities, rides, floors and who does what since when (`camera/happenings.ts`; no
   choice of shots reads its starts and ends yet). `camera/space-map/` keeps what is solid.
2. `LiveWorld.tsx` calls `WorldBroadcast.sample` each frame. Only bodies a Soul plays are filmed (`isSoul`, `withSouls`),
   and one whose figure is not loaded yet waits (`camera/broadcast-opening.ts`: `FIGURE_WAIT` 20 s, `FIGURE_ALONE` 3 s).
3. `camera/one-scene.ts` says which scene is followed (below), and `scene-stay.ts` gives it to the director as its choice. While there is
   none, `WorldDirector.ts` chooses four times a second: a Soul, several Souls, a ride or a view (`candidates`, `choose`).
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
| The first picture of a world and the way from there to the first scene (not on phones) | `camera/heart.ts`, `camera/broadcast-opening.ts`, `camera/first-move.ts` |
| The views: named places, an aerial over each cluster of Souls, the world itself | `camera/broadcast-views.ts`, settlements in `camera/places.ts` |
| The moves over a view | `WorldTour.ts`, `broadcast-horizon.ts` |
| The ride shot: of a balloon and what is as big | `WorldBroadcast.ts` (`riderPose`, `RIDER_DISTANCE` 14 m) |
| The ride shot of a smaller thing (a bicycle, a boat): nearer by its drawn size, from where the face is seen, tried on the way ahead, never in a building or through its windows (the map's rooms); one that has stood for 3 s is filmed as anybody who sits | `camera/ride-near.ts` (`NEAR`) |

## The scene that is followed

One rule in one file, `camera/one-scene.ts` (numbers in `SCENE`), in every world, whenever somebody is awake. It chooses among the scenes that
go on, the same as the channels' (`scene-channels.ts`: every Soul is in exactly one).

| | |
|---|---|
| Which | The most eventful: some do something together and talk (4), do something together (3), talk (2), one is busy or speaks (1); only with none of those one who walks (0.5), some who are awake (0.3), one (0.2). Among equals first the one where more was said in the last half minute, then the one with more people |
| Who takes part | Who did something in the last 10 s or began a line in the last 20 s (`did`, `said`); in a thing done together everybody in it |
| How long | 45 s, and 15 s for each further one who takes part, 15 s for talk, 4 s for each line of the last half minute, up to 120 s in all. With nobody doing anything 75 s (`still`). With nothing else going on it goes on |
| When it ends sooner | Its people have parted (25 m, `beside`), gone or fallen asleep, for 5 s (`after`). A pause, however long, ends it only after its 45 s. Not one good picture of it for 6 s, from whatever angle (`EMPTY.give`): it is given up, and its people are not gone to for 90 s (`barred`). Who goes on together, on foot or in a boat, is the same scene; when only one of them is left where they were, it goes along with the others once the picture has stood 4 s and the line is said, after 12 s (`finish`) at the latest |
| The 45 s are for a scene where something happens | Or did since it was gone to: two or more together who talk or do something, or one who is busy. A pause in it ends nothing. One where nobody has done anything gives way after 10 s (`idle`) to who talks or does something together, and to one alone once they have been at something for 15 s; among idle ones a calm look of 75 s stays. One alone who is busy gives way after 30 s (`alone`) to some who have begun something together since, and talk |
| The one interruption | Five or more, twice as many as on screen, have just begun to do something together (`big`). Never because others begin to talk |
| How it is left | After the line that is being said and read, at most 12 s (`finish`) |
| What comes next | Whoever was shown in the last 3 minutes weighs less (`again`), and so does a place shown in the last 10 (`seen`); the same scene only when there is no other. One alone is gone to after 15 s at something (`steady`), not while it only walks by: what is on screen goes on, up to twice its time |

A scene that begins somewhere else (20 m and more) opens on one wide picture (`opens`, 8 s). Then the sequences below cut between the group, who speaks and who listens, a little slower (`SEQUENCES.followed`), and a face comes back after
14 s. Who has the floor of what they do is filmed as [such](#an-activity-that-one-has-the-floor-of). Who of the scene speaks beside them has the picture for a turn (`beside`). A scene that cannot be filmed as asked is tried with
another of its people, then shown plainly (`plainShot`); with no good picture from anywhere for 6 s it is given up. Who goes up or down a stair has one picture that stands for the whole way, from the foot, the landing or above, where one shows two thirds of it (`STAIR`). Whoever is on another floor than the one it is about is in no picture with them (`LEVEL`), and a picture that has just come stands 3 s (`EMPTY.stands`), one with nobody of them in it 1.5 s (`blank`), twice in 12 s at most. However long the scene, no picture of it stands longer than 28 s: after 23 s without a cut another place is looked for (`ANGLE`). A ride is shown from another side as soon (`RIDE_TURN`), where one is free and stays so; where none is, its side stays and it is asked again every 3 s. A page keeps what was followed, for how long, why it was left and
how many others there were in `window.__soulsScenes`.

With everybody asleep or nobody there, while the piece is still loading, and with `?director=stories`, the director's own rules hold:

## Whom the director chooses by itself

- **Worth.** A paired gesture 10.5, a conversation 10 (12 within 10 s of a line), a talk circle or a presentation 9, a
  game, a dance together, a ride or an arrival 8.5, speaking alone 7, doing something 6, a short
  move of the hands or a step up a ladder 4 (up to `HANDS_LINGER` 5 s between two counted in), resting in company 4, walking
  1.5, idle 0.5, asleep 0.3 (`activityScore`, `candidates`). Something new gets 4 more. Under `LANDMARK_SCORE` (2.5)
  nothing is going on, and views and turns begin.
- **A load in hand.** Who carries, lifts or places a load, by the world's record of the holds (`holding`), does something,
  on foot too, and is not left in the middle of it (`CARRY_HOLD` 45 s of one carry).
- **Nobody there.** While somebody awake does something or speaks, and up to `SOMEBODY_AT_IT` (40 s) after, a Soul asleep
  alone and a view with none of those near it (`VIEW_NEAR`) are no scenes. With everybody asleep or idle they are, as before,
  and so is any view where nothing else can be filmed (#11098). Nobody holds the camera by it: a ride whose share is used up
  makes room, after `HOLD_LIMIT` (28 s) without a cut whoever stands beside them counts again, and after `CARRY_HOLD` (45 s) any view.
- **Next to nothing there.** A view found in the world is measured by what stands in it: every built block as an upright board
  from the ground to its top, as the lens sees it (`fills`). One filled less than a quarter (`EMPTY_BESIDE`) of its settlement's
  fullest is not offered; what lies flat fills next to nothing. Each settlement's overview and views somebody named stay.
- **Nothing new.** An act that has gone on for `NEWS` (60 s) with nothing new to it is shown as a still scene is: 12 s from one
  side, then somebody else who is at something, or another side. While the same Souls at work stay on screen, a short look at
  something else is due every `BREATH_EVERY` (40 s), then back (#12035).
- **Draw.** A seeded draw among those within `BAND` (20 %) of the best; who, where and how was shown in the last `NOVELTY`
  (90 s) weighs less.
- **Holds.** `MIN_HOLD` 8 s to `MAX_HOLD` 24 s, one Soul who only stands there `STILL_HOLD` 12 s
  from one side, then whoever does something (a ride too whose quarter is used up, for `OVER_HOLD` 15 s), or, where nobody
  does, the same one from another side; several who sit together, none of whom has done or said anything for `SOMEBODY_AT_IT`
  40 s, the same 12 s, but only where somebody else does something, a conversation 12 to 36 s, a view `LANDMARK_HOLD` 14 s (8 s, `DULL_HOLD`, for one
  with little in it); while somebody is busy no two views within `VIEW_AGAIN` (30 s); a first framing at
  most `HOLD_LIMIT` 28 s. No cut within `MIN_CUT` (6 s) of the last, whatever made it.
- **No repeats.** No return to the same Souls within `RETURN` (120 s; the viewer's own 60 s) unless something new
  happened, no third shot in one 20 m place (`PLACE_RUN`). A bound gives way only when nothing else is left (`allowed`).
- **Rides** take at most `RIDE_SHARE` (25 %) of a minute. At most `RIDE_CAST` (6) of those who ride in the same thing are one picture.
- **The viewer's own Souls** are a lean in the draw, never a lock (`MINE_LEAN`), with a look at each every `MINE_EVERY`
  (180 s) and at most `MINE_CAP` (35 %) of the air time.
- **Opening.** A world opens on its heart: one view from above of the settlement where the world has people arrive, else where
  Souls live. It stands 2.5 s at least, then the camera travels once, slowly, with the lens unchanged, to the first scene;
  every change after that is a cut (#11376, #11377). Where it cannot travel (too far, no clear way, less motion asked for, a page that
  draws too slowly) it cuts. With nobody awake the view stands 15 s and other views follow (`OPENS`, `FIRST_MOVE`).
  A phone, or a page where that part came too late, opens on a view for `OPENING` (7 s); skipped at night when Souls are there,
  and by day when no Soul awake is near the view. A phone films its first built picture first (`firstShot` in `WorldBroadcast.ts`).
- **Nobody doing anything.** Views, and after each a walker's turn (`castTurn`). By night, or in a world with one view, a
  Soul who stands idle has a turn too (`idleTurn`), a sleeper only when nobody there is awake (by day at most one every
  `SLEEPER_EVERY`, 28 s). By night only views with a Soul within `VIEW_NEAR` (30 m) are shown, if any has one. Where enough
  views are a show by themselves (by night `SIGHTS` 3, lit ones first; by day with nobody awake `VIEWS_ALONE` 5), a sleeper has a turn
  seldom and briefly: 8 s once no Soul has been on screen for `SLEEPER_NIGHT` (70 s) (#12119, #12235).
- **Never nothing.** While somebody awake is there, something is shown (`always`). A choice nothing films for `STAGE_WAIT`
  (3 s) is dropped for the next.

`?director=stories` puts Souls together first (`camera/broadcast-interest.ts`, `camera/broadcast-events.ts`): activities
and forming crowds, then a Soul and a thing it changed, then a thing alone; 60 to 70 % of the air time for the first
(`FLOOR_LOW`, `FLOOR_HIGH`), and no view while Souls act. The default has none of these.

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

### An activity that one has the floor of

Some kinds say in their entry who has the floor (`roles.now.floor`) or whose turn it is (`roles.<role>.turn`). `camera/floor.ts` reads that and `facts.floor(id)` says who it
is now. While it is one alone, standing or sitting, the director is offered one choice for the activity in place of its members one by one, and `FloorPage`
(`camera/floor-page.ts`, numbers in `FLOOR`) films it instead of the table above. It names no kind, and knows two pictures:

- the face of who has the floor; while they are silent and another member speaks, that one's;
- the whole now and then, and while the floor passes too fast to follow, if they are at most six and close together.

Where one keeps the floor of more than those, or of some who sit further apart, either picture is now and then of those who listen (`FLOOR.glance`): two or three who stand or sit close together, or the face of one where nobody does; for a
moment, then the speaker again. Somebody else who gets the floor goes first. Who is asleep has no floor here, and is no listener.

Each is taken from a place of its own (`camera/floor-face.ts`): near and in front, between or over the heads round it, with nothing of the drawn scene before it, and only a
picture that the page's own look at it (`camera/broadcast-empty.ts`) lets stand. The place holds for the whole shot, no picture is shorter than `FLOOR.cut`, and each is a cut.

Everything else goes the way of any scene: a floor that nobody has, or several; those who all perform (`part.while`); a group too large or too wide for the near place; who walks;
a face with no such place; replays of the past, where the page has no facts of that time. A floor that stood empty goes on with the face. The code is a part of its own, loaded when
Broadcast is on and somebody first has a floor; until it is there the table films them.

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
| In a room several who are at something are also shown from another side, and a place where a face shows comes before one used just before | `camera/other-side.ts`, `camera/used-places.ts` |
| Left as empty: none of the people filmed to be seen (0.5 s; at once when somebody on a stair is about to go out of sight; on a page too slow to look all the time up to 1.5 s, as it looks once a second (`SLOW_SCENE`); not on a ride or where a viewer stays with a Soul); nobody to be seen (4 s); something near fills the frame, the Soul is hidden, or a blank wall (2 s); a cover before the Soul (3 s). But for the first, not filmed from that place again for 60 s | `EMPTY` in `broadcast-empty.ts` |
| That look costs rays, so it runs only while the page keeps time (95 % of its pictures within 33 ms) | `PACE` in `broadcast-empty.ts` |
| A view's next move glides only where it begins under 40 m away and under 65 % of the way to its target; else a cut | `NEAR`, `NEAR_SHARE` in `WorldTour.ts` |
| Nobody on screen is cut away from in the middle of a spoken line, but for something worth twice as much; a line begun after the cut was first wanted does not hold it | `camera/whole-line.ts` |
| One cut clock for every path | `cutClock` in `WorldBroadcast.ts` |

## Channels, subtitles and the viewer's own camera

- **Channels** (`scenes-load.ts` loads `scenes.ts` once the world stands). Every Soul is in exactly one scene
  (`scene-channels.ts`). While Broadcast runs, ← and →, a sideways swipe, or the line under the camera button and its list
  go to another scene (`scene-press.ts`, `SceneLine.tsx`), and Broadcast stays there (`scene-stay.ts`, `scene-hold.ts`)
  until "Back to automatic", or 8 s after the scene has ended (`BACK_AFTER_MS`). A shot is held 15 to 60 s there (`HOLD`).
  `channels.goTo(people)` goes to the scene with most of them and holds it past its end, until automatic.
- **Subtitles** (`subtitles.ts`, `scene-lines.ts`, `Subtitles.tsx`). In the scene Broadcast follows: one line at a time, 12 letters a second and 2.5 s at least, 1 s between two (`READ_PER_S`,
  `READ_MIN_MS`, `REST_MS`). With a scene followed or stayed on, only its people's words, and none after it. What cannot begin within 5 s or be read
  within 8 s of being said is left out whole, and who answers it with it (`addInExchange`; an answer to a line shown is waited for longer). Where nothing has stood for 2 s (`ROOM_MS`) nothing is left out, also what begins 8 s late; the conversation's panel holds it. Automatic shows them while Broadcast or Follow has the camera and
  bubbles in the free one; the choice is in the camera menu.
  In Follow, and wherever no scene is followed, every line has its place: two speakers at most, one above the other, 3 to 8 s a part.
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
| `?director=stories` | Broadcast puts Souls together first (above) |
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
(ms a frame), `__soulsBroadcastEmpty` (what the look at the picture found), `__soulsScenes` (the scenes followed), `__soulsSubtitles` (their lines, shown or not) and `__soulsBroadcastLog` (what was refused,
and why).

```sh
# the tests beside the file you change, then the types
node --test apps/web/src/camera/broadcast-sequences.test.ts && pnpm typecheck
# a busy half hour of a local Eden with scripted minds, as a recording
node tools/film/camera-reel/busy/busy.mjs a --out .local/busy/A
# many viewings of a recording in Node, no browser: who was shown, when, for how long
node tools/film/camera-reel/replay/recording.mjs --history .local/busy/A/world/world/history --from <ISO time> --minutes 10 --pkg <replica package> --out .local/busy/A.rec
node tools/film/camera-reel/replay/contest.mjs --rec .local/busy/A.rec --name "Eden, busy A, 16 Souls" --out .local/busy/contest --directors today --code "mine=<checkout>"
# the same minutes on film, one picture every 2 s, and two directors as A and B without their names
node tools/film/camera-reel/films/film.mjs --recording .local/busy/A --from 0 --to 90 --hour 12:00 --out today.mp4
node tools/film/camera-reel/films/film.mjs --recording .local/busy/A --from 0 --to 90 --hour 12:00 --query director=stories --out stories.mp4
node tools/film/camera-reel/films/sheets.mjs --film today.mp4 --out sheets --cuts
node tools/film/camera-reel/films/pair.mjs --first today=today.mp4 --second stories=stories.mp4 --out pair
# one staged scene and its rundown's numbers
node tools/film/camera-reel/run.mjs --scene broadcast-live-eden --variants new
```

The guides: [recordings](../../tools/film/camera-reel/busy/README.md), [viewings](../../tools/film/camera-reel/replay/README.md),
[films](../../tools/film/camera-reel/films/README.md), [staged scenes](../../tools/film/camera-reel/README.md).

- The replay draws nothing: walls in the picture, backs and empty pictures show only on film. The whole score is a hint.
- `film.mjs --build <built page>` films another build. `pair.mjs` takes two directors of one build only; films of two
  builds are looked at side by side, by eye.
- A film is kinder than live: a steady 32 pictures a second, nobody signed in, no interface in the picture.

## Planned shots of recorded history

`tools/film/launch-video` films a past moment with a planned camera (`packages/camera`, over `packages/camera/src`). It tries
every move, side and framing and scores how each reads. The planner only reads the world. A camera stays 0.3 m clear of solids
(`MIN_CLEARANCE`) and crosses one only as a cut, never as motion. A shot that cannot be made is refused with its reasons, never a
clipped camera. How to run it: [playtests](../testing/playtests.md).

## On the way

Not in main; an issue number is no promise.

- The camera on whoever speaks where no kind says who has the floor: a talk among some who stand together (#10938, second part).
- Outdoors, one good place for a group that stands or sits together (#11109).
