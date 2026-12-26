# Two films of the same minutes, and a blind reader

One recorded world, filmed twice by the page's own Broadcast over the same minutes, with the same seed and light. Then
somebody who does not know which film is which says which one they would keep watching (#10944).

```sh
node tools/camera-reel/films/film.mjs --recording <folder> --from 0 --to 300 --hour 12:00 --out a.mp4
node tools/camera-reel/films/film.mjs --recording <folder> --from 0 --to 300 --hour 12:00 --query director=stories --out b.mp4
node tools/camera-reel/films/pair.mjs --first today=a.mp4 --second stories=b.mp4 --out pair
#   a fresh reader gets pair/round-1, another one pair/round-2; each follows its BRIEF.md and writes answer.json
node tools/camera-reel/films/reader.mjs check --pair pair
```

| File | What it does |
|---|---|
| `film.mjs` | A recording, a span, a page build, a seed and a query to one mp4: 1280x720, 30 pictures a second, each its own moment, real speed, uncut, no sound. Beside it `.list.json` (who was filmed when, and the cuts) and `.run.json` (every setting). |
| `sheets.mjs` | A film as pictures: one every 2 s, a sheet a minute, and the pictures round every jump. |
| `pair.mjs` | Two films as A and B by a coin, and again the other way round. The key is in a file of its own. |
| `reader.mjs` | The reader's brief, the check of its answers, the verdict (JSON and a paragraph), and the reader's own test. |
| `stream.mjs` | The recorded live stream, given out again as it was at any moment. |

## Why the live page, not the replay

Broadcast runs in the page's replay too (`--past` films it), but it is told less there: activities, reserved places and
events belong to the present (`camera/follow-page.ts` `groupsIn`, `past`). A director that chooses by what Souls do
together would be judged without its facts. So the film is made of the live page. It reads the stream the world wrote then,
part by part as each was written, and its clock says it is then. It knows nothing the world had not said by that moment.

What differs from a visitor's page: nobody is signed in, so no Soul is the viewer's own and
Broadcast leans to nobody's; the picture is the world alone, without the page's bar, captions or subtitles, and it draws exactly 30 times a second.

## What a recording must have

`world/`, the world's folder as `v2/tools/dev/run.sh --dir` leaves it, with `store/stream-recovery` and `client/`. A world
keeps only its stream's newest generations, about two minutes of a busy world each, and a film lies within one. Record with
`SOULS_STREAM_GENERATION_PARTS=0`: one generation, all of it kept. `film.mjs` says which seconds it has if they are too few.
`cast.json` beside it, if there, gives the names and the moment the seconds count from.

The page must be built, and the library's media and the viewer's files be there (`pnpm assets:pull`,
`node tools/assets/mars-web.mjs`).

## Does the reader count?

Before its verdicts mean anything, a reader must agree with choices people made earlier. Make each of those pairs with
`--chosen <name>`, let it answer them like any other, then:

```sh
node tools/camera-reel/films/reader.mjs test --pair known-1 --pair known-2 --pair known-3
```

One miss and it is dropped. A reader who keeps the same letter in both rounds chose the order, not the film: that is
"no difference". One who saw only the sheets saw no motion, and its verdict says nothing about timing.

Tests: `node --test tools/camera-reel/films/films.test.mjs`.
