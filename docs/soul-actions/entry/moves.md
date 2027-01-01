# Moves: how a body does it, and how it is drawn

One page of the [entry format](../entry-format.md); its index names the others and the rules that hold everywhere.
A move and its timing, its drawing, a movement only one kind has, and where the hands go on a thing one plays.

## A move

A form's `move` step names a move and a point; moves are their own data in `content/moves/<name>.json`
(SA-D4, [#2856](https://github.com/soulsimulation/soulsimulation/issues/2856); feeds Engine v2 B2, [#2681](https://github.com/soulsimulation/soulsimulation/issues/2681),
and T9, [#2663](https://github.com/soulsimulation/soulsimulation/issues/2663)). `souls-move/1`: `claims` and `blocks` (resource
classes `locomotion`, `manipulator`, `gaze`, `voice`, never anatomy), `cancels_on` (`claim_taken`, `out_of_reach`),
`effector` (`hand`, `held_point` or `aim`), `reach_mm` (whole millimetres: at most 700 for contact, or 20000
for `aim`) and `phases` in whole microseconds:
`start_up_us`, `recovery_us` and for a slide `slide_us`. `seated: true` (#4143) marks a move made from a seat (a
stretch, a slump): a body a seat, a bed or a standing slot holds makes it with its legs left to the slot, which its
`locomotion` claim and block then skip; any other move that claims the legs is refused there `resource-held`. `ground: true` (#5729) marks a move done on the ground (push-ups, yoga): a body a
slot holds standing is refused it `move-needs-ground`; a body on the ground makes it where nobody else and no thing is in
the way of its length, a few steps off if need be, and is refused `no-free-ground` where there is no such place (#11864). `lying: true` marks a move that is made lying on a thing too, whatever the
thing (sit-ups on a gym bench, the sky watched from a hammock): a body lying in a slot makes it with its legs left to
the slot; one who sits there is refused it as before. `round: {side, turn_us}` (#7374) makes a move go once round
its contact: from contact the hand on `side` (`left` or `right`) keeps hold of the point while the world's mover takes
the body round it at the distance it stood, in `turn_us` (1 to 8 s; never faster than a walk). A round claims
`locomotion` (every leg), reaches with a `hand` and ends in `hold_us`, which the round ends: `done` once round,
`round-blocked` where something stops the body, `out-of-reach` when the point itself, not just the thing, is beyond
`reach_mm` (`swing_round`, on a lamp post's `grip` or a path light's `cap`). `uses_held: true` (#7243) marks a move made with what the hand
holds (a toast raises the cup): where the step is given the body's empty hands (a form's or an activity's move), a
one-hand move takes a hand that holds a thing when one does, never an empty one in its place; with none, or where no
empty hands are given (a form that needs a thing in the hand), the first free, as before; the record names that hand, so the page draws the move on it and the thing
held moves with it. Contact is the one instant at the end of start-up; a phase
includes its start and excludes its end. A key or unit in ticks is refused. `press` goes to a point; `slide` goes to a
point and then to a second one. Five more hand moves share that shape (SA-D4b, [#2857](https://github.com/soulsimulation/soulsimulation/issues/2857)):
`swing` (a hinged leaf pushed through its arc), `stroke` (a hand drawn along a line), `tug` (a handle drawn down) and
`knock` and `lock` (one contact, like `press`, with their own timing). The middle phase of the first three is named
`slide_us` and is the same straight path; an arc or a rotation is the viewer's to draw. `turn` grips a thing and
holds there while it turns over in place (a sand timer): its middle phase keeps the hand on the grip (the record's
second point is the grip). A rope pull is a `tug`. `push_along` (#11213) is for a push at somebody in a place that hangs and goes to and fro: the hand stays with them for one beat, and its `at` is the point
where they come to at that end of their way. `pour` (SA-D5a, [#2858](https://github.com/soulsimulation/soulsimulation/issues/2858)) has the effector
`held_point`: a named point of the thing in the hand (a spout), so the reach is measured from it. Its `pour_us` is a
contact window after start-up (a move slides or pours, not both); the record adds `effector_mm`, the point's offset from
the hand, and the hand is placed so the point stays on `contact_mm` (the target's rim) for the window. `effectorAt` gives that point. `consume` (SA-D5c, [#2860](https://github.com/soulsimulation/soulsimulation/issues/2860)) is a sip or a bite: the same effector, a window `consume_us` per `count` in the record at the body's mouth point (`contact_mm`), claiming the hand and the mouth (`voice`) and leaving the gaze free. At a point of role `outlet` of a thing the body does not hold (a fountain's spout) the page draws it the other way round: the body bends, and its mouth goes to the water (#11938). `strike` and `pump` (SA-D5b, [#2859](https://github.com/soulsimulation/soulsimulation/issues/2859)) are the same shape with the effector at the tool's head (a hammer's face, a pump's nozzle): a window `strike_us` per blow or `pump_us` per stroke, `count` of them in the record, claiming the hand only. `craft` is hand work at a point in front
of the body (carving, weaving, sewing, drilling, honing): slide-shaped, its `slide_us` is the working spell across a
small span from `contact_mm` to `to_mm`, claiming the hands by class (`manipulator`). Each hand has its own record; the
small repeated strokes inside the span are the viewer's to draw, and a longer spell is the step repeated.

```sh
node tools/entry/move.mjs content/moves    # validate every move; prints each one's provisional reference
node --test tools/entry/move.test.mjs      # acceptance, with cases in tools/entry/cases/moves.json
```

`tools/entry/pose.mjs` gives the hand's position in whole millimetres at any time from a move, a record
(`start_us`, `from_mm`, `contact_mm`, and `to_mm` for a slide) and a time. It has no imports and uses whole-number
arithmetic only (easing in permille; a position is rounded to the nearest millimetre, halves away from zero, Engine v2's
rule for positions, T4 [#2971](https://github.com/soulsimulation/soulsimulation/issues/2971); progress, a count, rounds down), so Node and a browser build give the same position. It does not check reach or
move the thing's frame into the world's: the caller passes world positions. This is the authoring diagnostic's
pose helper, not the page's rig. The native move loader accepts `hand` and `held_point` as its held-resource effector,
and `aim` as a non-contact target ([Move::from_entry](../../../v2/crates/replica/src/moves.rs)). That declaration and a
sheet do not supply the page with actual hand targets: generic press/touch and take/put contact, including crew
hand feeds, still need their stream-to-page integration and final-draw validation.

## How a move is drawn

The page draws a move from its drawing file, `content/draws/<move>.json` ([#6486](https://github.com/soulsimulation/soulsimulation/issues/6486)):
page data beside the catalog, read by no engine, so it changes without a new move hash or a world upgrade. It is one of

- `{"pose": "<id>", "whole_body": bool, "loop": bool, "seated_ok": bool, "pair": bool}`: a pose the page already has,
  by its id (`POSE_IDS` in `apps/web/src/people/activity-poses.ts`);
- `{"keys": [{"at_permille": n, "hands": [[x, y, z], [x, y, z]] | null, "lean_mrad": n, "look_mrad": n, "hop_mm": n}], "loop": bool, "whole_body": bool}`:
  a new pose as data. Each key is at a thousandth of the move's own length (its phases, a held last one left out);
  each hand's goal is from its shoulder (forward, outward, up) in whole millimetres, or `null` to leave that arm to the
  base posture, in every key or in none (so a hand with goals starts and ends at its first and last key, seated or
  not); values are eased from key to key. Its activity id is `keys:<move>`, so it never hides a pose. A drawing with a
  goal for the right hand alone is drawn on the hand the world records. Keys are refused for a move that touches a
  point the world publishes (its `contact`, a `held_point`, or a form that makes it `at` a point of a thing): that
  move is drawn by a pose that goes there;
- `{"hold": true}`: drawn as a hand hold with the member it reaches (`hold_hand`). Beside a `pose` and its flags the body does
  the pose and the one hand stays with that member's (`dance_hand_in_hand`);
- `{"clip": "<name>", "mode": "loop" | "once", "fit_us": n, "body": "stand" | "seat"}`
  ([#8128](https://github.com/soulsimulation/soulsimulation/issues/8128)): a library clip the rig carries, a whole-body
  animation as data. `clip` must be one the humanoid kit's manifest lists for every frame
  (`apps/web/public-assets/modular/humanoid/kit.json`, each frame's `clipNames`); `loop` repeats it, `once` plays it from the
  move's start and holds its last frame (`fit_us`, only with `once`: stretched to end that long after the start);
  `body` says where it is drawn, standing or on a seat, and the body's own posture is drawn anywhere else. Its activity
  id is `clip:<move>`; it takes no pose flags (it is whole-body, loops by its mode and may overlay a seat when its body
  is a seat's). Where the world publishes a hand point the clip is not played: the hand goes there.

`whole_body` lays out the whole body (it never overlays a seat; `seated_ok` defaults to its opposite); `loop` repeats
keys for as long as the record runs, and for any drawing draws one record on until the next cycle's begins (a dance on
the beat), where a one-shot pose is not repeated by it; `pair` marks a move that touches another body. Where the world's record
names a target and a contact, the hand goes there: a drawing never overrides a published contact. A move with no
drawing file draws nothing.

A new move costs two files and a page build, no page code: `content/moves/<name>.json` (and its line in
worldd's list, `v2/crates/worldd/src/moves.rs`, which a test holds to the folder), and `content/draws/<name>.json`
naming a pose the page has, keys for a new one, or a clip the rig carries. `node tools/entry/draws.mjs` (run by the web build) validates the
drawings and writes the page's table, `apps/web/src/v2-engine/draws.generated.ts`; `--check` says whether it is current.

## A movement of a kind's own (`moves`)

Section 27. A creator who misses a movement writes it into the kind that uses it ([#10933](https://github.com/soulsimulation/soulsimulation/issues/10933)):
no new move file, no page build. `moves` is a table of 1 to 16, by name. Each is a [move](#a-move) without `format` and
`move`, and beside it `draw`, how it looks:

```json
"moves": {
  "salute": {
    "claims": ["manipulator"], "blocks": ["manipulator"], "cancels_on": ["claim_taken"],
    "effector": "hand", "reach_mm": 700,
    "phases": { "start_up_us": 500000, "recovery_us": 900000 },
    "draw": { "keys": [
      { "at_permille": 0, "hands": [null, [60, 20, -600]] },
      { "at_permille": 300, "hands": [null, "brow"], "curl_permille": [0, 0] },
      { "at_permille": 700, "hands": [null, "brow"], "curl_permille": [0, 0] },
      { "at_permille": 1000, "hands": [null, [60, 20, -600]] } ] }
  }
},
"forms": { "greet": { "who": "anyone", "starts": "act", "needs": [], "effects": [],
  "steps": [{ "step": "move", "move": "salute" }] } }
```

- **Named by its kind.** A step (`move`) or a role (`move`, `moves`) of the same record names it plainly. The world stores and
  shows it as `<the kind's full name>/<name>` (`mine:board@1220…/salute`), and another kind may write that name to use
  it. The full name holds the hash of the record, so a changed movement is another one and the past keeps its own. A name
  is a small letter, then small letters, digits and `_`, at most 40, never a common move's nor `sit`, `lie` or `rise`.
  The kind's own name is at most 80 letters, as every record of the movement holds it.
- **One body, where it stands.** No `contact`, `round`, `ground` or `hold_us`, and no step makes it `at` a point of a
  thing unless its keys say `"point"`. `effector` is `hand` (at most 700 mm) or `aim` (at most 20 m); a role's movement
  that is not aimed is made at the member itself, not at another. `seated` and `uses_held` are as in [a move](#a-move).
- **On the way.** One that claims no `locomotion` is made while its Soul walks, when its act is sent during the walk, and
  the walk goes on to its own end, as with a common wave ([intents.md](../../../v2/docs/intents.md) rule 10). One that claims it ends the walk.
  It takes two acts: to rock a baby on the way home, a Soul walks, then does the baby's own `rock`, a movement with
  `uses_held` and `loop` under a step with `for_s`. The rocking ends by its own time, also when the walk is over before.
- **Drawn by keys or by a clip.** `{"keys", "loop"}`: the keys of [a drawing](#how-a-move-is-drawn), 1 to 64, at least 100 ms apart, and beside their
  values `side_mrad` (a lean to the side, + to the right), `feet_mm` (how far each foot stands from the middle) and
  `curl_permille` (`[left, right]`, how far each hand is closed, 1000 a fist). Or `{"clip", "mode": "loop" | "once",
  "fit_us", "body": "stand"}`, a clip of the list in [content/own-moves.json](../../../content/own-moves.json). A pose built
  into the page is not open to it: to use one, name the common move.
- **A hand at the Soul's own body** ([#11059](https://github.com/soulsimulation/soulsimulation/issues/11059)): in a key, in
  place of a hand's three numbers, `"brow"`, `"mouth"`, `"heart"` or `"hip"`, the hand's own side of it. The hand is laid flat there, palm to the body,
  and is open unless `curl_permille` closes it. The page finds the
  place on each body, and it goes along when the body leans or bows its head. Between a word and numbers the hand goes from
  the one to the other. Never another body's: that needs the other's own yes.
- **A hand to a point of the thing** ([#11060](https://github.com/soulsimulation/soulsimulation/issues/11060)): in keys next
  to each other, for one hand, `"point"` in place of its numbers: `"hands": [null, "point"]`. The step names the point, as
  for a common move: `{"step": "move", "move": "ring_wide", "at": "rim"}`; one that names none is refused, and so is a role.
  The first such key is the contact, at the end of `start_up_us`; the hand comes to it from the key before, rests on the
  point until the last such key and goes on to the key after. `effector` is `hand`, without `loop`, and the step has
  no `for_s`: write the step again for each time. The point's `role` is `contact`, or it rides on a moving part: at
  any other place the act is done and no hand is drawn going there. An argument may choose the point when its type is
  `part` or `field`. As for a common move, the Soul first walks up to the thing; the world measures to the point or to
  the thing's nearest side, whichever is nearer, and farther than `reach_mm` is refused `out-of-reach`. So keep the
  point at a height an arm comes to: at the foot of a tall thing the hand only reaches toward it. Only a point of the
  kind's own thing: another kind cannot use such a movement by its full name.
- **What it draws, it claims:** `manipulator` for a hand, `gaze` for `look_mrad`, `locomotion` for the lean, the hop, the
  side lean and the feet, all three for a clip. One hand drawn is made with that hand when it holds nothing, else with
  the other; with both drawn (or a clip) both must be empty, else the act is refused `hands-full`. One with
  `uses_held` is made with what the hand holds, as a common one is. A body without hands (a floating head) is refused
  `resource-missing`, as for a common move of the hands.
- **A hand is kept within the arm's length, not out of the body.** A goal inside the chest, the belly or the head is drawn
  as written: before the chest, give a hand about 150 mm forward or more.
- **The limits** are numbers in one file, `content/own-moves.json`: a hand at most 700 mm from its shoulder, lean -60 to
  550 mrad, head -200 to 450, side 280 either way, hop and feet 320 mm, half a second to a minute in all. The world asks
  them of a new record wherever it is defined, and refuses it `kind.invalid`, naming the value and the limit
  (`v2/crates/replica/src/kinds/own_moves.rs`); a world has at most 512, counted over the newest revision of each kind
  (`kind.too-many`). A kind whose movement another one names is not removed (`kind.in-use`).

`node tools/entry/own-moves.mjs <entry.json>` makes the same check in the same words, and `format.mjs` runs it on every
entry; both and the world are tested against `packages/form-rules/cases/words/own-moves.json`. The page checks the
numbers again before it draws (`apps/web/src/things/own-drawings.ts`).

**Only a kind defined in a world brings movements.** A kind of `content/kinds` or `content/activities` does not: the world
reads no `moves` there and would leave the whole kind out. `tools/entry/own-moves.test.mjs` refuses one that has them. Such
a kind uses a common move, and a new common move is a file of `content/moves` ([new-activity.md](../new-activity.md)).

## Where the hands go on a thing one plays (`plays`)

(#12041.) Whoever the link `player` names while the state `music` is not `silent` is drawn playing the thing. Where their hands go, and
what they do there, the entry says with `contact` points that have a word `plays`:

| `plays` | The hand |
|---|---|
| `press` | the fingers come down on it from above: a key, a button |
| `pluck` | the fingers go into the strings; beside a hand that holds the neck, they go across them |
| `hold` | the hand is closed round it: a neck, a tube |
| `strike` | the flat hand comes down on it: the skin of a drum |
| `beat` | a stick comes down on it, one in each hand: a bar, a gong. The page draws the sticks |

- One such point is for both hands. Of two, the left hand takes the one further to the player's left, and a neck above the
  strings. Of more, each player's hands take the two nearest to that player.
- The points are in the thing's own frame and go with its size. Whoever stands before it at +z looks toward −z and has their
  left at −x; whoever sits in a slot that faces +z has their left at +x.
- A hand gets 750 mm from the middle between the shoulders, a stick 1000 mm. The shoulders are 1340 mm over the feet of one who
  stands and 500 mm over the slot of one who sits. A point nobody gets to from a `stand` point or a `sit` slot is refused, and so
  is `plays` on a kind without `player` and `music`.
- Whoever stands to play has to get to the `stand` point, or their hands miss: no arm makes up for 300 mm. It takes two things.
  A body fits there: at least 375 mm from the thing's box, as the library's keyboard has (the harp: 400), and as far from
  whatever else stands there; nearer, the world puts them on the next free place, to one side (with a bench 200 mm from the
  harp's place: 200 mm, once 1000). And a `move` follows right after the `walk_to`, at a point straight before them (the
  harp's `touch`): the walk then ends within 50 mm of the point, without it within 300. Whoever sits is in the slot.
- A kind without `plays` is drawn as before. The page draws an instrument of its own in the hands only for a kind whose name has
  a word such as `guitar`; hide the one your shape draws meanwhile (`when`, as the library's guitar stool does), or use another name.

A harp one stands at, whole:

```json
{
  "format": "souls-entry/1",
  "kind": "my:harp",
  "owner": "thing",
  "state": {"music": {"n": 28, "type": "enum", "values": ["silent", "calm"], "default": "silent", "audience": {"rule": "everyone"}}},
  "links": {"player": {"n": 1, "from": "soul", "most": 1, "within_mm": 1000, "audience": {"rule": "everyone"}}},
  "points": {
    "player": {"role": "stand", "at_mm": [0, 0, 700]},
    "strings": {"role": "contact", "at_mm": [0, 1150, 80], "plays": "pluck"}
  },
  "geometry": {"bounds_mm": [300, 1700, 600]},
  "forms": {
    "play": {
      "who": "anyone", "starts": "act",
      "needs": [{"need": "state", "field": "music", "is": "silent"}, {"need": "unlinked", "link": "player"}],
      "steps": [{"step": "walk_to", "point": "player"}, {"step": "move", "move": "touch", "at": "strings"}],
      "effects": [
        {"change": "link", "link": "player", "from": "actor", "event": "took_up_playing"},
        {"change": "set", "field": "music", "to": "calm", "event": "played_calm"}
      ]
    },
    "stop": {
      "who": {"link": "player"}, "starts": "act",
      "needs": [{"need": "state", "field": "music", "not": "silent"}],
      "steps": [],
      "effects": [
        {"change": "set", "field": "music", "to": "silent", "event": "stopped_playing"},
        {"change": "unlink", "link": "player", "from": "actor", "event": "stepped_away"}
      ]
    }
  },
  "motion": {"how": "two_souls"},
  "loose": {"ever": true},
  "looks": {
    "model": "look:harp",
    "table": [{"do": "sound", "sound": "tune", "mood": "calm", "mode": "loop", "field": "music", "at": {"calm": 700}, "reach_mm": 12000}],
    "shape": {
      "shapes": [
        {"kind": "box", "at": [0, 60, 0], "size": [300, 120, 560], "tint": "wood"},
        {"kind": "box", "at": [0, 890, -240], "size": [70, 1560, 70], "tint": "wood"},
        {"kind": "box", "at": [0, 1650, -60], "size": [60, 80, 430], "tint": "wood"},
        {"kind": "box", "at": [0, 870, 80], "size": [5, 1500, 5], "tint": "string"},
        {"kind": "box", "at": [0, 870, 20], "size": [5, 1500, 5], "tint": "string"},
        {"kind": "box", "at": [0, 870, -40], "size": [5, 1500, 5], "tint": "string"},
        {"kind": "box", "at": [0, 870, -100], "size": [5, 1500, 5], "tint": "string"},
        {"kind": "box", "at": [0, 870, -160], "size": [5, 1500, 5], "tint": "string"}
      ],
      "round": 0, "palette": {"wood": "#8a5a33", "string": "#e6d9a8"}, "tags": ["music"]
    }
  },
  "text": {"card": "A harp one stands at.", "music": "music", "strings": "strings"},
  "card": {"text": "card", "category": "music", "synonyms": ["strings"]}
}
```
