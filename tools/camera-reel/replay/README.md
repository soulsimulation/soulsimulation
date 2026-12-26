# Broadcast from a recording

Runs the page's own Broadcast over a world's public recording, in Node: no browser, no picture, many seeds in minutes.
It writes a shot list for each seed and scores it against what truly happened.

| File | What it does |
|---|---|
| `keep.mjs` | copies a span of a public recording into a folder |
| `recording.mjs` | reads a span into one file: bodies, the stream's parts, the named events |
| `box.mjs` | one viewing: the page's WorldBroadcast on the page's clock |
| `truth.mjs` | what happened, second by second, with the ends known (`Happenings`, apps/web/src/camera/happenings.ts) |
| `score.mjs` | the questions below, their weights, the reference path, the random directors |
| `contest.mjs` | directors × seeds, a few processes at a time, and the table; `--again` scores a contest's lists anew without holding it again |
| `page.mjs` | a real page writes down its seed, frames and arrivals; the box runs on exactly those: do both film the same? |
| `live.mjs` | the same for a world played for it: world, page, recording and comparison in one command |

    node tools/camera-reel/replay/keep.mjs --page https://<site>/w/<world> --from 2026-12-25T04:28:00Z --minutes 12 --out <folder>/history
    node tools/camera-reel/replay/recording.mjs --history <folder>/history --from 2026-12-25T04:29:00Z --minutes 10 --pkg <replica package> --out <file>.rec
    node tools/camera-reel/replay/contest.mjs --rec <file>.rec --name "<world, day, how many Souls>" --directors today,stories --seeds 50 --jobs 2 --out <folder>

## The page's pace
Broadcast is asked once a frame, at even frame rates or at a page's own frame times. The world's facts come in the stream's
half-second parts, 0.6 to 1.1 s before the picture reaches them. A line is "speaking" from when the picture reaches it.

A page's film must begin after its recording does. A town view is the same view under both of its names.

**Page against box**: the aim is the same subject for 90 % of the time. Broadcast's choices hang on the exact moment of its frames: the box against
itself, on the same frames with their times off by 0.1 ms, films at least 90 % the same in 11 of 12 seeds (least 72 %); off by 1 ms, in 9 of 12
(least 67 %; 5 minutes, 6 Souls). A page's times are known no better than that, so one film under 90 % does not yet show a fault of the
box: the first difference that `page.mjs` names has to be looked at.

## What it cannot judge
- **Framing.** The page's planner runs with the world's solids, but nothing is drawn: a shot blocked by scenery, an empty
  frame or a found view is not noticed, and the page would leave some shots that the box keeps.
- **Words.** A recording has a line's length and not its words; the box gives text of the right length.
- **Light, sound, and whether a shot is beautiful.** Pictures decide; these numbers only choose what is worth filming.
- Landmarks come from `--views <file>` (the page takes them from the drawn world). Without it a world has only the
  views Broadcast makes itself.

## Definitions
Fixed on 26 December 2026. A change after that is a new line under "Changes", with its reason.

**Time** goes in half seconds. **Known afterwards:** starts and ends are the real ones, not what the page could know.

**Worth of a Soul at a moment**: the largest of: says a line 3; hands a thing over 3 (for 3 s); is in a talk 2; does an act, a
gesture or a joint activity that has begun 2; walks, or is on its way to an act or activity 1; else 0. Times its **freshness**:
half as much every 20 s since its last news, never under 0.3. **News** of a Soul: something of worth 2 or 3 that it takes part in
begins or ends, or a line is said in its talk. For a walk, the walk's start. What is said in private counts nothing.

**Scene** of a Soul: the Souls joined to it by a talk, an activity, an offer or a thing handed over, or who stand within 4 m while
both do something; and those joined to them. **Worth of a scene**: its Souls' worths, the largest first, times 1, 1/2, 1/4 …

**Shot**: from one picture cut to the next. Its Souls are those the framing was asked to show. **Interest shown** at a moment: the worth
of the best scene among its Souls; a town view and a body nobody plays show 0.

**Choice**: a cut to a shot of another choice of Broadcast's. A cut to another angle of the same choice is not one; it is counted alone.

### Questions
Each is a share from 0 to 1, more is better, and has a weight in the whole. **The whole** is their weighted mean; a question with
nothing to judge in a list is left out of that list's mean.

| Question | Definition | Weight | Why this weight |
|---|---|---|---|
| `best` | interest shown, summed, as a share of the most any path of shots of 6 to 60 s could show (found exactly, by dynamic programming) | 4 | what is worth watching is on screen: what a viewer comes for |
| `air` | of the half seconds in which some Soul is worth more than 0, the share in which a Soul on screen is | 2 | never miss live action; half of `best`, because the two overlap |
| `first15` | of the events, the share with one of their Souls on screen within 15 s of their start. Events: a talk, a begun activity, a thing handed over, an act of 4 s or more once it has begun | 2 | something new is found in time |
| `first8` | the same within 8 s | 1 | sooner is better, but it counts the same events again |
| `stays` | of the choices away from Souls, the share that do not leave a scene still developing: one with news within the next 5 s, for one not worth 1.25 times as much over the next 6 s | 2 | stay until the play is over |
| `reason` | of the choices, the share with something of worth 2 or 3 beginning or ending in the scene left or the scene taken, from 2 s before the cut to 1.1 s after | 2 | every cut has a reason |
| `ends` | of the choices away from a Soul that did something of worth 2 or 3 in the 10 s before, the share made within 2 s after its end with nothing of it going on | 1 | few cuts count here, so it is the noisiest |
| `groups` | of the talks and activities of two or more Souls that last 60 s, the share on screen within 120 s of their start (or the opening) | 1 | only a few such groups in a recording |
| `main` | share of the air time on Souls in which the first Soul of the framing is worth the most in its scene (or as much) | 1 | the framing itself is not judged here |
| `rhythm` | 1 when the middle shot is 12 to 25 s long; shorter: its length / 12; longer: 25 / its length | 1 | one number for the whole list |
| `rules` | of the shots, the share that keep all three hard rules | 3 | flicker, jumping back and frozen shots are what a viewer notices first |

**Hard rules**: a shot lasts 6 s or more (3 s when the speaker changes inside one talk; the last shot is not counted); 60 s at most; and no jump
back: no choice of a scene left less than 120 s ago in which nothing of worth 2 or 3 has begun since.

### The reference and the aims
**Reference path**: one path of shots, knowing the whole recording, that keeps every hard rule and has the highest whole that a search finds
(`reference` in score.mjs: started from exact paths for a simpler score, then improved step by step on the whole itself). It is the best found,
not proved the best: a list that beats it shows a fault of the search, and the table says so.

- The aim of a question is **85 %** of what the reference reaches; the aim of the whole is **90 %** of the reference's.
- **Reach** of a question: the most a path found for that question alone gets under the hard rules. Where this is not above the 90th in a hundred
  of the fair random director, the recording cannot tell a good director from chance there: the question is no aim in that table, only a number.
  `rules` keeps its aim always: the random directors keep the hard rules because they are made to, not by luck.
- The whole is also given with three other sets of weights. Where one of them changes the order of the directors, the table says so.

| Weights | best | air | first15 | first8 | stays | reason | ends | groups | main | rhythm | rules | Sense |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| the weights | 4 | 2 | 2 | 1 | 2 | 2 | 1 | 1 | 1 | 1 | 3 | above |
| `equal` | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | no opinion |
| `craft` | 2 | 1 | 1 | 1 | 3 | 3 | 3 | 1 | 1 | 2 | 3 | how it is cut counts most |
| `events` | 4 | 2 | 3 | 2 | 0 | 0 | 0 | 2 | 1 | 0 | 1 | what is seen counts most |

### Random directors
Both keep the three hard rules and draw their shot lengths from those of today's director on the same recording (its shots of 6 to 60 s). They
draw a body for each shot, always another one; where every other body would be a jump back, the shot goes on. Neither takes town views.
**`random, all bodies`** draws among all bodies in the world, also those nobody plays, as today's director may: the fair opponent of a director
that does not know them apart. **`random, Souls`** draws among played Souls only: the fair opponent of one that does. The second is the one
used for reach.

### About many viewings
A single path cannot answer these; their aims are the plan's own.

| Measure | Definition | Aim |
|---|---|---|
| `sameRates` | one seed at 10, 20, 30 and 60 frames a second: share of half seconds in which all four film the same choice | 95 % or more |
| `opening` | 200 openings with 200 seeds at one moment with several scenes: share of the commonest first choice of Souls | 40 % or less |
| `mineTie` | openings where the two best scenes are within 10 % of each other over the next 10 s and the viewer's Soul is in one: share whose first choice of Souls is that scene | 70 % or more |
| `mineWorse` | the same, where the best scene is worth at least twice the viewer's | under 10 % |

### Numbers without an aim
`nobody` (share of all time on a body no Soul has), `views` (on a town view), `first50` (seconds from an event's start to its first shot, the middle),
`length` (the middle shot length), `returns`, `short`, `long` (hard rules broken, in 10 minutes), `angles` (cuts to another angle of the same choice, in 10
minutes).

**Noise**: every number is the middle of its seeds with the range from the 10th to the 90th in a hundred. Two directors are compared by the
difference of their means with its 95 % interval, and by how often a seed of the one beats a seed of the other. That is the noise of the draws on
one recording; what another recording would say is only known from another recording.

## Tests
`node --test tools/camera-reel/replay/*.test.mjs`: every measure is shown one good and one bad made-up shot list.

## Changes
- 26 December, after a trial of the tool with two seeds: of equally good best paths the one with the fewest cuts is taken.
- 26 December, after the first table and before any new director was scored: the first aims pulled against each other, and even the path best on
  `best` alone missed four of them. Aims are now shares of one reference path that is best on the whole. For that, each measure became a share
  where more is better (`developing` is now `stays`; the seconds to the first shot became `first8` and `first15`; lengths became `rhythm`; the
  hard rules became `rules`). What counts as an event, a reason, an end or a jump back is unchanged. The random director keeps the hard rules
  and today's shot lengths, and there are two of it. The weights were written down before the whole was computed for anybody;
  the single measures of the first table were known by then.
- 26 December, after a trial of the new table with four seeds, before the contests: `rules` keeps its aim (see "The reference and the aims"); shots of
  5.94 s count as 6 s among the lengths the random directors draw from, as they do for the hard rule.
