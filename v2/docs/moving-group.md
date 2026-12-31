# One moving group

Engine v2 E23 (#2736). The one mechanism behind carrying together (B9, B14), pushing and wheeling (E5), walking
together (E9), driven vehicles (E12) and rides (N12): several bodies and things move as one, each keeping its place,
with one of them steering. What does any of these builds on this page and defines no group of its own. Code:
`v2/crates/replica/src/group/` (types, the check, the fixtures and their tests). No world runs the check: the tests of
carrying (`sim::activity::carry`) and of rides (`sim::courses`) hold what they build against it. E5, E9 and E12 (#2778,
#2780, #2783) were closed before they were built as planned: walking hand in hand is below, driven things are
`worldd`'s `engine::driven` (#4932). It rests on T2
([world-model.md](world-model.md)), T4 ([pose.md](pose.md)), T1 ([zones.md](zones.md)) and B5's joint activities.

## The group

1. **A group is a node whose frame moves, with one owner of its motion** (T4 rule 7): its own mover, or a track (a
   ride). For carrying, pushing and walking together the node is the joint activity's (B5); for a vehicle or a ride
   it is the thing itself. **A group is not a record.** It is read from what is already stored: the node, its
   children, the member links to it and its kind. Nothing about it is stored twice.
2. **A rider** is the group's child at a fixed pose: a carried or pushed load, a body in a vehicle's slot, a body on
   a ride. Its T2 parent is the group's node and its owner is the slot, so it moves with the frame and nothing writes
   it while the group moves. Things on a rider (contents of a pushed thing) are the rider's children, not members.
   A vehicle's or a ride's rider stands from its thing's slot point (field 13). An activity's node whose kind gives
   it a slot (a carry's) says where it holds each slot's rider itself (`replica::activity::F_RIDES`, field 15 of an
   activity's node: `[[slot, x, y, z], ...]`, mm in its own frame), in the change that makes it: a rider's pose is the
   node's pose, then that point, then the rider's own. The engine holds such a rider in the node's own frame, so each
   point is its origin; a reader composes from the field, and places nothing in the slot of a node that has none (one
   made before the field existed, until its members leave). An activity's node never carries field 13: the ground
   reads what stands at one of those points as fixed geometry (`sim::ground::scene::carried`), and its rider is
   carried.
3. **A walker** is linked to the group's node (B5's membership link, `souls:member`, when the group is an activity),
   keeps its own parent and its own mover, and steers toward its **place**, a point in the group's frame. The place
   is a target, never a constraint. A walker is never the group's child: its pose would be rewritten on every step
   (`walker-is-child`).
4. **Nothing has two parents** (T2 rule 2). A carried load is the activity's child and its carriers are linked; it is
   in nobody's hand slot. A rider whose parent is not the group's node, or a rider of two groups, is refused as
   `member-two-parents`.
5. **Joining is consent.** A body becomes a walker only through B5's join, and a rider only by its own boarding or
   sitting (or, for a thing, by being put there). Being near a group never makes anyone a member.

## The steerer

6. **Exactly one steerer.** A walker that steers is the **leader**: the frame follows its own walk. A rider that
   steers is the **driver**: its intents route the frame, not its body. Or the group's **track** owns the frame and
   no member steers. Two are refused as `group-two-steerers`, none as `group-no-steerer`. The steerer is a role of
   the activity, the occupant of the kind's drive slot, or the track; never a field naming another body.

## The outline

7. **The outline is what the route check sweeps** before the first step: **rigid**, a footprint in the group's frame
   (half its length and half its width, in µm) swept along the route, members included; or **loose**, the walkers'
   own bodies, who fall into single file in member order at a narrow place and open out after it.

## Leaving

8. **A Soul leaves a group whenever it chooses; a leave is always accepted.** The kind states what follows, and a
   group whose kind states nothing is refused as `group-no-leave-rule`:
   - **close up**: the rest close up and go on (walking together);
   - **stop and set down**: the group stops, and what it moves is set down where it stands, one change of parent to
     the node it is in, at rest (carrying, pushing). A carry lowers its load there on a short track of its node first
     (#5067, `sim::activity::carry::Hoist`), so the change of parent happens where the load already is; a lift is the
     same track upward, from where the load lay;
   - **at a stop**: the leaver is let go at the next stop, which the kind states is reached within a bounded time
     (vehicles, rides). Getting on and off is a link to the ground beside it, usable while it stands still.

## Across edges and restarts

9. **A group crossing a node's edge is one paired transfer** for its node (T1), never one per member: riders go with
   their parent; walkers cross as themselves.
10. **A group survives a restart as nodes and links.** Its skills are handed their intents again (K13); no skill state
    is stored. Each member of a crew takes its claims again on its own (#7773). One whose claims do not come back
    is taken out by the world once the crew's load is down (`souls:activity-ended`, why `souls:claims-not-restored`);
    where the part it holds stands only by it, it holds on and is named (`souls:hold-kept`, the same why, told to each
    member that still holds the part and to nobody else, #9552).
    Until it is let go, its walk and any act that is not the crew's are refused `in-a-crew`: one who joins the crew
    relieves it, or it lays the part down (`part:unseat`) and the world lets it go. Its own `activity:leave` is
    taken too, and waits while there is no room to lay the part down.

## The fixtures, and the six tasks

The check (`Scene::check`) refuses, group by group: `group-no-leave-rule`, `group-two-steerers`, `group-no-steerer`,
`member-two-parents`, `walker-is-child`. The five fixtures pass it.

| Fixture | Riders | Walkers | Steerer | Outline | Leaving | Tasks, and what differs |
|---|---|---|---|---|---|---|
| `carried-load` | the 2 m load | two carriers at its ends | leader (front) | rigid 3.3 × 0.56 m | stop and set down | **B9**: as is. **B14**: the same group; the load's pose along the route is searched at planning and the carriers' places follow from it (they swing about their grips) |
| `pushed-thing` | the thing | the pusher, behind its grip | leader | rigid 2.7 × 0.9 m | stop and set down | **E5**: one walker; the grip is a point of the kind; wheeled is the same at a higher speed, its contents the thing's children |
| `pair-side-by-side` | none | two, 0.4 m each side | leader | loose | close up | **E9**: places beside or behind by number; single file at a narrow link; the leader slows for the slowest, never stops |
| `rowed-with-passenger` | rower (drive slot), passenger | none | driver | rigid 3 × 1.2 m | at a stop | **E12**: the group is the vehicle; its mover runs on its own kind of region (water, or ground without stairs) |
| `ride-on-track` | one body | none | track | rigid 2 × 1.5 m | at a stop | **N12**: the track is a formula of world time; riders' stored poses never change while it moves; boarding waits for the stop |

**Walking hand in hand (0.135 R1)** is `pair-side-by-side` for a hold of two: the first member to walk leads, and the
other walks to its place, the width of the kind's two stands to the side it stood on, square to the way the leader
last walked, by its own `souls:follow` order with a place beside (`skills::close::Follow::beside`). The place is a
target: a walker more than 1.5 m from it for 2 s lets go (`souls:follow-lost-place`). When the leader goes through a
doorway or up a stair onto another floor, the world walks the other after it by a planned walk, as it walks a follower
along a trail (#7183), and the place is kept again on that floor (#9121). Its leave rule is the hold's:
either member's leave, the other's own walk or act, or a restart (moves are not stored) ends it for both.

**Carrying together** is `carried-load` with every carrier a walker: when a lifted carry's front walks, it leads,
and every other carrier that is not moving on its own (no move, no order of its own) walks with it by its own
`souls:follow` order, keeping its place in the carry's frame as an offset from the front on the plan (parameter 4,
`[x, z]` µm, `skills::close::Follow::at`): the back the carry's span behind the front, a side where it stood at the
lift or take (worldd's `keep_carry_orders`, the engine's `carry_follows`). So one walk moves the crew: separate agents
need not set off within the 0.7 s a 1 m stretch allows.

**The crew turns with its front.** A front's walk that names the carry's heading at its goal (the walk's parameter 3,
`[x, z]`, from the back toward the front: the client's `carry to <crew> <bay> <slot>` and `carry to <crew> the loading
spot` send it, so a load goes into a slot or a bay square), or that goes to a pose of the way a lift found (0.135 R2:
the walker's own end of it within 0.1 m of the walk's goal: the front's point for the front, the back's for the back, none
for a side, #5791), turns the group: each order also names the goal and the place's offset there
(parameter 5, `[goal x, goal z, x, z]`, `Follow::turning`), and the place swings about the front by the share of the way
to the goal the front has walked, keeping its length, at most a jog's pace along its chord (`skills::close::SWING`), so
a large turn on a short walk is a pivot that goes on after the front stops; the carrier is fed its place's own pace, so
it keeps up as the place swings. A walk that ends short of its goal (a granted spot) finishes its turn where the front
stands, the same way. A front's new walk takes the places again when it or the walk before turns the crew; a straight
one keeps them. The turn's sweep is not checked before it starts: each step is C7's check, so a load swung into a post
is set down there (`souls:carry-blocked`). A walk that names no heading and goes to no pose leaves the load turned as it
is.


**Bound while loaded (#5373).** From the lift (or take) until the load rests or is seated, a carrier walks only with
its crew: a walk that names the crew (walk parameter 4, the crew's id: the client's `carry to`) leads it, whoever of
the crew sends it ("the front" above is that leader), and one sent by another member while it goes is already done
(`souls:already-done`). Any other walk or act is refused `in-a-crew`, try `activity:leave`. With the crew's goal
(`F_GOAL`), one who did not open the crew walks it only to within the load's length and 2 m of the goal's slot. The leave
rule is the carry's: a side's leave with the load's crew left closes up, its order cancelled; a carry that breaks off
(`souls:partner-left`, `souls:carriers-apart`, `souls:carry-blocked`) stops the front's walk with that reason and
cancels the walkers' orders, so the whole group stops with one reason. A restart sets the load down (C3) and cancels the
orders.
**Holding a part in its place (#9470).** A crew's holds on a standing part name who is at it, and only those count for
what stands while held. A holder's legs are its own: one that walks out of a grip's reach stays a member of its crew and
holds nothing from its first step (`souls:carry-grips` names who still does). Its hold is taken again when its walk ends
in reach; ended anywhere else, however it ended, it alone is told so (`souls:hold-out-of-reach`, #9552: where to stand,
and in field 7 who holds the part now). Where that point is taken, by somebody or by a thing, it is told the nearest
clear one it still reaches its end from; with none, who stands in its way (field 8). One kept from a member is
`souls:somebody` in either field. Where the part stands only by it, the walk is refused `in-a-crew` and it does not
move: the refusal names who else is in the crew, how far off, and what it can do (wait until that one is back in reach,
step aside for it with its hands still on the part, have another Soul join, or `activity:leave`). So is an order that
gives its legs to another (`souls:follow`, `souls:queue`), and an act whose place is known only as it starts is stopped
there by the same name. A step that keeps its hands on the part is taken.
**On a building's floor (#8784).** A crew's node is a child of the open ground and never changes parent; a carry
offered at a floor is opened there. The carry works in the frame of the floor its carriers stand on (its sweep, its
steps, the boxes it meets read from that floor's own surface, its set-down onto that floor); its node's samples are
written in the open ground's frame. A member's step onto another node (a doorway, a stair's top step) is not taken:
the crew stands, nothing is set down, and the front's walk is refused `souls:crew-held-up` naming the member and both
nodes, with the next step. A walk asked to a point of another floor is not started at all
(`carry-goal-on-another-floor`, naming that floor; `Engine::goal_off_floor`): the crew stands as it stood, told that
its load can be set down or carried to a point of its own floor. Only the goal's floor is read then; the hold at the
step remains for a walk that meets one once it runs. A lift is made with every member on one floor
(`carry-floors-apart` otherwise) and never
on a floor that keeps a course or stands on a node that does (`carry-floor-moves`). The floor of a lift is kept on the
crew's node, so a restart sets a load held on a floor down on that floor. Carrying a load from one floor onto another
is not built, nor is a crew taking a part out of its place on a floor (`crew-on-floor`).

**One frame (#9122).** A carry reads every body in its own frame (the floor it was lifted on): each member where its
step would stand it, whatever node it stands on, and the bodies round it, those on its floor and those on another
node within 1.5 m of its carriers' level (just inside a doorway), each carried into that frame. Positions written on
two nodes are never compared as they are written.

**Handover (#9123).** At the tick every one of a carry's carriers (its ends and its sides) stands on another floor
than the one it works on, the carry is handed over to that floor: its track, the place it was last stopped at, its way
and the outlines it began in are said in the new floor's frame in one transform, so nothing moves in the world; what it
keeps from its carriers (span, sides' places, the hold off them) is no frame's and stays. The floor is kept on its node
at once, so a set-down, a break-off and a restart land on that floor. Not while the node is on a lift's or a
set-down's track. A member's step onto another floor is one the joint may take (a floor that stays put, level with the
crew within 0.25 m), but the door stays held (`souls:crew-held-up`), for a crew's other members cannot follow through
it (#9177, not built): no served crew is split, and none is handed over (`Engine::hand_over` is off).
A load a restart set down (#5665) leaves no walk running: the front's walk, sent again by its gateway after the
restart, is refused (`in-a-crew` while the load goes down, `crew.load-set-down` once it is down), each saying the load
was set down by the world, with `try: activity:leave <crew>`; the crew's own next lift, take, put or set-down ends that.
A crew's set-down whose load would rest on a body outside the crew (its outline where it would lie, each body by its
own class's radius) is refused `edit.would-bury` before the load moves (#7129): the crew keeps holding, and the refusal
names who stands there and the next step (ask them to stand clear, or carry it elsewhere, then `carry:set-down` again).
A member's leave that would break the carry off is judged the same way (#7250), and waits rather than being refused:
where the load would come straight down, a body outside the crew keeps the leave pending and the crew holding; the
leave is asked again each tick and goes through once the place is clear. A side carrier the carry goes on without does
not wait. A carrier a joined build's load needs keeps its hands on it while its leave waits, whatever keeps the load from
coming straight down (#9356).
**A leave that waits has one end, and it is what happened (#9559).** Any crew's leave the world keeps is answered
`accepted` as it is kept and every 10 s from then on: it still stands, and the act's 10 s deadline does not end it. Its
one final answer comes with its end: a receipt once the Soul has left, over a restart too. A request whose own expiry
passes first is refused `intent.expired` in words that say it is still in the crew (and, in a joined build, still holds
its part), and nothing is done for it later; a new request waits again. A leave of an activity the Soul is not in, or of one that
is over, is refused `not-a-member` in words that say so.
In a joined build too, one who leaves and holds a standing part that falls without it lays that part down first, where
there is room at that moment. Only when that is refused does its leave wait while the others brace the part
(`member.leave-bracing`, #9983): enough are there, each place that braces it has a part of its own lying ready or in
their hands, and no standing part is on its way down. Until then the build begins only what braces it, and one whose
hands are free leaves at once. After a minute with nothing in hand between two parts brought in, laying it down is asked
again; refused for ten seconds, the build goes on once more.
Where the plan is being taken apart (#7793) the others go on taking out what hangs in that part, and only that
(`member.leave-unloading`), as long as two of them have their hands free of a standing part. The last of it out, one of
them takes hold of the standing part as well, for it is their next work, and the member goes. As the last move of its
join it steps clear of where that part comes down, of where the others take hold of it, of the way to where it lay and
of where any held part would be laid down by one alone, and its leave's answer says so; with no such ground it is out all
the same.
Where nobody can take the part over, for the others are too few or got nowhere for a minute, the member lays it down
alone beside the assembly once nothing hangs in it any more, and goes. While parts still hang in it and fewer than two
others have their hands free, the leave waits until somebody joins, and says so. Only for this last lay-down what stands
and lies around is read by its own outline, not as a square as wide as it is long; no body and no other part may be in
the way of it. It is one step, from standing to lying, with no motion between. One lay-down of a crew is prepared at a
time.
One who is no carrier and holds a load up on its way between two levels waits as well where too few would hold the load
without it (`member.leave-holding`, #9142): the load goes back with it still holding, and it is out once the crew has
its load again. Where those who hold it up there are gone another way, or the way back stays blocked, the load comes
down from where it is, as after a restart.
Where the load cannot come down where the crew stands, the crew first carries it back to where it lay before it was
taken up, when that is within 4.5 m of where its front stands (one number for every load) and on the floor it carries
on. Before the first step the world checks that place: the whole load at rest there, each holder's standing place and
straight way to it, and the landing as any set-down's is judged; the way is searched off the clock, and meanwhile the
leave is said to wait while the world looks (`member.leave-looking`). The walk is the crew's ordinary carry with every
check of one (`member.leave-carried-back`); the ordinary set-down then puts the load down there and the leave is done.
That is said only while the crew moves: a walk back that stands still for 3 s says so (`member.leave-way-held`).
A crew that is not walked back says why, by the rule's own name, and what would end it: somebody stands where the
load lay (`edit.would-bury`; it is carried back once that place is free), or it would not rest there either (the
set-down's own refusal, such as `carry.unbalanced`). A request that runs out quotes the last of these.
No other place is searched for a leave: with none, or once the way or the place is no longer as checked, the crew holds
as before. In a joined build a crew of two carries its part aside once no leave waits any more (#9242,
[group builds](../../docs/architecture/group-builds-v1.md)); once it lies there, one who asks again leaves at once.
The break-offs the world starts itself are judged the same way (#7259): carriers apart, a blocked step, a
part brought back to carriers who are apart, and a carry found riding after a restart. While a body outside the crew
stands where the load would come down, the carry is kept, its load held where its last sample had it (or where it was
found); it never steps while kept, is judged again each tick, and breaks off as it would have once the place is clear.
Where no ground near has room for it, a walk of its crew ends that: they carry it on, after a restart too once every
place was looked at (#9719). Too few left to carry it are refused the walk and told to leave: the leave is taken at
once, or once every place was looked at, and the load stays where it is held. One who leaves the world waits only for
the rings below, not for the places between them.
A carrier gone from the world (a retire, a Soul whose client is gone) is not kept while its load can come down:
nobody holds its end (#7270). With a body outside the crew where it would land, it is set down on the nearest clear
ground beside: no body in it (its carriers' too), reached straight across at the height it is held without meeting a
fixed box at that height or a body not already under it, searched outward from there in rings 100 mm apart out to the
load's own length; where the rings have none, places between them too, 25 mm apart, a sixteenth of them at each judging
(#9719). It goes across first, then straight down; the world says why and how far aside. With no such ground
it stays where it is, unsupported, judged again each tick, and the world says so by name (`carry.no-clear-ground`); a
last carrier gone leaves it there on the ground, out of the crew. Each time a carry is kept, the world says why on the
crew (`souls:set-down-waiting`: `edit.would-bury`, the break-off it waits on, who stands there, and the leaver for a
leave), again only when who stands there changes. Its members are told, wherever they stand, and so is each one it
names in the way, crew or not, where everybody may see the load (#10083); one in the way, or a leaver, whom any member
may not see is said as `souls:somebody` (#8109, #9552). A load on its way down that stops for a body under it says so
once (`souls:rest-blocked`), with who it is by the same rule (#9563).

**Let down where it can be taken up again (#9142).** A joined build goes on by itself with a load the world has let down,
so a load that a build's crew holds goes first where both who take it up by its ends have room to stand, no higher over
their floor than they carry it, and neither of them at the foot of a ladder or in another way in: straight down if that
is so there, else the nearest such places beside, as far out as
brings the load and the one at its end past what it is over (`carry.no-room-to-take` in `souls:set-down-waiting`, with how
far aside). Where one alone still holds it, after a restart or with another holder gone, and reaches no such place, it goes
to one all the same, past every body there. With no such place it goes down as any other. A load handed up between floors
needs it: it goes in over the build while those below stand still. Whoever holds such a load is said to hold it on its way
down only if they reach it both where it sets off and where it comes to rest; otherwise all let go as it sets off
(`souls:released`), and it comes down by itself.

**Whoever fits hands it up (#9142).** Who of a joined build raises a part from below, and who takes it over above, follows
who joined first, unless those find no place: then others of a different size or height are asked for in their stead. Each
carrier needs the room of its own body on its way, not that of the widest of the crew. The two who raise it have to bring
it as high as the floor above and, where it goes in over their heads, reach it over both, and each of those above has to
reach it from there: how high the others of the build reach does not count. Where nobody of the build fits, it says so
before anybody lifts (`member.nobody-reaches`), with who could make way for one no wider, taller or shorter than most;
where they are too few, how many it takes.

**A part that lies on a floor above is fetched down (#9142).** A part that a joined build could use may lie on one of
its floors: let down there when nobody could take it on, or put there by somebody. Once no part that lies on the ground
does for the place, two of the crew stand under the floor's edge, slide the part out along its length to whichever side is
clear, set it down there, and then carry it to its place as any other. Whoever is up on the build comes down first. While
it cannot be slid out, the build says why (`member.part-above`) and looks again. Two who come to a stop with it on its way
out let it down there and are not asked for it again for ten minutes; others are. Only parts carried by two are fetched.

**Who could not does not go again first (#9142).** Where a crew finds no way to a place with its part, the place is open at
once to as many others of the build, the narrowest and then the lowest of those with nothing in hand, whoever joined
first. Those who had no way make room for them. Where these have no way either, the place is passed over: a minute, then
two, then four at most. The build says what is in the way, and with wide or tall ones in that crew, who
could make way for one no wider or taller than most. With another part in the build, the count starts afresh at
the next try; a wait that is running goes on.
A wide body reaches a part from its edge as far as any, while it holds one too.

**Never rested where it would cut a Soul off (#7353).** Before a load goes down (a set-down asked, a carrier gone, a
break-off, led or not, a member's leave), its landing at each place is judged off the clock by its own guard, as a judge-only part: straight
down, then for a carrier gone the four nearest clear places beside, in order. The crew holds the load meanwhile, and
a last member's leave waits for the answer as it waits for a lowering. A set-down asked that would be refused is
refused by the guard's rule (`edit.would-cut-off`, naming the Soul); with no place clear, a carrier gone takes the
no-clear-ground path above, said the same way. A break-off that stops a led walk (carriers apart, a blocked step)
stops it at once with its reason and words, the load kept held until its landing is judged clear; refused, the crew
keeps holding it, told why, and a walk of the crew carries it on (#7408). The world is not still while a landing is
judged, so its answer is read without another act to wake it. A last carrier retiring while its landing is still
judged leaves nobody to hold it: it comes straight down as before when no body outside the crew is under it. A load
lowered and waiting for its landing's commit is on the walkers' map at once, so nobody walks through it.

**A lift somebody holds up (#11174).** A lift draws its load in to its carriers, and stops short of a body it would
meet until that body has moved (`souls:lift-waiting`). Held up for five seconds, an ordinary crew's lift ends as soon
as one of the crew asks to set the load down: it goes straight down, or on the nearest clear ground beside where
somebody stands, and never on anybody. With no clear ground near, the load stays held: the set-down is refused naming
who stands there (`edit.would-bury`), and it comes down by itself once they have moved. A joined build's lift ends by
itself after a minute: back down the way it came if it went straight up, else as above.

**Too slow to set down (#9464).** After a restart every load found held is kept, and one is set down at a time, the
lowest first, so the world always comes up. A load whose set-down ended the world (the watchdog's note names it) is left
held by the next start, as its crew's node says (`F_LEFT_HELD`: the load, the build, how far that build has got with
it). Its crew's ask or leave tries it once more; if that ends the world too, this build no longer works it out on the
clock unseen, and refuses a set-down asked of it (`carry.set-down-too-long`). A leave is still taken: one of several is
let go at once; the last one's waits, the crew told why (`souls:member-waiting`), and while it does the same work is
done on a copy beside the clock, once a minute. As soon as that is quick the load is set down as any other, its landing
judged as ever, and the leave is done. One that never is keeps its last holder until another build starts, or until that
Soul leaves the world. One load ends the world at most three times under one build (`stalled::MOST_ENDS`). A body that
leaves the world is let go at once, its load left where it is (#7270). `health.json` counts such loads (`left_held`:
`loads`, `for_good` of them, and `trials_late`: trials that have not come back in a minute).

**Held up, not dropped (#5441).** A carrier's place is kept straight from its leader, with no route of its own, so one
whose straight way meets a fixed box (the stand a frame was taken from, a post) is held against it while the leader walks
on. When a carrier is more than half a metre off its place (`engine::HELD_UP`, half of `STRETCH`: an end's distance from
the other against the span at the lift or take, a side's drift from its place) and further off than when the walk began,
the leader's walk stops, refused `souls:crew-held-up`, and the carriers' orders are cancelled (`Engine::held_up`, read in
worldd's `keep_carry_orders`). Nothing is set down: the crew keeps holding its load, and any member may walk it another
way or leave. The refusal names the carrier, how far off its place it is, where it stands and where its place is,
what is in its straight way, and the next step. What is in its way is a thing, else the nearest body there (#8998),
named as the hiding rule allows: a body in a closed container is told as the outermost closed container it is in; with
neither it says `nothing in its way`. The next step is a point a metre or two square to the load either side of the
leader, or back, or one to three metres short of the walk's goal, whose way keeps the load clear of every box and each
carrier clear of every other body, then on. The load's own sweep and, toward a named goal, the whole way on from the
point keep clear of other bodies too: the line between the carriers a body's radius and the load's half width off,
each carrier two body radii (#9011, `engine::sweep_clear`); a body already that near holds a step only if the step or
its sweep brings it nearer. The bodies are those the leader's Soul may see: one in a closed container that keeps it from
that Soul is left out, as a stand is. While the carry lasts, a spot where the crew was held is never told as a point
(within 0.5 m), and a point told before is told again only when no other point is clear. Where the ground's geometry is not read the same search runs with no boxes,
and the words say so (`(clear of bodies; walls here not read)`). When no point is clear, none is told and the next step
is to set the load down (`no point to carry it to is clear; next: carry set-down <crew>`). Past 1 m the carry still breaks off `souls:carriers-apart` as above, with the same
facts in its refusal, where the load was set down and `next: part take <crew> <part>`; its `souls:carry-set-down` adds
fields 4 (the carrier), 5 (how far off its place, µm) and 6 (what is in its way: a thing, a body, or the closed
container a body is in; absent when none).

**Seated parts are in the crew's way (#5571).** A part lower than a step where it lies (a beam, a 2x4, a rail) has no
walk outline of its own, so seated in a slot at knee or chest height it is in no walker's map. A creator's live place
of one, with no boxes given, gives it its kind's bounds as its boxes (#6022, `buildsafe::stand_as_kinds`): the ground
judges them where the part rests, so on the floor it is walked over and seated at a body's height walkers go round it.
The engine reads each part seated in a slot its holder gives a point for, with no boxes of its own or only the bounds box a
live place gives it (boxes a creator gives mean what they say), by its kind's bounds (`engine::Seated`):
each carry step checks the load against them with the rest of its ground's geometry, and a crew walk is held up
(`souls:crew-held-up`, the load still held) when a carrier, looked 0.1 s ahead on its walk (`engine::SEATED_AHEAD`, no
further than the leader's goal), would newly meet one within a body's height. The refusal says `<carrier> would walk
into <part>, seated in <holder>` and names points a metre or two aside whose ways keep bodies and load clear. A carrier
that starts beside or inside a seated part may walk out of it. When the leader's walk names a goal (a slot's mouth, say),
every point named after a hold-up or a `souls:carry-blocked` also leaves the load's way on to that goal clear, the load
turned with the leader as a crew walk turns it (`engine::swing_clear`); besides the points aside, points a metre to
three short of the goal or beside its line are tried. With none such, the points whose step alone is clear are named.


**Others keep apart from a carried load.** The walkers' map learns where a load rests only when it is set down or
seated, so while it is carried it stands among the bodies a walker keeps apart from (`sim::host::Carried`, the route
skill's `Ask::Near`): points across its outline as held, at most 0.4 m apart and drawn in a walker's own space from
its edge, moving with it, so a walker never passes between them and goes round it as round a row of standing bodies.
Its own carriers do not see it.

No task needs a seventh idea: each is one of these with its own data (places, outline, speed, region, stops).

## How holds work today

Paths start in `v2/crates`. Creator edit claims play no role.

* **Hand.** In `sim/src/slots/hands.rs`, `Holding::take`, `put` and `contact` transfer a thing
  into or out of a body slot. A put or accepted give can free it. Another Soul cannot take it.
  Leaving an activity or restarting leaves that parent and slot intact.
* **Crew.** In `worldd/src/engine.rs`, `Engine::act_on` admits Take, Lift, Put and SetDown.
  Naming a goal gives no grip. The carried load rides in the crew's slot. `holds_on` reads the
  grips. `carrier_leaves` can release a spare side carrier. Losing a required carrier calls for
  lowering. In `sim/src/activity/carry/mod.rs`, `Carry::set_down`, `release` and `lower` bring
  the load to rest. A blocked landing can keep it held and Leave pending.
* **Raised but unseated.** In `worldd/src/engine/raise.rs`, `raise_busy` can park a part
  standing in its crew's grip when seating stalls. `member_part` in `worldd/src/steps.rs`
  skips it. A crew member can retry Raise or request Lower through `raise_again`. After restart
  `raise_resumed` turns a recognized interrupted raise into lowering.
* **Seated support.** Put can end a carry while `hold_standing` records continuing grips.
  In `sim/src/structure/mod.rs`, `Assembly::holders` counts started holds and kept shares.
  A share is kept for a holder who went, and ends as its crew takes the part out or lays it down.
  `Assembly::held_up` checks required holders or bracing. `Structure::check` checks the proposed
  change. Only joints declared for that pair count (`Assembly::joint`, `Structure::joint_link`).
* **Joined work.** In `worldd/src/steps.rs`, `Engine::member_builds` assigns workers per pass.
  `build_stations` picks stock and stations. `start_work` excludes competing assignments and
  records the child crew's load and goal under the original joins. Leaving before pickup can
  clear both. Seating or set-down ends the goal. `release_workers` tries safe departures from
  completed children. Direct Join or Accept cannot replace a child holder (`member.join-parent`).
  `holder_leave_step` can try Unseat or Lower under the pending Leave's own intent.
* **Ground.** `Bodies::take_places_by` in `worldd/src/bodies.rs` walks members under their joins.
  `Spots::write_sized` in `sim/src/spots/mod.rs` grants standing places. A grant can lapse on a changed
  or ended order, a blocked route or restart. `Town::spots` in `sim/src/walk/town.rs`
  still accounts for an idle body there. An approach can wait indefinitely.

After 120 world seconds of reported absence, `Away::gone` in `worldd/src/away.rs` triggers
`Engine::gone`. It tries to end memberships without moving bodies. A share or necessary holder
can remain. Online holds have no general deadline. `Engine::restore` rebuilds activities and goals,
`restore_member_leaves` restores pending requests and `Engine::tick` tries to lower riding loads.
In `sim/src/activity/offer.rs`, `Activities::offer`, `renewed` and `lapse` limit one proposal
to five initial lifetimes. Fresh offers get fresh deadlines.

## What would quietly break this

- **A walker made the group's child.** The group would rewrite its pose each step and its mover would fight it.
- **A load in a carrier's hand and in the group.** Two parents: the hand and the frame would each move it.
- **A second steerer.** A leader and a driver, or a member and a track, would each route the frame.
- **A group stored as its own record.** It would disagree with the tree and links it is read from.
- **Per-member transfers at an edge.** A frame half in one zone and half in another.
- **A group that holds a leaver.** Gene's rule: a Soul leaves whenever it chooses.
