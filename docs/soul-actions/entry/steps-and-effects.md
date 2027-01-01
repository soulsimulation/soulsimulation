# Steps and effects: what a form does

One page of the [entry format](../entry-format.md); its index names the others and the rules that hold everywhere.
What the body does, one step after the other, and what then changes. Who may do it and what must hold is in [forms](forms.md).

## What the body does (`steps`)

- **steps**, each a move or the walk: `walk_to` (a point, or a slot's stand point), `sit`, `rise`, `move` (a move
  by name, `at` a point, `toward` an argument; moves are their own data, SA-D4; `for_s` repeats it back to back, with
  no pause, for whole seconds from 1 to 3600, written out or `{"arg": <a count it takes>, "default": <seconds>}`
  (with no default, a move the act gives no such count is done once: a wave, unless asked to keep waving): the
  humanoid's `dance for=60` dances a minute, `dance` alone (default 3600) until the Soul's next act or `stop` (a
  stop or a walk ends it at the move's next phase, another form at once; a repeated move that takes only the hands ends
  at once for each of them); its held activities and gestures are listed in `content/kinds/body/humanoid.json`.
  A first move `at` a point of the thing is walked to first, unless it already reaches that point from where the body
  is (seated or standing: no walk and no rise, #5796). A first move `at` or `toward` a thing argument is walked to
  that argument, not to the form's own thing: the walk is aimed at the argument's place and ends within the move's
  reach of it, and the move then judges its reach from there (#6980). With no way to the argument the move is made
  from where the body is and, out of reach, ends `out-of-reach`; a walk the planner refuses ends with the planner's
  reason. It never walks anywhere else. A move on the body itself, or on
  the thing whose seat the body is in, is never walked to. `"from": "here"` makes it only from where the body is, never
  walked to, and out of the move's reach it is refused `out-of-reach` (the question stand's `post_question`);
  the log holds a
  record of it for viewers at its start and every 15 s (a viewer who comes in mid-dance draws it from the next), each
  planned to the latest it can end, and the run's end says where it stopped), `take`, `put`, `use_held`,
  `wait` (`us`), `settle` (`posture`, `sit` or `lie`: a ground posture taken where the body stands, with no slot; any posture but `stand` ends with
  the body's first step on its own legs, unless a finished stage of the act it is in set it (#11000);
  SA-G3, [#2875](https://github.com/soulsimulation/soulsimulation/issues/2875)). A form that starts with a `take` naming no
  move (a cup's `take`) first walks to its thing, unless the body is already within reach; the hand step of a `take`
  or `put` naming no move lands only with its thing within reach of the body, else the run ends `out-of-reach` with
  nothing moved ([#4086](https://github.com/soulsimulation/soulsimulation/issues/4086)). A `take` of the form's own
  thing is within reach only where an arm of the body gets to it from its shoulder, height included (the rule of a
  hand's place: 950 mm from a shoulder 700 to 1450 mm over the feet for the standard 1.75 m build; a seated body's
  shoulder 350 to 600 mm over its seat; a body in a standing place is measured as standing there; a lying body
  rises; a body seated on a thing that moves is not measured, and takes as before), measured to the nearest `grip` point of the thing's
  kind, else to its place: the body walks to a place to stand that reaches, judged at that place's height. Kept
  short of that place it ends `out-of-reach`, the words naming the place; where no place reaches (the middle of a
  wide top) the take is done as before, within 1.5 m, and counted (`takes.beyond_arm` in `health.json`)
  ([#8860](https://github.com/soulsimulation/soulsimulation/issues/8860)).

## Timers

- **A timer is named by the form it starts.** Starting a timer replaces the thing's pending timer for the same form
  (Engine v2 T6 rule 15: the engine clears it, a clear being "fired or cancelled"; T5: it is due at a world time in
  microseconds). A crank lamp put out early and lit again goes dark at its new time, not by the earlier timer. A
  timer effect with `"keep_pending": true` instead keeps a pending timer of its form and sets none; with none pending
  it sets one. Watering a planter arms its growth steps this way, so watering again never moves the next step later
  ([#6372](https://github.com/soulsimulation/soulsimulation/issues/6372)). Its event is written either way. The
  timer's form still checks its own needs when it fires.
  `after_us` may be a `duration` argument of the act, `{"arg": "wait"}` (#11548): how long is said by who does it, up to a
  year. A stall that opens at each full moon is wound once with the wait to the next one, and winds itself from then on.
  A stock's refill needs no act to begin ([#10483](https://github.com/soulsimulation/soulsimulation/issues/10483)): where
  an act takes from a whole number and sets the timer of a world form that fills it again (no steps, no need but counts
  `at_most` so many, `set` to a number or `by` more), the world sets that timer itself where the count is no more than
  the form's `at_most` needs say, or, for a form with no need, at its `min`, and none is pending: after an edit or an undo
  as after the act, and in a world that starts so. It is due after the least `after_us` its acts say, one second at least.
  A count with no such need that is above its `min` stays as it was set until an act takes from it.

## What changes (`effects`)

- **effects**, each a generic change plus a named event (contract T6): `set`, `reparent` (the actor, this thing or a
  `thing` argument, into a slot, the actor's hand or `here`, loose in the actor's place: holding is a change of
  parent), `link` (`from`: `actor`, or `{"next": <role>}`, #6485: the holder of that role who joined next after the
  actor, wrapping to the first, a role of one giving the actor again; the role's link is from the same end as this
  one. Joining order is the role's links' ids rising, which is joining order within one start of the world: a member
  who joins after a restart keeps a fixed place in the round but may not come last; or `{"arg": <name>}`, #9211: this
  thing is tied to the thing the act names, by a link from a thing and for everyone, refused `tied_to_itself` for this
  thing itself and `bad_input` for a body or a place), `unlink` (`from`: `actor`, which changes nothing when the actor holds none, or `all`, every end of the link on
  this thing: anyone takes down an out-of-date poster; it writes only this thing's own links, Engine v2 T6's rule that
  an entry writes its own node; an unlink of the actor's may add `"to": {"next": <role>}`, #6485: the link it held
  passes on to that role's next holder after it, and when it was the role's last holder the link is only taken down,
  the round over; it comes before the actor's own unlink of that role, or it finds no next holder, and the format
  refuses it `pass-after-role-unlink`, #7028), `add` (`field`, `by`: moves an `int` field by so many as far as its `min`
  and `max` let it, and is never refused),
  `create` (a kind, `here`, in a slot or in the hand; `set`, a list of `{field, to}`, gives the made thing fields chosen at
  the bench, each a value or a value argument: a candle's shape and colour; T6's create carries its fields, and the check
  gate checks them against the made kind; `here` is loose on the ground by where the body stands when the form's steps
  are done, not where the source thing lay: the world finds a clear place for every piece the form makes at once, or
  refuses the form `setdown.no-room` and nothing changes, and a kind walkers go round is not made `here` yet, #6520), `remove` (the actor, this thing or a `thing` argument; or `{"held": <kind>}`, every thing of that kind the actor holds in its hands, as the hand a card table dealt a Soul, given back when it leaves: holding none, a leave changes nothing and stays always accepted, and any other form is refused `not_holding_kind` (`not-held` in the engine), as a `transfer` from what is held is, #8219, #8880; a Soul that leaves the thing another way, by walking off, rising by another act, going away or being retired, is left as the thing's own leave would leave it, its removes and passes included, #8297), `timer`, `transfer`,
  `draw`. The body's `pick_up` and `push` reparent a thing argument into a free hand (a push holds the thing while it
  moves), and its `put` sets a held one down `here` by a placement word and an anchor described by a selector; another
  body has no `motion`, so it is never picked up or pushed. `packages/form-rules/README.md` ("What a form does")
  defines what each does. A `set` on a timed value gives its new `rate` (a whole number, in the field's unit per second)
  and, if it gives no `to`, its value is settled at the act's time; a `to` (a whole number) is the value from the act's
  time on (SA-V4b: watering soaks the planter's soil full). The kettle's switch gives its heat a rate and a timer for the
  boil; the timer's form needs the heat at the boil, so it reads boiled at that microsecond and not before. A `set` on
  an `int` field may give `by` (signed, never 0) instead of `to`: it adds to the value, within the field's bounds, for a
  count or an amount used up that nothing balances. A cup's `sip` lowers its `water` by 50 and raises its `sips` by 1.

## Amounts from one field to another (`transfer`)

- **transfer** (SA-F2b, [#2844](https://github.com/soulsimulation/soulsimulation/issues/2844)): `{"change": "transfer", "field",
  "from", "into", "amount", "event"}`. `field` is an `int` field of this kind, and of the same name and unit at the other
  end; `from` and `into` are each `"this"` or a `thing` argument; `amount` is a whole number above zero, a `count`
  argument, or `"room"` (fill to the target's `max`, so a field filled to the brim here has a `max`). It moves the least of
  what it asks and what the source has above its `min`: two `set`s whose amounts sum to zero. Between **two fields of
  one thing**, `from` and `into` are both `"this"` and `into_field` names the `int` field it lands in, of the same unit:
  `{"change": "transfer", "field": "green", "from": "this", "into": "this", "into_field": "well_green", "amount":
  {"arg": "green"}}`. It is two `set`s on the one thing that still sum to zero; to move a field's whole value, ask for
  its `max` (it moves what is there).
  The other end may instead be a **`timed` field**, or a field in a **finer unit of the same quantity** (grams into
  milligrams, the only pair today), [#7264](https://github.com/soulsimulation/soulsimulation/issues/7264): a watering can's
  `water` (g) poured into a planter's `water` (mg, drying at its rate). The timed value is read at the act's time, its
  room is its `max` less that, and it is written with what landed and its rate kept, set at that time; the amount lands
  times the units' scale, and `"room"` is counted in the source's unit, rounded down. Its two `set`s carry no `by`. A
  timed field is never a transfer's source; the entry that has it says the same pour from its own side with `from` a `thing`
  argument and `into` `"this"` (a planter's `water`, out of the can in the hand).
  `from` may instead be `{"held": <kind>}` ([#8854](https://github.com/soulsimulation/soulsimulation/issues/8854)): out of
  what the actor holds of that kind, into `"this"`, the same field. Everything of the kind in its hands counts as one
  amount, drawn in order of their ids. In a **leave** (a form that takes the actor out of exactly one role) holding none
  moves nothing and what does not fit stays behind, so a leave is never refused for it and the target never goes over
  its `max`. Any other form must have the need `{"need": "hand", "holds": <kind>}`, so that holding none is refused with
  that need's reason, and more than there is room for is refused whole. `room`, `enough` and `after_moves` do not count
  it: a form that needs those takes the thing as an argument (`"in": "held"`). A Soul that leaves another way (it rises,
  goes away or is retired) gives the amount back as the thing's own leave would. A `remove` of `{"held": <kind>}` in a
  form that moves an amount out of that kind keeps each thing that still holds some of it: what did not fit is never
  deleted. The card table's `leave` puts the cards
  left in the hand back in the pack and then removes the hand if it is empty. With the thing itself taken out of the
  world while its leave ran, there is nothing left to give back to: what is held of the kind is removed as it is.
  **When nothing would move** (#11753), the world tells two cases apart:
  - **It is so already.** Every `"room"` the act fills is full (a can, a cup, a wet bed), whether or not the source has any.
    It is done, moves nothing, and its end says that nothing was needed, so a plan goes on. This holds too where the
    entry's own `state`, `room` or `enough` need about one of those amounts would refuse it (a can's `at_most` 4999); its
    other needs are asked as ever, and a form the world starts is still held to all of them. Beside the transfers the act
    may only set timers with `keep_pending`. Full as it starts, it is done where the actor stands; filled by
    somebody else on the way, as it lands. (It was `no-room` at first: refused, a plan would stop at a plant that is wet.)
  - **There is none to be had.** The source has nothing and the act is transfers alone: refused `nothing-to-move`, which
    names the nearest thing its argument may be that has some. Told before anybody walks, and again as it lands when
    somebody else had the last of it. Into a field that changes by itself (a bed that dries) it is told as it lands only.

## Offering something (`offer`)

- **offer** ([#10932](https://github.com/soulsimulation/soulsimulation/issues/10932)): `{"change": "offer", "what":
  {"held": <kind>}, "to": {"link": <role>}, "event"}` hands a thing on: the world makes the actor's own give of what it
  holds of that kind to whoever holds the role. **Nothing moves before the other's own yes**, which is the answer to a
  give; joining is no such yes. As with every give, the world looks again when the yes comes: the giver still holds the
  thing, both are on one floor within 1.5 m, and the taker has a hand free. If not, the yes is refused with the reason,
  the thing stays where it is and the offer stays open until it lapses (30 s). A walk that no move follows ends up to
  300 mm short of its point, so stand the two at most 900 mm apart, or have the act that holds the thing out walk to
  its own point right before its move: then 1150 mm will do. Once the giver or the taker has left its
  role, the offer is over: a yes is refused `offer-withdrawn` and the giver keeps the thing. Only a member hands on
  (`who` is `{"link": <its role>}`), with `{"need": "hand", "holds": <kind>}`, never in its leave. Refused
  `kind.effects` as the kind is defined where that is missing, or where the taking role does not say it: `"handed":
  {"kinds": [<kind>], "by": <the giver's role>}`, so whoever joins can read what it will be offered there, and by whom.
  Refused as it is done: `not-held`; `offer-to-nobody` (nobody else holds the role); `offer-not-for-all` (what it holds
  is shown to some alone). There is one such offer open between two at a time, and one who said no, or did not answer,
  is not asked again for that giver for a minute: the act is then done and nobody is asked. An act that only hands on
  holds nothing of the thing, so several do it there at once.

## An outcome nobody chose (`draw`)

- **draw** (SA-F13, [#2852](https://github.com/soulsimulation/soulsimulation/issues/2852)): an outcome nobody chose.
  `{"change": "draw", "outcomes": [{"name", "weight", "event", "set": [{"field", "to"}]}]}`. Each `weight` is a whole
  number from 0 or `{"field": <an int field of this kind>}` (a practice count); names differ. The world draws one as the
  effect lands, by an id minted for that draw alone, and writes what it sets: that is in the log, so a replay and a world
  started again show the same and draw nothing. Where nothing weighs anything it is refused `nothing-to-draw`. Asked
  beforehand, the rules answer unknown and list the whole table. A draw carries its events on its rows, not on itself.

## What no form can say: the code hatch (`hatch`)

([#2850](https://github.com/soulsimulation/soulsimulation/issues/2850).)
A form may carry one `hatch`, for the rare thing no declared form can say (whether a chess move is legal, which step of a
lamp's pattern is lit). It is not a section: it is a key of the form, so the kind's hash covers it. It holds no code:

```json
"hatch": { "module": "prov-1220<64 hex>", "reads": [{"field": "pieces"}, {"field": "turn"}, {"arg": "from"}, {"arg": "to"}],
           "steps_most": 20000, "answers": "verdict", "why": "why_chess" }
```

`module` is the hash of the function's WASM module; `reads` is every field (a bool, enum, int, duration, timed value or
list) and every `count` or `duration` argument the function may see, and nothing else; `steps_most` is the meter, from 1 to
1 000 000; `answers` is `"verdict"` (the form can be done only if the function says yes), `{"field": <name>}` (its whole
number answer is that field's new value) or `{"fields": [<name>, ...]}` (a verdict, and with a yes it writes these
fields' new values, a list's records among them, in place of the form's own sets of them: the chess table's moves answer
`pieces`, `en_passant` and `castling`); `why` names a text entry, told to the Soul with
the refusal when the function says no (`hatch-said-no`), as a need's `says` is: what the act asks for, in at most 240
bytes (the chess table's names `promotion` and its values) (#10154). The function is
pure: no I/O, no clock, no randomness, no float, the same bytes in Node, the browser and the new engine. The check gate
(rule `hatch`) refuses a hatch that reads fewer than two things, or only bool fields with a verdict (a declared form's needs
say those), and a kind with more than four. It prints the number of hatches in the kit, and marks an entry that names one
`waiting_for_engine` for the old engine. Engine v2 runs it: `worldd seed --entries` ships every `.wasm` beside the
entries into the world's `hatches/`, loaded by its hash; the chess table's module is `content/kinds/games/chess_move.wasm`,
whose source and build script are `v2/crates/sim/tests/hatch/chess-move` (#7333). Cases for the two known uses are data
(`tools/entry/cases/hatch.json`).
