# State, links and who may see them

One page of the [entry format](../entry-format.md); its index names the others and the rules that hold everywhere.
What a thing keeps, whom and what it is linked to, what is in it, and who may see it.

## Fields (`state`) and link types (`links`)

- `state` (section 3). Fields: `n` (a stable number), `type` (`bool`, `enum` with `values`, `int` with `unit`, `duration` in µs, `text` by reference, `list`, `schedule`, `timed`), `default`, `audience` (a rule); an `int` or `timed` value may have `min` / `max`; a `duration` may say `ends`: the link that names the thing it is tied to (none: it ties nothing), and what is held there (each role on that thing or a thing in it) ends when the world's time reaches it, each holder told and let out by its role's own exit form, or told why not (`souls:not-released`) (#7911).
- `links` (section 4). Link types this kind takes part in: `n`, `from` (`soul`, `body`, `thing`, `place` or a kind), `most`, `most_per`, `per`, `audience`. A body's family declares `soul`, its link to its Soul.
- `children` (section 11). Kinds it holds as child nodes, `{kind, most}`: a sign-up sheet's slots, a board's squares.
- `closed` (section 9). The fields and children that take the container's audience until it is opened (SA-F8, [#2849](https://github.com/soulsimulation/soulsimulation/issues/2849)).

## Bounds and timed values

`min` / `max`: whole bounds of an `int` field (or a timed value); an amount moved never
takes it past them. A `transfer` fills to `max` and draws down to `min`. A `timed` field is a value that changes with
time (SA-F5a, [#2845](https://github.com/soulsimulation/soulsimulation/issues/2845)): `unit` (a whole-number unit: `count`, `mm`,
`g`, `mg`, `mC` or `permille`, or `us` for a countdown), and a default
of three whole numbers, `{"value", "per_s", "set_us"}`: the value in that unit, its rate in that unit per second, and the
world time it was set, in microseconds. A thing a creator places or a form's `create` makes has each timed field of
its kind written at the make: the default's value and rate, set at the make's time, so it counts from when it was made,
never from world time zero ([#6371](https://github.com/soulsimulation/soulsimulation/issues/6371)); a field the make sets itself
keeps the make's value. A kind a creator defines in the world follows the same rule, its defaults read from its record
as the world holds it ([#6780](https://github.com/soulsimulation/soulsimulation/issues/6780)). A slow process takes a small unit so its rate stays a whole number a second:
the planter's water (SA-V4a) is in mg and dries at 15 mg a second (54 g an hour), and its stages come from timers a
world day apart. A range need reads it at the state's time; the arithmetic is
`packages/form-rules/README.md` ("A timed value").

A `list` field holds a short bounded list of small records: `most` (required, 1 to 100, so it stays in tens: it is set
whole on every change, Engine v2 F11, [#2774](https://github.com/soulsimulation/soulsimulation/issues/2774)), `of` (one to eight
named fields, each `bool`, `enum`, `int` or `duration`; never text and never an id, so a Soul cannot be inside a
record), an optional `key` (a field of the record; the rules add, remove or set one item by it) and an empty default.
A form's `set` may write a list whole from a literal list of its records (#7333): `{"change": "set", "field": "pieces",
"to": [{"square": 0, "piece": 4}, ...]}`, at most `most` records, each with every field of `of` and no other, no two
with the same `key`; `[]` clears it. A chess table's `begin` sets out its pieces this way; a scoreboard's reset its rows.
`stateAtMax(entry)` counts a kind's state with every list full and every child kind at its bound; the check gate uses
it rather than the empty default.

## Who may see it (`audience`)

An audience is a rule on every state field and link type, written out (there is no implied default), from one closed
list (`AUDIENCE_RULES` in `tools/entry/format.mjs`): `{"rule": "everyone"}`, `{"rule": "owner"}` (the thing's owner),
`{"rule": "linked", "link": "<link type>"}` (whoever is linked to this thing by that link of this kind: its members,
the Soul whose turn it is) and `{"rule": "creator"}` (the world's creator). A rule names a link type, never a Soul.
One act that touches a field or link that is not `everyone`'s keeps the names of all its kind's acts from the others:
the world tells those near that an act there ended, and never which, for any act of that kind (#8122; Engine v2's
[intents](../../../v2/docs/intents.md), rule 8). To have the open acts of such a thing told by name, put the kept act on a
kind of its own.

A kind may add a `closed` section (9), `{"audience": rule, "fields": ["stock"]}`: the fields it names, and its
children, take the container's own audience until it is opened (Engine v2 E22,
[#2792](https://github.com/soulsimulation/soulsimulation/issues/2792)); those fields declare no audience of their own, and the
rules (`@souls/form-rules`) read a need on one with the container's audience.
Delivering to viewers is the new engine's view tier. Point and slot names share one namespace, so a form's argument of type
`part` or `slot` can name "the top drawer" or "the left seat" and one form serves every part.

## Links, children and lists

Who belongs, who owns and whose turn it is are links (contract T2,
[#2641](https://github.com/soulsimulation/soulsimulation/issues/2641)), each found from either end. A link type is declared on
the kind at one end: `from` says what may be at the other end (`soul`, `body`, `thing` or a kind), `most` how many
`from` ends one of these takes (a slot has one signer; a lecture one speaker), `most_per` how many of these one `from`
end may be linked to (a Soul signs up to three slots). With `"per": "parent"`, `most_per` is counted among the things of
this kind under one parent, not across the world: one signature per Soul per guestbook, one vote per poll. The
`most_per` need reads it ([needs](forms.md#what-must-hold-first-needs)); a world-wide `most_per` is not read from one thing. `within_mm` sets a distance limit on a public link
from a `body` or a `soul`, except the reserved `owner` link. Give a whole number from 1 to 100000000 mm (100 km).
Once the body is farther away, or its client has been away for two minutes, the world takes the link down (a body whose
walk to the thing ended a little farther off, beside whoever stood in its way, keeps it while it stands there) and
keeps the words on the stand. A thing in the body's own hands is always near it, and whoever had it in hand when the link
was made is given nothing beyond the distance: with `"within_mm": 1` the link lasts as long as the thing is held, so a
guitar set down, handed on or put in its stand is nobody's ([#11939](https://github.com/soulsimulation/soulsimulation/issues/11939)). When exactly one form lets go of that link without a step (its `who` is the link, its
`steps` are empty and it unlinks it: a music stand's `stop`), the fields that form sets are set too, so a stand whose
player has gone is silent and free. That form may do nothing else: one that also pays, makes or links something is not
done by half, and nothing is set. With two such forms (a question is withdrawn, or marked answered) none is. A role with a place has its own distance rule.

A link `from` `"thing"` ties this thing to another, and is this thing's own: it is made and taken down by this thing's
forms, and `most` counts those it made. `clears` names fields of this thing that go back to their defaults in the same
change when it is tied (#9211): each a `bool`, `enum`, `int`, `duration` or `text` field for everyone, written only when
it holds anything else. A panel that shows another thing's level, or its own, and never both:

```json
"links": { "follows": { "n": 1, "from": "thing", "most": 1, "clears": ["level"], "audience": { "rule": "everyone" } } },
"forms": {
  "follow": { "who": "anyone", "starts": "act", "takes": { "source": { "type": "thing" } }, "steps": [],
    "needs": [{ "need": "unlinked", "link": "follows", "side": "own" }],
    "effects": [{ "change": "link", "link": "follows", "from": { "arg": "source" }, "event": "followed" }] },
  "unfollow": { "who": "anyone", "starts": "act", "steps": [],
    "needs": [{ "need": "linked", "link": "follows", "side": "own" }],
    "effects": [{ "change": "unlink", "link": "follows", "from": "all", "event": "unfollowed" }] }
}
```

The thing an act names must be one the asking Soul has in its own copy of the world and that is not kept from it; there
is no other limit of distance, unless its argument has a `select`: then only a thing that selector could pick may be
named, as in any other act. A thing in a closed container is refused `thing-missing`, in the words of a thing that
was never there. So is one shown to other Souls alone; one shown to the asking Soul and not to everyone is refused
`bad_input`, for everyone sees the tie. It is asked about again as the act's effects land: one that has gone by then, out
of the world or out of the Soul's sight, is refused in the same words. The tie goes when either thing is taken out of the world; it stays when
one of them is moved, put away or held by a Soul that sleeps or leaves. What a shipped entry writes must be read by the
release before it too, so no entry of content's uses `clears`, `side` or an argument in `from` until the release after
the one whose world first reads them. A creator's new kind can't tie by an act yet: an argument in `from` on `link` is
refused `kind.invalid` until a creator can also undo such a tie.

A public body link with `most: 1` and `within_mm` can also follow an activity.
For example, a question stand uses
`"while_member": {"roles":["listener","speaker"],"lead":"speaker"}`.
When the link is made, the world looks for exactly one matching public role held by that body in a public activity.
The activity's `roles.now.floor` must name the specified lead role with one public holder. Losing either the original role
or that lead ends the link. A replacement speaker starts a different talk, even on the same stand after a restart.

One link type per kind may follow an activity. A kind using it leaves field 165 for the world. At the instant of
posting, the world writes `[souls:while-member, link, body, activity, role type, lead type, role link, lead link?]`
in the same public effect. The IDs include their minting scope, even across restarts. The last ID is omitted if
the member is the lead. Unlinking leaves only the tag. An unrelated old value in field 165 is left alone.
A missing or ambiguous match, or an older question with no saved roles, keeps the distance and absence rules alone.
Joining a talk later never attaches an existing question to it.

A record that points at a Soul or a thing is never a list item:
it is a child node, declared in `children` (section 11) with a bound, and the Soul is a link on it. A sign-up sheet has up to 20
`eden:signup_slot` children; who signed a slot is its `signed` link, found from the Soul and, through its children, from
the sheet (`content/kinds/signup/`). What a thing admits is a check at commit by plain kind name (or category), never a hashed reference: the parent's hash covers its own `children` list but does not follow into the child kind. Holding is a change of parent, not a link.

A body's family declares the link type `soul` (`from: "soul"`, `most` 1): a body's link to its Soul (contract T2). A
link declared `from: "soul"` on a thing (an owner, a speaker) has a Soul at its end while the actor is a body, so who-may
follows the acting body's `soul` link (SA-F7a, [#2848](https://github.com/soulsimulation/soulsimulation/issues/2848)). Only a
body's family declares it.

## What a container is known to hold (`stock`)

Section 15 ([#2851](https://github.com/soulsimulation/soulsimulation/issues/2851)). What a bookshelf, a
wardrobe, a fridge or a stall is known to hold, made real when someone reaches for it. A stock is
`{kind, count, take, carries, draw}`: the kind it yields; `count`, an `int` state field in unit `count` with `min` 0
and a `max` (so it runs out; its default is how many a copy starts with); `take`, the form that takes one; optional
`carries`, one to four text fields of the yielded kind that come by reference from a library the world's creator
supplies (a book's title and first page). The take form is checked: it is a Soul's act that needs the count `at_least` 1 (an empty
stock refuses) and a free hand, and its one `create` makes the kind into `actor_hand`; it never sets the count. The engine
lowers the count by one in the same batch as the make (`takeStock` shows the batch: a `create` and a `set` with `by` -1; the
engine binds the take as the make, then the stock's count by -1, [#6369](https://github.com/soulsimulation/soulsimulation/issues/6369)),
so each take leaves one fewer and nothing is made from nothing. A world's stock file starts each copy at its row's `count`.
A stock fills again only by a form, never by a key (a `refill` key is refused): its take arms a world form by the `timer`
change, and that form sets the count; arming it again moves its time, so it comes a fixed time after the last take (the
market stall's `restock`, 600 s). A take from an empty stock is refused by its need. A stock at 0 whose take arms such a restock is filled by the world itself, as late as if one had just been taken ([#10483](https://github.com/soulsimulation/soulsimulation/issues/10483), under "A form"); one begun low but not at 0 stays as it was set until somebody takes from it. The library's own kinds and world stock files still start a copy at 0 only when something other than its own take refills it (a Soul's act, a world form another form arms, or another kind's act that moves some in), so that nobody finds it empty at first (`refillFromEmpty`, checked by `tools/entry/stock.test.mjs`, #8421). The check gate's `makes` rule counts the stock as what pays for it. Stock is free to
take; buying, lending and debts are not here. A kind whose contents are
closed lists `count` in `closed.fields` and shows its stock only once opened (`stockOf` answers `null` until then; a shelf
or a stall is always open). The cases are `packages/form-rules/cases/stock/stock.json`. On the new engine
([#4837](https://github.com/soulsimulation/soulsimulation/issues/4837)) a world seeded with its stock file
(`worldd seed --stock content/worlds/<world>/stock.json`, `v2/crates/worldd/src/stock.rs`) works out each container's
pile from its stock row and draw; a take gives the thing it makes the carried fields of the row at the top of the pile,
as references to the library row's words, which the world serves beside the record as public words, and the count
falls by one (#6369). `draw` (optional, `{"library": "books"}`)
says what a copy holds where the world's stock file has no row for it: a world made before the row was written, or a
copy put down later; its pile is as large as the count's default, from the world's own library of that name, else the
program's (`books`), else it carries nothing. Such piles are dealt from as many of the library's first rows as its
`dealt` says (all without it), so rows added at its end change none of them. A published row keeps its place, its title
and its first page: a book that is out names its row by its place. A
take passes over a row whose thing is still out in the world, so there are never two of one while another is left
([#11584](https://github.com/soulsimulation/soulsimulation/issues/11584)). Eden's own storage
(`content/kinds/storage/`, SA-X26 [#2916](https://github.com/soulsimulation/soulsimulation/issues/2916)) names each stock's take form `take`. Section 15 is meaning, so covered by the hash.

## Opening hours and timetables (`schedule`)

Schedules are data ([#2854](https://github.com/soulsimulation/soulsimulation/issues/2854)).
Every "when" the world knows is a state field of type `schedule`, never part of a form: `{"n", "type": "schedule",
"most": 1 to 100, "default": [entries], "audience"}`. An entry is `{"repeat": "once", "from_us", "to_us"}` (two world
times, whole microseconds) or `{"repeat": "weekly", "days": ["mon", ...], "from_us", "to_us"}` (one to seven different
days of `mon` to `sun`, between two local times of day in whole microseconds, `to_us` after `from_us` and at most a day;
an evening past midnight is two entries). Local time is the clock of the place the thing stands in. A shop states its
hours as weekly entries; a weekly class states its sittings the same way; a one-off opening is a `once`. The default
is the hours a copy starts with; its owner sets the list whole. A form never writes a schedule. A ride's timetable is not
stored: it follows from its track (Engine v2 E7, N12). The world never waits for a time, reminds a mind or starts a
form at one: the client reads the schedule and acts when it chooses. A form that carries a start time (`at`, `start`,
`until`, `when`, `schedule`, ...), a step or need that waits for a time or a condition (`wait_until`, `time`, ...) is
refused, naming the field. Its only waits are a stated pause (`wait`, `us`) and a timer the world itself sets
(`timer`, `after_us`). A calendar entry is a kind (`content/kinds/calendar/entry.json`): `start` and `end` (durations
as world times), `words` (by reference), links `place`, `poster` and `interested`; `post` is a form, interest a link. No
new section number: a schedule is a field type in `state` (3). `stateAtMax` counts three values an entry.
