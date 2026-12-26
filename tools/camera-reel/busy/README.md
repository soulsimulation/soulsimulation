# A busy world to judge the camera by (#10942)

One command starts a local Eden with scripted minds, brings the timetable's Souls in as released clients, plays the
timetable, waits until the last minute stands in the world's history, stops what it started and leaves one folder.

    node tools/camera-reel/busy/busy.mjs a --out .local/busy/A          # 16 Souls, 30 minutes; b and unseen c alike
    node tools/camera-reel/busy/busy.mjs trial --out .local/busy/trial  # 4 Souls, 3 minutes
    node tools/camera-reel/busy/busy.mjs <file.json> --check            # what is wrong with a timetable; starts nothing
    node tools/camera-reel/busy/happened.mjs .local/busy/A              # reads the recording again

No model, no browser and no graphics card for a recording. `V2_BIN` and `V2_REPLICA_PKG` (and `SOULS_REPLICA_PKG`, the
same folder) name prebuilt programs. Recordings never go into git.

**The folder:** `world/world/history` (the recording: the world's own public history), `world/store` (its live stream, in
one piece: the world is run with `SOULS_STREAM_GENERATION_PARTS=0`, and a recording whose stream is in several is
refused), `cast.json` (names, bodies, whose are the viewer's own, the time's zero), `happened.json`, `numbers.json`,
`played.json` (what was asked), `names.json`.

**When it is there it is whole.** It is made in `<out>.part-…` and takes its name at the very end. When something fails
before the world is copied and the copy compared, the world stays where it stood and the last lines say where. The tool
ends with 0 when at least 90 % of the planned scenes happened and everybody came, with 3 when the recording is whole but
poor (`numbers.json`, `poor`, says why), with 1 when there is none. Whatever it started it ends, by process id.

**`happened.json` is read from the world's history, never from the timetable** (`happened.mjs`): who, what kind, where,
from when to when, how it ended, how many. A step that was refused is not in it; `refused` lists those with their words.
An act has `from` (asked, its walk included) and `begun` (its first move at the thing). One that began and did not come to
its end is in it with `failed: true` and the world's word for why: something was to be seen, but not what was planned.
A talk is made of lines whose speakers heard each other, as the world itself wrote down who heard each line (`heard`); a
line said to somebody (`to`) who did not hear it is no talk.

**`numbers.json`** holds the planned scenes beside it: which truly happened, and for how long each had to last to count
(`wanted_s`: half its time for people seated together, a third for a dance, a high five only has to be done), the scenes
that began late, who never came, the refused walks before the beginning, and the longest quiet.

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
| `solo` | acts one after another | `acts` (`paint:@street-easel-1 picture=…`), `again`, `rest`, `end` |
| `move` | walk or jog along points | `path`, `gait`, `again` |

A Soul is in one scene at a time. Small delays, spots and gaits come from the timetable's `seed`. `timetables/unseen/`
is for whoever judges, not for whoever writes a director.
