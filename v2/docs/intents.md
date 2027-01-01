# Intents and the protocol

Engine v2 T10 (#2664), contract T10 in [TRUNK.md](TRUNK.md). It fixes the intent envelope, the two ways an intent is
answered, the closed list of orders, and how protocol and checker versions are named. Code:
`v2/crates/replica/src/intents.rs`. Fixtures: `v2/crates/replica/fixtures/intents/` (one per kind, and
`goldens.txt`, their bytes as hex). Checks: `crates/replica/tests/intents.rs` natively and the `intents-goldens` step
of `v2/tools/ci.sh` for the WASM build. Sockets and tokens (I1), checking (I2, I3), receipts and orders at runtime (I4,
B7) and plans and schedules (the client's: I9, R15) are not here.

## The envelope

1. **An intent is what an agent asks; the engine performs the motion.** The zone's writer mints an id for each intent
   it reads, from its own scope (T3 rule 1), and every effect the intent causes names that id as its cause (T6 rule
   6, cause 1). The intent is kept in the log with its id: field 3 of the tick's part lists each intent answered in
   the tick, `{1: actor, 2: sequence, 3: intent id, 4: answer frame, 5: intent}`, 5 as received and left out when the
   intent holds words (`worldd::answers::ANSWERED`). An order's own entry carries it too (`souls:order`, field 6); that
   is how an order is in the log and survives a restart. Words in it are references (T8), never words.
2. **An intent is `{1: actor, 2: verb, 3: target, 4: parameters, 5: sequence, 6: basis, 7: expiry, 8: resources, 9:
   fallbacks, 10: replaces, 11: body, 12: reflex}`.** 3, 4, 8, 9, 10, 11 and 12 are left out when empty, never written
   empty (`not-canonical`), and an intent re-encodes to exactly its own bytes. Any other field is refused
   (`intent-not-a-record`): there is no field for a start time or a condition, and a new field is a new protocol
   version. Field 12 (protocol 2, #3764) is `1` on an intent the Soul's client sent on its own standing consent (an
   R9 reflex), and left out on its agent's act; any other value is refused (`intent-not-a-record`). A reflex is not
   the agent acting: it neither keeps a body from going idle nor wakes it (`Intent::agent_act`, the wind-down rule,
   B16). The world keeps the marker with the intent in the log, so a replay reads the same.
3. **What each field holds.** The actor is a Soul or a creator's principal id (T6); a creator driving a body the
   world owns is the actor, with the creator's own sequence, and field 11 names that body; it is there exactly when
   the actor is a creator, an edit excepted (rule 15) (`creator-without-body`, `body-not-a-creators`). The sequence is per actor
   and never reused, so a reconnect never repeats an act. The basis is the version it was decided against (T3:
   lineage, zone, epoch, sequence). The expiry is in world time (T5), never the client's clock. The target is a node,
   or a selector from a closed list that the engine binds at commit and records as its choice: the first, any free
   slot of a kind in a node with its binding rule as a field (`replica::selector`, I5); the second, a described spot
   (`replica::select`, E2): a pick among things or free slots, or a point on one node's shape, in ten relations.
   A walk or a sit aimed at a described spot is resolved by a checker on its copy, the client's answer at that
   version, and bound once when the act commits; a spot with no answer is refused by its name (`spot.no-front`).
   A sit aimed at the first (`eden:sit` on any free `eden:chair` in a room, #3178) is bound when its form starts, on
   the clock, one sit at a time: the thing of that kind in the room whose free seat is nearest the body, skipping a
   seat another run is on its way to, then that seat's own sit runs as a sit naming it would. None free is refused
   `place.none-free`, its detail the next step: the nearest free seat of another kind there, or to wait; a room
   with no seat of that kind at all is refused `place.none-of-kind`. Aimed from the open ground, a seat in a place on
   it (a room or a place, the innermost holding the seat) is named by its id, which the client reads as its title as
   `look` names places (the log holds no words), and how far it is: the seat taken, in its act's end
   (`souls:act-ended` field 8; the client's receipt `sat_in`); none free, the nearest seat of the kind the Soul may
   use, in the refusal's detail.
   Resources are T9's claims (`{1: 1 all, 2 one or 3 named, 2: class or name}`). Parameters are the form's arguments;
   none may be a time or a condition, the one exception being a move's next beat (rule 9).
4. **An intent's kind is its verb.** A form's verb (`namespace:form`) is a checked act. The engine's own verbs are
   `souls:move` (a move inside a joint activity), `souls:cancel`, `souls:edit` (a creator's edit, rule 15) and the
   orders; any other `souls:` verb is refused (`order-unknown`). Follow and queue need a target (`order-without-target`); naming the act at a queue's head is
   optional, and B7 says what a bare queue does.

## Orders, and what the engine never holds

Taking part below records the approved contract; implementation evidence remains on the task issues.
[Joined-build V1](../../docs/architecture/group-builds.md) requires progress from actual world state and
consistent restoration of geometry, walk map, parts, connections, bodies, holds and pending commands. A named
safe pause needs a demonstrated recovery through supported actions after prerequisites are restored, without
duplicate effects, lost material or an unexplained permanent body lock. Automatic completion after arbitrary
interruption is not required; restarting repeatedly is not a recovery action. Clean-restart evidence does not
prove interrupted pending operations or crash replay.

5. **The orders are a closed list of five:** ranked fallbacks (any act's field 9), a held stance (`souls:hold`, its
   stance a parameter), follow (`souls:follow`, its target; a band behind it (parameters 1 and 2, the gap and the bound, µm: 1.2 m and 2.5 m
   when unnamed, a gap of at least the walking clearance, 0.315 m; a leader on another node is walked after by a
   planned walk, `worldd::follow_walks`, #7183), a place beside it, or a place at an offset from it on the
   plan, `[x, z]` µm, parameter 4, as a carry's crew keeps its places from its front, turning toward the offset at the
   leader's goal as it nears it, `[goal x, goal z, x, z]`, parameter 5; a place at most 20 m away) and standing in a queue (`souls:queue`, its target, and
   the act taken at its head as a parameter: "queue for this seat and sit"; or, #9143, a line for a role: the act is
   one the Soul sends itself, with the role's link and how many it takes as parameters 2 and 3, `sim::orders`), and
   taking part in an activity.
   A Soul that joins a started activity asks for that activity's moves until it leaves. Each move the world gives
   it names its join as the cause. Leave is always accepted. Joined construction may keep it pending until the
   next physically safe operation checkpoint through general activity/entry semantics, not whole-building
   completion or merely an animation end while support still needs the member. A stalled operation needs tested
   safe recovery or abort. The concrete boundary, files and cost must be specified before implementation; this
   rule adds no policy field or API. Reuse pending leave, lowering, movement ownership and receipts, preserving
   already stronger behavior. Ordinary carry and unrelated activities and commands retain their existing leave
   semantics: a load stays supported by real holders or is safely set down; a final holder with nobody to take
   over is released automatically after safe lowering, with a visible reason if lowering is blocked.
   The first four expire and can be cancelled; taking part lasts until leave. Each is recorded as the agent's;
   an order is in the log, so it survives a restart. The [V1 contract](../../docs/architecture/group-builds.md)
   requires valid recoverable physical state and exactly-once effects, rather than exact animation continuation.
   A role held on a thing whose entry gives the role a `part` (#6482, `worldd::parts`) is taken part in the same way:
   while the body holds the role's link, stands in the role's place and the part's `while` holds on the thing, the
   world starts the part's act (one of the body's own forms) whenever the body does nothing else (no form run, no
   open intent, no standing order), on the world's next beat when the part says `on_beat`. It is the lowest order:
   any act the Soul's agent sends ends it, by the rule that a Soul's new act ends its own running one, and it starts
   again once that act is done. When the `while` turns false or the link goes, the world ends each act it started
   for the part, as a stop ends a run. The act runs as the body's own Soul through the forms' one start, so its
   claims, refusals and records are a Soul's; its intent is minted from the role link and the tick (scope: the
   link's id hashed, `worldd::parts::scope_of`; counter: the tick), so every entry it writes names the link as its
   cause. Nothing is answered for it: a refused start is silent and asked again no sooner than 2 s later, as is an
   act that ended at once or was cut short within 2 s; a short act that finishes starts again at once. Nothing
   about parts is stored: they are derived each tick from the links, the entries and the fields, and again after a
   restart.
6. **Fallbacks are ranked and bounded:** at most 4, each another act `{2: verb, 3: target, 4: parameters, 8:
   resources}`, carried by an act only and tried by the engine, in order, when the one before is refused at commit
   (`fallbacks-too-many`, `fallback-not-an-act`, `fallbacks-not-on-an-act`). A client's own retries (SA-C8, #2989,
   after a refusal or an act that ends failed) are new intents with new sequences; one intent is never retried by
   both.
7. **Nothing waits for a time or a condition.** Standing in a queue is a body in line taking its turn. When to act is
   the agent's: its client schedules itself from the clocks, calendars and timetables the world publishes (R15).
   Standing consent ("I accept high fives") is a rule in the Soul's own client, never an order the engine holds; it
   works only while the owner's machine is on. The one exception is the world's own: a body silent for an hour is
   wound down (B16), as a record whose actor is the world, not as an intent.

## Answers

8. **A checked act gets a receipt or a refusal.** A receipt is `{1: actor, 2: sequence, 3: 1, 4: intent id, 5: [log
   sequence, ...], 6: {name: id}}`, naming the entries that carried it out (one act may be several, since each entry
   writes one node); 6 is an edit's (rule 15), left out when empty. An undo's or redo's that left something its edit
   had set as it is now adds `8: words` and `11: [name, ...]` (#9771: `souls:weather`, a creator's weather that has
   ended by itself since; #10401: `souls:changed-since`, what somebody has changed since or has put something else in
   the place of, and `souls:gone-on`, what went behind another on a line that has gone on without it: a move of it is
   not taken back, for it would stand in the way there, and one that was removed is back by itself, each with what to
   do; the rest of the edit is undone;
   #10422: `souls:no-undo`, what the world has no way back from, and `souls:at-rest`, what was in motion when it was
   taken away and is back at rest; #10415: `souls:put-beside`, what stands beside its place, for another thing stands
   there by now),
   and so does an edit's whose state values were brought to ones their fields take (rule 15: `souls:state-value`,
   #9928), and one's that put a thing in another's place whose timers the new one's kind has no form for
   (`souls:timer-ended`, #12143: which, and the time each had left; all others run on in the new one, due when they
   were), and a set-down's whose thing counts as somebody else's from then on (rule 16: `souls:counts-as`). An edit,
   an undo or a redo that put something down where nobody can board it says so too (`souls:no-ground`, #10384: a boat
   with no ground to stand on near enough), and an edit, and its check, that shuts something off that was open
   (`souls:shuts-off`, #11342: a thing or a place nobody gets to any more, a doorway or stair nobody passes, a floor no
   walk reaches), or that puts a window where the wall that holds it is shut (`souls:opens-nothing`, #11801: it stands
   there, and nobody sees out by it). So do an edit, and its check, that takes away something with things in it or on it (`souls:went-with`,
   #11587), with `14: {1: how many went, 2: [[thing, Soul], ...], 3: how many of them are a Soul's own}` as a fact: 2
   names those that are a Soul's own, by a mark on them or on what they are in, at most 32, left out when there are
   none; 3 is left out where 2 has them all. Counted is every thing under those that the edit names, at any depth, as
   the world is when the edit is made; not what it names itself, nor a floor, a room, a place or a game. What not
   everyone may see is in 1 alone. With those of #10401, #10422 and #10415,
   `12: [{1: thing, 2: fact, 3: field, 4: why, 5: other}, ...]` says each as a fact,
   at most 32 (the words count the rest): fact `place`, `field` (the one numbered 3), `there` or `join`; why
   `changed` (by the body 5, when everyone may see it), `holds` (5 was put in it or on it since), `in-use` (things are
   of the kind it defines), `gone`, `nowhere` (what it was in or joined to is gone), `with` (it only makes sense with
   5, which stays: 1 itself where that is another fact of it; where 5 is the ground, its tiles there were shaped
   since, or stay), `gone-on` (it went behind 5; of a `place` it stays where it is, of `there` it is back) or `behind`
   (it goes behind 5 on a line again); with `souls:no-undo`, `no-undo`, with `souls:at-rest`, `stopped` of a `place`,
   and with `souls:put-beside`, `beside` of a `place` (5 stands there by now); and `taken` (5 stands there by now, and
   there is no other spot for it: it stays where it is, in its shape, or away). 5 is left out where it is not for
   everyone. Each fact that stays is said
   once, and again by the undo after a redo for as long as it stays; one of a thing that is not for everyone is
   only counted in the words. A refusal is `{.., 3: 2, 4: reason, 5: version now, 6: [node, ...], 7: operation, 8:
   detail}`, naming what changed since its basis (6 left out when empty), for an
   edit, the operation that failed by its place in the batch (7 left out when none), and the refusal's own words
   (8: UTF-8 bytes, at most 240, left out when it has none; words over 240 are cut at a word and end in `…`, and a
   next step, last after `; next: `, is kept whole: the words before it are cut, and only a step over 240 alone is cut,
   with the words before it left out (#9085); `together.too-far`'s say how far apart and how far the
   move reaches, and a form whose move is out of reach says how far its thing is and the move's reach, `look: 31200 mm
   to <id>, reach 20000 mm`; an aimed move at a thing it does not see adds `, not in sight`, or past 60 m `, sight 60000
   mm`). An aimed move at a thing seen beyond its reach, within 60 m, is made from afar (#5063): its act's end
   (`souls:act-ended`, which the receipt names) carries its words in field 8, `look: from afar, 31200 mm to <id>, reach
   20000 mm`. The end of a done act also says which act it was and at what thing (#8122: field 12, `namespace:form` as
   bytes, and 13, the thing's id), to every reader of that entry. So it says it only at a
   thing all of whose acts are everyone's: every field and link the forms of its kind read, need or write has the
   audience `everyone`, and every kind they name is known. One kept act silences its kind, so a missing name does not
   tell which act it was. Nor is an act named whose thing, or a thing it was given, is a closed container or in one or
   is marked private, as it began or as it ended: at a kind whose acts are named, that silence tells that such a thing
   was given. A reader is then told that an act ended and not which. A client acts on the
   reason; the detail is for reading. The world decides by every link and every member there is,
   and says only what the asker's copy has (#9226): an id, in 8 or in 6, of a node a closed container keeps from the
   asking Soul is not told; 8 says `something you cannot see` for it (`role-taken`: `eden:one by something you cannot
   see`), and the refusal stands. In a refusal that says something is not there (`…-missing`, `…-gone`,
   `…-unknown`) an id the asker gave in its own request is said back as given, hidden or not, as one that never was is:
   the words never tell which. A holder is not said, whatever ids the asker sent along. A refusal whose next step is to stand
   somewhere says where as a fact too (#8833), `9: {1: node, 2: [x, y, z], 3: 1, 4: 1}`, left out when it has none: the
   node to stand on (the open ground, a floor of a building, a deck, the floor of a thing that moves; it says the
   storey and the building by being that node), the point in that node's own frame, µm (true while a moving thing
   moves; its height tells a node's pieces at one point on the plan apart), and 3 when the refused act is to be asked
   again from there, left out when standing there is the whole step. With 4 it is no walk target: the asker is in a
   seat that runs, its seat carries it there, and it waits for the stop and then asks again (3 is there too).
   Without 4 the command is the walk that exists: a walk whose target is 1 and whose point is 2, which asks what a
   walk to the node
   asks: a node a closed container keeps from the asker is `node-missing`, one no body stands on `no-surface`. The
   place is the walk's own for the asker's body, so it tells nothing a walk to the same thing would not, and it is
   left out, with its clause of the words, when a closed container keeps what the refusal is about from the asker, or
   keeps the asker from the places of the node to stand on. Its words are made from the same value: `stand at (x, z)
   mm` on the open ground, `stand at (x, y, z) mm on <node>` elsewhere; words cut at 240 bytes keep this clause, the next step, and the field is whole.
   It is in the answer alone, which goes to its asker; no event carries it. Today a set-down
   out of reach carries one (as its place is chosen, and again as it is written, where the body stood), a rider's set-down
   while its seat runs (the ride and the stand point of the stop it gets off at next, in the ride's own axes, with 4), and a crew's lift or take whose asker is the carrier out of reach of its
   grip (the other carrier's answer has the words alone), and a join of an activity on an assembly from too far off
   (`together.too-far`: ground beside the assembly, within the join's distance of its nearest place, with 3), and a join
   of a full one (`activity-full`) whose asker stands where the crews of an unfinished assembly work (#9242: ground
   beside it, clear of that), and an act
   that says to walk to its thing because what it seeks is told only within reach (#9480: ground in reach of that
   thing, with 3; its words stay `walk to it, then ask again` and name no point). That one is left out where no way on
   foot leads near the thing, where somebody stands at the place, and for a thing under way or in a hand.
   Bytes refused before an actor and a sequence are read get `{3: 5, 4: reason}`. How an act
   ends later (done, failed, timed out) is I4's. A form's act is due by its run's start plus its steps' own time (its
   walk, moves and pauses, C20), a walk's by its planned route's time from when it is planned (C29), and a sit's, a
   lie's or a rise's by a form's move step's time from when its move starts. Each is answered in progress in the tick
   its run starts, its route is planned or its move starts, `{.., 3: 3, 4: intent id, 5: µs left}` (W11, #4087: not at
   the deadline it got on arrival), and its receipt or refusal follows by its own deadline. A walk's also carries
   `6: µs expected`, its route at its gait with none of the deadline's margin (#6621): the time to tell an agent. A
   bare sit or lie from beyond its reach walks to its place first (#7253), so it is answered in progress twice: when
   that walk's route is planned (with its walk's deadline and expected time), then when its move starts.
   A leave the world keeps until it can let the Soul go (#9559, `moving-group.md`) is answered in progress as it is kept
   and every 10 s from then on. It has no deadline but its own expiry, so 5 is that, at most 60 s: a gateway whose world
   is away for less than that does not give the leave up.
   A crew's set-down is answered so once, to its asker alone, as its landing goes to be judged or its load starts down
   (#9568): its deadline stays the one it got on arrival, and its receipt or refusal follows as before.
   A refusal whose next step is one act of the asker's own, a wait, or a thing to look for first (#10067) says it as a
   fact too (#9480), `10: {1: act, 2: node, 3: [[argument, value], ...]}`, `10: {4: seconds}` or `10: {5: [kind, ...],
   6: set}` (an edit's refusal has a fourth form, below): the act by its plain name, the thing it is done on, and its arguments (a choice or a place of the thing's
   own as a name, a number, or a thing by its id; 3 left out when it gives none). A wait is the seconds until the
   world itself has made the asked act possible, which is then asked again. It is made of the one value the words
   after `; next: ` are, never read out of them, so a name in the words cannot make one. It is one step, with no list
   of steps and no ranking, and names only what the asked act was decided with (its thing, the things it was given or
   the world chose for an argument it left out) or the asker's own body. Where both an act and a wait would do, it is
   the act; the words say both. An act is told only when the rules that refused, asked of that act on the same world
   by one who sees only what is everyone's, say yes: a field or a link the kind keeps from others never shows in
   whether there is a step. It is left out when it names a thing or a body a closed container keeps from the asker,
   whoever chose it. A thing to look for is told by the kinds that would do, any one of them, by their plain names in
   the entry's order, at most 16 (more: no step, never a part of the list), and by the set the act then takes it from,
   in the entry's own words: `held` (the asker's hand), `here` (its hand, or within the 20 m a thing is chosen from by
   itself) or `this` (in the thing asked of). It never says which thing, nor that there is one: it is made of the
   kind's entry and of which words are said, so it tells nothing they do not. It is left out where the words say
   another step (none is out anywhere, the nearest is on another floor, a hand to empty first) and where a place on a
   thing is sought. A client may name the nearest one its own copy shows; one that does not know this form finds
   neither an act nor a wait in it, and reads the words. **Left out means "read the words", never "there is no
   step"**: a thing to find that no kind is named for, a hand to empty, an argument to choose, a wait of no known
   length and another Soul's act are in the words alone. The world checks the step as any act when it is sent.
   An edit refused `edit.overlaps-thing` gives the free spot its words name as a fact too (#11587), `10: {7: operation, 8:
   parent, 9: [x, y, z]}`: the operation of the edit, from 0, that places or moves what would stand through another
   thing, and where in `parent` (left out on the open ground) its origin would stand clear, in micrometres. It is the
   nearest spot found, not one the asker meant: a client that takes it says so. The edit is judged anew when it is sent
   with it. Left out when no spot was found, when the thing is in a slot or was put there by no operation of its own
   (what holds it moved, or the other thing did), when the edit makes its parent itself, and for a door in a
   wall of its building: it belongs in an opening, and the spot is in front of the wall.
   To the world's own creator the same field says that the thing may be meant to stand so (#11654): `11: operation`, alone
   or beside 7 to 9, is the operation to name in the edit's parameter 12 for it (rule 15). Left out for a door
   and a build's parts, and where that would not make it stand. And `10: [w, x, y, z]` beside 7 to 9 is how the thing is
   turned in `parent`, given where that is another node than the operation has: then 8 to 10 are where the thing would be
   already, as a thing of the building on whose floor it would stand or past whose outer wall it goes, and not a free
   spot.
   A receipt's own field 10 has the same form, 7 to 9: where the one thing that the edit put would stand clear of a doorway
   or a stair that it shut off (`souls:shuts-off`), the nearest spot found. To take it, move the thing there.
   A refusal of a kind's need gives its words in their parts too, `13: {1: what, 2: own, 3: then, 4:
   step}`, each UTF-8 bytes, at most 240, left out when empty: what is wrong and what changes by itself (1, 3) and what to
   do next (4) are the world's words, 2 is the kind's own (its `says`). The world's words can hold
   names the kind gave its fields, values, places and forms. A reader takes the step from 4; 8 says the four in
   one, for a reader that knows no parts.
   Today the refusals of a kind's needs (`worldd::needs`) carry one, and those of a thing the act chooses by itself
   and finds none of (`thing.none-selected`).
9. **A move inside a joint activity is accepted, then resolved:** `{.., 3: 3, 4: intent id}`, then `{.., 3: 4, 4:
   outcome}`; a miss is an outcome, not a refusal. Its parameter may name one of the activity's next beats, at most
   about two seconds ahead (B8): a parameter of a move already accepted, not an order waiting on the world.
10. **A cancel ends and a replace supersedes the actor's own earlier intent,** named by its sequence in field 10. A
    cancel without it is refused (`cancel-without-replaces`), and so is one that carries anything else
    (`cancel-not-bare`). A Soul's new act needs neither: sent while its own form run is open, it leaves that run as a
    cancel does (the old act ends `left`) and starts at once, or right after a seat taken or left or a ground
    posture in progress ends (never half seated). A walk replaces it at any point: in the run's walk the walk's
    claim on the legs ends the run (`claim-taken`); in a hand move the run is left (`left`) at that move's next phase
    end, its contact or its end, never mid-contact, and the walk goes on (an effect landed at the contact stays; 0.134
    I4); work of the hands a form repeats for a while (`for_s`) is left at once, in any phase. Only a walk sent after the run does: a hand move sent while its Soul walks (a point, a look, a wave) is made
    as the walk goes on, and both end by their own receipts (#4171). A walk whose legs a newer claim takes ends `claim-taken`:
    a newer move of its Soul's (a jump, a bow), or any other driver the controller lets cancel it. `form-running` is left only for a run of another actor (#4187).
    An answer's frame `{1: version, 2: answer}` may carry one optional field, 3: where the act's time went, in µs
    between stamps of one machine's steady clock (O4, #2694; `replica::intents::ANSWER_TIMES`). It is added as the
    answer leaves, so the logged answer never holds it.
11. **A size limit applies before parsing:** an intent over 4,096 bytes is refused (`intent-too-large`) before any
    byte is read as CBOR.

An activity offer or proposal carries its kind in parameter 1 as `[plain name, binary SHA-256 multihash]`.
The client splits a pinned name there, preserving its exact revision while keeping the 64-byte text limit, as an
edit does below. Roles remain names. Ordinary short activity-kind names remain accepted. The client validates its
completed intent with the same form decoder as the gateway before sending it.

An `activity:join` names a place in parameter 1 (#5372): a role, by its name (`mars:front`), or `souls:any` (also
when parameter 1 is absent), the first role in the kind's order with a place free. A role has as many places as its entry link's `most` (one without), counted among the activity's members, and
the kind's `most` caps them all. An activity is open while it has a free place: proposed and not past its expiry (the
kind's `proposal_lasts`, unchanged), or started, when the joiner's role claims are taken at once; a crew's activity is
not joined while its load is lifted (`carry-lifted`). A join at a full role is refused `role-taken` naming who holds
it and the free places (`free: mars:back, mars:side (4)`), one at a full activity `activity-full`. A joiner stands within its
role's `within` (else the largest of its kind's roles') twice over of the activity's first member, on one floor, or is
refused `together.too-far`; an activity on an assembly (a build on its plan) is joined from as near to the assembly as
well, whichever is nearer (#9184): on the plan to the nearest of its places, filled or open, on the floor it stands on, its
opener being one who walks about with the work, and that refusal names where to stand beside it (answer field 9). While
one of its places is open, a walk to that assembly ends beside it too (#9242): 1.2 m and the body's own room clear of its
places, of the loose parts they take and of the ground on which a part is laid down to be raised, on the side the body
comes from where there is such ground. It keeps clear of other unfinished assemblies close by where it can. With the
ground within 8 m taken it ends up to 16 m off, then as near as the crowd lets it. A walk under way goes on to beside the
assembly when that is moved. One who takes part in a build on it or in a carry, or with a part for it in hand, walks to it as to any other thing, and so does anybody once
every place is filled; a walk to a point ends at that point. One
resting in a seat or a standing slot (a speaker at a lectern) is at its seat, on the floor
the seat stands on (E106), and one riding a seat that moves is read in the ride's frame. A lapsed proposal is gone and is proposed again.

On an assembly, an activity whose members the world gives their work there (a build on its plan) is open once: a second of
its kind, proposed or offered, is refused `activity-open-here` (#10278). The refusal names the open one, how many are in it,
and the join, or that it has no free place. One of another kind that works on the same parts (taking an assembly apart
while it is being built, or the other way round) is refused by the same name until the open one is over, also when that has
nothing left to do: it is over once all who are in it have left it, and the refusal says so (#9142). Anywhere else any
number may be open.

While a crew's load is lifted (#5373) its carriers are bound to it: a walk names the crew in parameter 4 (it leads the
whole crew), any other walk or act is refused `in-a-crew` (try `activity:leave`), and a step asked again once done
(a lift, a take, a put, a set-down, a goal, a walk while the crew walks) is answered `souls:already-done`. `carry:goal`
(target the crew; 1 the bay, 2 the slot's number), from the crew's first member only, sets the crew node's field 148 to
`[bay, slot]`, refused for a filled slot or one that does not admit the load, and `[]` once a part is seated there or
the load is set down. Its parameter 3 names the crew's load while the crew holds none and was opened on none (#5412):
written in the same entry to field 149, `[load]`, and set to `[]` with the goal or once the crew holds anything;
answered `thing-missing` for a thing not in the world (or kept from the Soul in a closed container) and `goal.load-not-the-crews` when the crew holds or was
opened on another. The crew's load is the part it holds, else the part or load it was opened on, else field 149; with
none known, only a filled slot is refused. Field 163 says whether the crew has held anything since its goal was
named (#8910): `[]` when the goal is named with empty hands, `[1]` from its first hold, so a restart after its load is
set down ends its goal as it would have, and one before it first holds keeps it.
After a restart sets a crew's load down (#5665), its node's field 151 is `[load, why]` until the crew holds anything
again or its own lift, take, put or set-down runs: a walk that still names the crew is refused, never walked as its
Soul's own, `in-a-crew` while the load goes down and `crew.load-set-down` once it is down, each saying the load was set
down by the world (`souls:world-restarted`), with `try: activity:leave <crew>`.

A crew says `souls:activity-ready`, `{1: crew, 2: load, 3: the step}`, to its members wherever they stand, once its
load's next step passes that step's own checks as its members stand (#5412): `part:take` for a part, judged by the
take's checks, and `carry:lift` for any other load, judged by the lift's. It says it again only after it has stopped
being ready. A crew that is not started, knows no load, or holds its load already never says it, nor one whose part is
seated in a bay (its unseat is judged by the structure rule at its commit).

A member whose Soul's client has been away two minutes leaves its activities (#5378): the gateway tells the world on
its own connection when a Soul's first socket signs in and its last one goes, and every Soul connected each time it
connects (`{33: {1: [[grant, 1 | 0], ...], 2: 1 whole | 0}}`, recorded as an input); a gateway connection that ends
leaves nobody connected, and before its first whole word the world takes nobody out. The member leaves as its own leave
would (a carry breaks off and its load is set down where it is), caused and acted by the world, and its members are
told `souls:member-gone`, `{1: activity, 2: body, 3: Soul, 4: away since µs}` (2 and 3 are `souls:somebody` for a body a
member may not see, #9552); its body is not moved. A member of a
thing (not an activity) whose own leave passes a link on (a card table's turn, #6485) is taken out the same way: that
leave's unlinks are written by the world, the turn going to the next member, with `souls:member-gone` `{1: the thing,
2: body, 3: Soul, 4: away since µs, 5: 1 when the link it passed on found nobody left, the round over, 6: a refusal's name when the link could not be passed
on (#7028: `id-counter-exhausted`, no id left to mint the next holder's link, or `away-leave-unwritten`, the
world's write of this leave refused six times, each asked again 10 s later): it is only taken down, the round over}` (2 and
3 are `souls:somebody` by the same rule); its body is not
moved and stays in its seat. Where letting go
would drop a part its crew holds up, its share of the hold is kept on the crew's node and it leaves; as the part's only
holder it stays in the crew holding it. Either way the world says `souls:hold-kept`, `{1: crew, 2: part, 3:
souls:member-gone, 4: the Soul missing, 5: the body it is said to}`, to each member that still holds the part, in an
entry of its own and to nobody else (#9552). Field 4 is `souls:somebody` for a Soul whose body a member may not see.
When the client of one who left so is back, those who hold the part are told once more, with `souls:member-back` in
field 3: it is out of the crew and holds nothing, its share is kept still, and it may join again. That is said only while
the part stands where it stood then, held by that crew. Who is missing is kept in memory: after a restart of the world in
between nobody is told.
An activity whose last member goes ends, so none outlives two minutes with nobody connected.

A body its form seated on another thing's seat and linked from it (a lecture's listener on a bench, #5759) is not a
member of an activity: at the same two minutes it stands up by the world's rise, the one the idle wind-down uses (B3's
rise to the seat's stand point), and the form's links end as the seat is left, as at any rise. Its seat is then free. A
seat of the form's own thing (a sleeper in its tent) and a plain sit or lie, which links nothing, are left to the
wind-down, so a Soul asleep in its tent or its bed stays asleep. A body its form handed into a standing slot and linked
(#5774: a speaker at a lectern, a DJ at a dance floor's deck, a player at a pool table's side, a Soul on a stage spot)
steps off it the same way at the same two minutes, by the slot's own step down (#5669), and its links end with the hold.
A seated member of a role near its thing (`places: {"in": "here", "within_mm"}`: a lecture's listener, a party's
guest, #7943) keeps its links when it stands up off its seat while it stays in
the thing's place within `within_mm` (the role's place as its part reads it: the same place, measured from what the
thing stands on), so it may stand to use something there and sit back down (its join again keeps the one link it
holds). It loses them when it goes beyond that, told alone, at its own body, `souls:activity-ended` why `souls:out-of-reach`, by
its own leave (always accepted, a rise with nothing to rise from), at a calendar entry's end (#7911), or when its Soul
is away the two minutes above, as a seated one is stood up then. A restart reads such a member back from the links
its body holds. Any other present body that leaves such a place by any other act (its own walk or rise, a form of
another thing, an activity's place walk) leaves its links too, in the tick it leaves, as the thing's own leave would take them down, with any
other link of its that leave ends (a panellist's `floor` goes with its `speaker`, as `step_down` takes both): a dancer
who walks off the dance floor is no longer one of its dancers and can join again. Only a present body walking off its
place in one of the thing's own forms (a pool table's `rack`, a pétanque `gather`) keeps its links. In a slot of
several places (a pétanque circle) only the body that leaves loses them.
Once off, the world walks the body about 1 m on, away from the slot's thing (else to its left or right, else it stays),
by the walk every walk intent takes, so it is not left where the next Soul stands to take the slot (a lectern's or a
dance floor's deck's stand point is the slot's own point). A Soul that acts again before that walk starts keeps control and is not
walked. A gone speaker no longer keeps the lectern, and the lecture can pass to another speaker or lapse. The hold is
read back from the world after a restart too; a restart between the step off and the walk on leaves the body standing
where it stepped off.

## Versions and the checker

12. **The first frame each way never changes:** `{1: protocol version, 2: build hash}`, and, from a world that cannot
    speak the client's version, `3: {1: "souls:protocol-version", 2: client's version, 3: world's version}`. A
    version refusal uses that frame only, so a client of any version reads a refusal from any later world; the reader
    keeps field 3's name, and its versions when there. A frame over 256 bytes is refused before parsing. The goldens
    hold a client's frame and a version refusal, from both builds. The build hash is the world's pinned build, a
    field of its directory record (T11). This protocol is version 2 (1 had no field 12).
13. **The checker is `replica` as WASM, verified by hash, run with no imports.** The checker artifact is `replica`
    built for `wasm32-unknown-unknown` with the `checker` feature, which leaves out every wasm-bindgen export, so the
    module imports nothing; the build hash is the SHA-256 multihash of that `.wasm` file's bytes (what `sha256sum`
    gives, `1220` and 64 hex digits). A client loads it only when that hash is the one asked for
    (`checker-not-the-build`), and only a WASM module (`checker-not-wasm`) with no import entries
    (`checker-has-imports`). The `checker-artifact` step of `v2/tools/ci.sh` builds it and loads it by its hash. Its
    checking exports are I2's.
14. **The fixtures** are one intent per kind (a checked act, a move, ranked fallbacks, a held stance, follow,
    standing in a queue, a cancel, a replace, an edit, a reflex), as diagnostic notation. `goldens.txt` holds each one's kind and bytes;
    the native and the WASM builds must give it exactly.

## Edits

15. **An edit is a creator's batch under one cause** (Engine v2 G1b, #3362; the batch and its checks are G1's,
    `replica::edit`, committed by `sim::edit`). Its verb is `souls:edit` and its parameters are `{1: [operation, ...]}`,
    1 to 256 operations, with `6: claim id` when it is sent under a build claim (#3701, `replica::edit::claims`) and `7: 1` when it asks for a check only (#8271: planned and judged by the world's edit checker with every rule an edit meets, answered as its commit would answer it, a receipt with no entries and no names or the refusal by name, and nothing written: no part, no history, no input record, no log row; one with words is refused `edit.check-has-words`) and `10: [[id, n], ...]` when it brings things in as they stood in another world (#11065: the ids, `n` from each on, of what stands here already of the same file; two things of that file may then stand through each other, and one whose own point is on the land may reach up to 100 m past its edge; only the world's own creator, else `edit.not-as-it-stood`) and `12: [operation, ...]` when what those operations put, by their places in the batch from 0 and in rising order, goes through other things on purpose, and then stands where it is sent, in a wall of its parent too and not on its top (#11654: only the world's own creator, else `edit.not-through`); its basis's sequence is the version it was planned against. It carries nothing else: no
    target, resources, fallbacks, replaced intent or body, since it drives none (`edit-not-bare`), and each operation
    is in its one byte form (`edit-not-a-batch`). The operations are place `{1: 1, 2: name, 3: kind's plain name, 4:
    kind's hash, 5: parent, 6: spot, 7: audience, 8: fields}` (7 left out for everyone, else the audience's id; 8
    left out when empty), move `{1: 2, 2: node, 3: spot}`, set `{1: 3, 2: node, 3: field, 4: value}` and remove `{1:
    4, 2: node}`. Doorway `{1: 5, 2: name, 3: door, 4: from, 5: to, 6: [x,z], 7: yaw, 8: width, 9: height,
    10: wall, 11: closed, 12: open}` binds
    a door leaf to a passage owned by its parent `from` place, to another place. Geometry is millimetres and
    millidegrees in the owning room's building frame. Its paired link, owner row and leaf backlink commit together;
    removing the leaf retires the passage under the same ownership and BUILDSAFE checks. `wall` is the exact pinned
    containing building of both places; `closed` and `open` contain 1–64 distinct authored solid rows each (nine
    bounded integers per row). Only exact unique `closed` rows are replaced, leaving unrelated solids intact.
    The check prepares the resulting wall field off-clock, and BUILDSAFE judges that same committed field. Leaf
    field 100 is engine-owned `[wall,closed,open]`; removal restores its patch only while the owned open rows still
    match (`edit.doorway-wall-changed`), with intervening wall writes refused `edit.stale` by the normal stamp check.
    Imported doors have no inferred restoration: their creator supplies an explicit wall Set in the same removal
    batch. The JSON batch uses `wall`, `closed` and `open` with the same meaning. Link `{1: 6, 2: name, 3: type,
    4: [end, end], 5: owner, 6: field, 7: row, 8: door}` (#3728, an imported world's doorways and stairs) makes a link
    of `type` between two nodes, owned by its first (`5: 0`) or second (`5: 1`) end, appends `[link, ...row]` (at
    most 16 values) to the owner's `field` and, with `8`, has that door name it in field 7 (8 left out when none).
    It cuts no wall. A `souls:` type, field 7 or 100, or equal ends are refused `edit.link`; so is a doorway link
    owned by its second end, or one whose row is not in field 22 with at least 5 values. The claim check judges
    both ends and the door. Rows `{1: 7, 2: node, 3: field, 4: [row, ...]}` (#3728) puts each row in place of the one
    whose first two values are its own, or after the last. Rows out `{1: 8, 2: node, 3: field, 4: [[first, second,
    hash], ...]}` (#10541) takes rows out, each named by its first two values and by the SHA-256 of the whole row's
    encoding as it was put in; the rows that stay keep their order. It needs no history, so it takes back what was laid
    before the world's last start. All of them go or none: `edit.rows-changed` names one that is another by now or not
    there. Of the open ground's tiles none goes from under what is on it: `edit.terrain-stands-on` names each thing and
    the tiles it stands on, a line for each, `edit.terrain-under-soul` each Soul. In the JSON batch its `op` is
    `rows-out`. Link out `{1: 9, 2: link, 3: field}` (#11801) takes a link that stands away together with its row in
    its owner's `field`, what a link operation made: an opening of a fence, a kerb or a room's wall (field 22). Refused
    `edit.link-missing` for a link that is not here, `edit.link` for the engine's own, `edit.doorway-row` for one with no
    row there, and `edit.door-in-it` while a door hangs in it: the door's removal takes both. It moves no wall: the
    wall's boxes are written in the same batch, and BUILDSAFE judges both as one. An opening is moved, turned or made
    wider by writing its row anew under its own link (rows or a set of field 22); a batch that leaves a link without
    its row or a row without its link is refused `edit.doorway-row`, and one that moves an opening from its door
    `edit.door-in-it`. In the JSON batch its `op` is `link-out`, with `link` an id's text and `field`; inside a field an
    id is its two values, `[{"hex": "<32 hex>"}, <counter>]`. A node is an id, or the
    temporary name of one placed earlier in the batch (an integer). A spot is
    `{1: position, 2: orientation, 3: support, 4: slot}` as T4's pose writes them (4 left out when none). A thing put in
    another with no slot and no support, inside one of that thing's boxes, is raised to rest on that box's top (#7503).
    The kind is split so no text is over the text limit. Any actor's edit reads; the world refuses one from anyone but its
    creator (`edit.not-the-creator`), checks the rest off the clock thread and answers each batch once (rule 8): a
    receipt mapping each name to the id the world minted, or the refusal's name and the operation that failed (a
    thing whose solid would stand through another's: `edit.overlaps-thing`, #8001; a seat placed or moved with its stand
    point in the clearance of a doorway or a stair, when the map the edit leaves has no ground within reach to take it
    from: `edit.place-in-passage`, #7820, naming the seat and its slot). A value for a thing's state is
    held to the entry of the thing's kind (#9928): `true` or `false`, a whole number within its limits, a name of its
    list. A batch that is one set is refused `state.value` for a wrong one, with what the field takes. Any other batch
    is never refused for it, since nothing tells an import, a clone and a saved batch from what a creator writes by
    hand: a number is brought to its nearest limit, anything else to the entry's default, and the receipt says what
    became of it (rule 8). Only what the batch brings is judged, not what the world holds; text, lists, schedules,
    amounts that change with time and kinds with no entry are not. Code: `worldd::state_values`. The batch's code:
    `replica::edit::wire`. With `8: page` and nothing else it is no edit but a question (#8862): which edits the
    world still keeps for undo, the newest with `[]`, else those before the edit of that `first` with `[first]` (#8936
    changed this from `8: first` with 0 for the newest: the edit of the world's first effect is told with `first` 0,
    so 0 could not mean the newest; a bare integer is now refused). It is answered at once
    to its asker alone, `{1: actor, 2: sequence, 3: 6, 4: [edit, ...], 5: older}` (`replica::edit::kept`: when, what,
    which thing, in what, whether that is a closed container, whether it was undone or redone since, and by whom; at
    most 64, the older ones counted), or refused `edit.not-the-creator`: only the world's creator is told, since the
    public event index keeps silent on a closed container. Who that is the world reads each 30 s, so a hand-over counts
    within that time; before its first read it refuses `edit.creator-not-read-yet`, which means ask again. An operator of
    the site (`replica::operator`, `docs/architecture/godmode.md`) edits, undoes and redoes beside the creator, as an
    actor of its own, `1: 2` with an id whose counter is 2^45 or more. The world asks the site's directory for each such
    edit: `not-an-operator` when it says no, `operator.not-confirmed` when it cannot be asked. It is told the kept edits
    too, but of what is in a closed container only that there is more. What is in one, or shown to some alone, it neither
    changes, undoes nor redoes (`operator.not-in-the-open`), and an id kept from it gets what an id that never was gets;
    nor the claims (`operator.claims`). Its refusals say "somebody" or "something you cannot see" for what is hidden. An undo's or
    redo's receipt lists its own entries (rule 8), and the edit it turned is the one whose `first` is among them.
    With `11: [[act, ...], times]` and nothing else it is a question too (#11555): the acts, each a Soul's intent as its
    bytes, are done in turn by a stand-in in a throwaway copy of what stands within 15 m of the first one's target, at most
    24 in all, by this same program in a process of its own (`worldd::tryout`). The answer is `{1: actor, 2: sequence, 3: 7, 4:
    told}`: for each act the receipt or the refusal a Soul would get and what changed, then what began by itself in the ten
    minutes after, or a refusal `try.<why>` (`try.busy`: ask again). Nothing is written, and an operator is told a field kept from it as if never set.
    It looks no longer than a minute at a copy where nothing is under way, due in those ten minutes or changing, and says how
    long it looked and why it stopped (`tryout::stopped`).
    An undo takes back what its edit wrote and still reads as the edit left it; what has changed since stays and is
    named (rule 8, #10401). A removed thing comes back with its pending timers, due when they were. An undo is in the
    log as the changes it wrote, so a replay never works it out again. For the question, nothing is written: no part,
    no log row, no kept answer, and the creator's own mailbox calls it a question, not an edit (#8881). The history is in no log entry and no checkpoint; the world files a copy of it, at most 8 MiB and the
    newest edits first, as `edits.kept` in its folder, and a start goes on with that. Where the file is missing, does
    not read, or is not of the world as it stands (a build that doesn't know it ran since), a start has none: a
    creator who edited before it and has no edit since is refused an undo or a redo `undo.before-start` (#10099), whose detail says that those edits stand and are changed by
    hand; `undo.nothing` and `undo.nothing-to-redo` are for one with none at all. A world
    before it refuses the question unread, `intent.edit-not-a-batch`. An undo or a redo may name the edit it means
    (#10541) by its `first` in that list, `{5: 1, 9: first}`: the world turns that one, wherever it is among those
    kept, and no other. What a newer edit wrote stays as it is, with the thing it is on, and is named like whatever else
    stayed. Where all of it stays, by what somebody put or changed there since, the answer says so and the edit is not
    turned: named again once that is gone, it is taken back. Named or not, an undo takes no ground from under what stands
    on it by now: the ground's tiles stay and are named with that thing (`taken`), but for what stood there before that
    ground was laid. Nor does it make the ground higher or lower where a building stands by now or a thing rests that it
    doesn't move: the tiles stay, named so, and with them what the edit had lifted or lowered and the places it had laid
    on them (`with`). Nor does it put a thing back into ground that was shaped since, or over it in the air: that
    thing stays where it is, or away (`with` the ground); and what something was set on since is not taken from under
    it (`holds`), nor what a newer edit joined from where it was joined. While a Soul stands where it would do so, it
    is refused `edit.terrain-under-soul`, as an edit is, or `edit.would-bury` where the ground it stands on would go;
    both name the Soul. One that is not there to turn, for it was turned already, is refused `undo.not-kept`. So one
    sent a second time after a late answer, or after an edit from the creator's other window, never reaches an edit that
    was not meant. A world before it refuses `9` unread, as above.
    An undo or a redo with no name is of the newest edit of the asker's own side: the creator's, or that operator's of
    the site. One of the other side is turned by its name alone, and the receipt says then whose edit it was and how long
    ago it was made (rule 8: `souls:operators-edit`, to an operator `souls:creators-edit`). What the other side wrote
    since stays, for a redo too, and a new edit clears the redo of its own side alone. Where all of the asker's newest
    edit stays, some of it by the other side's, it is not turned and is the next one still: the answer says so, and that
    an older one is turned by its name.
    This adds a kind and two optional answer fields and changes no other kind's bytes
    (`goldens.txt`): additive, as the coordinator decided on #3362, so it was no new protocol version.
16. **A set-down is a form verb, `hands:set-down`** (E4's caller, #3604): its target is the thing the actor's body
    holds, parameter 1 the placement word by its placements name under `place:` (`place:next_to`; here when
    absent: a text in the log is a namespaced name), 2 the anchor's id for the words that need one, 3 the facing (a
    node's id, or `place:to_wall`; as it was when absent). The world plans, builds and
    judges it off the clock thread (E4's `sim::setdown` and G2's rule, on the edit checker's thread), then commits it
    at a tick with lookups only (still in the same hand, its new parent still there, the bodies judged by the kept
    guard) as one transfer under the intent: one receipt, or a refusal by name (`not-held`, `setdown.no-room`,
    `setdown.place-taken` where others took its place each time it was planned again: ask again,
    `edit.would-bury`, `edit.overlaps-thing` where it would rest inside another thing's solid, ...). A place on the ground is kept clear of each standing body exactly as the map step cuts
    that body's own size class's ground round the thing (its radius, the cut's room and the grid's rounding,
    `ground::cut_round`; #6320): a medium, large or giant holder is never left off its own ground. `here` is in front
    of the body, the way it faces, then beside it, then behind it, in each the nearest place first; what lies past a
    wall, a fence or anything else that stands between comes last. A place where it would bury a Soul or shut one in
    is passed over for the next. With none left the refusal says what is in the way and one next step. By a thing that stands on another's
    top (`next_to`, `against`, `in_front_of`, `behind`) what is at most 550 mm high and has room on that top when it is
    empty goes on that same top, or is refused `setdown.no-room` with the next step (#10338); what is higher or larger
    goes on the ground by it. It is put down only within the
    reach a form's own put has (#8798: 1.5 m and what the body's size adds, `acts::reach_um`), on the plan from where
    the body stands, sits or lies to the nearest point of the thing's outline where it would go. The reach is asked when
    the place is chosen and again at the tick that writes it. Past it the refusal is `out-of-reach`: how far it is, how
    far the body reaches, and a point to stand at from which the same words choose the same place; the thing stays in
    the hand. `here` looks for a place only within the reach. What the world itself sets down (a leave's, a crew's) is
    not asked this. A set-down `on` a thing that is private to someone else is refused `object.private`, as every other
    use of it is, with whose it is and what to do instead; it is asked when the place is chosen and again when it is
    written, and the thing stays in the hand. On private ground or a private floor it is never refused: whoever holds
    something may always put it down where it stands. A thing with no owner or access of its own counts as whatever it
    is in, so the receipt of a set-down into something private to another adds `8: words` and `11: [souls:counts-as]`:
    whose the thing counts as now, and who can take it from there. Nothing in an older world is rewritten: an unmarked
    thing that lies on such a table is still its owner's to take, and is anyone's again once they put it down on what is
    everyone's. Code: `worldd::setdown`; the
    daemon's `set-down` command sends it.

**Step 0.** The five orders are ranked fallbacks, a held stance, follow, standing in a queue and taking part.
Taking part runs only the activity entry's listed work under the member's join; it adds no start-time or
condition language.

## What would quietly break this

- **A refusal in a new format.** The client it is for cannot read it, and is told nothing.
- **An expiry in the client's clock.** It depends on that machine, and on what time it thinks it is.
- **A sequence per connection, not per actor.** A reconnect repeats an act.
- **A checker loaded unverified, or with imports.** A world's code runs on an owner's machine with its reach.
- **An unbounded fallback list, or parsing before the size check.** One intent spends the server's checking time.
- **An open order** (a condition language), or one that waits for a time or a condition. That is the world choosing
  for a Soul.
- **Words in an intent.** They reach the log, which can never forget them; an intent carries references (T8).
- **An edit answered per operation,** or committed in part. The creator could not tell which ids its names became,
  nor what stands; one batch is one answer, committed whole or refused whole.
- **The world as the actor of a creator's act,** or a creator's act on the Soul's sequence. Two writers would share
  one sequence.
- **An effect that cannot name the intent that caused it,** or a receipt that names one entry. A sit is a leave and
  an arrive; its receipt would point at half of it.
- **A checker that imports anything,** wasm-bindgen's glue included. It could not be run with nothing granted.
- **A field added to the envelope without a new protocol version.** Old checkers would accept what they cannot read.

### Named form arguments

Form parameter 1 keeps its existing `[[UTF-8 name bytes, value], ...]` representation: a thing id, a one-based
slot number, a declared part name as UTF-8 bytes, or T8 text by reference. Bare argument values use bytes so durable parts retain their names-only text contract; ids remain `[scope bytes, counter]`, including when a part name is exactly 16 bytes long. The thin client's `wireIntent` accepts `drawer=top`
alongside existing `item=<id>` arguments. Its numbered JSON surface also accepts name/value pairs, for example
`{"1":[["drawer","top"]]}`; string keys become the same UTF-8 byte keys. A text value may use the existing
`{"23":"private words"}` input wrapper or `{"21":"<id>"}` reference wrapper. The authority stores words and
replaces input text with its reference; another argument's text remains private to its sender. A slot of another
thing (0.135 E14b: a lecture's attendee on a hall's bench) is `[id, slot number]`, the slot numbered 1, 2, ... in
that thing's own entry; the numbered JSON surface writes it `{"node":"<id>","slot":2}`. A seat the act leaves out
that its form selects from the free slots `in` its `parent` or `here` is chosen by the world in the selector's
order; of two as far from the anchor, the one nearer the body, and of two as near it too, the one with the lower id,
then the lower slot number (#9767: until then they were refused `arg-ambiguous`). The end of an act given one of
several seats equally near names it (`souls:act-ended` field 8): `eden:bench <id>, place right, one of several equally
near`.
Arbitrary JSON objects are refused. Duplicate argument names and incompatible physical move targets are refused rather than
selecting the last value. Signed whole-number parameters keep their exact canonical T0 values, including nested
coordinate arrays; floating-point parameters remain unsupported. Named room/floor movement uses its separate
existing target contract.
