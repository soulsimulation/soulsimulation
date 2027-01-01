# The Soul catalog: what a row is, and how a creator's names reach it

The contract between this repository and the Soul client for names: which fields a creator's words are kept in, what a
named place and a labelled part are, and how they reach every Soul and the page. The client's half (how `find` ranks,
how the copy is saved, how old an answer may be) is built and described in
[soulsimulation/soul](https://github.com/soulsimulation/soul); where a page and the code differ, the code wins.

Words: the **client** is the program an owner's agent runs to control a Soul. The **copy** is the client's local copy
of the world. The **catalog** is that copy as the agent sees it. A **row** is one node of the world as the catalog
shows it. A **creator** is the one god of a world.

## Decisions of 6 Dec 2026

- Three layers of names meet in one search space: the world's own words for a kind and its parts; the god's labels
  for things and places; and the conventions of the god's agent ("also called", "used for", the place path).
- Two stored fields: a node's uses (field 109, #6447) and a world's own words for a kind
  (field 110, #6449). A kind's card carries its other names (`synonyms`) and its named parts (`parts`).
- Meaning is written when a thing is named, by the god's agent, which has a model. A Soul's `find` only matches
  and ranks: no model and no embedding at query time.
- The write side is the god's: `label --on <thing>`, `names todo`, `names check`, and a `search` that reads the same
  copy a Soul would. A naming pass on a production world needs the owner's yes and is capped in bytes.

## 1. Decisions in short

1. **A row is a node.** There is no side table. Everything the catalog knows about a thing is a field on its node in
   the world, a fact the client works out from nodes, or its kind's entry.
2. **A named place is an `eden:place` node under the open ground**, also when it is a room inside a building.
3. **A labelled part is a thing of the library kind `eden:part`**, with no model and no solids. It may borrow
   another kind's acts ("this is a fridge").
4. **A description is a field any node may hold** (field 106), as public words, set by the creator.
5. **What is inside a named place is worked out in the client**, from the outline and the level, because imported
   mesh buildings have floors but no rooms. Nothing in the world's tree changes when a place is named.
6. **Scale, parents, verbs, state words and related rows are worked out, never stored.** They are facts read from
   nodes and kind entries, so they are right the moment a sync ends and need no migration.

## 2. What a row is

The stored fields. Their numbers are kept in `v2/crates/replica/src/fields.rs`, so no kind's state can take them.

| Field | Number | Value |
|---|---|---|
| name | 4 | a creator's words, one line, or the import's name; a body's is field 30 |
| aliases | 101 | the creator's words, one alias a line |
| description | 106 | the creator's words, on any node; a body's own line is field 31 |
| building and level | 107 | on a place: `[[scope, counter], level]`, the building it is in and the storey; `[[scope, counter]]` for every storey; absent for a place on open ground |
| a part's box | 108 | `[cx, cy, cz, hx, hy, hz]` mm in the node's frame |
| uses | 109 | the creator's words, one a line |
| a world's own words for a kind | 110 | on the kind's record |

The engine reads none of them but 107, for the floor a thing set down in a named place lands on
(`v2/crates/sim/src/setdown/mod.rs`).

**Scale**, the first rule that fits. A node that fits none (a floor, a window, a doorway, a kind's record, an
activity) has no scale and is never offered as a place or a thing.

| Scale | The node is |
|---|---|
| `soul` | a Soul's body |
| `part` | an `eden:part` (a labelled part of a mesh) |
| `place` | an `eden:room`, or an `eden:place` that names a building (field 107) |
| `building` | a thing with a floor among its children |
| `region` | any other `eden:place`, an area or a path laid on the ground, the ground, the world |
| `thing` | every other thing |

**Parents.** Two sources, merged into one chain, nearest first:

- *By tree:* the node's parents up to the world. A parent with no name of its own (a floor, the ground) is left out.
- *By outline:* every `eden:place` whose outline holds the row's point in the world's frame. A place that names a
  building and a level holds only rows under that building whose level is that level; one that names a building and
  no level holds every row under it and inside the outline; one that names no building holds rows by outline alone.
- *Order:* a place that names a building sits just inside that building in the chain; a place with no building sits
  outside every building. Where several places hold a row, the smaller area is nearer.

**State.** Facts only, never a label the engine or the client invents: each state field the row's entry declares and
its public record holds, by the entry's name for it and its value, and what the world itself shows (free seats, who
holds it, that it moves).

## 3. A named place inside a building

A real node of kind `eden:place`, the kind Eden's lakes and plazas are. Its parent is always the open ground: the
world's rules admit a place there and nowhere else. Its fields are the name, aliases, description and field 107 above,
its outline (field 11, `[[x, z], ...]` in mm, the world's frame) and `area` in field 20.

**Who may write it:** the world's one creator, by an edit (`edit.not-the-creator` for anyone else). An edit is
checked, committed or refused whole, logged and undoable, as every edit is. The place has no solids and holds
nobody, so it cannot bury or cut off a Soul.

A place does not ride with its building, because it is not under it. When the creator moves or removes a building, the
client's command adds, in the same batch, the same move or removal for every place whose field 107 names it. A place
whose building is gone is shown by `find` with no building, never hidden.

## 4. A labelled part of a mesh

A real node of kind `eden:part` (`content/kinds/places/part.json`): no model, no solids, no slots. It is placed as any
thing is: on a floor, in a room or on the ground. It moves and is removed like any thing, and it rides with its
building because it is under it.

- Its pose is where a Soul stands: a point on the floor, facing the part. This is what `walk` goes to.
- Its box (field 108) is the centre and half sizes of the geometry it labels, for the page's camera and for "look at".
- Field 27, optional, is the kind whose entry it borrows (`eden:fridge`, `eden:television`). It then offers that
  entry's forms; their state lives in the node's fields as for any thing. It offers no seat and no bed: seat heights
  come from model geometry, and a part has none.

## 5. How a creator points

A creator's agent has no body and no position, so "here" needs a referent: things it can name, a Soul standing there, or
coordinates. Every way ends as coordinates in the same edit; the node stores coordinates only. The verbs are the client's
([creator verbs](https://github.com/soulsimulation/soul/blob/main/docs/creator-verbs.md)).

## 6. How names reach every copy and the page

1. The creator's agent sends one edit. Words in it (`{"words": ...}`) go to the world's text store as public words;
   the node's field holds their reference.
2. The world commits on one tick and seals its sync copy.
3. Each Soul's client learns of it by its stream or by its own compare and fetches the changed records; the words
   arrive beside them (key 27 of the records answer, which carries the public words of any field of a public record).
4. The page reads the same nodes from the public stream and their words from the stream's text files. Its stream worker
   (`apps/web/src/v2-engine/source/worker.ts`) reads fields 4, 101, 106, 107 and 108, and Explore lists the stream's
   `eden:place` and `eden:part` nodes (`apps/web/src/places/named-locations.ts`).

So a new name is in every connected Soul's `find` within seconds, and on an open page too, with no restart and no
release of the client or the world. A Soul that was away gets it at its next sync.
