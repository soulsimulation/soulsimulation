# A busy world to judge the camera by (#10942)

One command starts a local Eden with scripted minds, brings the timetable's Souls in as released clients, plays the
timetable, waits until the last minute stands in the world's history, stops what it started and leaves one folder.

    node tools/film/camera-reel/busy/busy.mjs a --out .local/busy/A          # 16 Souls, 30 minutes; b and unseen c alike
    node tools/film/camera-reel/busy/busy.mjs trial --out .local/busy/trial  # 4 Souls, 3 minutes
    node tools/film/camera-reel/busy/busy.mjs <file.json> --check            # what is wrong with a timetable; starts nothing
    node tools/film/camera-reel/busy/happened.mjs .local/busy/A              # reads the recording again

No model, no browser and no graphics card for a recording. `V2_BIN` and `V2_REPLICA_PKG` (and `SOULS_REPLICA_PKG`, the
same folder) name prebuilt programs. Recordings never go into git.

**The folder:** `world/world/history` (the recording: the world's own public history), `world/store` (its live stream, in
one piece: the world is run with `SOULS_STREAM_GENERATION_PARTS=0`, and runs on until the stream too has passed the end;
in several pieces, or 5 s or more short, the recording is refused, and less than that is cut off: `trimmed_s`),
`cast.json` (names, bodies, whose are the viewer's own, the time's zero), `happened.json`, `numbers.json`,
`played.json` (what was asked), `names.json`.

**When it is there it is whole.** It is made in `<out>.part-…` and takes its name at the very end. When something fails
before the world is copied and the copy compared, the world stays where it stood, in a folder named after the recording
and its hour, and the last lines say where. The tool ends with 0 when at least 90 % of the planned scenes (walks not
counted) and at least one of every kind happened and everybody came, with 3 when the recording is whole but poor
(`numbers.json`, `poor`, says why), with 1 when there is none. Whatever it started it ends, by process id.

**`happened.json` is read from the world's history, never from the timetable** (`happened.mjs`): who, what kind, where,
from when to when, how it ended, how many. A step that was refused is not in it; `refused` lists those with their words.
An act has `from` (asked, its walk included) and `begun` (its first move at the thing). One that began and did not come to
its end is in it with `failed: true` and the world's word for why: something was to be seen, but not what was planned.
Those the world itself broke off are also in `broken_off`: whoever asked was told of no refusal.
A talk is made of lines that share two people, who spoke or heard. Who heard a line (`heard`) is not in the record of an
ordinary `say`: it is worked out by the engine's rule from where everybody stood and what they were in at that moment (in
an activity, its members within 30 m; else whoever is within the line's 5 m; and the Soul it was said to, within 5 m). A
line of which the world told its speaker that the Soul did not hear it counts as unheard.

**`numbers.json`** holds the planned scenes beside it: which truly happened, and for how long each had to last to count
(`wanted_s`: half its time for people seated together, a third for a dance, a high five only has to be done; a Soul by
itself is at it for half the time, pauses of up to 30 s between two acts counted in, with half of the different acts done
on their own things), the scenes that
fell short by 5 s or less (`near_misses`), for every kind that never happened why (`scene_kinds`), the scenes
that began late, who never came, the refused walks before the beginning, and the longest quiet.

A Soul that has no body in the world yet is asked in again, for up to 5 minutes; the log says who is missing and what the
world answered. What the world refuses ends the recording at once, but for a full arrival place, which can pass.

A is poor by the count (20 of 23); it is used all the same, because judging reads `happened.json`, not the plan.

## A timetable

Data in `timetables/<name>.json`; `--check` and the tests read every one. `cast`: `name`, `home` `[x, z]`, `yours`,
`joins` (a time: it arrives then). `loads`: loose beams by `name` and `at`. `scenes`: `id`, `play`, `from`, `to`
(`m:ss`), `who`, `late` (`{name: seconds}`), `least` (how many must be in it to count), `lines` (`[who, words]`) and:

| `play` | What the Souls do | Fields |
|---|---|---|
| `sit` | each to its seat, talk (seat them under 4 m apart, or they do not hear each other), up again | `seats` (things by name, one a Soul; the same bench twice for two) |
| `talk` | stand about a point and talk | `at`, `lines` |
| `together` | the first invites, the others accept | `activity` (as `together kinds` names it), `at`, `joinAt` (when each comes: it grows), `short` (it ends by itself) |
| `carry` | a crew lifts a load and sets it down elsewhere | `load`, `bring`, `then` |
| `ride` | board a thing at its stop | `thing`, `at` |
| `solo` | acts one after another | `acts` (`paint:@street-easel-1 picture=…`), `again`, `rest`, `end`; `at` for what the world doesn't walk to: a bed to sow or weed has to be within an arm's reach of it |
| `move` | walk or jog along points | `path`, `gait`, `again` |

A Soul is in one scene at a time. Leave time for the walk to a seat: about 0.9 s a metre outside, up to 3 s a metre into a
house. Small delays, spots and gaits come from the timetable's `seed`. `timetables/unseen/`
is for whoever judges, not for whoever writes a director.
