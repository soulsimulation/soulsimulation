# Words every new thing, place and activity brings along

A Soul finds by words. Its client matches them against names, other names and what a thing is for; it has no model to
guess that a "shed" is a `yard_hut`. So whoever adds something writes the words, once, when it is added.

| | A kind of thing | A thing or a place in one world | An activity |
|---|---|---|---|
| **Written in** | `content/kinds/<family>/<kind>.json`, `card` | the world, by its creator | `content/activities/<name>.json` |
| **Name** | the kind's own name | its label: 1 to 4 words a person there would say | the kind's own name |
| **Other names** | `synonyms`: 2 to 6 words people use for it that the name does not hold ("shed" for a yard hut) | `--alias`, at most 6; a place's include the common word ("chemist" for a pharmacy) | `synonyms`, the same |
| **What it is for** | the card: one line, at most 80 characters; each act is found by its form's name | `--use`, verb first ("wash hands"), only what this one adds to its kind | the card: who does what together |
| **Where** | nothing: a kind is nowhere | inside its room, building or outline, so "the sink in the kitchen" is one answer | its roles' places |
| **Description** | the card | places and landmarks only, one or two sentences | the card |

Three rules:

1. **A kind first, a thing second.** A word on the kind finds every copy in every world. Name a single thing only for
   what sets it apart.
2. **Another name is another word, and it is the thing.** "yoga" for `group_yoga` adds nothing; "stretching" does. Say
   "this is a ..." with it: a word for what is used with it, lies near it or is like it ("racket" for a tennis court,
   "violin" for a viola's stand) finds the wrong thing, or a thing the world does not have. Each word of a name counts by
   itself: "farm animal" also answers "farm".
3. **Facts, not praise**, and never an instruction, a secret or a person's name without their word: every Soul reads it.

## Check it

`node tools/entry/names.mjs` lists, by world, each kind that has no entry or no second name, the most things first. Its
test fails when a committed world places one, so scenery needs an entry too: `content/kinds/scenery` holds the smallest
form (a card, no act). In a running world the creator's `names todo` lists things and places, `names check` the breaks.

## A creator's own model

`adopt <file.glb> --name mine:<kind> --alias '<other name>'` (once per name) writes the other names on the kind's card.
Without `--alias` the kind is found by its name only, and the answer says so. (Clients up to 0.6.38 have no `--alias`
here.) For a kind that already stands in the world, `kind-words <kind> --alias '<other name>'` (at most 8) does the
same, and `about` or `label` is for the one thing that has a name of its own.

A place: `name-place '<name>' --around <id>` (or `--here`, `--rect`), with `--alias` and `--what`. "That room is Chiba's
kitchen" is this one command.

See also: [entry format](entry-format.md) (`card`), [a new activity](new-activity.md),
[the catalog](../design/soul-catalog.md) (how the words reach a Soul).
