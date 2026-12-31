# Group builds: a Soul joins once, the world runs the steps

A Soul chooses to join. The world uses the plan and the members' capabilities to coordinate the work.
Current work is under "Together" in [#6385](https://github.com/soulsimulation/soulsimulation/issues/6385), and
[#6499](https://github.com/soulsimulation/soulsimulation/issues/6499) is the independent-agent demonstration.
The original design discussion is in #5733.

The V1 contract (from [supported delivery](#supported-delivery) on), refined by the owner on 4 December 2026, defines the first
delivery: varied authored plans on prepared flat sites, staged materials, one working crew plus holders,
continuous physical safety and valid recoverable restart. It is acceptance, not proof of implementation.

**Terms.** A *plan* is a list of places, the part each place takes and what it joins to. A *crew* is the Souls
holding one part. A *member* is a Soul that joined an activity. A *member step* is the world running a listed step
for a member with no further command from it. The *runner* is the piece of the world that picks the next place and
runs its steps.

## The rule

A Soul's agent chooses what to take part in. It does not have to choose each obvious step of a choreography.

- **Taking part is an order, like follow.** A Soul that joins a started activity asks for that activity's moves
  until it leaves. Each move names its join as the cause. Leave is always accepted. Joined construction may keep
  it pending until the next physically safe operation checkpoint through general activity/entry semantics, not
  whole-building completion or an animation end while support still depends on the member. A stalled operation
  needs tested safe recovery or abort. Specify the exact boundary, files and cost before implementation; no new
  policy field or API is prescribed. Ordinary carry and unrelated activities and commands keep their existing
  semantics, including final-holder safe lowering, automatic release and visible blocked-lowering reasons.
  Reuse pending leave, lowering, movement ownership and receipts; never invent a remaining holder.
- The world still never runs a Soul's mind. Whether to join, when to leave and what to say stay the agent's.
- The single moves (take, lift, carry, put, raise, lower, hold, set down) stay as commands a Soul can send itself.
  Free building and moving furniture use the same machinery as a world-run build.

## Three layers

1. **Moves.** In `v2/crates/worldd/src/{assembly.rs, engine.rs, engine/raise.rs}` and
   `v2/crates/sim/src/activity/carry/`. They name no kind. A kind's entry states its grips, crew sizes, joints and
   how it goes in.
2. **Taking part.** The order above.
3. **The runner's V1 contract.** Read which places can be filled now; follow the plan's authored order, staging,
   approaches and material assignments using existing interfaces, with any necessary binding specified before
   code; pick the members the part's entry asks for and run layer 1's moves. On refusal preserve support and say
   why. Continue only through
   admitted moves, or enter a named safe pause with a demonstrated recovery through supported actions after
   prerequisites are restored.

## What the engine decides, and what it does not

The engine does not design, and it does not plan ahead. Before each step it asks two questions it can answer:

- Can this place be filled now? (The support rule, `v2/crates/sim/src/structure`.)
- Would this seating shut a Soul in or come down on one? (`edit.would-cut-off`.) A member in the way is stepped
  clear only through an admitted move that preserves support and contacts. Otherwise the world waits, says why,
  and proceeds only when a supported next move is available.

The order of a build is the plan's numbering, chosen by its author. The runner keeps no position in a script:
after a refusal, a member leaving, a restart or a misplaced part it reads the world again. Parts, connections,
memberships and support determine progress, not a second checklist. It continues where supported or pauses
safely with a valid recovery path; arbitrary disruption need not finish automatically.

For a pickup, `build_stations` in [steps.rs](../../v2/crates/worldd/src/steps.rs) reads the plan,
available stock and free members. Part entries describe working positions. The runner can look for a
nearby clear point for an idle member who blocks the operation. That local search cannot establish that
the entire build will fit. The assembly checks in [assembly.rs](../../v2/crates/worldd/src/assembly.rs)
determine where a crew can seat a part and where to feed it from (`ADMITTED_AT` and `fed_from`).

## Presets, and how the system grows

| To add | It takes |
|---|---|
| A building from the same parts | A new plan. Data only. |
| A part that is carried, put in and joined (a wall panel, a rafter, a door) | A new kind entry with its grips, joints and how it goes in. Data only. |
| A group action with no parts (a meal, a game, a dance, a speaker's turn) | The same member step, listing moves in place of parts. |
| A new kind of move (hand a part up a floor, receive from above, cut, tie) | Engine work: one task per move, each with its own small test. |

**Authoring.** A plan is a kind definition. A creator can define new construction kinds in a running
world. The served test [live_custom_plan_carries_and_seats_first_part](../../v2/crates/worldd/tests/edit_served/defined_assembly.rs)
checks the first placement after a definition. Drawing a plan in God Mode and storing it directly on a
building remain separate [extensions](#supported-delivery).

A plan may state ordering, staging, approaches and material assignments, using
existing fields first. Static validation checks applicable conditions; the world still checks support, reach, access and body exclusion against current state at each
operation. Validation is not a promise of whole-future feasibility in a mutable world. Keep kind data, plan data,
general moves, join authority and runner separate so later plan storage can change without replacing these layers.
Any necessary small general binding needs its meaning, validation, ownership and cost specified before code;
this does not authorize a new procedure framework or universal planner.
Parts and connections retain their identities; a completed building is not collapsed into decoration.

## What another activity gets

The group-build work is the first group activity made from general blocks; nothing in the engine names a rack.
What it brings to any other group activity (from the lane tracker #6392). This says what is wanted, not what has
landed; the runner switches on only for an entry that asks for it:

- **Member steps.** An entry says `state.member_steps`: `moves` or `assembly`. A Soul joins once; the world walks
  each member to its place, faces it, starts the activity when the roles are filled, and names the join as the
  cause of every move. The no-load control runs a wave with it.
- **A parent whose members authorise child activities.**
- **Leave that completes when it is safe**, kept across a restart and answered once.
- **Exact arrival at a station** for a follower, as an internal profile of Follow.
- **Contacts published by the world and drawn by the page**: two hands on a grip, by entry data.
- **Assembly, place, join point, holder**: a plan is a kind entry with places and joins. The timber shade proves it
  on parts that are not a rack.
- **The walk map stays true when things move.**

The author chooses the order and the part definitions. Stock can be staged explicitly or proposed by
[layoutStock](../../tools/playtest/rack-bay/layout-stock.mjs) for open, flat ground. The served bay test
uses prepared stock. A generated layout still needs execution checks for pickup, approach and seating.

## Hard rules, and what is relaxed for now

Hard: a part is never left unsupported; nobody and no load passes through walls or fixed things; a part is never
seated or lowered onto a Soul, and nobody is built in. No task loosens these to pass.

Members of the same activity may come close to one another and their own load. Report that proximity rather
than fail it; this does not relax support, fixed-geometry collision, landing body exclusion or escape.

V1 permits modest visual imperfections while the page follows authoritative positions and contacts. The
current-sample cosmetic left/right assignment approved under #5997 is permitted; native contact targets remain
authoritative. Keep hand-gap and transition diagnostics; universal five-centimetre/no-pop polish is deferred,
not passed. This does not
relax physical support, fixed collision, body exclusion, consent or admission.

## Limits

- The set of moves is closed and grows one task at a time.
- Members are interchangeable: the world picks who carries what.
- A building needs a plan before it is built.
- One crew works at a time at first; holders keep holding.
- Each plan is a kind with a revision today. Buildings drawn on the spot need plans stored on the building.

## Supported delivery

Souls join once; the deterministic world executes authored plan data through kind-independent physical moves.
V1 supports prepared flat sites with staged materials, clear approaches, reachable working heights, one working
crew plus holders, and real parts and connections. Progress comes from authoritative world state, never a second
completion checklist. The engine need not discover every possible construction path or run a Soul's mind.

Plans may author order, staging, approaches and material assignments. Reuse existing fields and interfaces first.
Any necessary small general field or binding must specify its meaning, validation, ownership and cost on the task
before implementation. No procedure framework, kind or actor IDs in engine code, test-only coordinator steps,
blind playback or universal planner is authorized. Parts and connections retain their identities. A parameterized
plan maker suffices; agent and God Mode authoring and on-building storage remain V2.

The gate uses one 13-place bay. The contract also calls for nightly coverage of a 25-place
two-bay plan without a stair, 31 places in three adjacent bays and a 23-place asymmetric layout.
Count a variation as exercised only with a matching run and test result. Record the exact plan revision,
part count, working heights and site and material prerequisites. Keep previous revisions and conformance
supplements. An omitted required place is incomplete. A supported raised deck alone establishes neither
access to the deck nor delivery to an upper floor.

## Safety and departure

Actual support and collision checks remain binding continuously throughout executed motion, as do ownership,
consent, admission, body exclusion and escape. No passage through fixed geometry, unsupported loads, burial,
teleport, fabricated holders, weakened reach/support tolerance or second movement path is permitted.
The one exception is a step that has stood for a minute ("A joined build never stands still", below).

Leave is always accepted. Joined construction may keep departure pending until the next physically safe
**operation checkpoint**, through general activity/entry semantics. It may not wait for the entire building or
release a member merely at animation end while support still depends on that member. A stalled operation needs
explicit tested safe recovery or abort. Reuse pending leave, lowering, movement ownership and receipts; preserve
already stronger behavior. Ordinary carry and unrelated activities and commands keep their existing semantics.
A Soul that leaves a joined build's crew steps clear of the part it carried, of the build's places and of its loose
parts as the last move its join causes (#9201); the answer to its leave says where to and how far, the leave never
waits for the step, and any order of its own ends it. A crew whose
leader cannot walk its lifted part on says so on the build within 10 s, and after 30 s the world sets the part down
and passes its place over. A walk held up is asked again from where the crew stands; when that is the same walk, held up by what
does not leave by itself (a seated part, another floor, one of the crew), it is given up; held up by a body that is not of the crew, the crew holds up to 10 s and walks on
once that body has gone by.
A lift that has begun and that a body then holds says whose body it is after 5 s, and is counted as a refused put is
(#9219). After a minute the crew passes the place over until that person moves. It keeps holding the part until
it can return it safely to the pickup point (#9419). While someone stands where it would come down, the build
names them when visible. A request to leave waits for the same return. After a safe return the build can work
elsewhere. An ordinary carry says whom its lift waits for and keeps its part.
Nobody moves, wakes or carries a sleeper, so the site gives way (#11441). A joined build, up or down, is refused at its
proposal (`site.somebody-sleeps`) while somebody sleeps where a running build would find them in its way: at its places and
round what goes into them, by the loose parts it needs, where a part is laid down to be raised, on or under what is taken down. The refusal says who, or
"somebody" to one who may not see them, and the nearest place at which the whole plan has free ground, if there is one
near. So a take-down waits for as long as somebody sleeps there. While a build is open, from its proposal on, nobody falls
asleep on that ground: the wind-down leads out of it by an ordinary walk before anybody lies down, and a place of a thing
there refuses lying down (`place-worked-on`). A build that has begun goes on round one who lay there before.
Asleep is who was put to sleep by the wind-down, and who lies in a place of a thing.
Somebody outside the build who stands where it needs the ground is asked aside, once where they stand, after 5 s, by the
walkers' `souls:make-way` with where to step (#11082). They answer that they stay by declining the build. They have a minute
to answer: an agent has to be woken, to think and to act. The first thing their agent does meanwhile gives them the minute
once more; after that only the answer or going does. One who is idle and still there then is led off by the world, and
`souls:step-aside` says why: 1.5 m at most where such ground is clear, up to 8 m where it is not, and up to 12 m to get past
the whole site of a build that goes up. One who sits or lies on the ground there gets up and walks. Whoever is at something, or
holds something by a claim or with others (a load, a rope, a hand), has three minutes for that and is asked once more, with
field 9: to finish it, or to let go. A minute after that with no answer, an act of its own that nobody else has a part in ends
as its own stop would end it, and it is led off. Nobody is taken from what it holds or from others: the build says that it
was asked twice, and does what it does for one who stays. Nobody who is asleep or on its way is asked twice or led. What one
only has in its hand goes with it. A question that nobody has needed an answer to for three minutes lapses, and they are
asked anew. 10 s after the asking, or as soon as they say
that they stay, the build does without that ground: it takes another part first, sets the part in hand down where its crew
stands, and says on its own node what it goes without, whom it waits for and for how long. All of this holds for a build
that goes up as well. It tries a place that one who stays keeps less and less often, after 1, 2, 4 minutes and so on, 30 at
most, and once all that is left waits for them it says how much stands and that the rest can go in only once they go. A part held over somebody who keeps that place is carried aside by all who hold it and set down
there, never onto anybody, and they take another. A crew's way is searched round everybody who won't move:
who stays, who is busy or holds something or somebody's hand, who sleeps or lies there, with the room of their whole
length, and who sits on something. A part that is handed down only
from where they stay stays with what bears it (`member.part-blocked`); the floors that it does not lie over still come out.
Whoever is up on what is taken down is asked to come down, and where to. One who does not answer walks down there after
the same minute, as on an order of its own. Whatever its agent does but speak ends that walk, on a ladder at the nearer
end; with no answer it walks on once it is idle again. While they
are up there, what they stand on stays, and so do what they come down by, which is what the world refuses to take from them
(`edit.would-cut-off`), and whatever bears one of these; `part.stood-on` names them. Nobody who said that they stay steps
aside for the builders' walks: a step from one floor onto the next is crossed beside them. Once nobody is in the way, the
build goes on by itself.
The exact policy boundary, affected files and estimate must amend the task before implementation; this contract
prescribes no new policy field or API.

A changed site, missing material, departure or misplaced part may cause a named safe pause with demonstrated
recovery through supported actions after prerequisites are restored. Distinguish an invalid operation, a blocked
proposed approach, a missing supported method, and missing materials, members or site prerequisites. Prepared
authored staging is legitimate. Arbitrary immediate departure and guaranteed automatic recovery remain V2.

A put the world refuses while its crew holds the part is a wait with an end. The build's own node says why, and what is
in the way, as long as it lasts (field 162, `souls:member-waiting`; the record is in
[entry-format.md](../soul-actions/entry-format.md), "What a member reads while a build waits"). After 10 s of world time
for a thing nobody can carry away, or 60 s for a body, a loose thing or a reason that names neither, the world sets the
part down by the ordinary lowering, says which place it passed over, and goes on to its next ready place. A lowering
that is refused keeps the part held and is the wait until it is safe. A put that is let begin and turned back is
counted with the others. Another cause starts its own time again, but all of them together last at most 60 s from when
the part last came nearer its place. A put whose time is up is asked once more before the place is passed over. One wait
has no such end: a member who has not yet come to its place.
Of a part that is handed up, a spot it could not go in from is not tried twice while those above stand where they did:
the crew goes on to the next one.
A build takes all its members for one size, one weight and one reach (#9242): who goes where is chosen without looking at
how tall or wide anybody is, and whoever holds a part reaches as high with it as anybody else.

No build stands without a word (#11082). One that has got nothing done for 60 s, and has no other words for it, says
`member.nothing-done` on the same field: which part is held, by whom, and what it is seen to wait for. A part in or out,
taken in hand, lifted, turned or lowered is something done, and so is a carrier somewhere it has not stood yet. Holds and
places count anew once the number of parts in it changes or it had other words. Its words change every 10 s at most. That
only says it: nobody is moved and nothing is given up for it. The words go once something gets done.

**A joined build never stands still** (#9242). When nothing of it has got done for 60 s of world time, or no part has come
in or gone out for four minutes whatever else was done, the world does the step the build is at. Going up, the place its
crew works on, or else the first that waits for nothing, takes the part its crew has or the nearest loose one that it
admits, with those that brace it where it would not stand by itself. Taken down, the part in the crew's hands, or else one
that nothing rests on, comes to lie on free ground beside the build. It is one write, judged by the rule of joined parts as
any seating is. Nobody holds it up: whoever is in the way is moved aside. Then the crew has nothing in hand, and
`souls:step-finished` says for each part that the world moved it. A refusal is tried again with the next part or place, and
where no part is to be had the build says what it lacks. There are no special cases, and none are to be added.

A member of the build with nothing to do who stands where its crew has to go with its part is sent back by the build
(#11485): once nothing has got done with that part for 15 s, to the nearest point clear of the work and of the part's
way to its place, by an ordinary walk. The one the build names goes first, else the one nearest to the part's way to
its place, one at a time and each once in a lift, and the crew stands until it has gone, 20 s at most. Nobody who holds
something, sits or may not know of the part is sent, and nobody while the build waits for somebody who isn't in it or
for more to join. One named because the part can't be put in for them stands clear of all that the put needs: of the
part on each stretch of its track, however it turns there, and of those who walk beside it (#9242). In the same way one who
has held up a lift for 5 s steps clear of the part where it lies and of those who lift it. With no such point, the first
stands off the part's straight way at least and the second stays; the put or the lift then ends after its own minute.

A build whose crew holds a part and gets nothing done with it finds its own way out, whatever stopped it and whatever it
says of it (#11485). After 90 s of world time, so that a step's own way on, after a minute at most, goes first, the crew
sets the part down where it is, if it came a metre or more with it and the ground there is bare, level and free.
Otherwise it carries the part, still held, back to where it lay, or to the nearest such ground within 10 m that the
build doesn't need, and sets it down there. The place is passed over until something about it has changed, or for a
minute, then for two, four and so on, half an hour at most. Another crew of the build is asked first. Where there is no
such ground the build says so once, the crew holds the part and its ordinary step goes on being asked, and the ground is
looked over again after a minute, then two, four and so on. A part kept in its crew's hands after its walk was broken
off, because somebody stands where it would come down or no ground near takes it, is carried on like that too. None of
it while the build waits for somebody who isn't in it or for more to join, nor while its crew is at something, however
long that takes; one who holds a standing part and comes to stand elsewhere has got something done too. The time that
one of the crew is at something of its own, such as a walk on which it leads its crew, isn't counted, and nobody is led
off from that. A crew that takes an assembly apart does the same, and its part then lies
there, out of its place. Each time, `souls:member-waiting` says `member.backs-out` to the build's members: what the crew
does with the part, that the build takes another step first (or goes on with the rest, where it is taken apart), how
long nothing had got done, and which step had failed. None of them has to do anything.

A crew of two whose set-down is refused because somebody stands where the part would rest, or because it would tip
there, carries it aside and sets it down there (#9242), a minute after it was stopped on its way: at most 3 m at a
time, by the crew's ordinary walk, to ground where it rests by the ordinary set-down's own rules, over nobody and past
nobody who stands on the way. Where there is such ground, it lies clear of the build's places and loose parts, and of
where the next part is laid down to be raised. Where no place near will do, it looks up to 10 m off on bare ground. A place with nothing beneath it is tried first: on another part it lies
too high to be stepped over, and shuts off its own ends from whoever is to take it up again. So does a crew that waits while one of its carriers shuts the way of
somebody who is not of the build and has come no nearer for some seconds. The build says that it is carried aside and
because of whom. The place is passed over until that body has moved or a minute has gone, and then the build takes the
part up again by itself. One lift is carried aside at most four times, a way that is given up counted too. After that,
and where no such ground is found, the crew holds the part and the build names who stands beneath it, as before, until
its way or the ground beneath it is clear. A crew of three or four does so as two do (#11082), and all of them at once over
somebody who was asked aside and keeps the place. Not carried aside is
one that takes an assembly apart (#7793): it holds, and the activity names who stands there. Nobody outside the build
is moved. A member of it who stands beneath with empty hands is walked off, also under a carry that was broken off; when
an assembly is taken apart, not under one that was broken off.

Before a crew sets its part down short of its place, the build asks whether it could go on with it there (#9242). It
could not where the part would rest on others so high that nobody gets to its ends again, nor where another place of the
plan is still to be filled from the ground. Then the crew keeps the part in hand and looks aside at once, near by first and
then up to 10 m off on bare ground. While there is no such place the build says `member.part-not-left` and why, and looks
again after a second, then after two, four, eight and sixteen. After four ways aside in one lift it no longer does; then the
build's way out of any stop (#11485, above) goes on with it. Back where it was taken up a part may always lie.

A part that would tip where it is laid down to be raised, because something lies there, is not held that long (#6503):
half a minute on, a crew of two carries it back to where it lay, or aside as above where it cannot, and always clear of
the ground where it tipped (#9242): the next part for that place would tip on it. For the same reason it does not go back
to where it lay if a part still to come is laid down there. Only a crew that gets no further at all (#11485) takes it
back there all the same. The build names what
lies there from the first, and who can carry it. The place is tried again once any of that is not where it was, also if
it was moved while the crew was still on its way back, or a member has joined; with nothing to name, a minute on too.
Where what lies there is another part that would do for that place, the crew takes that one next. Each is brought once:
that the build's own crew has one in its hands, or has put it back where it lay, does not have the others tried again.

A build with nobody at work, whose every open place is passed over until something is moved, does not wait for that alone
(#9242): one of those places is tried again after a minute too, then the next, and each that changed nothing after two,
four and so on, half an hour at most. The build says so. A place that is tried again each minute for a reason of its own,
such as somebody who stands there, does not keep the others from it.

Where what lies there is a part of the build's own that everybody in it may know of, and the build has nothing else to
begin, two with free hands take that part up and lay it aside (#11574): at most 3 m off, over nobody, and, while there
is another place, not where a part still to come is laid down. Then the place is tried again. A part that comes to lie
in the way again is taken aside after a minute and once more after two. After three times the build leaves it and says
so. Nobody takes a thing that is no part of the build, one that somebody holds or stands at, or one that only some may
see.

A part is never set in twice from a spot where it shuts one of its crew in (#11574). Refused once, the build remembers for
a minute where that one stood; the crew ends nobody there and looks for another place to set the part in from. With no such
place, the build says who would have no way out and by which part.

A part being raised over somebody stays leaning, held, and is lowered once they have gone. While they stay, its crew
stands it up again when its place allows it, at most three times. A crew that is refused the turn or the lowering at the
spot where it lays such a part down waits with the same end as a refused put: a minute, then the part is set down and
the place passed over.

If the world sets a lifted part down on its way before a fit, the build counts that failed delivery against the
empty place. The second failure passes the place over and records the reason even when a different crew took
the part. Moving the named obstruction, a new join or a minute of world time lets the build try again. Filling
the place clears the count. Deliberate set-downs, departures and restart recovery do not count (#9202).
The event can name a public obstacle. The node keeps an anonymous explanation for later readers. Both
give the planned place in field 8. Restart clears these waits and starts a fresh count.

A member kept off its working place by a body standing there or in the way is such a wait too, and nobody joins again
for it (#9185). The build names that body, does what needs another working place, and tries this one again once the body
has moved, or a minute on when it has nothing else to do. Where the ground itself leads nowhere, for a chair as well as
a wall, it is said once, and tried again only once the ground there has changed, a Soul named as sitting there
has moved, or a member joins or leaves.

Check which turn paths ordinary commands and construction can reach. The turn guards in #7881
and the joint crew and load step in #7886 cover specific failures from #5851 and #6300. Keep the
request service during overdue ticks (#6018) and verify support on the actual controller steps
even when a step crosses an authored vertex (#5858). See `check_track_support` in
[turning.rs](../../v2/crates/worldd/src/engine/turning.rs). Endpoint checks alone are insufficient.

Looking for another place to set a part in from is bounded for the whole world (#9186). A put that goes in, or is refused
without that search, is answered in the tick it is asked in, however many crews put. A search tries a fixed number of
places in a tick and goes on at the next, one crew's in a tick, each crew once a round, so its answer may come some ticks
later than its asking. A Soul's own put whose deadline passes meanwhile is told that the world is still looking; the same
put sent again goes on with that search. A build's crew that was refused after a search is asked again once a second while
it stands where it was, and the search itself is made again only when its place, the ground, the boxes about the place or
its carriers changed. A restart begins the search again and ends at the same answer.

Where no place has a straight way from where the crew stands, and the part cannot be fed in from either end, the crew of a
build comes round (#9202): the same search goes over the places once more and takes the first whose last metre is clear,
straight on toward the part's place. The crew is sent to where that metre begins, by its ordinary walk, and from there the
place has a straight way like any other. A Soul's own put is still told only of a place with a straight way to it.

## Restart and recovery

Restart must preserve identities, valid support, bodies, geometry/map agreement, pending authority and
exactly-once effects. Exact animation continuation is not required. Admitted return to a checkpoint or a named
pause with demonstrated recovery is acceptable. No save editing, teleport, wipe or restart loop counts as recovery.
Distinguish clean restart, interrupted operation and crash replay; none proves every other case.

Keep the pending landing checks in [pending_map_restart.rs](../../v2/crates/worldd/tests/pending_map_restart.rs)
and `member_frame_restarts_after_the_lay_without_another_join` in
[member_part.rs](../../v2/crates/worldd/tests/edit_served/member_part.rs). The latter restarts after a
frame is set down, before the raise. Preserve the separate beam requirement recorded as
`one_beam_resumes_after_restart_without_another_join` and the twenty settled-daemon no-displacement
observations where their source still applies. A frame restart alone cannot establish beam recovery.
Focus additional checks on meaningful placement and commit boundaries. Fix observed crashes rather
than using restart as a build step.

## Visual acceptance

Bodies, parts, movement and contacts must be truthful. Modest pose, hand-gap, ordering and blend imperfections
are accepted. #5997's approved current-sample cosmetic left/right assignment is permitted; native contact targets
remain authoritative. Preserve strict diagnostics and historical failures as deferred evidence; never turn them green
by relabelling them or deleting their history. Actual safety concerns become focused native tests.

Keep affected tests, typecheck, build and bundle checks, with proportional uncut real-speed review on the current
page. Reuse native, page, plan and film evidence across lanes; do not require eight separate films, continuous-time
certification, exhaustive historical reconstruction or a bespoke proof framework. Earlier page film cannot prove
later behavior. The historical #5988 clip is not current-page or full-build proof.

## How work here is tested

Start with the smallest joined crew, one loose part and one empty place. Isolate a failed operation
there before running a whole build again. The served tests exercise different parts of the contract.

| Served test | What it checks |
|---|---|
| [No load](../../v2/crates/worldd/tests/edit_served/member_unloaded.rs) | Members take their places and wave on their joins. |
| [Single bay](../../v2/crates/worldd/tests/edit_served/member_bay.rs) | Four joins, 13 places and 24 joints on the prepared site. |
| [Timber shade](../../v2/crates/worldd/tests/edit_served/member_shade.rs) | Four joins, five places and six joints on `mars:shade_site`. |

These use controlled inputs. The [live demonstration](#delivery-and-evidence)
requires four independently controlled Souls on the released client.

Restart safety is required during construction, held loads and pending commits or leaves. Identities, valid
support, bodies, geometry/map agreement, pending authority and exactly-once effects must survive. Exact animation
continuation is not required; admitted return to a checkpoint or a named pause with demonstrated recovery is
acceptable. No save editing or restart loop counts. Retain applicable current-source restart tests and the
settled-daemon no-displacement evidence; focus additional proof on meaningful placement/commit boundaries.
See the [V1 delivery and evidence requirements](#delivery-and-evidence).

## Delivery and evidence

The gate is the one the lane tracker #6392 set. It replaces the six-build, two-runs-each acceptance of 4 December.

- **Pull-request CI** covers the four one-part tests, the no-load control and two whole builds,
  the five-part timber shade and the 13-place bay.
- **Nightly runs** should cover the 25-, 23- and 31-place builds. These remain outside the pull-request gate.
- **Live proof** requires a fresh flat world on soul.game. A god places the 13-place plan and its parts.
  Four Souls, each driven by a real agent through the released client, join once and later leave.
  All 13 places are filled with their 24 joints, with no restart and no creator edit after the first join,
  twice on two fresh sites. The timber shade is built the same way once. One uncut, real-speed clip of the second pass is taken from the page.

Reduce a failing build to one operation first. Record the pull request, CI run and named test result
for each case. Static validation alone cannot demonstrate execution. The ordinary carry issues #6300
and #5851 have their own regression coverage. Preserve the physical checks above on every path.
Any change to an inappropriate test requires the revised contract. Keep earlier failures visible. This contract grants no merge or release authority.

The work lands as a short train of pull requests, each green by itself, engine first and switched off by data.
Proof is `ci` on the pull request and the named test's line in its log.
