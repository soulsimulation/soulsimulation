# Two films of the same minutes, and a blind reader

One recorded world, filmed twice by the page's own Broadcast over the same minutes, with the same seed and light. Then
somebody who does not know which film is which says which one they would keep watching (#10944).

```sh
node tools/film/camera-reel/films/film.mjs --recording <folder> --from 0 --to 300 --hour 12:00 --out a.mp4
node tools/film/camera-reel/films/film.mjs --recording <folder> --from 0 --to 300 --hour 12:00 --query director=stories --out b.mp4
node tools/film/camera-reel/films/pair.mjs --first today=a.mp4 --second stories=b.mp4 --out pair
node tools/film/camera-reel/films/reader.mjs hand --pair pair --round 1 --to <folder elsewhere>
node tools/film/camera-reel/films/reader.mjs hand --pair pair --round 2 --to <folder elsewhere>
#   each copy goes to a fresh reader of its own, who follows its BRIEF.md and writes answer.json there
node tools/film/camera-reel/films/reader.mjs check --pair pair
```

| File | What it does |
|---|---|
| `film.mjs` | A recording, a span, a page build, a seed and a query to one mp4: 1280x720, 32.3 pictures a second, each its own moment, real speed, uncut, no sound. Beside it `.list.json` (who was filmed when, the cuts, and when Broadcast chose nothing), `.track.json` (the moment and the camera of every picture) and `.run.json` (the recording, the build, the commit it was built from and main's newest in that, the query, the director the page itself says it runs and in which seconds it chose nothing, the seed, the span and lead, where the camera stood before, light, weather, size, rate, graphics and browser, in what share of the pictures the page looked for something in the camera's way, and what went wrong). It gives up at a deadline and leaves nothing half done, and films nothing when the page's director is not the one asked for: a page takes a name it does not know for today's without a word. |
| `sheets.mjs` | A film as pictures: one every 2 s, a sheet a minute. With `--cuts` also the pictures round each cut of the film's list, for whoever works on the director. |
| `pair.mjs` | Two films as A and B by a coin, and again the other way round. The key is in a file of its own. Both files have the same size. It refuses two films that differ in anything but the director (another build, another commit of main, any other word in the query), two that do not differ, and a take that is not whole, and says why. `--proof` makes a pair of two identical sides to try the tool; no reader is given one. |
| `reader.mjs` | A copy of one round for its reader, the brief, the check of the answers, the verdict (JSON and a paragraph), and the reader's own test. |
| `set.mjs` | Several directors over several spans, for a person to choose among: a folder with nothing but `span-1/A.mp4`, `B.mp4`, `C.mp4` and so on, the letters by a lot for each span, and one key outside it. Every two films of a span must be a pair by `pair.mjs`'s rules, with seed 1. A span in which two directors made the same film is passed over for the next `--reserve`. Film all of it with the same `--takes <file>`: by it the key holds every span dropped or filmed again, with the reason, and the count is printed without a name, to be told with the films. One director may be filmed on the page of another commit with the same main, if `--declare` wrote that into the file before the first take: the key holds it too. A take whose only flaw is that the world stands for a moment as a still world wakes passes with `--recording <folder>` if that is the page's own: at most 0.15 s, at most three times, within a second after a stretch in which nothing happened, at the same pictures in all films of the span, and the camera neither stops with it in any of them nor cuts in it in some only. Else the span is passed over for the next `--reserve`. The key says so. |
| `stream.mjs` | The recorded live stream, given out again as it was at any moment. |

A reader gets a copy that `hand` made, never the pair's folder: `key.json` lies in it. Put the copy where the path tells
nothing either: not in a checkout, not in a folder named for the task. Nothing a reader is given says how
often a film cuts. That tells two directors apart before anybody has looked.

## Why the live page, not the replay

Broadcast runs in the page's replay too (`--past` films it), but it is told less there: activities, reserved places and
events belong to the present (`camera/follow-page.ts` `groupsIn`, `past`). A director that chooses by what Souls do
together would be judged without its facts. So the film is made of the live page. It reads the stream the world wrote then,
part by part as each was written, and its clock says it is then. It knows nothing the world had not said by that moment.

A film far into a recording takes no longer than one at its beginning: the page opens `--lead` seconds before the film.

## What differs from a visitor's page

- Nobody is signed in, so no Soul is the viewer's own, and Broadcast does not lean to one.
- The weather is clear unless `--query weather=...` says otherwise, and the light is `--hour`'s, not the world's.
- Every part of the stream comes a quarter of a second after its time (a world gives it out after about a tenth), never late and never lost, and a still world's word
  every half second. A visitor's connection has delays, and Broadcast then learns of things later than here. The picture stays
  a fixed time behind the stream, where a visitor's page falls further back on a poor connection.
- The page draws a picture exactly every 31 ms, however slow the machine is. Broadcast looks whether something stands before
  its camera only while nearly all pictures come within 33 ms. It does so for most visitors, and at 30 a second (33.3 ms) it
  never would: a take whose page looked in under 95 % of its pictures is not whole.
- So a film is kinder than live: a steady 32.3 pictures a second, workers waited for, about twice the time to load. It judges
  which scenes are chosen and how they are shown, not smoothness.
- The page's camera stands still at one place (`--eye`, `--at`) until Broadcast begins, 30 s before the film does. Those
  30 s are not in the film: it shows Broadcast mid-programme, not its opening. On a visitor's page Broadcast begins with the page, and its
  draws are seeded by that moment.
- The picture is the world alone, without the page's bar, captions or subtitles, and there is no sound.

The same settings give the same film: every cut on the same picture, and the camera at the same place in each (compare two
films' `.track.json`). For that the page is stepped for 40 s before its Broadcast begins, until its clock goes on alike to
the last digit, and its workers have answered before each picture. A director may read something new that hangs on the page's
own past or on the machine's speed, so film one side twice when a director is new. Flames, smoke and leaves still differ.
`pair.mjs` refuses two films whose pictures are not the same moments of the world, or whose Souls do not stand at the same
places: a page that caught up wrongly has shown a Soul where it was minutes before.

## What a recording must have

`world/`, the world's folder as `v2/tools/dev/run.sh --dir` leaves it, with `store/stream-recovery` and `client/`. A world
keeps only its stream's newest generations, about two minutes of a busy world each, and a film lies within one. Record with
`SOULS_STREAM_GENERATION_PARTS=0`: one generation, all of it kept. `film.mjs` says which seconds it has if they are too few.
`cast.json` beside it, if there, gives the names and the moment the seconds count from.

The page starts from the generation's beginning and plays every part up to its moment before it shows anything. A film 28
minutes into a generation of half an hour needed no longer `--lead` than an early one. Untried: films of more than two
minutes.

The page must be built from a commit (`.run.json` names it, and `pair.mjs` refuses a page nobody can name), and the
library's media and the viewer's files be there (`pnpm assets:pull`, `node tools/assets/mars-web.mjs`).

## How many pairs

Two readers see a pair, with the letters the other way round. If both only guess, they still keep the same film in half of
all pairs. So **one pair proves nothing**, whichever film it names. Film several pairs of different minutes, better of
different recordings:

| All pairs name the same side | Readers who guess do that | Readers with a steady taste that has nothing to do with the question |
|---|---|---|
| 3 pairs | 3.1 % | 25 % |
| 6 pairs | under 0.1 % | 3.1 % |

Three is the least a contest needs, and six settles it. Say beforehand how many it will be. A pair that ends in "no
difference" names neither side, and the contest then has not been won.

## Does the reader count?

Before its verdicts mean anything, a reader must agree with choices a person made, in words that are on record. Make each
of those pairs with `--chosen <name>`, let it answer them like any other, then:

```sh
node tools/film/camera-reel/films/reader.mjs test --pair known-1 --pair known-2 --pair known-3
```

Of films without settings beside them `--chosen` checks only length, size and rate: never use it for a contest somebody
is to choose from.

It counts with at least three different pairs, all right in both orders, or at least five with one wrong. One who guesses
passes either way once in 64 (1.6 %). Until there are three such pairs no reader counts, and a verdict is an opinion.

A reader who keeps the same letter in both rounds chose the order, not the film: that is "no difference". One who saw only
the sheets saw no motion, and its verdict says nothing about timing.

Tests: `node --test tools/film/camera-reel/films/films.test.mjs`.
