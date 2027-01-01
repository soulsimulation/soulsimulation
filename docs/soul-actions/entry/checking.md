# Checking an entry, and its cases

One page of the [entry format](../entry-format.md); its index names the others and the rules that hold everywhere.
What the check refuses and warns of, how a case is written by hand, and the provisional hash.

## The check gate

```sh
node tools/entry/check.mjs kitchen        # one family (a folder of content/kinds); no argument checks them all
pnpm entry check kitchen                  # the same
node --test tools/entry/check.test.mjs    # one fixture per rule
```

One JSON line per file, then a summary; exit 1 if any entry has a finding. A finding is `{rule, form, field, path,
reason, fix}`: the rule broken, where, and the smallest change that passes. The format's own refusals are reported
under the rule they break; the rest are checked on top (`tools/entry/check.mjs`, `RULES`).

| Rule | Broken by | Format already refuses |
|---|---|---|
| `exact` | a float or a count in ticks | yes |
| `targets` | an argument whose selector picks the wrong list, or that nothing uses; an act's count no how-to step gives a value, no `of` lists and no `default` states, or its thing or slot with no `select` and no `of` (#8533: an agent has nothing published to send; a body's own moves and a duration are the agent's) | partly (closed selector lists) |
| `makes` | a `create` that pays for nothing in its own form (a stock's take is paid by its count, lowered by the engine) | where it appears (`into`) |
| `engine-names` | a name using a word of today's engine | closed lists of steps, needs, changes |
| `no-waiting` | a timer form that arms itself, a time of day in a name | `wait` is stated microseconds |
| `bounded` | a link without `most`; state, links, forms or parts over the budget (`BUDGET`: 32 forms, 48 for a body's family, which cannot be split) | slots and lists carry `most` |
| `way-out` | a form no sequence of forms can reach (a chain of needs with no start), or a form for its holder on a thing that offers no way to hold it (no take; for a vehicle, no drive seat a body can take) | no |
| `moves` | a thing says neither how it moves nor how long it lasts loose | no |
| `crew` | a thing whose `motion.how` is `two_souls` says no `state.carry_crew`, has fewer `grip` points than that crew, or has its outermost grips not apart along one of its sides (the side they are farthest apart on is the one it is carried along, #8885), or more than 0.36 m in from its ends (#8802). The kinds that stood so when the rule came are listed in `tools/entry/cases/no-crew-grips.json`; a kind that gets its grips leaves the list | no |
| `card` | no card, or a card whose purpose text is over 80 characters | no (a card that is given must name a text entry) |
| `no-labels` | a mood word in the card | no |
| `refs` | a kind that is not loaded, or kinds in a circle | no |
| `hatch` | a hatch that reads fewer than two things, or only bool fields with a verdict; a kind with more than four ([the hatch](steps-and-effects.md#what-no-form-can-say-the-code-hatch-hatch)) | no |
| `shape` | anything else the format refuses | yes |
| `slot-order` | a new slot written before one worlds already have, or a listed slot removed, renamed or moved (#9497). A new slot goes at the end ([the order of slots](places.md#the-order-of-slots)) | no |
| `drawn` | a part of `looks.shape` whose `role` is not in the shape language's closed list of roles (`KIT_ROLES`), which the library's kinds keep to; and a shape a page would not draw as it is written, in `looks.shape` or `geometry.parts` (`tools/entry/shapes.mjs`): the whole kind would stand there as a plain box, or the shape without that field | no |
| `reach` | a place of a slot a form puts a thing at or takes one from that no stand point, slot `stand` or seat of the kind brings within 950 mm of the shoulder (700 to 1450 mm above the feet, the standard 1.75 m build), or that is above the standing reach; or put or take forms in a kind that names no stand point or seat. It is the world's own rule (`v2/crates/sim/src/slots/hand_places.rs`, `place-out-of-reach` at run time), mirrored in `tools/entry/reach.mjs` | no |

An entry that passes may also have `warnings`, of the same shape: true of a correct entry, worth a look, never a refusal
(`WARNINGS`). **`part-any-place`** names an act whose argument of type `part` lists no choices (`of`), on a
thing with more than one sort of place: an agent is offered them all, seats, points and areas alike. **`place-names-larger`** names a slot whose `kinds` include one larger than its `fits_mm`.
**`place-holds-one`** names a place for several bodies (`most`) on a thing taller than a body reaches (2060 mm) with no
`fits_mm`: a gondola of a big wheel is not the wheel's whole box, so without a room of its own it lets one in. The room is
centred on the place's point, where the first one sits, and the next one sits 560 mm beside it: two side by side need
1680 mm across and 560 deep (`[1680, 1200, 560]`).
**`slot-renumbered`** names a kind whose slots a release did renumber (the band: [the order of slots](places.md#the-order-of-slots)).
**`stands-still`** names an act that leaves a Soul standing for ten seconds or more with no move of its own: everybody
sees it do nothing. Give the time to a move that lasts (`craft` with `for_s`, at a contact point), and end with a short
`wait`, so that the effects still come at the end. Where standing still is what the act is, let the Soul look at
something first (a `move` `look` before the `wait`); one that sits or lies is not named. Nor is one that reads: it looks
at the point where the thing keeps its `stock`, a hand goes there, the `wait`, a hand goes there again. The page draws a
book taken out, read and put back (of a stock of books; of another it draws the hands alone). The library's own acts that
still stand are listed in `tools/entry/cases/stands-still.json`; an act that gets its moves leaves the list.
**`seat-holds-thing`** (#9210): an act that gives the body a place on the thing and also changes the thing (an amount
moved, a thing made or taken away, a timer, a link passed on) holds the whole thing from the walk to it until it ends,
so of four Souls who set off for one card table together three were refused. An act that only takes the place holds that
place alone. So does one that also takes from a count (`set` with `by` below 0) and makes a thing into the actor's own
hand, with a `keep_pending` timer that fills the count again (#10388: the meal's cook and its ladle, a ticket with a
place in a queue), when its own `state` need says `at_least` what it takes: its needs are asked again in the tick it
takes, so of two at the last one, one gets it and the other is told. Without that need, or in a form that begins with a
rise, it holds the whole thing. An act that takes no place and only joins (links its actor) may take from a count in the
same way (#12207: a guest at a toast and its glass), so several who are asked at once walk up together. Its leave has no
steps, takes the role down and gives back or removes what it was lent (`transfer` and `remove` of `{"held": ...}`): that
holds nothing and waits for nobody, also while others walk up. Give the count a `max` above its `default`, so that there
is room for what comes back after the timer has filled it. By decision, a
counted stock taken from so no longer keeps the whole thing for who is on the way to it. The way out for the rest: let
the act only seat the Soul, and make the change in an act of its own, offered to whoever sits there (the card table's
`sit_in`, then `draw_a_hand`).

While a body is still on its way to a place it only takes, an act by another at the same thing goes ahead unless it
could make that walk end wrong (#9214): it moves, takes or removes the thing, takes or fills that place or one the
walker's act needs empty, or writes a field or a link that the walker's act needs or writes. So a leader calls a tune
while the listeners walk to their seats. What an act needs of the thing's fields and links is decided when it is asked,
again as its walk ends, and once more as its effects land if another has changed it since (a walker who sat down, a
member who left); if it no longer holds, the act ends with the need's own reason and nothing of it done. So a bed is not
made over a Soul who lay down in it meanwhile. A `slot_free` need of a place the act does not take itself is asked again
the same way: a chair is not pushed in under a Soul who sat down on it meanwhile. A leave is never refused so. Two
shapes are not asked again as their effects land: a form with `stages`, and one whose first step is `rise`, which counts
as a leave also when it goes on to change the thing.

A state field that no form of the kind sets to some declared value is taken as set from outside, so a need on it is not
a dead end (the kettle's water is filled by something else). A field or value argument stands for each of its choices,
so a `set` through one reaches each field it lists, with each value it lists.

## Writing a case by hand

A rule case (`souls-form-cases/1`) is `{"name", "act": {"this", "form", "args"}, "state": {"actor", "nodes"}, "asker":
{"sees"}, "expect"}`; `expect` names only the keys it checks (`verdict`, `reason`, `need`, `detail`). A node's
`fields` hold values as the entry writes them (`"raised": false`). An effect case (`souls-effect-cases/1`) is
`{"name", "state", "do": [{"act", "now_us", "receipt", "expect"}], "after"}`, and its `expect` and `after` hold values
as the world stores them: a bool's change is `"to": 1` or `"to": 0`, a text field's `{"text": "<key>"}`. An effect's
`event` is one entry of `events` (`{"event": "<namespace>:<name>", "node", "changes": [<index into changes>]}`); a
`timer` effect changes nothing, so its event has `"changes": []`, and it sets one entry of `timers` (`{"node", "form",
"after_us", "event": <index of its event>}`). A form a timer starts (`"starts": "timer"`) is done in a case as any form
is; a case with `"world_timers": true` instead lets it run only when due. `tools/entry/activity.mjs`'s `expectedOf` writes
these, and `packages/form-rules/cases/effects/` holds the examples.

## The hash, provisional

A kind's reference is `namespace:name@hash`. The hash these tools print is SHA-256 over a
canonical JSON form of the meaning sections (keys sorted, sections by number, no spacing) behind the purpose label
`souls/kind/provisional/1`, written `prov-1220<digest>` (multihash code and length, then the digest). A kind it
refers to (one it creates, or a selector's `kind`) is covered by that kind's own hash; kinds that refer to each
other in a circle are refused by name. Looks, words, card and how-tos have their own beside hash, so a better
picture or a fixed typo never renames a placed thing. Reordering keys changes neither hash.

**The provisional hash is not the one a world names a kind by**: that is `souls/kind/1`, over the kind in Engine v2's
encoding ([ids](../../../v2/docs/ids.md)). Nothing may store the provisional one as permanent, which
is why entries name each other by `namespace:name` and the tool resolves the hash.
