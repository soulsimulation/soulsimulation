# Broadcast from a recording

Runs the page's own Broadcast over a world's public recording, in Node: no browser, no picture, many seeds in minutes.
It writes a shot list for each seed and scores it against what truly happened.

| File | What it does |
|---|---|
| `keep.mjs` | copies a span of a public recording into a folder |
| `recording.mjs` | reads a span into one file: bodies, the stream's parts, the named events |
| `box.mjs` | one viewing: the page's WorldBroadcast on the page's clock |
| `truth.mjs` | what happened, second by second, with the ends known (`Happenings`, apps/web/src/camera/happenings.ts) |
| `score.mjs` | the measures below, the best path and the random director |
| `contest.mjs` | directors × seeds, a few processes at a time, and the table |
| `page.mjs` | a real page writes down its seed, frames and arrivals; the box runs on exactly those: do both film the same? |
| `live.mjs` | the same for a world played for it: world, page, recording and comparison in one command |

    node tools/camera-reel/replay/keep.mjs --page https://<site>/w/<world> --from 2026-12-25T04:28:00Z --minutes 12 --out <folder>/history
    node tools/camera-reel/replay/recording.mjs --history <folder>/history --from 2026-12-25T04:29:00Z --minutes 10 --pkg <replica package> --out <file>.rec
    node tools/camera-reel/replay/contest.mjs --rec <file>.rec --name "<world, day, how many Souls>" --directors today,stories --seeds 50 --jobs 2 --out <folder>

## The page's pace
Broadcast is asked once a frame, at even frame rates or at a page's own frame times. The world's facts come in the stream's
half-second parts, 0.6 to 1.1 s before the picture reaches them. A line is "speaking" from when the picture reaches it.

A page's film must begin after its recording does. A town view is the same view under both of its names.

## What it cannot judge
- **Framing.** The page's planner runs with the world's solids, but nothing is drawn: a shot blocked by scenery, an empty
  frame or a found view is not noticed, and the page would leave some shots that the box keeps.
- **Words.** A recording has a line's length and not its words; the box gives text of the right length.
- **Light, sound, and whether a shot is beautiful.** Pictures decide; these numbers only choose what is worth filming.
- Landmarks come from `--views <file>` (the page takes them from the drawn world). Without it a world has only the
  views Broadcast makes itself.

## Definitions
Fixed on 26 December 2026, before any director was scored. A change after that is a new line under "Changes", with its reason.

**Time** goes in half seconds. **Known afterwards:** starts and ends are the real ones, not what the page could know.

**Worth of a Soul at a moment**: the largest of: says a line 3; hands a thing over 3 (for 3 s); is in a talk 2; does an act, a
gesture or a joint activity that has begun 2; walks, or is on its way to an act or activity 1; else 0. Times its **freshness**:
half as much every 20 s since its last news, never under 0.3. **News** of a Soul: something of worth 2 or 3 that it takes part in
begins or ends, or a line is said in its talk. For a walk, the walk's start.

**Scene** of a Soul: the Souls joined to it by a talk, an activity, an offer or a thing handed over, or who stand within 4 m while
both do something; and those joined to them. **Worth of a scene**: its Souls' worths, the largest first, times 1, 1/2, 1/4 …

**Shot**: from one picture cut to the next. Its Souls are those the framing was asked to show. **Interest shown** at a moment: the worth
of the best scene among its Souls; a town view and a body nobody plays show 0.

**Choice**: a cut to a shot of another choice of Broadcast's. A cut to another angle of the same choice is not one; it is counted alone.

| Measure | Definition | Aim |
|---|---|---|
| `air` | of the half seconds in which some Soul is worth more than 0, the share in which a Soul on screen is | 85 % or more |
| `nobody` | share of all time on a body no Soul has | 0 |
| `first50`, `first90` | seconds from an event's start to the first shot of one of its Souls (0 when on screen; never seen within its length + 10 s: endless): the middle, and nine in ten. Events: a talk, a begun activity, a thing handed over, an act of 4 s or more once it has begun | 8 s; 15 s |
| `developing` | of the choices away from Souls, the share where the scene left has news within the next 5 s and the new one is not worth 1.25 times as much over the next 6 s | under 10 % |
| `reason` | of the choices, the share with something of worth 2 or 3 beginning or ending in the scene left or the scene taken, from 2 s before the cut to 1.1 s after | 80 % or more |
| `ends` | of the choices away from a Soul that did something of worth 2 or 3 in the 10 s before, the share made within 2 s after its end with nothing of it going on | 80 % or more |
| `groups` | of the talks and activities of two or more Souls that last 60 s, the share on screen within 120 s of their start (or the opening) | 90 % or more |
| `returns` | choices, in 10 minutes, of a scene left less than 120 s ago in which nothing of worth 2 or 3 has begun since | 0 |
| `main` | share of the air time on Souls in which the first Soul of the framing is worth the most in its scene (or as much) | 95 % or more |
| `length` | the middle shot length | 12 to 25 s |
| `short`, `long` | shots under 6 s (3 s when the speaker changes inside one talk); shots over 60 s; in 10 minutes. The last shot is not counted | 0; 0 |
| `angles` | cuts to another angle of the same choice, in 10 minutes | shown, no aim |
| `sameRates` | one seed at 10, 20, 30 and 60 frames a second: share of half seconds in which all four film the same choice | 95 % or more |
| `opening` | 200 openings with 200 seeds at one moment with several scenes: share of the commonest first choice of Souls | 40 % or less |
| `mineTie` | openings where the two best scenes are within 10 % of each other over the next 10 s and the viewer's Soul is in one: share whose first choice of Souls is that scene | 70 % or more |
| `mineWorse` | the same, where the best scene is worth at least twice the viewer's | under 10 % |
| **`best`** | interest shown, summed, as a share of the best path's | 75 % or more |

**Best path**: the sum of interest over all ways to fill the time with shots of 6 to 60 s, each on another Soul than the one before,
knowing the whole recording (dynamic programming). It is a ceiling: it does not mind returns. **Random director**: shots of 6 to 24 s
on a Soul drawn at random, the floor. Both stand in every table and are scored on every row, so an aim nobody can reach shows.

**Noise**: every number is the middle of its seeds with the range from the 10th to the 90th in a hundred.

## Tests
`node --test tools/camera-reel/replay/*.test.mjs`: every measure is shown one good and one bad made-up shot list.

## Changes
- 26 December, after a trial of the tool with two seeds: of equally good best paths the one with the fewest cuts is taken, and its framings name
  first the Soul worth the most. It changes no measure and no aim; before, its cuts were in arbitrary places.
