# Looks: how a thing is drawn, moves, sounds and shows words

One page of the [entry format](../entry-format.md); its index names the others and the rules that hold everywhere.
Its parts, how they change with its state, screens and boards, what comes off it, and ground cover.

## Keys of `looks`

Section 20. How it looks: `model` (a look id), `table`, the looks table, `gives_off`, what comes off it (steam, smoke, sparks, drops), and `shape`: the parts of the thing, whole millimetres and millidegrees.

## Its parts (`looks.shape`)

`looks.shape` is the parts of the thing the look gate draws (`node tools/entry/look.mjs`): `shapes`, `round`, `palette`,
`tags`, in whole millimetres (a polygon's points too), with an angle in whole millidegrees and a part's `scale` and
`glow` in permille. The format has no floating-point number and `look.mjs` converts to metres and fractions only when it
draws; a text, list or schedule field changes no part, so it is not drawn. Each of `shapes` is one part of the shape
language creators draw with (there in metres): `kind` (`box`, `rbox`,
`wedge`, `cyl`, `cone`, `capsule`, `sphere`, `ring`, `torus`, `arch`, `lathe`, `extrude`, `loft`, `sweep`), `at`
`[x, y, z]` (every part has one; y is up), and the kind's own keys: `size` `[x, y, z]` (a box), `r` and `h` (a
cylinder, axis up, centred; `r2` its top), `profile` `[[radius, y], …]` (a lathe, revolved about +y from `at`),
`polygon` `[[x, z], …]` and `h` (an extrude), `segments` (round parts' sides), `arc`. Any part may take `yaw`, `pitch`
and `roll` (millidegrees), `scale`, `tint` (a key of `palette`, `{"<key>": "#rrggbb"}`), `material`, `glow` and
`role`: the part's name in the model, which a `looks.table` row names as its `part` ([the looks table](#the-looks-table): the kettle's cap is
`"role": "lid"`, and a row moves the `lid`). In a creator's kind any name will do (letters, digits, `_-.:/@`, 64 at
most) that a row names; one that no row names is fixed, unless it is of the closed list (`KIT_ROLES`). `round` beside `shapes` rounds every box's edges; `tags` say what the
thing is to the gallery (a tag it skips draws nothing, and the gate says so). `content/kinds/kitchen/kettle.json` is a short
example. A part's lengths are at most 1 km and its `scale` ten times (10000), else the world refuses a new or changed
definition `kind.invalid`, naming where the number stands (#10471). One exception (#5766): `faces`, a list
beside `shapes`, each a flat face that shows one text field as a slide (the first line its title, up to five short lines
below, a line ending at a line break or a `|`, plain text only, capped on the page): `{"shows": "<text field>", "at": [x, y, z], "width", "height"}` in mm, its
centre and size, with optional `pitch`/`yaw` (millidegrees), `lit` (it glows while it shows words), `bg`/`ink` while it
does and `off`, its colour while the field is empty. The page draws it with the sign mesh; a change of words redraws the
face alone, never the thing. The lecture's screen (`slide`) and the hall board's page (`page`) are the first.

A shape tagged `beat` (#6220, the dance floor and the dance hall) keeps time on the page while its bool field `playing`
is true: its `wheel` part turns once every 8 s and its `light` parts pulse once every half-second beat, both a pure
function of world time (`apps/web/src/gen-mesh/vocab-look.ts` `beatAt`); when `playing` is false they rest.

## The looks table

`looks.table` is a list of rows that say how a thing looks in each state, with no code: a state `field`, a `part` of
the model and what to do to it (`do`): `rotate` (millidegrees, about an `axis`), `slide` (millimetres along an `axis`),
`scale` (permille, one axis or all), `show` (1 or 0), `glow` (permille), `tint` (a colour) or `pick` (no part: which
of several parts a choice shows). Three more kinds draw a thing's own moving picture from a field (SA-D2): `steam` (permille
of a plume leaving the part, so a kettle steams only above the level its range states), `flame` (permille of a flame
burning on the part, 0 is out), `grow` (a plant's stage in permille of a stage, 0 seed to 4000 fruiting; a value with no
amount draws no plants) and `wilt` (permille of how far those plants hang, 0 fresh to 1000 wilted; the planter's falls as its
water runs out, `content/kinds/garden/planter.json`). The part
is a role of the model (the closed list of roles of the shape language, the one the look gate draws with), not the
thing's name. A plant draws on plant roles (`stem`, `leaf`, `bloom`, `fruit`, `root`, and `shoot.1` to `shoot.6`
for shoots that go one by one), raked sand or soil on `furrow.1` to `furrow.4`; a thing's further amounts beside `fill` on `fill.2` to `fill.5`, a part that slides along a guide on `slide`, one a hand turns or swings to clamp or lock on `handle`; never on a creature's limbs (`arm`,
`wing`, `ear`, `leg`), which creature gaits move. The amount comes from `at` (field value to amount, for a bool or enum) or from
`range` and `to` (a whole-number field, linear between its ends, clamped; a fractional field is carried in permille). A
`rotate` whose `to` is whole turns apart, with no `over_us`, goes on turning beyond its range.
A row whose `field` is `@time_of_day` follows the world's own clock in place of a state field: whole seconds since
midnight, 0 to 86399, the hour the sun stands by, so every clock agrees, for every viewer and after a reload. It is for
`rotate` and `slide`, with `range` and `to`. A clock's hands are two such rows and no state: the hour hand over
`[0, 43200]`, the minute hand over `[0, 3600]`, each `to` `[0, -360000]` about the axis that comes out of the face, with
the hands built pointing at twelve. A `timed` field counts from when the thing was made instead: a stopwatch, a mill.
`over_us` makes a part take that long to get there. Part names and look ids use letters, digits and `_ - . : / @`
only, so Engine v2's encoding accepts them. `looks(input)` in `packages/form-rules/src/looks.ts` is the one plain
function that turns a table, a state and the time since it changed into each part's placement, in whole numbers; its
cases are `packages/form-rules/cases/looks/`. Collision shapes never follow looks: what stands in the way in
one state and not in another is said in [`geometry.while`](shape.md#what-stands-only-in-one-state-while). How far a row moves or stretches a
part has no limit in the format: the page draws it, and the page's own grids are cut at the world's extent.

A `throw` row says that a part goes from hand to hand (#12206): a frisbee, a ball. The state says it all: `field` is a `timed`
field, the time since the throw; `thrown_by` and `held_by` name two enum fields whose values are places, the one it was thrown
from and the one it goes to and stays at. `range` is `[leaves, arrives]`: at which values of the field it leaves the hand and is in
the other's. `lies_mm` gives, for every such place, where it lies while nobody stands there, `[x, y, z]`, within 1.2 m of where a
player stands; `arc_mm` how high it rises over the straight way (0 when left out). The act that throws sets all three fields: the
two places, and the time `to` 0 with a `rate` (a `unit` of `us` with 1000000 is real time); it needs the time to have come to the
end of `range`, or it could be thrown on before it arrives. An act that only takes it up
from where it lies sets `held_by` alone, once that time has come. The page draws it in the hand of whoever stands at the
place, in the air between, or on the ground, and moves the arms of those two; it is the same for whoever looks at that
moment later. The part is built about `[0, 0, 0]`, its shapes' `pivot` too: the page puts it where it is.
`content/kinds/play/frisbee.json` is one.

A `throw` row with `from_mm` in place of `thrown_by` is thrown at a place, not to somebody (#12300): a dart at its board. `from_mm`
is where it leaves the hand, `[x, y, z]` of the thing, by where its thrower stands; `held_by` the enum field that says where it
landed, `lies_mm` where that is. `counts` names the `int` field that counts those thrown and `nth` which of them this part is: while
the count is `nth` it is the last one and flies by `field` and `range`; after that it stays where it landed. A `show` row hides it
before it is thrown. The act that throws draws the place, adds one to the count and sets the time `to` 0 with its `rate`.
`content/kinds/play/dartboard.json` is one.

A `sound` row says what is heard (SA-D7). `sound` is one of the page's own synthesised set (`sound-plan.ts`: water, bell, hum,
chime, kettle and the rest) or `tune`; there are no audio files. `mode` is `loop` (default) or `once`. `reach_mm`, how far it
carries, is required on every sound row. It is driven by a `field` (`at` or `range` + `to` give the loudness in permille, 0 is
silent, so the sound stops when the field says so) or by a named `event` (with `level`, permille; played once when it comes). The page hears an
event by the change its effect makes, so only a `set` effect's event sounds, `by` or to a number, true or false: not one to
a word or an argument, nor a timer's, a transfer's or a draw's, nor one of two that make the same change and sound
unlike (#10095).
A `tune` row names a tune by id (`tune`) or a mood tag (`mood`, which picks one from `content/tunes/tunes.json` by hashing the
thing's id). The mood `dance` is the page's dance track instead (#8133): a kick on every beat of the world's, a clap on
the second and fourth, the bass and a melody, heard while the row's field is true, as the dance floor and the dance hall
say (`{"do": "sound", "sound": "tune", "mood": "dance", "field": "playing", ...}`); the page finds a floor by this row,
never by its kind's tags or name. A thing that carries sound to another place names the `link`. The function answers with what is heard
(`sounds` on the part, or on `@self` when the row has no part): which sound, loud how, reaching how far, and the microseconds
since the state began. A tune is notes, `[midi, start step, steps long]` over steps of `step_us`, repeating; which notes sound in
a window of world time is `tuneNotes`, a pure function of time, so every viewer, live or in replay, is at the same point of it.

```json
"table": [
  { "part": "fill", "field": "fullness", "do": "scale", "axis": "y", "range": [0, 1000], "to": [1, 1000] },
  { "part": "drawer", "field": "open", "do": "slide", "axis": "z", "at": { "true": 280, "false": 0 } },
  { "part": "needle", "field": "@time_of_day", "do": "rotate", "axis": "z", "range": [0, 3600], "to": [0, -360000] }
]
```

## What a thing gives off

`looks.gives_off` is a list of at most 8 rows, for a thing drawn from shapes and for one with a model of its own alike. A
row says what comes off, from which spot, and, if it isn't always the same, by which field:

```json
"gives_off": [
  { "like": "steam", "from": [180, 240, 0], "out_mm_s": [300, 100, 0], "field": "heat", "range": [80000, 100000], "to": [0, 1000] },
  { "like": "smoke", "from": [0, 4200, 0], "color": "#8a7f78" },
  { "like": "sparks", "from": [0, 950, 0], "field": "struck", "at": { "true": 1000, "false": 0 } },
  { "like": "drops", "from": [0, 2550, 1000], "over": [2900, 0] }
]
```

`like` is `steam`, `smoke`, `sparks` or `drops`: how one of them looks and moves, and what every value left out is. `from` is
the spot, `[x, y, z]` in millimetres in the record's own frame (as `looks.shape`), at most 3 m outside the thing's own size with
the patch it comes off. All else may be left out: `over` `[x, z]`, a patch around the
spot it comes off (a bath's water, an eave's edge); `part`, the role of a part the spot moves with; `amount` in permille, or a
`field` with `at`, or with `range` and `to`, as in the looks table; `color` (by day; it darkens with the evening) and `glow`
in permille, a light of its own; `size_mm`, how large one is as it leaves; `spread_mm`, how far they wander apart; `rise_mm_s`,
up, or below 0 down (drops and sparks fall by their own weight, and with a speed given keep to it: petals, bubbles);
`out_mm_s` `[x, y, z]`, thrown this way at first; `lasts_ms`, how long one is seen. By its speed and time one goes 60 m at most.

Only the page draws it: nobody gets wet, warm or burnt by it, and nothing catches fire. A drop stops on the first thing
under its spot, a roof, a tree or a table (the page looks there for the first 64 such rows; the others' drops fall to the foot of
their thing). The ground stays dry under it. Smoke and steam go with
the world's wind. Each puff's place is worked out from the world's time, so a still, a look back and every viewer show the
same, also of a thing that is gone now or stood otherwise then. A thing in a hand gives nothing off while it is held. A phone draws
half as many of each, a page that shows hundreds of such things fewer of every one, and where thick smoke would cover the picture
many times over, the rows that cover most show fewer, denser puffs. A row that can't
be read is left out and the rest is drawn; the check of a record (`tools/entry/format.mjs`) names the row and the reason
before it is sent. The plain rules:
`packages/form-rules/src/gives-off.ts`; the drawing: `apps/web/src/fx/given-off.ts`.

## A face that follows another thing

(#9130.) `"shows": {"link": "<link>", "field": "<text field>", "else": "<own text field>"}` shows
that text field of the thing at the end of the display's own link (a link `from` `"thing"`, `most` 1, for everyone, which
the display owns), and, while the link names nothing, its own field `else` (left out: off). One rule for every screen,
television, board and sign. Nothing is copied: the words are kept once, on the source, so a change costs one field
write however many displays follow, and who may change them is the source's forms (`who`); a display has no form that
writes its source. What a display follows is its link: a creator ties it (a `link` op, as a calendar notice is tied to
its place). Each reader resolves the link in its own copy of the world, so a display never shows what its reader may
not see: a source in a closed container, or a field that is not for everyone, is not in that reader's stream and
neither is the link, and the face is off. So that such a reader never sees old words instead, a display's own words are
never written while it follows: each form that sets `else` to words needs the link unlinked (`kind.face-own-while-linked`),
and whoever ties the link clears them first. A source that is moved keeps its followers (the link is by id); one that
is removed takes its links with it. The stream lists a link at both its ends without a direction, so the page reads none
(`apps/web/src/v2-engine/followed-text.ts`): a display with words of its own draws those, and one without draws the
words of the one linked thing that has some. That is one hop only: a display that follows a following display finds
no words there (`display.source-follows`), and a loop finds none anywhere. Two arrangements show the wrong
thing, both only when a creator ties a display that still holds words of its own (the tie does not clear them): that
display goes on drawing its own old words and not its source's; and a source of a kind that can itself follow, while
it is empty, draws those old words of its follower. Clear a display before tying it. A `field` the source's kind does
not have, or has but not for everyone, is found only on the page (`display.no-such-field`, the face off): the entry
check cannot know what kind a link will name. Because the world counts a link at both its ends, the `unlinked` need
also refuses a followed display its own words: two displays of one kind cannot mirror each other until the tie is
cleared. The stream's link row carrying its owner, and a need that reads one end, would lift all three (#9211). The check refuses by name a link the entry does not have (`kind.face-no-link`), one of
`most` above 1 (`kind.face-link-many`), one not from a thing or not for everyone (`kind.face-link-not-thing`,
`kind.face-link-not-public`), and an own field that is missing or not text (`kind.face-no-field`,
`kind.face-field-not-text`). The television and the projector screen follow by `follows` and show a source's `slide`;
`signage/wall_display.json` is a wall of lit panels that does the same, `signage/lit_sign.json` a lit sign whose
keeper alone writes its own words.

## A face that shows one slide of a deck

(#9129.) `"shows": {"field": "<text field>", "slide": "<int field>"}`. The
text field holds a deck, its slides in order with a line `---` between them (on one command line a line ends at `|`,
so ` | --- | `), at most ten; the int field (unit count, min 0, the same audience as the text) says which slide is
shown, 1 the first. 0, or a text without that line, shows the text as one slide, so a kind's older "show one slide"
form keeps working on the same field. The count is the thing's own fact: a face of another thing that follows this
field (#9130) draws the same slide, with nothing copied and nothing declared on the display. A count past the deck's
end draws an empty face, never another slide. Refused by name: `kind.face-no-slide-field`,
`kind.face-slide-not-count`, `kind.face-slide-audience`, `kind.face-slide-differs` (two faces of one deck by two
counts). The world keeps words by reference and never reads them, so it does not count a deck's slides: the form that
prepares a deck takes the count as an argument (the lecture's `prepare_deck deck=<text> slides=<n>`; a count above
the field's max is refused `out-of-range`), and its forms turn the slide by needs on int fields alone (`shown`, and
`slides_left`, the slides from the one shown to the end), each refusal with words of its own (`says`). A deck is one text,
so at most 2,000 bytes: ten slides of a title and three short lines fit. The deck is one text for its audience:
from the moment it is prepared every Soul that reads the field, and the public stream, hold all its slides, also
those not yet shown. A kind whose later slides must stay unseen needs one text per slide, each written when it is
shown; a talk's deck is not such a secret. A text put up by a one-slide form that holds a line `---` shows its first
part only.

A slide may name one picture by a line `picture: <id>`, an id of `content/library/pictures.json` (with or without
its `picture:` prefix; rows are only appended). The page draws it beside the words; each row is a file the site's build
already serves, so nothing a Soul types is loaded as an address, and nothing is uploaded. An id that is no row draws no
picture and stays on the face as the line the speaker typed (`slide.picture-unknown` on the page); the world does not refuse it when the
deck is prepared, because it does not read the words. `node tools/entry/deck.mjs <file> [count]` reads a deck ahead
of sending and names what is wrong (`deck.picture-unknown`, `deck.count-differs`, `deck.too-many-slides`,
`deck.too-long`, `deck.empty`, `deck.picture-twice`). The rule and the list are that one library file (its `deck` and its
rows), and each world serves them to its clients after its entries (`souls-slides/1`, #9218).

## A face that draws a live board

(#8654.) `"shows": {"board": {...}}` draws, from what the thing publishes, who has
the turn and how a game stands, so that someone watching can tell. The board has up to three parts and reads nothing
else: `"turn": {"link": "<link>", "says": "<text key>"}` names the one holder of a link of `most` 1, or
`{"field": "<enum field>", "says"}` the holder of the link the enum's value names (every value names a link of `most`
1: `white`, `black`), with an optional `"while": {"field": "<enum field>", "is": "<value>"}` when the turn means
something only then; the words under `says` hold `{name}` ("{name}'s turn"). `"rows": [{"says": "<text key>",
"field": "<int field>"}]`, one to four, each its words and a number. `"list": {"says": "<text key>", "link": "<link>"}`
names a link's holders, the one that has the turn marked. `"idle": "<text key>"` is the title while nobody has the turn.
A board is seen by everyone who sees its face, so every field and link it names must be for everyone:
`kind.board-not-public` names the one that is not (a hand of cards, a hidden score), and the page reads no such field
even from an entry that was never checked. Further refusals by name: `kind.board-no-link`, `kind.board-no-field`,
`kind.board-turn-many`, `kind.board-turn-not-links`, `kind.board-turn-no-name`, `kind.board-row-not-number`,
`kind.board-no-words`, `kind.board-empty`, `kind.board-differs` (an entry has one board; a second face, its other
side, shows the same one) and `kind.board-field-name`. A name is the holder's body's as the page names it
(its public name, or the page's own "Soul <n>" until that arrives), put in as plain words; a holder whose body the
reader's stream does not hold is not named, and then the turn's line is left out: the idle words are drawn only when
nobody has the turn. A board hung over a table declares `geometry.solids_mm`, or the world takes the whole footprint
as solid up to the board's top. The page keeps the board's words under the key `board`
and draws them as any slide (`apps/web/src/v2-engine/board-words.ts`); a display that follows (`"field": "board"`)
shows the board of the thing it is linked to. The world does nothing for a board: it is drawn from fields and links
already published. The card table and the chess table carry the first two.

## What a thing holds, laid out (`laid`)

(#9293.) `looks.shape.laid` beside `shapes` draws the records of one list field, each in
a cell of a grid and as its value says, so a game's pieces stand where the world has them:
`{"field": "<list field>", "cell": "<int of a record>", "look": "<int of a record>", "columns": 8, "first": [x, y, z],
"column": [x, y, z], "row": [x, y, z], "looks": {"pawn": [<shapes>]}, "values": {"1": {"look": "pawn", "tint": "ivory"}}}`.
Cell `n` is column `n mod columns`, row `n / columns`; `first` is the middle of cell 0 and `column` and `row` the steps
to the next, in mm. A look is one to eight shapes as in `shapes`, from the middle of its cell, with no `role` and no
`when`; `values` says for each number of `look` which look it has, in which colour of the palette, and an optional `yaw`
(millidegrees). A record whose number is not listed is not drawn. The world's list is the only source: a record that
leaves one cell and stands in another slides there, one whose cell was taken goes when the other arrives, and a page that opens in
the middle of a game draws the list as it is. The field must be for everyone (`kind.laid-not-public`); further refusals
by name: `kind.laid-no-list`, `kind.laid-no-number`, `kind.laid-no-look`, `kind.laid-no-tint`. A public `laid` list uses its entry’s own shape, even when a library model has the same name.
The world’s bound revision decides which field the page reads and how to draw it. The chess table is the first.

## Ground cover (`ground`)

Section 25. What the kind is as ground cover (#8371): `cover`, `plants` (grown over an outline: a meadow, a wood, reeds) or `ground` (laid on one: a lawn, sand, gravel), and `palettes` (optional; when given, 1 to 8 lower-case names, none twice): the ground palettes whose own ground it lays. A thing or a place, never a body's family. It sits beside the kind, so a kind that says it keeps its name. The world publishes it with the kind (`editKinds`' `ground`), and a creator's client reads it to find the cover laid in an area and the kind that lays a palette, never from a kind's name. Eden's cover kinds say it, and Eden's kind export carries an entry's `ground` into its kind's line. A creator's own kind (`define`) carries `ground` too: checked when it is defined (a bad one is `kind.invalid`, `kinds::defined`) and listed by `definedKinds` as a boot kind's is. The fact is additive: the entry check and a definition refuse a bad one (`replica::world_model::check_cover`, the same rules as `format.mjs`), but a kinds line whose section 25 does not read still loads its kind, with no cover, so a kept line of an older form never stops a world.
