# A busy world to judge the camera by (#10942)

One command starts a local Eden with scripted minds, brings the timetable's Souls in as released clients, plays the
timetable, waits until the last minute stands in the world's history, stops what it started and leaves one folder.

    node tools/camera-reel/busy/busy.mjs a --out .local/busy/A          # 16 Souls, 30 minutes; b and unseen c alike
    node tools/camera-reel/busy/busy.mjs trial --out .local/busy/trial  # 4 Souls, 3 minutes
    node tools/camera-reel/busy/busy.mjs <file.json> --check            # what is wrong with a timetable; starts nothing
    node tools/camera-reel/busy/happened.mjs .local/busy/A              # reads the recording again
    node tools/camera-reel/busy/open.mjs .local/busy/A --out <folder>   # opens it in the page's replay (needs a browser)

No model, no browser and no graphics card for a recording. `V2_BIN` and `V2_REPLICA_PKG` (and `SOULS_REPLICA_PKG`, the
same folder) name prebuilt programs. Recordings never go into git.

**The folder:** `world/world/history` (the recording: the world's own public history), `cast.json` (names, bodies, whose
are the viewer's own, the time's zero), `happened.json`, `numbers.json`, `played.json` (what was asked), `names.json`.

**`happened.json` is read from the world's history, never from the timetable** (`happened.mjs`): who, what kind, where,
from when to when, how it ended, how many. A step that was refused is not in it; `refused` lists those with their words.
An act has `from` (asked, its walk included) and `begun` (its first move at the thing). A talk is
lines said to one of its speakers or within the 5 m the world lets talk carry. `numbers.json` holds the planned scenes beside it: how many truly happened, and the longest quiet.

## A timetable

Data in `timetables/<name>.json`; `--check` and the tests read every one. `cast`: `name`, `home` `[x, z]`, `yours`,
`joins` (a time: it arrives then). `loads`: loose beams by `name` and `at`. `scenes`: `id`, `play`, `from`, `to`
(`m:ss`), `who`, `late` (`{name: seconds}`), `least` (how many must be in it to count), `lines` (`[who, words]`) and:

| `play` | What the Souls do | Fields |
|---|---|---|
| `sit` | each to its seat, talk (seat them under 4 m apart), up again | `seats` (things by name, one a Soul; the same bench twice for two) |
| `talk` | stand about a point and talk | `at`, `lines` |
| `together` | the first invites, the others accept | `activity` (as `together kinds` names it), `at`, `joinAt` (when each comes: it grows), `short` (it ends by itself) |
| `carry` | a crew lifts a load and sets it down elsewhere | `load`, `bring`, `then` |
| `ride` | board a thing at its stop | `thing`, `at` |
| `solo` | acts one after another | `acts` (`paint:@street-easel-1 picture=…`), `again`, `rest`, `end` |
| `move` | walk or jog along points | `path`, `gait`, `again` |

A Soul is in one scene at a time. Small delays, spots and gaits come from the timetable's `seed`. `timetables/unseen/`
is for whoever judges, not for whoever writes a director.
