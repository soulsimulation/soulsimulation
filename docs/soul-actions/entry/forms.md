# Forms: what can be done, by whom, with which needs

One page of the [entry format](../entry-format.md); its index names the others and the rules that hold everywhere.
A form is one act. This page: its name, who may do it, what it is sent with, what must hold first. What it then does is in [steps and effects](steps-and-effects.md).

## A form (`forms`)

Section 8. What can be done with the thing, each act under its name:

```json
"switch_on": {
  "who": "anyone",
  "starts": "act",
  "needs": [{ "need": "state", "field": "water", "not": "empty" }, { "need": "within_reach", "point": "button" }],
  "steps": [{ "step": "move", "move": "press", "at": "button" }],
  "effects": [{ "change": "timer", "form": "boiled", "after_us": 150000000, "event": "boil_started" }]
}
```

A form owned by a body's family or a kind of ground is written the same way (`owner: "family"` or `"place"`).

- **Its name**, and each argument's in `takes`, is one word an act is sent with: a small letter first, then small letters,
  digits and `_`. A definition with any other is refused (`kind.invalid`).
- **Its words** are `who`, `starts`, `takes`, `needs`, `steps`, `effects`, `stage`, `stages`, `hatch`, `ends` and
  `either_way`. A new definition whose form has another word is refused `kind.invalid`, naming the word and the nearest right one, and so is
  a form that would do nothing: it has no step, effect, stage, hatch or `ends` (#11112). A form with `stages` (each its own
  `steps` and `effects`, its effects only a `set` with a `to`) has no steps, effects, hatch or `ends` beside them, and its
  `stage` names the `int` field that counts the stages done; a form a timer starts has none. A kind a world already
  holds is read as it was.
- **who** may: `anyone`, `holder`, `world` (a form a timer starts, and only such a form), or `{"link": <type>}`.
- **starts**: `act` (a Soul's act) or `timer` (set by a `timer` change).
- **ends** (#6929, optional): a key of the text table, why the thing's activity is over once this form's effects are
  written (a dance floor's `stop_the_music`: `the_music_stopped`; a timer's world form: its time is up). The world
  tells every holder of one of the entry's roles, each at its own body and caused by this form's act:
  `souls:activity-ended {1: the thing, 2: <namespace>:<key>, 3: souls:leave}`, the reason and the one command each
  sends next, its `leave` of the thing. It releases no one: each member leaves by its own leave, as ever. Only an
  entry whose roles are its links may say it.
- **either_way** (#11808, optional): `true` on an act of two walks, to one end of the thing and to the other (a bridge's
  `cross`): it is walked from the end the walker comes to and ends at the other, so asked again it goes back. Where the
  far end is an area it ends on the ground past it (#11970), or by that end where nobody can stand there. Without it
  the two walks keep their written order, as a round or a procession wants.

## What it is sent with (`takes`)

- **takes**: named arguments, typed `slot`, `part`, `thing`, `text`, `duration`, `count` or `placement` (one of the
  [placement words](places.md#where-a-put-puts-it-place), chosen when the form is done; a `put` step's `place.at` may be such an argument). A `slot` or `thing` may
  be described with `select`: a candidate set (`of`: `things` or `free_slots`, optional `kind`, one kind or a list of
  them, optional `has`, a state field name: only things whose entry declares that field, such as a pitcher's pour
  `into` with `"has": "water"` (#8585), `in`: `this`, `here`, `parent` or `held`), an `anchor` (`me`, `this`), an `order` (`nearest`, `furthest`) and a `rank` (1, 2, ... or
  `last`), the same closed list as Engine v2 E2 ([#2709](https://github.com/soulsimulation/soulsimulation/issues/2709)).
  A `count`, a `duration`, a `value` or a `field` argument may state the value it has when the act leaves it out,
  `"promotion": {"type": "count", "default": 0}`: a whole number, zero or more, or one of its `of` (#10154). The world
  and the rules (`@souls/form-rules`) then judge and run the act as if it had given that value, so a plain chess move
  is `from` and `to`. Only a form that `starts: act` may state one. One that states none, and that no `select`
  chooses, must be given: `arg-missing` names it. A world of 0.197 or before reads the entry, passes over `default`
  and asks for the argument as it did.
  A `thing` may state one value, `"default": "me"`: left out, it is the body of who acts, so a `sit_down` with no `spot`
  is done where the Soul is (#11272). A `select` may stand beside it, for a world of 0.201 or before: that one passes
  over `me` and picks by the `select`. Any other thing is chosen by a `select` alone.
  A `slot` may be given by its name or by its full id, `<thing id>/<slot>`, as the world prints it. One of the asked
  thing itself is the same slot either way: same posture, same choices, same refusals (#11452). One of another thing is
  for a form whose `select` looks elsewhere (`in` `here`, `parent`); a form that takes the thing's own slots refuses it
  `slot-unknown` and says whose slot it is.
  A body's slot left out, asked by a body already sitting or lying in one of those slots of the thing by a form whose
  one posture step is a sit or a lie, is that body's own slot, and the form is done where it is: no rise, no second
  link (a sleep asked by a Soul lying in the bed, #7193); `slot_free` counts that place as free to it.
  So is a seat it has on another thing, when the form seats it in a place of other things (`in: parent` or `here`) and
  it can take part from there: no farther than the `within_mm` of the role the form links it to, and not facing away
  (#11308). With a role that says no distance, it is given its own seat when that is the one the select would choose. Else it
  gets up for a free one; with none free, or its own seat asked for by name, it is refused `place.not-from-here`. A
  seat that moves (a boat's) never counts: it would carry the member off.
  A `thing` argument the act leaves out is bound by its selector when the act commits (#3914): `in: this` the
  thing's own children, `here` those of the node the actor is in, `parent` those of the thing's parent, `held` what
  the actor holds (#7638: a guitar put back on its stand, a thing put in a bin), never the thing, the actor or a body; by squared distance from the anchor, ties by id; then the rank. None qualifying is
  refused by name: `none_selected` in the rules (`@souls/form-rules`), `thing.none-selected` from the world.
  A `thing` the act names is held to the same conditions as one the world picks: its selector's `in`, `kind` and `has`,
  asked before anything of the act is done, again as a walk to a seat ends, and again as the effects land if it was moved
  since. Otherwise it is refused by name with the next step: `thing.none-selected`, or `held-by-another` when it is in
  another's hand. One the actor names and can't see is `thing-missing`; one the world picks by itself needs not be seen
  (a search of a closed stump finds what is in it). A `kind` the selector does not list, such as one a creator defines, is
  right by name where the form's use of the thing says what it has to be: a form that only moves an amount into it takes
  any that declares that field, and one that only puts it into a place, or takes it out of this thing into the hand,
  leaves its kind to the place's own list. A form that does anything else with it (draws an amount out of it; `remove`:
  a log on a fire), or nothing, takes the kinds it lists and things that borrow the entry of one (a creator sets the
  thing's field 27 to that kind; the refusal says so). `here` is judged where the act takes the actor, so a thing a step
  walks to is near however far off it is when asked. A thing shown to the actor alone may be named, though the world
  never picks one. An argument only the steps name (a point to turn to) is not limited so. The world asks this; the rules
  (`@souls/form-rules`) do not yet.
  A thing slot's `fits_mm` (width, height, depth) is the room it has. A put, or a thing made into it, is refused
  `child-not-admitted` with both sizes when the thing's `geometry.bounds_mm` does not stand in it upright, as it is or
  turned a quarter. It is asked only of a slot that names no `kinds`: one that names them takes them whatever their size,
  and the entry check says so as advice (`place-names-larger`). A thing that stands in a smaller slot already stays, and
  can be taken out. A creator's own placing, in an edit, is not asked. A place open upwards states 1200 mm of height,
  whatever its rim's: what stands in it may stick out. The world asks this; the rules (`@souls/form-rules`) do not, so a
  test over every shipped case does (`tools/entry/room.test.mjs`).
  A put, or a thing made into a place, is refused `place-blocked` when something loose on the same thing lies where it
  would go, with what lies there and the next step (take it away, then ask again) (#9806). What stands in a slot is not
  loose, and what the Soul could not take away itself bars nothing: a thing no hand carries, one that needs more hands
  than its body has, one private to someone else. In a slot of several places (`places_mm`) it goes to the first free one
  where nothing loose lies in its way, whoever's that is; only with something in the way at each is the first free one
  judged so (#10329). A set-down with no spot named goes to the middle of a top, so a slot there is
  barred by the first cup set down: put a slot beside the middle where the top is also a place to set things on. The
  world asks this; the rules (`@souls/form-rules`) do not.
  A thing no hand carries (`motion.how` other than `one_hand` and `two_hands`) comes into a hand only by a form that
  needs `moves` by `push` for it; any other form is refused `moves_by`.
  A `slot` argument the act leaves out whose selector is `free_slots` `in` `this` and that no body takes (a rack's
  stand) is bound after the things: the free slot its selector ranks, by the slot's own point; none free is
  `place.none-free`. A thing so chosen that the form puts into such a place with no take first (a bicycle wheeled in)
  must be held or within reach, else `out-of-reach` by its name, before any walk (#7196). Within reach is measured from
  the slot's stand point. A walk may end 300 mm from its point: where the thing would be out of reach from there, the
  walk ends on the point, or as much nearer the thing as the put needs, never more than those 300 mm (#8799). A slot whose kinds do not
  take the thing the form puts there is passed over; when none of them takes it, `child-not-admitted` (#8745). So is
  one where something loose lies in the way; when no other is free, `place-blocked` (#9806).
  One whose selector is `free_slots` `in` `here` or `parent` and that no body takes (a board's patch a held sheet is
  mounted in) is bound after the things too: of the things its selector ranks, none private to someone else, carried
  by a body or inside a closed container the Soul may not see in, the first with a free place whose kinds take the
  thing, and that thing's such slot nearest the anchor; two things that rank the same go to the one whose stand point
  is nearer the body, else `arg-ambiguous`; none is `thing.none-selected`, whose words say whether the places that take
  it are taken or none takes it. What is put there is checked again as for a place the caller names (#8745). A place
  the form walks to is taken first when the act's own thing and the thing put, where the body does not carry them, are
  within reach from its stand point in the same way; else one they may be reached from beside, walked to at a spot that
  reaches them where the world finds one, and judged at the put; when there is none, the act is `out-of-reach` before
  any walk, with the distance and what to bring nearer (#8799). An act on a thing inside a closed container the Soul
  may not see in, or one that names such a thing or a place of one, is refused `thing-missing` before anything is
  judged or walked, in the words a thing not in the world gets: the same near and far, with a way there or none, held
  or not (#8878). A bare act word never tries, names or counts such a thing; a set-down (or a put that names a place)
  by one, a crew's lift, take or goal naming one, and an activity proposed or offered at one get the same answer, as
  does an id that never was (#8901). The same rule is asked again when such an act commits: a set-down, a held crew
  act run again or a lift whose way came back, naming a thing shut away since it was asked, ends `thing-missing`, with
  nothing moved and what is in hand kept (#8921). So are the rest (#8920): hiding is asked before whose a thing is, so
  a private thing the Soul may not see is `thing-missing`, never `object.private`; a join, a start and an accept of an
  activity or offer in such a container, a crew's put, raise, lower and unseat naming such a part or place, a prepared
  lift or take whose load was shut away before it was written, and a set-down whose check refused it, get that answer
  too. A crew's step at a private thing gets the same answer as one Soul's: a lift, a take, a put, a raise and a goal
  that name a thing, a site or a part private to somebody who is not in the crew are refused `object.private` as they
  are taken in, before anything moves, with what is private and a next step. An owner who is in the crew at that moment
  has said yes to it, for this crew alone: each crew at a private site needs its owner in it. What a crew itself holds
  its members may always set down, lower, turn or unseat where they stand, whoever's the place is; a part whose owner
  has left the crew they set down, and put in nowhere. A sit by kind never binds, names or counts a seat on such a thing, and a queue for one is `order-target-gone`, as
  for an id not in the world. Letting go is never asked of one who has a part in it: a member's leave, set-down or
  turn, a decline by one who was asked, steering by one aboard, a cancel, and a holder's lower or unseat of the part
  its crew holds. Anyone else who asks one of these of such a thing is answered `thing-missing`, as for an id that
  never was; and a leave (a form that hands the actor's body out, or one only for who holds a link, `who: {"link"}`,
  that takes that link down; and that links the actor to nothing) is done also when its thing leaves the world while it
  runs, without what it would change on that thing (#9728); and an offer that ended with its withdrawn kind is `kind-withdrawn` only to a body it asked (#8969).
  A thing given to an act that its effects move, remove, tie to, or pour from or into is asked whose it is like the act's
  own thing, both as the act starts and as its effects land: `object.private`. A place to sit or lie on is asked before
  the body is handed into it, so a refused one leaves the body on its feet. One's own body and what it holds are one's
  own, whoever's the place is; a thing in the hand marked as another's is put down or passed on, not used up. Letting go
  is never refused for whose a thing or a place is: a set-down of what is held, getting up from a place, and a leave.
  Anywhere a point, slot or value is expected, `{"arg": <name>}` uses an argument. Two more types are a **choice from
  the form's own closed list**, `of`: `field` (two or more of this kind's state fields, of one type) and `value` (two
  or more values). A `set` or a `state` need may name a field argument as its `field`, and a value argument as its
  `to`, `is` or `not`: every choice is checked against every field it may meet, and the rules refuse an act whose
  choice is not in the list (`bad_input`, `not_a_choice`), so a form never writes a field it does not name. A `slot`
  argument may list its choices too, one or more slots of this thing (`of`, #7036: a role's own places): another
  slot is refused the same way, and one left out is chosen among them. A `part` argument may list its own too, one or
  more points, slots or placed areas of this thing (`of`: a shared meal's six bowls): another place is refused the
  same way, and one left out is `arg-missing`, as with no list. A field
  argument used as a place (`walk_to`, a move's `at`) needs a point, slot or placed area of the same name for each
  choice. A pruning shrub's one `prune` takes `{"shoot": {"type": "field", "of": ["left_low", ..., "right_high"]}}`
  and sets `{"field": {"arg": "shoot"}, "to": false}`; a sand garden's `brush` takes a `cell` (field) and a `pattern`
  (value, `along` or `across`). A refusal of a need compared with a value argument names as its fix the same act with
  another choice of that value (brush the other way); another choice of a field is another act, never a fix.

## What must hold first (`needs`)

- **needs**: `state` (a field `is` or is `not` a value, or an `int` or `duration` field `at_least` and/or `at_most`
  a whole number), `slot_free`, `within_reach` (of a point, or of a `thing` argument), `held_by_actor` (this thing,
  or `{"thing": {"arg": ...}}`), `moves` (`{"thing": {"arg": ...}, "by": "carry" | "push"}`: the thing's kind moves
  that way by its section 18 `motion.how`; carrying takes as many free hands as it says, a push by one body is refused
  for `two_souls`; refused as `moves_by`, `motion_unsaid`, `needs_souls` or `no_free_hand`), `hand`
  (`{"free": true}`, one hand free; `{"empty": true}`, every hand empty; `{"holds": "<namespace:name>"}`, a kind
  the hash follows; or `{"holds_none": "<namespace:name>"}`, no hand holds that kind, whatever its revision: refused
  `holding_kind`, the fix a form that needs the kind held and does the act's links and places with it, else one that removes it (`give_back`), else `put`. It reads hands only: a thing set down or put in a
  container is not counted, and one who holds two of the kind passes a `holds` need with either, #8880), `linked`, `unlinked` (whether the link has any end; with `"end": "actor"`, whether the actor is
  one of its ends, so "only its author takes a note down" refuses with the original's words; on a link from a thing,
  `"side": "own"` counts only the ties this thing made and `"side": "other"` only those other things made to it, #9211), `most_per` (the actor is
  linked by this link to fewer than its `most_per` things of this kind under this thing's parent, the link declared
  `"per": "parent"`; a thing under no parent counts alone; a refusal is `already_linked` with `on`, the things that hold
  the actor, so moving a vote is taking it back there first), `not_in_hand` (this thing is in nobody's hand, else
  `in_hand`; the actor's own hold names `put` as the fix: a lantern is set down before its wick is worked), `room`
  (no parameters: every amount the form's transfers move has room where it lands, else `no_room`, but what is full
  already is done, not refused, [steps-and-effects.md](steps-and-effects.md); only on a form with a
  `transfer`), `enough` (no parameters: every amount the form's transfers ask is there to give at the source, else
  `not_enough`, so a pitcher asked for more than it holds refuses rather than pouring less), `sum` (below). A range
  need also takes a `timed` field.
  A `state` need with a `link` reads the **place the thing stands in**: `{"need": "state", "link": "place", "field":
  "rain", "at_least": 101}`, where the link type is declared `{"from": "place", "most": 1}`. The field is the place
  kind's, read by its number and only by its audience; the place is never read from the tree, since a parent means
  lifetime and frame only (Engine v2 T2, `v2/docs/world-model.md`), and never from a global weather call. Who links a
  thing to its place is outside the kind (Engine v2 E4, E6); a rain collector collects only while it rains there.
  A link declared `{"from": "thing", "most": 1}` reads the thing this one is tied to the same way (#9211): a gate that
  opens only while the bell it listens to rings. Only the tie this thing made itself is read, never one another thing
  made to it.
  A need read through a tie to a thing in a closed container is answered as if there were no tie, unless the asker may
  see into the container: a gate that depends on a thing in a closed box is shut to everybody the box's `audience` leaves
  out, the world's creator and whoever put the thing there too. The words say that nothing is "in sight", tied or not.
  A `state` need with `of` reads the **thing an argument names**: `{"need": "state", "of": {"arg": "mug"}, "field":
  "dirt", "at_most": 0}`, where `mug` is a `thing` argument. The field is the named thing's kind's, read by its number
  and only by its audience (an asker outside it gets `unknown` naming the thing and the field); a missing argument is
  `bad_input`. A coffee grinder doses only a washed, empty mug; a fire toasts only the skewer side not yet golden.
  A `sum` need adds two or more `int` fields of this kind, of one unit: `{"need": "sum", "fields": ["well_green",
  "well_mint"], "at_most": 4}` (`at_least` and/or `at_most`, whole numbers). With `"after_moves": true` it adds them as
  the form's transfers would leave them, so a capacity shared by several fields is never overfilled: a tea caddy's well
  holds four portions across its green and mint.
  An `any` need asks that at least one of two or more fields of this kind is `not` a value written out:
  `{"need": "any", "fields": ["back_left", "back_right", "front_left", "front_right"], "not": "smooth"}`; a refusal is
  `field_differs` with every field's value (`detail: {fields, found, wanted}`). A sand garden that is smooth everywhere
  refuses to be smoothed ("The sand is already smooth.").
  Any need may name its refusal's words with `says`, a key of the `text` table (words by reference, SA-F6b), so a
  conversion keeps the original's wording: `{"need": "hand", "empty": true, "says": "put_down_first"}`.
  SA-F2 evaluates them. **Reach to another thing** is read in this order: (1) the walk, taken as done: entries store
  no position for a loose thing (Engine v2 holds poses, and today's adapter walks first), so `within_reach` of a
  `thing` argument that the form `walk_to`s is met when the thing is in the actor's place, and refused `out_of_reach`
  when it is elsewhere; (2) else the measured pose: `"of": {"arg": ...}` names the thing whose point it is, placed by
  that node's `at_mm` in the input; (3) else `unknown`. A kettle's `fill` takes the nearest `eden:tap` (a selector on a
  kind) and moves toward it: the water comes from a thing in the world, never from a refill the kettle does by itself.
  Its effect is a `transfer` of `water` (grams) out of the tap and into the kettle until it is full, so a need for water
  on the switch names `fill` as its fix.
