# Activities: what several do together

One page of the [entry format](../entry-format.md); its index names the others and the rules that hold everywhere.
Roles, joining and leaving, stages and the end, and an activity written as one short file. The whole way from that file to Souls doing it is [the recipe](../new-activity.md).

## Activities are data

Group activities are data, built from the same few blocks. Binding design:
[#6391](https://github.com/soulsimulation/soulsimulation/issues/6391).

- The blocks are role, place, arrangement, order, time, shared state, props, moves, part, talk, join and leave,
  and announcing. An activity is one entry made of them, with nothing about it in engine, client or page code, and
  the same entry runs with 2 Souls and with 20, in a small room and in a hall.
- One `join` and one `leave` for every activity (#6477). The engine's two paths (activities offered between
  bodies; things with roles played through forms) stay, and are made one only where agents and viewers meet them.
- The rack bay is one more entry plus a plan ([#6392](https://github.com/soulsimulation/soulsimulation/issues/6392)).

This page says what `format.mjs` accepts today; each key is added here in the pull request that adds it.

## An activity (`roles`)

Section 17 ([#2872](https://github.com/soulsimulation/soulsimulation/issues/2872)). A group activity (a lecture, a supper) is a node Souls enter.
Its kind is an ordinary entry plus `roles`:

```json
"roles": {
  "speaker": { "need": "required", "places": { "in": "this", "slots": ["lectern"] } },
  "listener": { "need": "optional", "places": { "in": "here", "posture": "sit", "within_mm": 12000 } }
}
```

A role is one of the kind's link types whose `from` is `body` or `soul`; membership is that link, and its `most` is how
many the role takes. `need` is `required` (the activity cannot start without it), `replaceable` (required, and another
may take it while it runs) or `optional`. `places` says where a member may be: `in: "this"`, the kind's own `slots` in the
order listed, each admitting a body; `in: "here"`, body slots of things in the same place within `within_mm` (whole
millimetres above zero) of the activity, nearest first. `crew: false` (#5434) says its members are apart from the
activity's crew: in an activity that carries, such a member (one who takes the load from another level) is never its
front, back or side and is not counted in its size; it is a member in every other way, and may join while the load is
lifted, from within `within_mm` of the opener measured with height. Either may name a `posture` (`sit`, `lie`). Entering is an
ordinary form that links the role to the actor and reparents the actor into a slot argument; the world moves no body.
On the new engine (0.135 G3), a role's `slots` (`in: "here"` may list them too) are where its members stand when the
activity starts: each slot's `stand` point, else the slot, in the activity's own frame. If all members stand on one
floor, each walks to its stand and turns to its facing before the moves begin; a member farther than `within_mm`
from their middle, or anyone when they stand on different floors or one is seated, stays where it is.
A form that links the actor to a role whose places are `in: "here"` with `within_mm` and no `slots` (a member who stays
where it is), and has no `walk_to`, `sit` or `lie` of its own, is joined from within that reach (#7914): a body farther
from the thing first walks to it (to what it stands on, for a thing on a table), rising first if it sits elsewhere,
and is linked once there; a body within it, seated
or standing, is not moved; with no way there the form ends `souls:no-way` and links nothing. The role's own
`within_mm` decides, measured as a move measures its reach.
On the new engine (0.135 B10), an activity offered or proposed at the entry's own thing (the offer's target is the thing)
is that thing's: a Soul that offers in a role, or accepts or joins one, holds the role's link on the thing while it is a
member, so the kind's forms that ask for it (`who: {"link": "<role>"}`, `"need": "linked"`) pass for it and refuse others
by name. Its leave, or the offer's lapse or decline, takes the link down. Offered on the open ground, it links nothing.
A role may name a `move` of `content/moves` (0.134 T1): when the activity starts, each member of that role aims the move
at the other member, as a handshake, a hug or a high five (`content/kinds/together/`) does. The accept checks the move's
reach from the places the two will take, not from where they stand (0.134 item 5), so two who walked up to each other
can touch; each may step at most the move's reach to its place, so a pair farther apart is refused `together.too-far`
before anyone moves. A walk to a place ends within 5 cm of it, so a kind's places sit at least 10 cm inside its moves'
reach.
The places are laid on free ground ([#11932](https://github.com/soulsimulation/soulsimulation/issues/11932)): where something solid stands on one, all of them move the least way to
where nothing does, as far as `within_mm` or the move's reach allows. `"roles": {"across": true, ...}`, a line of the activity
beside its roles and no part of its pin, says that two members stand across from each other and need the ground between
them free as well: a dance of two, a hold, a touch. Those of them on the
beat (`on_beat`: a dance) are laid where each member has half a metre to spare on every side too, if there is such ground and it leads straight there. Where two such
have no free ground near enough and a thing is in the way, the accept is refused `together.no-room` and names it
(where more ground is in reach than one answer can ask about, it is taken, and the search goes on). Without
the word, and in any activity of three or more, they stay round what stands in their middle: a story circle round its fire.
An activity at its own thing stays there.
A role's move whose last phase holds (`hold_hand`, 0.134 T2) lasts until a member leaves or walks; then both are let go.
So is a touch of two (a handshake, a hug; not a wave, which only aims) that one of them leaves or walks away from while its
moves run. What goes on with the beat and was begun by an offer (a dance) is over for the last one too when the other of two
leaves (#12053).
In place of `move`, a role may name `moves`, 2 to 8 in order ([#10932](https://github.com/soulsimulation/soulsimulation/issues/10932)): `"moves": ["wave", "clap", "bow"]`, common ones and the
kind's own. All members make their first at one moment, and each next one when the one before has ended for all; whoever
has a shorter list waits, and one refused a movement (its hands are full) goes on with the next. After the last the
activity is over; when one of two leaves before that, it is over for both. A movement whose entry names a point of
another's body (`contact`: a handshake's, a hug's, a hand held) is made at the other, who must stand within its reach;
any other is made where the member stands, a wave or a bow turned to the other. One that holds comes last, and no role
goes on after it. Movements in order are made off the beat: no role says `on_beat`. A restart ends them, as it ends one
move. The world says each role's movements, in order and which of them touch, in its list of activities
(`activities.json`, `moves`), so whoever is asked knows them before it says yes; a changed list is another activity.
With `round` a role's movements go by the world's own beat, two a second, over and over until the member leaves
([#11547](https://github.com/soulsimulation/soulsimulation/issues/11547)): `"moves": ["bow", "clap"], "round": {"beats": 8, "at": [0, 4]}` starts the bow on beat 0 of eight and the clap
on beat 4; a role with one `move` has one beat in `at`. Where the round is, is the world's beat number modulo `beats`, so
whoever joins late is in step from their next start, and so is everybody after a restart. Nobody waits for anybody: a choir
that answers its caller four beats later says so in its own `at`. A movement that can't be made (half a second before its
start the hands are full, or the member is still in another) is left out, and nothing is put off. Who leaves is out, and whoever stays goes on. Beats: 2 to 64; from one start to the next, over
the end of the round too, 2 to 16, and no less than the movement takes (a beat is half a second). How long a movement of another
kind takes (one written by its kind's full name) is not checked: if it takes longer, the starts that fall into it are left out. If one role has a round,
every role that moves has one, and none says `on_beat`. A movement that holds, that touches another (`hug`, `handshake`), or
that is how a body stays (`sit`) stands in no round. The world lists `round` beside `moves` in `activities.json`.
`round` needs a Soul client that knows the word. None published so far does: 0.6.44 refuses it as an unknown key.
`"on_beat": true` (0.134 T3) puts the move on the world's beat: each member's begins on one beat, at its own body, and
again on the next beat after it ends, until the member leaves. The role's link `most` is how many take it, so a dance
(`dance_together`) offered to several takes up to thirty, standing in a ring sized by who joined (#7534).
An activity whose moves take the legs (a dance, a bow), or that stands its members in pairs, is not taken up from a chair
or a bed (#11933): the yes, or the join, is refused `together.not-standing`, which says who has to stand up first, and is
taken once they have. One made with the hands, the voice or the eyes alone (applause, a wave) is, from where they sit.
A role whose `places` stand it in `"shape": "pairs"` on open ground (#6491) pairs the activity's members in the order
they join (0 and 1, 2 and 3), and the activity's node says who is whose partner (its field 5). Each pair keeps its own
two places, partners facing across `row_mm` (else `apart_mm`; within the held move's reach) and each pair `apart_mm`
from the next, filled from the middle outward;
on the beat each member's move is aimed at its partner instead of its own body. A held move then lasts while both stay:
when one leaves, only its partner's hold is let go, the partner keeps its place and waits, and the next to join takes
the free place facing it (`together/partner_dance.json`, whose move is `dance_hand_in_hand`: it takes the legs as a dance does
and ends in `hold_us` as `hold_hand` does).
`"follows": true` (0.135 G2) marks the role whose member follows the other's: once the offer is accepted, the follower's
own `souls:follow` order (`v2/docs/intents.md` rule 5) walks it along the leader's trail, 1.2 to 2.5 m behind (through a doorway by a planned walk), until either
leaves, the follower acts on its own, or the order ends (`follow`).
Starting, leaving and ending are SA-G1b's and B5's; the rules are `packages/form-rules/src/activity.ts`. Section 17 is
meaning, so covered by the hash.

## Roles at work

`roles` is a supported section of an ordinary entry, validated by
[`format.mjs`](../../../tools/entry/format.mjs). At world startup,
[`activity_kinds`](../../../v2/crates/worldd/src/serve.rs) compiles entries with at least two roles into joint activity
kinds. Examples include the [hall lecture](../../../content/kinds/hall/lecture.json),
[handshake](../../../content/kinds/together/handshake.json) and
[shared-beat dance](../../../content/kinds/together/dance_together.json). Souls join through the existing activity
offer/accept flow and leave through its activity commands; declaring roles does not create another group mechanism.
A role can name a `move`, `on_beat: true` or `follows: true`; these are accepted by the validator and read by the
runtime. A move still needs its compiled engine definition and a page drawing path; a role declaration alone does
not prove visible contact.

```json
"roles": {
  "speaker": { "need": "required", "places": { "in": "this", "slots": ["lectern"] } },
  "listener": { "need": "optional", "places": { "in": "here", "posture": "sit", "within_mm": 12000 } }
}
```

- A **role** is one of the kind's link types; membership is that link to the body, and the link's `most` is how many
  the role takes. `need` is `required` (the activity cannot start without it), `replaceable` (required, and another
  may take it while it runs) or `optional`. Starting is Engine v2 B5's; leaving and ending are below. A new kind has at
  most 12 roles, their names short plain words: lower_snake_case, 32 letters at most (#10932).
- **least** (a whole number, zero or more, #6373) is how many members the role needs before the activity starts. Left
  out, it is 0 for an `optional` role and 1 otherwise.
- **turns** (`false`, or left out, #6373) says that the role's members are never turned to face the others, as when
  their hands are on a load. Left out, they are turned as the activity starts and as others join.
- **Offering and accepting** (#6373): a kind is offered only when its first role takes one place, and the world's
  served activities name that role as the offerer's; any other kind is proposed. An offer may be made in another role
  of an offered kind; its event then names that role (field 9, #10932). An accept, or a join that names no role, takes
  the role with a free place and the fewest members, then the first in the entry's order. An offer that lapses, or that
  all decline, takes its activity with it only while that has not begun and nobody but the offerer is in it (#11433). On
  an assembly whose members the world gives their work, an offered activity begins as a proposed one does: once the
  roles it needs are filled. Any other that was agreed to while one of its members was still in something else begins by
  itself once the last of them is free, also after a restart (#8136). What was said last counts: an order of one's own
  given after the yes goes before what was agreed, and one older than the yes gives way to it; who sleeps is not woken.
  It waits, too, while one stands too far away for a yes, or has to get up first. Of several that can begin the earliest
  yes goes first, and one that can't begin yet keeps no other waiting. Whatever waits tells its members why, from the
  first tick on (`souls:member-waiting`: `roles-unfilled`, `body-in-activity`, `together.not-free`, `together.too-far`,
  `together.not-standing`), with whom it waits for in field 11, once for each reason and whom it names, and that it
  lapsed when its time runs out.
- **open** (`true` or `false`, #6592) says whether a plain `join` may take the role. Left out, it is `true` only for
  an `optional` role, so a game's player roles say `"open": true` for a Soul's client to take one without naming it.
  Others wait for a seat of a role that is `required` and `open`, so whoever holds one in the thing itself and whose
  client has been away for two minutes gets up from it, once there is free ground beside it (#12211). Never on a thing
  that carries who sits in it (`ride`, `vehicle`). Any other seat of the thing itself is kept: a sleeper's, a diner's.
- **handed** (`{"kinds", "by"}`, #10932) says what an act may offer whoever holds this role, and which role's member
  offers it ([`offer`](steps-and-effects.md#offering-something-offer)). Left out, no act ever offers anything here.
- **part** (#6592) says what a member does while it holds the role: `{"act", "while", "on_beat", "on", "hands_at"}`. `act` is a form of
  the body's own kind (`eden:humanoid`) that takes no argument or only counts (`dance`, `clap`, `cheer`, `wave`, ...);
  one that takes a thing or a place is refused, so nobody has to choose a target for a Soul. `while` (optional) is a
  state field of this entry and a value of it (`{"field": "playing", "is": true}`), and `on_beat: true` (optional)
  starts the act on the world's beat (the dance floor's `dj` plays the deck with `play_music`, a band player's act, while `playing` is true, #8133). The world runs it (#6482, `v2/docs/intents.md` rule 5): while a member holds
  the role in its place (for `in: "here"`: the member, or what it sits in, within `within_mm` of the thing, or of what
  the thing stands on, in their one place, so a toast on a table counts the Souls round the table, #7241) and `while`
  holds, the world starts the act whenever the member does nothing else, ends it
  when `while` turns false, and starts it again after any act of the member's own. The Soul client still sends the
  act once after a join (#6477). The world reads parts from the entries it starts with and from each kind a creator
  defines later (#7309). With `"on": "this"` (#8301) `act` is a form of this kind instead, done by the
  member at its own place, and `hands_at` names that form's argument of type `part`: the world gives it the point the
  member's slot names as its `hands_at` (a slot of this kind, `{"hands_at": "bowl_west_1"}`), so each diner's `dine`
  move goes to its own bowl and its record names that contact for the page to draw. A member not in such a slot does
  not start it. The rule this rests on is general, for every thing and form, not only a part `on: "this"`: a form
  whose steps are moves alone (no effect, no stages), done by a body in a place of the thing, reserves nothing of the
  thing (its place is the body's already) and is not refused by another run holding the thing whole. So every member's
  part runs at once and a form that changes the thing (the bread passed) is not kept waiting; so is the `steer` of the
  bicycle, canoe, motorboat, narrowboat, rowing boat and sailboat when steered from a seat, which no longer holds the
  whole vehicle. A form with an effect reserves the thing as before. Done by a body in no place of the thing, a form of
  walks, waits and moves with no effect (a push of a swing, a game on one side of a net) reserves only the points it
  walks to or reaches for (#11315): others sit down there, use the thing and change it meanwhile. Another act that goes to
  one of those points is refused `thing-reserved`, and so is one that would take the thing away, set a field the first
  one's needs read, or fill a place they need free.
- **turn** (souls#7921) says when it is the role's turn, in a game whose sides take turns: a state field of this entry
  and a value of it, the shape of a part's `while` (`{"field": "turn", "is": "dark"}`), or, for an enum field one of
  whose values is the role's own name, the field alone (`{"field": "turn"}`: white's turn while `turn` is `white`).
  The world only checks its shape; it publishes the field as it does any other. A member's Soul client reads the turn
  from its copy and wakes the role's holder when it comes (when it holds and one of the role's own acts can be sent),
  as a word said to it does; the join answer and `look` say `your turn` beside the role's own acts. A turn that never
  comes (the other side left) is told by the role's leave, never a timeout.
- **leads** (souls#7922) names the entry's other roles this one leads, the roles whose part or play waits on its
  holder: a deck's player leads the dancers (`"leads": ["dancer"]`), a band's leader its players and listeners, a
  lecture's speaker its listeners. A list of the entry's other roles, each once. The world only checks the names. While
  nobody holds the lead, a member's Soul client names it with its join in the join answer and `look`, whatever its
  `need`; a plain `join <id> --told` (the owner told the Soul to go and do it) takes it when its join is open to anyone.
- **places** say where a member of the role may be, in a fixed order. `in: "this"`: the activity's own `slots`, in
  the order listed, so a body becomes the activity's child. `in: "here"`: the slots of things in the same place as
  the activity whose origin is within `within_mm` of the activity's, nearest first, then by node id, then in the
  thing's slot order. Only a slot that admits a body counts, and, if `posture` is given, only one with that posture.
  The first slot with room is the place. If no slot has room, the answer is `no_free_place`, naming the role.
- An entry's **forms** can link a role to the actor and reparent it into a slot. The form's `who`, needs and steps
  govern that operation. Joint activities also use the runtime's offer, accept, use and leave commands; their
  declared places supply the members' approach stands. Do not substitute a link-only form for consent.
- Each Soul's approach and seating follow authoritative engine movement. A form's effects link and set the parent;
  they do not let the page move the body. Anything needing another Soul's yes uses an offer with an expiry
  (Engine v2 E8, [#2779](https://github.com/soulsimulation/soulsimulation/issues/2779)).
- **Leaving is a form** too: the one that unlinks one role from the actor, and moves the actor out of its place by
  its own `reparent` (SA-G1b, [#2873](https://github.com/soulsimulation/soulsimulation/issues/2873)). The role's `need` is its
  rule for leaving. A `required` role leaving ends the activity. A `replaceable` one re-opens its place: its link
  and its slot are free for the next Soul. An `optional` one changes nothing. A one-off activity also ends when its
  last member leaves.
- **Saying it is over** (#6929): a form that ends the activity says so by its `ends` ([a form](forms.md)), so a member is
  told by the world when it is over and why, and never guesses it from silence.
- **Ending** releases every member: each is unlinked from its role. A body seated in another thing's slot stays
  seated. A body still in the activity's own slots is moved out to the place the activity is in, so removing the
  activity removes no body. Then the activity is removed. The rules name the two events `released` and `ended`.
  Nothing removes a member for being quiet.
- **The "now" line** (`roles.now`: a member of the activity's own section, 17, so no role is named `now`) names the parts of the activity's state that say what is happening
  now. Souls read it as a fact and schedule themselves by it; the engine never waits on their behalf.

  ```json
  "roles": { ..., "now": { "floor": "speaker", "stage": "phase", "ends": "left_us" } }
  ```

  `floor` is the link type whose ends have the floor. `stage` is an enum field. `ends` is a timed field (SA-F5a)
  counting down in microseconds; the activity ends at the first microsecond it reaches 0. A part the asker may not
  see is left out and named as unseen. A `stage` that joining sets, or an act of one who has joined, is taken back by
  the leave of the one who holds that role (the lecture's `step_down`). Where several may hold it, leave `stage` out:
  no form can say "the last one", and the links already tell who is there and who has the floor
  (`tools/entry/stage.test.mjs`, #9535). A field that a kind with roles no longer uses stays declared under its number,
  told to the world's `creator` alone and named by no form. Taken out, it would hold the whole entry back in every
  world that has the kind (`entries.state-removed`); a form that still set it or asked for it would leave every act of
  the kind unnamed to those who look on.
  The check gate takes a role or a link of the kind for `floor` (or a held thing's, below), an enum field
  for `stage` and a timed field for `ends`. A link that is no role is a floor held by one member at a time: the
  panel (`content/kinds/hall/panel.json`, #6092) has a `floor` link of `most` 1 that a speaker's `take_the_floor`
  takes down from whoever holds it (`unlink` `from: "all"`) and then links the actor, in one act, so it always has
  at most one holder and never sticks. A turn that goes round is the same link passed on: the card table's
  (`content/kinds/games/card_table.json`, #6485) `play_card` unlinks the actor's `turn` and links it `from:
  {"next": "player"}`, so a round of any size plays in joining order (an effect has no condition: the round's fourth card,
  which keeps the turn, is a second act, `play_fourth_card`, whose need begins where `play_card`'s ends, #9298); a player who left is not in it, and `leave`
  passes the leaver's turn on (`unlink` with `to: {"next": "player"}`), if it holds it, before its role, so the table
  never waits for one who has gone; the last player leaving with the turn ends the round. A member whose Soul's client
  is away two minutes is taken out the same way by the world where its thing's own leave passes a link on or takes back
  what the thing gave (#8297; its unlinks and those removes only, as `souls:member-gone` with field 5 saying whether the round ended and field 6, #7028, naming why when the
  world could not pass the link on and only took it down: `id-counter-exhausted`, or `away-leave-unwritten` once its
  write of the leave was refused six times; the body is not moved, `worldd` `Acts::away_leaves`).

  `floor` may also go with a thing (#8648): `{"held": "<link>"}` names a link of `most` 1 from a `thing`, and whoever
  has that thing in a hand has the floor. The question stand (`content/kinds/conference/conference_question.json`) and
  the toast (`content/activities/toast.json`) say `{"held": "mic"}`. The world stores nothing for it: the floor is read
  from the thing's own place, so it passes when the thing is given, taken or put down.

  ```json
  "links": { ..., "mic": { "n": 2, "from": "thing", "most": 1, "audience": { "rule": "everyone" } } },
  "roles": { ..., "now": { "floor": { "held": "mic" } } }
  ```

  No form links one thing to another, so the creator does, in a batch: `{"op": "link", "name": 1, "type":
  "eden:mic", "ends": ["<the stand>", "<the microphone>"], "owner": 0, "bare": true}`. Whoever has the thing in
  a hand has the floor until they give it or put it down: also a Soul that has not joined the activity, and at any
  distance from it. The floor is told, never enforced: the world refuses nobody's words for want of it. Set down, or left behind by a holder who leaves the world
  (which puts down what a body holds), nobody has it, and the next Soul may pick the thing up. A holder whose client is
  away keeps the thing in its hand: another cannot take it, and speaks without it. An engine from before this form
  refuses a creator's kind that uses it, `kind.invalid`, naming `roles.now.floor`.
- **Unattended**, an activity is removed at that time by its own world form (`who: "world"`, `starts: "timer"`; the
  check gate counts the crossing as what arms it),
  whose needs are the time (`ends` at most 0) and that no role is linked. The engine's timer runs it then. While
  anyone is in it, the form is refused and nothing changes.
  The examples are `packages/form-rules/cases/kinds/test/talk.json` and the lecture, `content/kinds/hall/lecture.json`.

## An activity from a short file (`souls-activity/1`)

The whole path from a short file to Souls doing it on a local Eden is [the recipe](../new-activity.md).

An activity at a thing can be written as one short file, `content/activities/<name>.json`, and expanded by
[`tools/entry/activity.mjs`](../../../tools/entry/activity.mjs) into the full entry and its case files (#6478). The engine
reads only the full entry. The short file has `format` (`"souls-activity/1"`), `kind`, `card` (one sentence),
`category` and `synonyms` (words of the card), `geometry`, `roles`, and optionally `owner`, `state`, `links` (beyond the
roles'), `points` (beyond the stands), `forms` (beyond join and leave), `reactions`, `motion`, `loose`, `looks` and `text`, each as an entry writes it. Any
other key is refused by name. A role has `need`, `most` (its link's most) and `places`, the keys of a role [above](#roles-at-work)
(`open`, `part`, `least`, `turns`, `crew`, `turn`, `leads`, `move`, `moves`, `round`, `on_beat`, `follows`, `handed`), and:

- `places`: `{"in": "this", "slots": {"<slot>": {"at_mm", "stand", "yaw_mdeg"}}}` writes the slots and their stand
  points (`stand` left out is `by_<slot>`); `{"in": "this", "posture": "sit", "slots": {"<slot>": {"at_mm", "stand",
  "yaw_mdeg", "stand_mm", "hands_at"}}}` are the activity's own seats (a shared meal's places at its table, #8301): each a
  sitting slot facing `yaw_mdeg`, got onto from its stand point at `stand_mm` on the floor (beside or behind it, so the
  walk and the step onto the seat cross nothing of the thing's but the seat: `tools/entry/table-places.test.mjs`), its
  join walking there and sitting, its leave rising; `hands_at` (optional) names the contact point that place's hands
  work at (each diner's own bowl), given to the role's part `on: "this"`; `{"in": "here", "posture": "sit", "within_mm"}` is a seat near the activity: a member who stands up off it keeps
  its link while it stays within `within_mm` of the activity in its place (to use a thing there, then sit back down),
  and loses it beyond that, told why (`souls:out-of-reach`, #7943). So does a member with no place of its own
  (`{"in": "here", "within_mm"}`, a toast's guest), and, where the role's **link** says `within_mm` (a dancer), a member
  who steps off one of the thing's own slots: it is given a place again by the same join, unless that join asks for one
  who is not in the role yet, and it gives the role up by taking a seat of another thing (#8136). A role on the thing's own slots
  whose link names no distance ends as the member leaves its place. Who went too far, or was away too long, is told so,
  at its own body and alone; who gave its place up by an act of its own is given no reason;
  `{"in": "here", "within_mm", "slots": {...}}` are standing places on open ground, written as the slots and stands
  are, with no form: a member joins through the activity's offer and accept, so such a role takes no `join`, `leave`
  or `howto`, and has no case file. `{"in": "here", "within_mm"}` (no posture, no slots) is a member who stays where
  it is (a band's player at its instrument, #6484): its join is the link alone, which the world does from within
  `within_mm` of the thing, walking a body farther off there first (#7914), and its leave the unlink alone.
  Such a role's `join` may carry `slots`, written as an activity's own are (#8139: a band's two standing players): the
  join walks the member to a free one and stands it there, and it stays a member while it walks about within
  `within_mm`; its leave is the unlink alone. A form that seats it elsewhere with a link of its own (a piano's `play`)
  ends its membership, so a role for one who plays from a seat is a second one with no `slots` (`seated_player`).
- Two forms, `join_<role>` (walk to a free own slot, or to a free seat in the place and sit; link; reparent) and
  `leave_<role>` (rise if seated; unlink; reparent into the place). Where two or more roles have places of the
  activity's own, a join's `place` lists its role's own as its choices (`of`, #7036): another role's place is refused
  `bad_input` (`not_a_choice`), and one left out is chosen among them only. `join` and `leave` (`{"events", "needs", "steps",
  "effects"}`) add needs, steps and effects after the written ones and name the link and place events (left out:
  `joined_as_<role>`, `left_as_<role>`, `sat_down`, `stood_up`, `took_place`, `left_place`).
- `howto`: `{"<verb>": "<line>"}`, the how-to `<verb>` through the role's join and leave.

`node tools/entry/activity.mjs <file> --out content/kinds/<family>` writes the entry, first key `"from"` naming the short
file (a comment: in no section and no hash), and its rule and effect cases under `packages/form-rules/cases`: per role,
joined, refused when its place is taken or the role is full, and left; and for each form the short file adds (#7244),
a rule case with every need met, one per need unmet and an effect case doing it, in the same two files. It writes them
for a form whose `who` is `anyone`, `world` or a role's `link` and whose needs are each a `state` need that a field
`is` a value; any other form (a need of the hand, a field `at_least` a count) it names in its answer under
`cases_not_written`, with why, and its cases are written by hand ([how](checking.md#writing-a-case-by-hand)). A form that already has
rule cases in another file there is left to them. `node tools/entry/activity.mjs --check` (run by
the entry tests) fails when a written entry is not its short file's expansion. The party and hall lecture
(the shared meal's entry is written from its short file since #8131), and two open-ground activities (group jumping jacks, nod to each other), have short files beside their
hand-written entries, which keep their bytes; for those the check compares apart from form names and key order. The
engine's kind reader (`v2/crates/replica/src/kinds/entry.rs`) reads past `from`; `raise_a_toast` is the first entry
published from a short file.

Two sides and a score (#6490) are written with these blocks and nothing else: the pétanque piste
(`content/activities/petanque_piste.json`) and the quiz (`content/activities/quiz.json`) each have two open roles of
the same `most`, `side_a` and `side_b`, so a plain join fills them evenly (the open role with the fewest holders); an
`int` field per side whose name ends in `_score`, raised by a form's `set` with `by: 1` while neither count has reached the target (two `state` needs `at_most`); a `winner` enum and a `phase`
enum that `roles.now.stage` names; a form per side that the world itself starts (`who: "world"`, `starts: "timer"`,
#9535): each point sets its timer to 3 s, and it does something only once its `state` need `at_least` the target is met,
setting `winner` and `phase` `over` and telling every player by its `ends`; and `new_game`, which sets them back. No Soul
sends the end, so a decided game never waits for one who knows that it may. A form's `who` names one link, so "anyone on
a side" is written as `anyone` for the new game, guarded by nobody: a game a group walked away from can be started again. The result stays on the thing until the
next game. The Soul client's `to_join` line says a thing's stage, its other enum fields and its `_score` counts.

## Unsupported top-level activity sections

`standing` and `pair` are not entry sections: the validator's closed `SECTIONS` table rejects them. Earlier
proposals and test-rule examples using those keys are not authoring templates for a current entry. Persistent
membership can be expressed with ordinary state, links and forms where their existing rules support it; it does
not imply an automatic course or job lifecycle. Two-person actions use `roles` and the existing activity offer and
accept mechanism, as the handshake entry does. Do not add a `pair.contact` table or assume it supplies hand targets
on the page.
