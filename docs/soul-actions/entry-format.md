# The entry format: a kind as data

An **entry** is one kind written as data for Engine v2 (spec [#2635](https://github.com/soulsimulation/soulsimulation/issues/2635)):
what a thing, a body's family or a kind of ground is, which state it keeps, where it can be held, stood at or sat in,
and what can be done with it. Entries live in `content/kinds/<family>/<name>.json`, where the folder only groups
them for people. The new engine reads the world's entry catalogue: `worldd seed --entries <dir>` copies entries
into the world, and `worldd serve` loads that world's `entries/` into its rules and activity kinds
([loader](../../v2/crates/worldd/src/serve.rs)). The development launcher copies `content/kinds` for a facts-backed
world ([run.sh](../../v2/tools/dev/run.sh)). Editing a catalogue file alone neither updates an already-running
world nor places an instance; a thing still needs the world's normal admission and placement path.

Read this page, then only the page your question names; each is a few minutes' read. The rules below hold on all of them.

| My question | Page |
|---|---|
| What does it remember (a count, a switch, a timer's value), and with which bounds? Who may see it? Whom or what is it linked to? What is in it: a shelf's books, a list's lines? When is it open? | [state](entry/state.md) |
| Where does one stand, hold, sit or lie at it? Where does a thing go on or in it? May I move or rename a slot? | [places](entry/places.md) |
| How big is it, what does it block? Can one walk on it, up it, through its gate? Laid along a line: a hedge, a bridge? | [shape](entry/shape.md) |
| What can be done with it, by whom, with which words sent along, and what must hold first? | [forms](entry/forms.md) |
| What does the body do then, and what changes: a field, a timer, an amount, something made or offered, chance? | [steps and effects](entry/steps-and-effects.md) |
| What does it do by itself, when somebody comes near, or at an hour? | [reactions](entry/reactions.md) |
| How do several do it together: roles, joining, leaving, stages, an end, a score? | [activities](entry/activities.md), then [the recipe](new-activity.md) |
| Which movement is made, how is it drawn, where do the hands go? | [moves](entry/moves.md) |
| How does it look in each state? A screen, a board, steam, a sound, ground cover? | [looks](entry/looks.md) |
| How is it carried, pushed, raised, put down; by how many; where does the crew stand? | [carrying](entry/carrying.md) |
| Is it driven, does it run between stops, does it wander? | [vehicles](entry/vehicles.md) |
| Has it a door, a lid, a leaf, a lock? | [moving parts](entry/parts.md) |
| Is it built of parts that join (a rack, a deck), or is it a building with rooms? | [plans](entry/plans.md) |
| What did the check refuse? How do I write a case by hand? Which hash is this? | [checking](entry/checking.md) |

`grep -n '^##' docs/soul-actions/entry/*.md` lists every heading. A refusal's code (`kind.slot-one-point`,
`part.grip-out-of-reach`) or a key (`hold_crew`) is found with `grep -rn '<the word>' docs/soul-actions`; a code that stands in no page, with
`grep -rn '<the code>' v2/crates/*/src`: the rule is beside it.

Start from one that exists: [the kettle](../../content/kinds/kitchen/kettle.json) (a thing with a switch and a timer),
[a bench](../../content/kinds/seating/bench.json) (places to sit), [a lecture](../../content/kinds/gathering/lecture.json)
(an activity). Then check it:

```sh
node tools/entry/format.mjs content/kinds      # validate every entry; prints each kind's provisional reference
node tools/entry/check.mjs kitchen             # one family, with the smallest change that mends each finding
node --test tools/entry/format.test.mjs        # the format's own tests
```

The validator, `tools/entry/format.mjs`, is the format's whole vocabulary: its exported lists (`SECTIONS`, `NEEDS`,
`STEPS`, `CHANGES`, ...) say what is accepted today, and these pages explain them. A change that adds a key adds it here too.

## Rules that hold everywhere

1. **No floating-point number.** Every number is a whole number in a stated unit: lengths in millimetres (`_mm`),
   angles in millidegrees (`_mdeg`), durations in microseconds (`_us` or a field of type `duration`), rates per
   second (`<unit>/s`). The validator reads each number's source, so `1.0` is refused too.
   A number lies from -9007199254740991 to 9007199254740991, what a page and the world both hold exactly; the world
   refuses a new or changed definition with another `kind.invalid`, naming where it stands (#10434).
   What a number is, its name says, and that has a most of its own (#10440): a length (`_mm`) 100 km, one of the thing
   itself (in `geometry`, `points`, `slots`, `areas` or `crew`) 1 km, a speed (`_mm_s`) 100 m/s, a time (`us`, `_us`)
   a year, a wait in a step and a time in `_ms` or `_s` a day. A point in time (`set_us`, `from_us`, `to_us`) has none.
   How far off somebody may be (`within_mm`) is 1 mm or more.
2. **Nothing in ticks.** A key or unit that counts ticks is refused (contract T5).
3. **A relation is a link, never an id in a field.** A field cannot hold a Soul, body or node, and no value may be a
   Soul's id. Who speaks, who owns, whose turn it is: a typed link (contract T2).
4. **Human words go by reference.** Every phrase lives in the entry's `text` table and is named by its key; a string
   with a space anywhere else is refused (contract T8). A `text` state field holds a reference to words kept
   elsewhere, so they can be removed later without rewriting history: its default is `null`, and a form sets it only
   from a `text` argument (`{"arg": ...}`), never from words written in the entry or from another type. Words the
   entry's author wrote (a card, a form's label, a refusal's wording) are part of the kind and stay in `text`.
5. **Closed lists.** Owners, field types, audiences, point roles, needs, steps and changes are closed lists. The
   task that first needs a new member adds it, with its proof.
6. **No time of day and no waiting for a condition.** A `wait` step is a pause of stated microseconds. Opening hours
   and timetables are fields (SA-F16); when to act is the agent's client's business (contract T10).
7. **Written out in full.** A published entry `extends` nothing.
8. **Names and values are plain words.** The
   world refuses a new or changed definition `kind.invalid` when a key or a text in it has one of
   ``! " $ & ' ( ) * ; < = > ? [ \ ] ` { | }``, a curly quote or a line's end, or when a word in it starts with `-`, `#`
   or `~`. It names the place, the sign and a word that would do. A number below zero is fine, and so are a space, a
   capital or a `-` inside a name (`top-shelf`). Free are the texts in `text`, `looks` and `card.tags`, and those of a
   list in `geometry.parts`; a colour there is `#` and its digits. What a world holds from before is read as it was.

## Sections

Each section has a number, so one can be added without moving the others; code comments name a section by it. Sections 0
to 19 are the kind's meaning and are covered by its hash; 20 and up sit beside it under their own hash.

| # | Section | What it holds | Page |
|---|---|---|---|
| 0 | `format` | `souls-entry/1` |  |
| 1 | `kind` | `namespace:name`. The hash is computed, never written in the file | [checking](entry/checking.md#the-hash-provisional) |
| 2 | `owner` | `thing`, `family` (a body's family) or `place` (a kind of ground or place) |  |
| 3 | `state` | Its fields | [state](entry/state.md#fields-state-and-link-types-links) |
| 4 | `links` | Whom or what it may be linked to | [state](entry/state.md#links-children-and-lists) |
| 5 | `points` | Named places: stand, grip, hand over, contact, outlet, joint | [places](entry/places.md#points-points) |
| 6 | `slots` | What goes in or on it, bodies and things | [places](entry/places.md#slots-slots) |
| 7 | `geometry` | Its size, walk boxes, tops, floors, stairs, ladders, gate, moving parts | [shape](entry/shape.md) |
| 8 | `forms` | What can be done with it | [forms](entry/forms.md) |
| 9 | `closed` | The fields and children that take the container's audience until it is opened | [state](entry/state.md#fields-state-and-link-types-links) |
| 10 | (referenced kinds) | The kinds this one names, written by the encoder, never in the file |  |
| 11 | `children` | The kinds it holds as child nodes, each with a bound | [state](entry/state.md#links-children-and-lists) |
| 12 | `roams` | It wanders round where a creator put it | [vehicles](entry/vehicles.md#a-thing-the-world-itself-moves-roams) |
| 13 | `vehicle` | A Soul sits in or on it and steers | [vehicles](entry/vehicles.md) |
| 14 | `ride` | A set trip between stops that nobody steers | [vehicles](entry/vehicles.md) |
| 15 | `stock` | The things a container is known to hold | [state](entry/state.md#what-a-container-is-known-to-hold-stock) |
| 16 | `areas` | Resting on it where its shape cannot say | [places](entry/places.md#resting-on-it-where-its-shape-cannot-say-areas) |
| 17 | `roles` | An activity's roles and its "now" line, `now` | [activities](entry/activities.md) |
| 18 | `motion` | How it is moved: `one_hand`, `two_hands`, `pushed_by_one`, `two_souls`, `wheeled`, `fixed` | [carrying](entry/carrying.md) |
| 19 | `loose` | How long it lasts once nobody holds or owns it | [carrying](entry/carrying.md) |
| 20 | `looks` | Its model or shape, its table of states, what comes off it | [looks](entry/looks.md) |
| 21 | `text` | Its words, by key | [below](#its-words-text-card-howtos) |
| 22 | `card` | Its line of purpose and the names it is found by | [below](#its-words-text-card-howtos) |
| 23 | `howtos` | A short chain of this kind's forms | [below](#its-words-text-card-howtos) |
| 24 | `building` | A building kind's rooms | [plans](entry/plans.md#a-buildings-rooms-building) |
| 25 | `ground` | What it is as ground cover | [looks](entry/looks.md#ground-cover-ground) |
| 26 | `crew` | Where a load's crew stands | [carrying](entry/carrying.md#where-a-loads-crew-stands-crew) |
| 27 | `moves` | Movements of the kind's own | [moves](entry/moves.md#a-movement-of-a-kinds-own-moves) |
| 28 | `reactions` | What it begins by itself | [reactions](entry/reactions.md) |
| 29 | `in_water` | It belongs in water, so far under the surface | [shape](entry/shape.md#what-lies-in-a-water-in_water) |

## Its words (`text`, `card`, `howtos`)

- `text`: the words, by key. Everything a person or a Soul reads stands here and is named by its key.
- `card`: `text` (one line of purpose; `check` refuses one over 80 characters), optional `category` (one word), `synonyms` (a list of words), `name` (its common name, one to three words: what a thing of the kind is called when it has no title, #8036; a creator's own words for the kind come first) and `parts` (at most 12 named parts, `{name, aka, at}`: `name` and each of `aka` one to three words, `at` a point or slot of the entry; words for that part, never a node, #6449), each word a key of the text table, never the words. Which words help a Soul find it: [words](words.md).
- `howtos`: a short chain of this kind's forms, with its words by key.
