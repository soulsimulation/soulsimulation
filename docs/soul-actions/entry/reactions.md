# Reactions: things that begin something by themselves

One page of the [entry format](../entry-format.md); its index names the others and the rules that hold everywhere.
Somebody comes near or waves, a field changes, the light, the weather, an hour: section 28, `reactions`.

## A reaction

A form is what somebody does. A reaction is what the thing does when nobody does anything to it
([#11548](https://github.com/soulsimulation/soulsimulation/issues/11548), the rules of
[#2853](https://github.com/soulsimulation/soulsimulation/issues/2853)). It is written on the thing that changes, by a name
of its own, and has the same needs and changes as a form:

```json
"state": {
  "running": { "n": 28, "type": "bool", "default": false, "audience": { "rule": "everyone" } },
  "visited": { "n": 29, "type": "bool", "default": false, "audience": { "rule": "everyone" } }
},
"forms": {
  "falls_silent": { "who": "world", "starts": "timer", "steps": [],
    "needs": [{ "need": "state", "field": "visited", "is": false }],
    "effects": [{ "change": "set", "field": "running", "to": false, "event": "fell_silent" }] }
},
"reactions": {
  "wakes": { "when": { "on": "body_entered", "within_mm": 3000 },
    "do": [{ "change": "set", "field": "running", "to": true }, { "change": "set", "field": "visited", "to": true }] },
  "is_left": { "when": { "on": "body_left", "within_mm": 3000 },
    "do": [{ "change": "set", "field": "visited", "to": false },
           { "change": "timer", "form": "falls_silent", "after_us": 20000000 }] }
}
```

- **What begins it** (`when.on`):

  | `on` | Begins when | Also says |
  |---|---|---|
  | `body_entered` | somebody comes within `within_mm`, once for each who comes; with `at_least`, once as so many are there | `within_mm` 500 to 20000, `at_least` 2 to 100 |
  | `body_left` | the last of those who were that near has gone (0.5 m farther) | `within_mm` |
  | `unlinked` | the last who was tied to it by one of these links is tied no more, however that came: left, walked off, was away two minutes, is gone from the world | `links`: names of its own links |
  | `gestured` | somebody that near makes this gesture, at it or at nothing | `gesture` (`wave`), `within_mm` |
  | `changed` | a field of its own changes | `field` |
  | `linked_changed` | a field of the thing it is tied to by this link changes, however far that stands | `link`, `field` |
  | `near_changed` | a field of a thing of this kind changes, that near and on one floor | `kind`, `field`, `within_mm` |
  | `world` | the light or the weather changes, or an hour of the world's day begins | `field`: `light`, `weather` or `hour` |

  One that looks at a value may say which, with `is` or `not`: `{"on": "world", "field": "light", "is": "dusk"}`.
  Somebody who rides in something is near where it stops, not as it goes by. Who sleeps there is there.
- **What it doesn't see.** What not everybody may see begins nothing on another thing: a field whose `audience` is not
  `everyone`, a thing in a closed container, somebody who hides in one. A thing's own fields it always sees.
- **What it needs** (`needs`): `state`, `sum`, `any`, `slot_free`, `linked` and `unlinked`, as a form's, about the thing
  itself. Where one does not hold, nothing happens and nothing is said. There is no "otherwise": write a second one with
  the other need.
- **What it does** (`do`): `set`, `add` (by so many, as far as `min` and `max` let it), `rate` (`per_s`, of a `timed`
  field) and `timer` (start a form of its own later). It changes its own thing. For another thing to change, that one
  looks at this one (`near_changed`, `linked_changed`).
- **It is about things.** A reaction moves, speaks for and decides for no Soul, makes no offer and joins nobody to an
  activity. It never draws either: start a form by a `timer`, and that form may ([`draw`](steps-and-effects.md#an-outcome-nobody-chose-draw)).
- **It ends.** Reactions that would set each other off without end are refused as the kind is defined, `kind.effects`,
  naming them in their order. One that puts a timer of 50 ms or more between is a clock and may go round. In a world, at
  most eight begin one after the other; the next is not begun, and the thing's history says `too-many-steps`.
- **It lasts.** A reaction is due on the thing as it begins, in the same tick's record, and is done in the next one. A
  world started again goes on with what was due, and holds what was changed. `body_left` begins at a start only where
  nobody is near and a plain `set` of it is not so yet: that field tells that somebody was there.
- **The last has gone** (`unlinked`) is decided as the tick ends: two who go in one tick are one end, and where somebody
  else is tied by then nothing has ended. A start of the world ends no tie. A game that is new again for the next
  players (`content/kinds/play/petanque_piste.json`) is `{"when": {"on": "unlinked", "links": ["side_a", "side_b"]}, "do":
  [...]}` with a `set` for each field; what a `set` can't write (a list, links) goes into an act a `timer` starts.
- **Its name** is its own: not one of the thing's acts', and not `take`, for a thing with an act of that name can be
  carried (`names_taken` in [`content/reactions.json`](../../../content/reactions.json)).
- **Its limits.** 32 to a kind. At most 1000 things of a world look at what is near; one more is refused
  `kind.too-many`. At most 64 begin in one tick, the others in those after it. A thing nothing happens near costs nothing.

An act that waits stays refused: a Soul does something now or not at all (rule 6), and what happens later is the thing's.
