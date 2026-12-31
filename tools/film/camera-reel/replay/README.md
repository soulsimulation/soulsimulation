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
| `worths.mjs` | prints the table of worths below; a test holds this page to it |
| `contest.mjs` | directors × seeds, a few processes at a time, and the table; `--again` scores a contest's lists anew without holding it again |
| `code.mjs` | which code a director ran with: commit, query, and the sum of the files the box loads |
| `page.mjs` | a real page writes down its seed, frames, facts and choices; the box runs on exactly those: the same facts, the same decisions? |
| `live.mjs` | the same for a world played for it: world, page, recording and comparison in one command |

    node tools/film/camera-reel/replay/keep.mjs --page https://<site>/w/<world> --from 2026-12-25T04:28:00Z --minutes 12 --out <folder>/history
    node tools/film/camera-reel/replay/recording.mjs --history <folder>/history --from 2026-12-25T04:29:00Z --minutes 10 --pkg <replica package> --out <file>.rec
    node tools/film/camera-reel/replay/contest.mjs --rec <file>.rec --name "<world, day, how many Souls>" --directors today,stories --seeds 50 --jobs 2 --out <folder>

## The page's pace
Broadcast is asked once a frame, at even frame rates or at a page's own frame times. The world's facts come in the stream's
half-second parts, 0.6 to 1.1 s before the picture reaches them. A line is "speaking" from when the picture reaches it.

A page's film must begin after its recording does. A town view is the same view under both of its names.

**Page against box** asks three things. The check passes only if all three hold; otherwise it says which failed and ends with an error.

1. **The facts:** at least 99 % of the starts and ends told to the page are in the recording, and the other way round.
2. **The decisions:** the box is given the page's seed, the exact time of each of its frames, and the moment each part came. At least 90 % of the
   framings are the same choice of the same Souls, cut or glide alike, within 20 ms. The first that differs is named, with what the
   page's own log says around it (a page may leave a shot for its picture, which the box cannot see).
3. **A listener,** a small director made for this check: it cuts to what has just begun and away from what has just ended. It runs on the page's
   facts and on the recording's; at least 90 % of its decisions must be the same. Then it runs with the facts withheld, which must bring it
   under 50 %, or the check says nothing on this piece and does not pass. (Today's Broadcast hardly listens: without any facts it filmed the same 99 % of the time.)

Can it fail? Tried in Node on 26 December with #10957 at 1d6487ea57 and the rules below, 150 s of two recordings, 12 seeds (the listener 3); how many
reach 90 %:

| What is changed | Trial | 04:44 |
|---|---|---|
| Nothing | 12 of 12 | 12 of 12 |
| Frames off by 0.001 ms | 11 of 12 | 12 of 12 |
| Frames off by 0.1 ms | 7 of 12 | 10 of 12 |
| Frames off by 1 ms | 0 of 12 | 8 of 12 |
| Another seed | 0 of 12 | 0 of 12 |
| Listener: one row in ten missing | 0 of 3 | 0 of 3 |
| Listener: facts 2 s late, or withheld | 0 of 3 | 0 of 3 |

So frame times are taken from the page exactly, not from its rounded camera log. The finished command passes on a stand-in page, 100 s, and ends with
an error on the same film with another seed, frames off by 1 ms, a tenth of the facts missing, all missing, or all 2 s late. No real page has been held against the box with this check yet.

One process may show one recording many times, but only that one: the page's modules keep things of the world they saw first.

## A director from another checkout
`--code <name>=<checkout>[:<its recording>][?<query>]`, as `--code "rota=../other:other.rec?director=rota"`. An unpacked archive names its commit in a file `COMMIT`.
Beside every result stand each director's commit, query and code: the sum of the files the box loads from its checkout.

- A name nobody knows, one that is there twice, or a second `today` is an error.
- So is a director that films exactly as today's, or as its own checkout does without the query (a few viewings of that are held too), the openings with one's own
  Souls included: a misspelt query runs today's, and every difference would be 0. `--like-today` lets it through, and the table says so.
- Not found out: a second switch that is misspelt beside a right one. `director=stories&empty=of` runs plain stories.
- `--again` takes a stored list only for the same code, query and recording. Lists from before this was written down are held again.
  Where a director's code, query or recording is another one now, it says so before it begins to hold them.
  The code is summed again when the last viewing is over: if a file was changed meanwhile, that is an error and no list is kept.
- `--verdict` says so if a director's code or query is not the same in all its contests. It refuses contests that were not all counted by this checkout's rules
  (`score.mjs`, `truth.mjs`, `contest.mjs` and what they load): count their lists anew with `--again` first.
- Run a contest from an unpacked copy (`git archive`), not from a checkout somebody works in: a file changed and changed back while it runs is not seen.
- On 26 December the code sum was mended (one commit had several sums, by folder), and the stored lists of three contests got the new sum in a copy of their files. That is sound because
  each old sum was first made again from the very folder its lists were held in, and matched. No viewing was held anew, and the original files are kept.

## What it cannot judge
- **Framing.** The page's planner runs with the world's solids, doorways, stairs, floors and ground, as the live page has them. (Of other things the live page knows, a recording has
  not the names of places nor the seats of rides.) A recording without solids is refused, or with fewer than it was made with; and one a director brings along unless the very same walls stand in it, in the same places, as in the contest's; and so is one of the
  first kind (`broadcast-recording/1`), which had none: no wall stood in the camera's way there. But nothing is drawn: a shot blocked by scenery, an empty
  frame or a found view is not noticed, and the page would leave some shots that the box keeps.
- **Walls in the picture, backs and empty pictures.** The planner goes round a wall, but no line of the table sees one, so clips of any winner have to be watched.
- **Words.** A recording has a line's length and not its words; the box gives text of the right length.
- **Whether a rider or a player does more than hold its place.** Who is held by a drum kit counts as playing until it gets up, who is aboard as riding.
  Leaving either midway counts as leaving in the middle (`ends`), though a ride of minutes has no end worth waiting for.
- **A swing** counts as a seat. **Who lies down** counts as asleep.
- **Light, sound, and whether a shot is beautiful.** Pictures decide; these numbers only choose what is worth filming.
- Landmarks come from `--views <file>` (the page takes them from the drawn world). Without it a world has only the
  views Broadcast makes itself.
- **What the shot list does not tell of a view.** It tells the Soul in front, the size (`scale`) and the word `angle`. It does not tell the side itself, nor whether
  the camera truly moved: a director that changes the size a little, or says `angle`, every 12 s has a new view each time. An endless stay on one lone
  Soul while others do something is stopped by `best`, `groups` and the rule against camping, not by the clock; a lone Soul never shown breaks no rule. One scene for 118 s and then 121 s away, again and again, still beats today. Who is hidden, or out of the frame at a close size, is not known either.

## Definitions
Fixed on 26 December 2026. A change after that is a new line under "Changes", with its reason.

**Time** goes in half seconds. **Known afterwards:** starts and ends are the real ones, not what the page could know.

### Worth
**What a Soul does, at a moment**: 3 when it says a line in a talk, or moves (walks, or makes a movement of 1 s or more) in a joint activity that has
begun; 2.5 when it plays an instrument (a drum kit or piano holds it, or its act is on an instrument): an instrument is active, sitting is not;
2 when it rides along (what holds it is under way or has moving seats: a balloon, a car, a boat, an animal), is in a talk or a joint activity otherwise, does an act by itself, or says a line outside a talk; 1 when it walks, or is on its way to an
act or activity; 1 for anything **brief**: over within 4 s, alone or together (a glance, a nod, a high five, a thing handed over); 0.5 when it only sits
or stands awake, so that no second counts for nobody while somebody awake is there; 0 asleep (it lies down, or the world says so). It counts
from when that Soul joins to when it leaves, not from the thing's start to its end. What is said in private counts nothing.

**Does something**, here and in the questions: worth 1 or more. Who only sits or stands does not.

**A talk**, for this judge alone, goes on while the next line of the same people comes within 45 s, and ends with its last line. The same people: all of
the next line's are in the talk already; or one of them is, and all stand within 5 m of one another. Who is in it, listening too, stays in it until it ends,
he walks off (more than 5 m from all the others) or does something else that lasts 4 s. The page itself waits 8 s, as it cannot know.

Times its **freshness**: 1 at its last news, falling to 0.7, half of the way every 20 s. **News**: something begins or ends that is not brief or is done
together; a line is said; somebody joins or leaves. For freshness alone also: a walk begins.

**Scene** of a Soul: the Souls joined to it at that moment by a talk, an activity or a thing handed over, or who stand within 4 m while both do
something; and those joined to them. **Worth of a scene**: its Souls' worths, the largest first, times 1, 1/2, 1/3, 1/4 …: each more counts.

| Happening | As it begins | After 100 s |
|---|---|---|
| Five dance together | 6.8 | 4.9 |
| Three dance together | 5.5 | 3.9 |
| Four talk, a line every 5 s | 5.1 | 5.1 |
| Two talk, a line every 5 s | 4.0 | 4.0 |
| Two carry a beam | 4.5 | 3.2 |
| Two sit at a game together | 3.0 | 2.1 |
| Two play instruments together | 3.7 | 2.7 |
| Two ride together | 3.0 | 2.1 |
| One plays an instrument | 2.5 | 1.8 |
| One rides | 2.0 | 1.4 |
| One paints | 2.0 | 1.4 |
| Two high-five (1 s) | 1.5 | over |
| One walks | 1.0 | 0.7 |
| One glances about (1 s) | 0.7 | over |
| One sits or stands awake | 0.5 | 0.4 |
| One is asleep | 0.0 | 0.0 |

(Made by `worths.mjs`. A glance is no news, so it does not even begin fresh.)

### What is judged is what is seen
**Picture**: the Souls the framing was asked to show, at a moment, as far as they fit one frame: the first of them, and of the others those of its scene and
those within 12 m of everybody already in it, 6 at most, as the page's own framings. A close-up (size C) holds the first Soul only. Who else is named is not in it. Its scenes are those of the Souls in
it. What the director calls its choice is never read.
**Interest shown**: of a scene, what the Souls in the picture are worth together: the largest first, times 1, 1/2, 1/3 …, as for the scene itself. So
one of five dancers shows 3, the five 6.8. Of several scenes in one picture, the best one. A town view and a body nobody plays show 0.

**View**: goes on until another Soul is in front, the size changes, or the shot list says `angle`, its word for another side; by a cut or a glide. Past its
60th second a view shows half as much interest every further 30 s. A view of under 6 s does not begin the 60 s anew, and neither does going back to what was seen
before it. So new shots of 6 s or more within a scene that goes on cost nothing by the clock. The **middle view** should last 12 s or more.

**Change of scene**: from one picture to the next, by a cut or a glide, no scene of the old one is in the new one. Turning to another Soul of the same
scene, or to another angle, is none. **Hold**: the time from one change of scene to the next, whatever is cut or glided within it.
**Shot**: from one cut to the next; a glide does not end it.

**Clearly better**: worth more than 0, and 1.25 times as much or more, over the next 6 s.

### Questions
Each is from 0 to 1, more is better, and has a weight in the whole. **Named by the owner** are `best`, `groups`, `rhythm`, `stays` and `ends`.

| Question | Definition | Weight | Why this weight |
|---|---|---|---|
| `best` | interest shown, summed, as a share of the most any path of shots of 6 to 60 s, each a new view, could show (exact, by dynamic programming) | 4 | what is worth watching is on screen: what a viewer comes for |
| `air` | of the half seconds in which some Soul does something, the share in which a Soul in the picture does | 2 | never miss live action; half of `best`, because the two overlap |
| `first15` | of the events, the share with one of those who began them in a picture within 15 s of their start. Events: a talk, a begun activity, a thing handed over, an act that is not brief, a ride, an instrument taken up | 2 | something new is found in time |
| `first8` | the same within 8 s | 1 | sooner is better, but it counts the same events again |
| `stays` | 1 − (departures from a scene still developing, in 10 minutes) / 10, at least 0. A departure: a change of scene away from Souls. Still developing: news in it within the next 5 s, and the next scene is not clearly better | 2 | stay until the play is over |
| `reason` | of the changes of scene, the share with news in the scene left or the scene taken, from 2 s before to 1.1 s after | 2 | every cut has a reason |
| `ends` | **seen to the end**: of the departures from a scene in which something worth 2 or 3 went on while it was in the picture: the share made when nothing worth 2 or 3 goes on there any more, however long that is ago. One in the middle, but to a clearly better scene, is not counted | 1 | few departures count, so it is the noisiest |
| `groups` | of the half seconds in which some scene has two or more Souls each doing something worth 2 or 3, how much of such a scene is in the picture: the interest shown of it, as a share of its worth, on average | 1 | only some recordings have many |
| `main` | share of the time on Souls in which the first Soul of the framing is worth the most in its scene (or as much) | 1 | the framing itself is not judged here |
| `rhythm` | of the half seconds in which some Soul does something, the share that is in a good part of a hold: the hold lasts 6 s or more; not past the 60th second of a view, unless nobody outside the picture's scenes does anything; and somebody in the scene has done something within the last 5 s. That share, times the middle view / 12 s where the middle view is shorter | 1 | 15 s, 30 s, sometimes 60 s; dead air is no hold |
| `rules` | 1 − (hard rules broken, in 10 minutes) / 10, at least 0 | 3 | flicker and jumping back are what a viewer notices first |

**Hard rules**: a shot lasts 6 s or more (3 s when the speaker changes inside one talk; the last shot is not counted); and no jump back: no change
to a scene left less than 120 s ago in which nothing has begun since, unless it is the turn of that scene: something worth 2 or 3 goes on there and went on in the scene left for it, and nobody else outside the
picture who does such a thing has waited longer to be seen (a rota among lone painters is no jumping back; coming back from somebody idle or from the town is). And no camping: at most 120 s on one scene while another group (two or more Souls each
doing something worth 2 or 3) has been at it for 60 s and was not in the picture for 120 s. Coming back to a scene within 120 s goes on with its clock: a look at the town ends nothing. Camping counts once past 120 s and again every 60 s of it. It is a rule for
automatic Broadcast: whoever chose a channel stays there (`chosen` in `score`). The reference also keeps every view to 60 s, and the random directors every hold,
unless nobody else does anything.

### The reference, the aims, and what is left out
- **Reach** of a question: the most a path found for that question alone gets under the hard rules. Where this is not above the 90th in a hundred
  of `random, Souls`, the recording cannot tell a good director from chance: the question is **out** there. It has no aim, and it is not in the whole.
  The questions the owner named and `rules` are never out for this reason; the table still says where chance gets as far. A question with nothing
  to judge in a recording is out there for everybody.
- **Reference path**: one path of shots, knowing the whole recording, that keeps the hard rules and has the highest whole (of the questions that are not
  out) that a search finds (`reference` in score.mjs). It is the best found, not proved the best; a list that beats it is named under the table.
- The aim of a question is **85 %** of what the reference reaches; the aim of the whole is **90 %** of the reference's.

### The whole is only a hint
**The whole** is the weighted mean of the questions that are not out. The weights were written after a first table of single measures had been seen, and the
order of the directors can turn with them. So it is never quoted alone and decides nothing. It is also given with three other sets of weights:

| Weights | best | air | first15 | first8 | stays | reason | ends | groups | main | rhythm | rules | Sense |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| the weights | 4 | 2 | 2 | 1 | 2 | 2 | 1 | 1 | 1 | 1 | 3 | above |
| `equal` | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | no opinion |
| `craft` | 2 | 1 | 1 | 1 | 3 | 3 | 3 | 1 | 1 | 2 | 3 | how it is cut counts most |
| `events` | 4 | 2 | 3 | 2 | 0 | 0 | 0 | 2 | 1 | 0 | 1 | what is seen counts most |

### The rule for a winner
One director is better than another only if:
1. it is ahead on `best` by **3 points or more** in the mean of every recording;
2. it is not behind on any other question of the rule: `groups`, `rhythm`, `stays`, `ends`, `rules`, and the viewer's own Souls, `mineTie` and `mineWorse`.
   Behind is: clearly, beyond the noise, in any recording; or by 3 points in any recording where no noise is known; or, however little, in five of six recordings.
   And in every recording its middle view lasts 12 s or more, and it camps no more than the other;
   and its camera (`camera`, below) has no more new views a minute than the other's over all recordings together, and in none more than a tenth more;
3. that holds in at least **six independent recordings** (another world, or another cast; two pieces of one evening are one recording) in each of which every question
   of the rule has been judged and the camera measured. A question with nothing to judge is "not judged": such a recording can speak against a director, and cannot make it better.

Seeds that gave the same list are one viewing: their mean counts once. Where a director has one list only, no noise is known.
Openings (`mineTie`, `mineWorse`) are weighed otherwise: moment by moment, both directors at the same moments with the same Soul. Each moment counts once, however
many different lists it gave; the noise is how the difference changes from moment to moment. Fewer than six common moments judge nothing.
This was mended on 26 December, after the results of three recordings were known; it changes no winner.

`contest.mjs --verdict` reads several contests and says which of these hold, and in words which of them bar a director. "Not better" is not "worse".

### Random directors
Both keep the hard rules (a single jump back slipped through in 2 of 40 viewings) and draw their shot lengths from those of today's director on the same recording (its shots of 6 to 60 s). They draw a body for
each shot, always another one; where every other body would be a jump back, the shot goes on. Neither takes town views. The framing holds what a
director can see: the body drawn, first, and the nearest others within 8 m as the shot begins, as many as today's framings hold (that number is drawn from
today's too). The true scenes are not told to it.
**`random, all bodies`** draws among all bodies in the world, also those nobody plays: the fair opponent of a director that does not know them apart.
**`random, Souls`** draws among played Souls only: the fair opponent of one that does. The second is the one used for reach.

**`random, held 60 s`** is another kind, the plain opponent: a Soul that does something at that moment, by chance, held for 60 s whatever happens, then another. It knows who is
busy then and nothing else, but for the pause between two lines of a talk, where the truth knows that the talk goes on (about 1 pick in 80). When nobody else is busy it takes an idle
Soul (20 to 32 % of its picks). It may break a hard rule. Who does not beat it loses more by leaving than it wins by choosing.

### About many viewings
A single path cannot answer these; their aims are the plan's own.

| Measure | Definition | Aim |
|---|---|---|
| `sameRates` | one seed at 10, 20, 30 and 60 frames a second: share of half seconds in which all four show the same scene (or the same body nobody plays, or a view) | 95 % or more |
| `opening` | 200 openings with 200 seeds at one moment with several scenes: share of the commonest first scene | 40 % or less |
| `mineTie` | does Broadcast **open** with the viewer's own Souls: openings where the two best scenes are within 10 % of each other over the next 10 s and the viewer's Soul is in one: share whose first scene is that one | 70 % or more |
| `mineWorse` | the same question, where the best scene is worth at least twice the viewer's | under 10 % |

Both ask only what Broadcast opens with, not whether one's own Souls get their share while it runs. Openings at fewer than 6 different moments judge nothing.

### Numbers without an aim
`clean` (**cut within 2 s of the end**: of the departures `ends` counts, the share made within 2 s after the last thing there ended; polish, not a question),
`left` (departures from a scene still developing, in 10 minutes), `changes` (of scene, in 10 minutes), `hold` (the middle hold, s), `over60` (share of the
time in holds of more than 60 s), `length` (the middle time from cut to cut, s), `view` (the middle view, s), `camera` (a new view every … s, measured on the
camera itself: a cut, another Soul in front, 30 degrees round it, or 1.6 times its size, and not because the Soul alone has moved; the shot list does not tell when the camera wanders within a framing. Measured with
`--camera <seeds>`; it is in the rule for a winner), `angles` (cuts within one scene, in 10 minutes), `returns`, `short` and `camped` (hard rules broken, in 10
minutes; the table has them under `rules`, which cannot fall below 0), `nobody` (share of the time on a body no Soul has), `views` (on a town view), `first50` (seconds from an event's start to its first picture, the
middle), `storylines` (of the talks and activities of two or more Souls that last 60 s, the share seen within 120 s).

**Noise**: every number is the middle of its seeds with the range from the 10th to the 90th in a hundred. Two directors are compared by the
difference of their means with its 95 % interval. That is the noise of the draws on one recording, not of other worlds. The table says how many
**different lists** a director's seeds gave (the same first Souls in the same order is one list): where there is one, its range says nothing, and it counts as one viewing.

## Tests
`node --test tools/film/camera-reel/replay/*.test.mjs`: every measure is shown one good and one bad made-up shot list.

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
- 26 December, after a second reader and before any whole score was computed anew. No new director had been scored. The weights are the same as before.
  - Cuts were judged only where the director's own name for its choice changed: the same pictures scored 80 or 94 by how they were called. Now the
    scene in the picture decides (`stays`, `reason`, `ends`, `rules`, `rhythm`, and all measures about many viewings).
  - Turning to another Soul of the same scene counted as leaving it. It no longer does. `stays` was a share, which hid how often it happens; it is
    now a count in 10 minutes.
  - `rhythm` was the middle shot length: holds of minutes on one scene passed, and a middle of 30 s did not. It now looks at holds. The longest
    hold moved from `rules` to `rhythm`, and `rules` became a count, because more cuts made the old share better.
  - Whoever ever joined an activity counted from its start to its end; now from joining to leaving.
  - Three Souls that had danced for 100 s were worth 1.05, one glance of a second 1.97. The worths are new (the table of ten). Brief things alone are no
    longer news, so a glance is no reason for a cut.
  - `ends` asked for a cut within 2 s of the end. The world says that a talk is over only up to 8 s after its last line, so almost no cut could
    count; now it asks whether the thing was let end, and it looks at the whole scene.
  - `groups` was "seen once within 2 minutes", which chance reaches; that is now the number `storylines`. `groups` asks how much of the time with
    Souls doing something together is shown.
  - Random was handed the whole true scene as its framing. It now gets what a director can see.
  - Questions that were out still counted in the whole. Out now means out; the owner's questions are never out.
  - The rule for a winner is new, and the whole decides nothing.
  - Talks between people who name nobody are now seen (`WorldFacts`, #10957): who hears a line is worked out from where everybody stands.
  - Page against box asked for the same subject 90 % of the time. Two different seeds could reach that, and so could a page without any facts, while frame
    times off by 1 ms could miss it. It now compares facts, decisions and a director that lives on starts and ends.
- 26 December, #10957 at 1d6487ea57 in place of 1095b1702a: a named one out of reach makes no talk, a third one no longer joins by speaking to nobody,
  seated bodies hear from their seats. The rules above are the same. Three recordings had been scored on the older truth; all were scored again.
- 26 December, decided by the project after the busy recording had been scored once, and before any score with the new rules: an instrument is worth 2.5,
  riding 2, sitting or standing awake 0.5, asleep 0. Before, all four were 0, and in 135 of 598 s of that recording nobody was worth filming. The order behind it:
  several Souls first, active doings next, one's own Souls in ties. No other number changed. So that dead air stays dead air, "does something" means worth 1
  or more.
- The same day, for the judge alone: with hindsight a talk goes on for 20 s of silence instead of 8, and ends with its last line whoever walks off. What another tool
  says of the busy recording has two talks, `Happenings` five of a line each; now they are two.
- The same day, a mistake in reading, no rule: who boards in the same half second as its last step was missed as a rider (a ride of 655 s in recording A).
  Found by holding this truth against that recording's own account of what happened, before A was scored. Who is held is now read from the records themselves.
- The same day, after a second reader had tried to win by tricks, and before the busy recordings were scored by any of these rules (the two pieces of 25 December had been
  compared once by the rules of the entry before; those numbers are withdrawn). The aims, the weights and the worths are the same.
  - One shot of 30 minutes naming 16 Souls had all of `best`, `groups`, `rhythm` and `stays`; six Souls of six scenes nearly so. A picture now holds what fits
    one frame, earns of a scene what it shows of it, and one view fades past 60 s.
  - The 60 s of `rhythm` were those of the hold. They are now those of the view: staying with a scene that goes on, with new shots inside it, costs nothing.
  - The best path could not stay on one Soul with a new shot; now it can. Its framings put its Soul first.
  - The rule for a winner had no hard rules and no own Souls in it, took any lead beyond the noise, never saw a small loss in every recording, took
    a question without anything to judge as no loss, and counted one list fifty times.
  - A talk goes on for 45 s of silence, no longer 20: pauses at a table are 24 to 27 s long. It is the number the recorder of the busy worlds uses. Listeners
    dropped out of a talk between lines addressed to others; now they stay.
  - Tests for each trick, for the 60 s of the random directors, and for `rhythm` with several scenes in one picture. Each rule was taken out once: a test fails.
- The same day, after the second reader's third look, before any director was scored by these rules: the middle view lasts 12 s or more (another size every 6 s had `best` 98 and
  `rhythm` 100); no camping (up to 588 s on one scene had `rules` 100 and never showed 2 of 15 busy Souls); a close-up holds its first Soul only (naming the
  scene in it had 94 for 56); a director with one list a recording can be behind, by 3 points (it never was). A test for each.
- The same day, after the same reader's fourth look and the first table of the 10-minute busy recording (the try-out); recording A had not been looked at.
  - Camping took points of `rules`, and a director that broke other hard rules less could still win by it (26 of 30 minutes on one scene). Now who camps more
    cannot win. A group counts only once it has been at it for 60 s; before, one that had begun 5 s ago did.
  - Going round among four to eight lone painters counted as jumping back each time. Now it does not, while it is the turn of the one gone back to.
  - `ends` looked only at the last 10 s before a departure. Who saw a thing to its end and stayed on for longer was not counted at all: of 440 departures 90 were of this
    kind, and 30 more ended well, but only 30 of 350 were told. It is two numbers now: `ends`, seen to the end, and `clean`, cut within 2 s of it.
  - Openings at fewer than 6 different moments judge nothing about one's own Souls.
  - New lines without an aim: `clean` and `camera`.
- The same day, after the fifth look; recording A had still not been scored.
  - A look at the town every two minutes ended the camping; now the clock goes on, and a group is unseen when it was not in the picture for 120 s.
  - Most jumps back let off as somebody's turn came from an idle scene or the town. Those count again.
  - `camera` is in the rule for a winner, and no longer counts a view that is new only because the Soul moved.
  - From here the scoreboard stays as it is until the owner has chosen a director.
- A recording nobody may know anything of yet is made with `--quiet`: it says only `done` or `failed`.
- 26 December, walls: a recording now keeps each thing's solids, doorways and stairs and the ground's heights, which the page's reader of the past leaves out. Before, the replay's camera
  flew through houses where the page's cuts. Every number of a contest held on a recording of the first kind is to be made again.
- 26 December, a fault of the count, no new rule: a glide to a new choice begins a new entry in the shot list, and every entry was counted as a cut, against the definition of a shot above.
  Since the first version. 23 to 28 % of today's entries are such glides, so today's director, `stories` and any that glides had more short shots, a shorter time from cut to cut and lower
  `rules` than they should. The plain opponent and the best path have no glides. The random directors draw their shot lengths from today's, so theirs become longer.
