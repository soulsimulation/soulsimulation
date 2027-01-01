# Bodies, skills, the host and the hatch

Engine v2 T9 (#2663), contract T9 in [TRUNK.md](TRUNK.md). It fixes what a body is (declared resources), what a skill
is (a claim on them), the one interface a skill touches the world through, and the code hatch's shape. Code:
`v2/crates/replica/src/bodies.rs` and `host.rs`; the built-in skills in `v2/crates/skills`. Fixtures:
`v2/crates/replica/fixtures/bodies/`. Checks: `crates/replica/tests/bodies.rs` and `crates/skills/tests/`. Moving
the real walk behind the interface and handing intents back after a restart (K13, T9b) are not here; running a
hatch (F8) is rule 11. The controller (B1) is summarised under [The controller](#the-controller-b1).

## Bodies and skills

1. **A body's family declares its resources:** each a name and a class from a closed list, 1 locomotion,
   2 manipulator, 3 gaze, 4 voice (a class added later takes the next number; another is `class-unknown`), and for a
   manipulator the body's slot that holds what it holds. There is no fixed body plan: four legs and no hands, two of
   each, a beak. A family is authored as a kind whose owner is `family` (SA-F1, E21), with its resources in a
   meaning section of its entry: section 13, `{1: resources, 2: actions, 3: full model, 4: simple model}` (B13,
   `kinds/body.rs`; `v2/tools/import-body` writes it for a body from the authoring kit);
   `replica` holds it decoded as `{1: name, 2: [{1: name, 2: class, 3: slot}, ...]}`, never an authored or stored
   form. Unknown fields, and two resources of one name, are refused (`not-a-family`, `resource-duplicate`).
   **The default body's family is the world's to say (#5068).** A body that wears no catalogue body takes the
   family the world gives every joining Soul. The world publishes it on its root node, field 146
   (`replica::bodies::F_DEFAULT_FAMILY`): `{1: kind, 2: [{1: name, 2: class, 3: slot}, ...]}`, `kind` the default
   body node's exact pinned kind (`namespace:name@revision`) and the resources as above, so a view reads which slot
   is which hand from the world and never guesses. The world writes it at a start's first tick whenever the root
   does not hold exactly what that start gives bodies (a restart of an unchanged world writes nothing); an edit that
   sets it, whole or in rows, is refused `edit.body-family`. Reading it: a body that wears a catalogue body (field
   32) is described by that body's own hash-bound kind file, first; only a body with no field 32 whose kind is
   exactly `kind` takes these resources (the page: `apps/web/src/v2-engine/source/family-record.ts`).
2. **A skill claims classes or names, never anatomy:** every resource of a class (a walk takes all the legs), any
   one of a class (a carry takes one hand), or one by name (a family's own skill). So one walk runs unchanged on a
   dog and a person.
3. **A skill instance has its claims, what it blocks and what cancels it, and an end that always releases.** It
   blocks classes it does not hold (a sit blocks walking). It names the classes whose claim by a new skill cancels it
   (a new walk ends the old one). However it ends, done, cancelled, refused or failed, it releases all it holds.
4. **Starting is all or none, and every refusal has a name.** For each resource a new skill claims, a running
   instance that holds it or blocks its class gives way if it names that class in what cancels it, and otherwise
   refuses (`resource-held`, `resource-blocked`): cancelling beats blocking. A new skill that blocks a class another
   instance holds cancels that instance the same way, or is refused (`resource-blocked`); a sit never starts under a
   walk that goes on. Each resource is judged on its own: an instance cancelled for one claim still refuses another
   claim on a class it does not give way to. Also `resource-missing` (the family has none) and `instance-duplicate`. Several skills run at
   once on one body when their claims do not meet.
5. **A joint activity claims on several bodies, all or none.** Every body is planned before any starts, so a refusal
   on one body names it and changes no body.
   The activity is a node with one owner (T1), so it survives a restart.
6. **Reach is measured from an effector, which may be a held tool.** A held thing is a child of the hand's slot
   ([world-model.md](world-model.md) rule 2), so it moves with the hand and lengthens it (B12): a move that reaches
   with the hand reaches from the named tip of a tool held in it. Take and put are moves whose contact instant is one
   transfer, a leave and an arrive in one part; a thing's kind says whether it takes one hand or two (section 18,
   `motion`); a body with no hands is refused `take-needs-hands` (B4, `sim::slots`).

## The host and the wall

7. **A skill touches the world through one trait, `Host`, in `replica`:** world time (T5; never a machine's clock),
   its body, reading nodes (its body as of this tick, every other node as of the previous tick, T1), a closed list of
   geometry questions answered in integers (a distance, a point, and the bodies near it: their ids, positions and
   velocities on the node it stands on, as of the previous tick), timers on its body set and cleared (T6 rule 15),
   draws from the world's random numbers, controller inputs (T4's own `ControllerInput`: a velocity in three
   dimensions in the body's frame and a movement mode), a request to be carried across a link by the link's move
   (T4; the controller carries it, its read shows field 40 meanwhile, and a shut door on the way is opened for it by
   the world, the body as the acting Soul, while it stands that tick; in a served world it stands until the door is drawn
   open, which it is before a body that comes walking is there, #11383), and entries of its own node (T6 rule 6:
   generic changes, all or none, with the named event that says what they meant), any other node refused as
   `write-outside-own`, a motion change on its own body refused as `motion-outside-controller` and a reparent of its
   own body as `reparent-outside-controller` (it moves only by controller inputs and crossings). A skill
   is a `Skill`: its shape and a step that returns going, done or failed with a name. The built-in skills use the
   same trait. A skill only asks: the claims it holds are made by the body, so nothing it returns needs sealing.
8. **The wall is a crate boundary, and a scan for what the compiler allows.** Built-in skills live in
   `v2/crates/skills`, which depends on `replica` alone (K14's dependency list holds it there) under
   `#![forbid(unsafe_code)]`. A skill crate that names `sim`'s state does not compile, and neither does one that uses
   `unsafe`, and the crate denies float arithmetic (lane note 4). Safe Rust cannot refuse a `static`, a
   `thread_local!`, `extern crate std` or a clock, so a scan of every source file, by tokens with comments and
   literals blanked, refuses them by name: `skill-reads-clock` (`std::time`, `Instant`, `SystemTime`, `UNIX_EPOCH`),
   `skill-keeps-global`, `skill-reaches-out` (`std::env`, `fs`, `net`, `process`, `thread`), `skill-uses-hash-order`
   (`HashMap`, `HashSet`, `RandomState`), `skill-names-state` (the fixtures' harness) and `skill-allows-unsafe` (a
   crate root without the `forbid`); `use std as` counts as reaching out. A name reached through a re-export or a
   macro gets past a scan of text.
   **The walk's fields (T9b A3).** A walker waiting for a link taken in turns sets field 41 on its own body,
   `[link, distance µm]`, and clears it with `[]`; the world shows field 42 (1) on such a link and field 43, the body
   its owning node lets in, both read with `read(link)`. The owner reads the marks as of the last tick and writes
   its grants; a walker never writes the link. A crossing of a link taken in turns lands only on a spot 315 mm from
   every body, standing there or landing there: the far end's middle, else the nearest free spot along the end that
   the end's span leaves room for; with none free, the crossing is held and the walker asks again each tick. A body
   that comes to stand there while it is under way holds it at the end while it stands there, unless a spot along
   the end is free, for at most 16 s whatever the walker's order; then it lands on the track's end, on the surface,
   and is stepped out of any body's room (#5711), even a walker that ordered itself to stay while held: a step
   out is the lesser harm than leaving the overlap. The ladder asks the bodies there to make way at 5 s and, at its
   END, carries a walker back where it began if that is free, under the same hold. A body staying by its own order
   on a narrow landing (the narrower of the link's two ends) counts against that end's room, so nobody is let in
   toward it (#6263). **Two links to one place (#10258).** The ends of two links can lie nearer each other than two
   bodies' room (the steps on the two sides of a short piece of deck). An ordinary crossing waits while somebody being
   carried over another link lands within 315 mm of where it would land. Whoever stands in the mouth a body is carried
   toward keeps out of it until that one has landed: straight back. Whoever waits at a step also goes aside along the edge
   where straight back leads nowhere (the ground ends, or a body stands there), keeps out of the mouth it landed from
   as well, steps out of the way of a walker let in close by, and makes room for one that has to come out of a mouth;
   at a stair or a doorway a queue stands as before, for there the same rules walled in whoever came out. A step
   between two floors is walked over without turns until it has stood still for 2 s while somebody waited: from then
   until nobody waits for it its walkers go by its turns too (it shows fields 42 and 43), and a turn not used within 2 s
   passes on to the next; so does a direction in which nobody could land for 2 s, when the other can. Neither starts
   the ladder's clocks again: at a step only a walker let in does, and at any other link a direction that changes
   before anybody was let in doesn't, so where somebody stays by each end, those who wait are told. A walk the ladder gave a new route that leads over
   other links and back to the leg's end it left goes on there with the time it had stood. The ladder's make-way asks
   whoever stands beyond the link a walker stands at the end of, whether the walker waits for a turn or not.
   **N10 and N9 (T9c #3127).** The world sets on a walker's body field
   44 (the shoulder turn, no body pushes it: an array of the ids of the still bodies within 1.2 m of it when the turn
   began, staying by their own order or with no walk, which it may squeeze past at one radius and slack while they
   stay still and are more than 3 m from its last goal, E16; every other body and every carried load keeps its whole
   space), field 45 (a new route, `[count, [[x, y, z] or [x, y, z, link],
   ...]]`, walked from its first leg: N10's reroute, or the way to a standing spot N9 granted) and field 46 (1: the
   world walks it out to legal ground, and the walk stands); it shows field 47 (1) on a body standing on its own
   granted spot. Ending a walk by name is the world's: it ends the run. A walk N10 ends `goal-unreachable` with its
   body inside both radii of another (not a crew's member, nor a walk to a place of the same thing) is then stepped
   back out by the least step, up to 2 m, away from where it was going first, at its walking speed in a straight line
   that passes no body nearer than it is or than one radius and slack (as the shoulder turn squeezes past) and that
   its own walk could take on its surface for its size (no wall or fence on the way), keeping its room from where
   bodies the world is carrying land: it stands with the room a walk answered done keeps
   (#5711). The entry is a `souls:step-aside` with the walker as both field 1 and field 3. Field 48 is the queue spot the world assigns
   a body (B7, `[x, y, z]` in its floor's frame). **Crowds (0.133 A2-4).** A wide link is taken in turns too while
   anyone waits for it or is inside it: a walker near it that sees three bodies within 1.5 m of its end marks itself
   waiting (field 41), a body carried across it holds it too (#6719: its line is one track whatever its width), and
   the link shows field 42 until none waits and none is inside. Grants are fair, at any link
   taken in turns: a waiter passed over by later ones twice (six times at a narrow link) goes next. **Round a body at
   rest (#9252).** A walker held by a body standing in its way steps to a point beside it and keeps to that way: on
   from point to point round that body, and round one beside it that closes the next point, while the shortest way on,
   which knows no bodies, leads back into the room one of them keeps, as between a body and a wall. A body is gone
   round once while it stands there; where neither side leads on, the walker is held as before. It keeps to no such way
   round somebody waiting their turn at a link or held in a seat, nor round a carried load. **Giving way (#6775).**
   Two walkers that met head-on (each came toward the other while in the other's sight) and hold each other where neither has a way round (a passage narrower than two bodies' room) and no third body
   is within two rooms of them: the
   higher id stands and sets field 51 on its own body, the id of the one it gives way to (`[]` when it stops); the one
   named passes it one radius and 15 mm off, and the one standing walks on once that one is past, or has stood 20
   ticks without passing, or after 100 ticks in all, and does not give way to that body again while it stays near.
   The world takes the field off when the walk ends, however it ends. A form's walk (a `walk_to` step) reads and
   sets these marks (fields 41, 49 and 51) as a body's own walk does, and reads a link's turns (fields 42 and 43):
   it waits its turn at a narrow place, takes a pass another gives it, and its own marks are on its body for the
   turns and every other walk (#7273). **Letting something by (#4932).** A walker that wants to go on and is kept where it
   stands for half a second because a thing on its way (one that is driven, a bus or a train on its line) needs the ground
   before it shows field 52 on its own body: `{1: that thing, 2: since when, 3: until when at most}`, world time µs. 1 is
   left out where not everybody may be told of that thing, and 3 where no end is known: the thing stands for something else
   and does not know for how long, or looks for another way. It is written again only when one of them changes, and is empty
   once the walker may go on or no longer wants to. While an end is known the walk does not count as making no progress;
   after it, or with none, it climbs and ends as any other. Whoever has a part in an activity does not show it. **Turned to who
   speaks (#12088).** A body that stands free is turned to whoever says a line to it by name, as the two of a give are;
   of two lines in one tick the first turns it, and nothing of it is kept. A walk held near its goal by a body at rest nearer it sets field 49 (1)
   on its own body and is done short of it (a form's walk before a sit, a move or a hand's contact only within 0.3 m of
   its goal, or 0.465 m when a body at rest stands on the goal, so that step still reaches; farther off it stays held, #7261); the world writes its `souls:move-ended` as
   `done.as-near-as-the-crowd-allows` and takes the field off; so does a walk that reached the place it was granted
   off a point it may stand on and reach clear of every doorway and stair while another body has taken the point
   (#5279 follow-up, #5619): that body's granted place is within both bodies' radii of the point (140 mm more unless
   both are standard), even while it is still walking there (once it has arrived, only where it stands on that node),
   or it stands at rest that near it, not carried. Where nobody can stand on the point itself (by a wall or a counter,
   #10036), whoever ends beside that body is done the same way: within 1.5 m of the point, on ground from which its
   walk reaches where that body stands. A body walking past,
   or holding or standing on a place a ring out, has not taken it, and a walk that ends more than 0.4 m short of a
   point nobody has taken ends `walk.stopped-short`. Such an end carries field 7 (how far short, mm) and field 11,
   the body that has taken the point (for a walk held off by a body at rest nearer it with nobody on the point, the
   other body nearest the point, within 1.4 m). A walk to its own granted spot ends so only when a
   body at rest stands on that spot, or once held there past a way round's ticks; its spot is then released. Places
   granted for two points a step apart keep both bodies' radii from each other (#5605), except from a place a crew's
   member holds (or one of two Souls walking hand in hand): the world moves it with its load or keeps it at its grip.
   Two places of one thing keep no room from each other either, as its def spaced them: a walk to a point within a
   loose load's stand places (its ends and sides widened by 150 mm) is to that load's place, and a member's walk to its
   place in an activity (a handshake, holding hands) is to that activity's. A body standing on the ground at rest that
   holds no spot (after a restart, which rebuilds bodies from the log's rows and not their grants; after a walk that
   ended short; born or risen there) counts as holding the place it stands on, by the same rule: no walker is granted
   a spot inside both bodies' radii of it, unless it is in a crew (#5617). A seated body does not, yet.
   **A walk to a clear point (#5592).** A point that is clear ground, that no body holds and that is not kept for
   another body's room, is granted itself when the walk reaches it, however long the walk is, and whether or not it
   goes through doorways. Of bodies sent to it in one tick, the lowest id gets it; the others, and a walk to any
   other point, are given the place that costs least by walk and gap. **What that cost is, in plain words (#5609):**
   the walk to the place, as the engine measures it, plus 3 times the place's straight distance to the point. So a
   Soul sent to a point no body can stand on (inside a bench's clearance, in water) ends on clear ground beside it:
   the nearest such ground, unless reaching it means walking round an obstacle (a pond, a bench, a wall) for 3 m or
   more for each metre nearer; then it stops on its own side. Never on the other side of a wall, though: the place is
   on the point's side of every box 0.8 m high or higher (a wall, a fence, a counter), however long the way round, and
   whether the walk is to a point or to a thing among furniture. Where the rings, 0.7 m apart, have no place within
   1.4 m of the point on that side, the floor there is looked over every 0.1 m before a place farther out is given, so
   a walk to a thing in a small full room ends beside it when a body fits there. When those are
   all taken, the overflow round the point comes next (A2-5, below); a place of it with a wall between is no arrival
   either (out of doors, for a thing in a room). Only when neither gives a place does it stop
   behind a wall, and then the walk is no arrival: it ends `walk.stopped-short` with how far off it stands. A new order
   to the same target looks for the way again, and sees a wall put up since. Crowds are
   served in id order, each body taking the least-cost free place. There is no second step that sends a body farther
   round for a smaller gain. A body that holds another place for that point
   keeps it while the same order is sent again (the world's own resends of a walk); a new order to the point is
   checked once the same way, and the body is given the point if it passes, else keeps its place. A place whose own standing spots its walk reaches are all held overflows (A2-5): the next sent there is granted the
   nearest free standing point round it on the open ground (never in a room), out to 15 m, a body's room from every
   other and joined to the place on foot; it walks there, holds it like any spot (kept across a change of the ground
   while it is still one), and its walk ends `done.as-near-as-the-crowd-allows`. A place the walker cannot reach at
   all, or with no such point within 15 m, is refused `spot-none-free`. A target with no standing place on its 10 rings
   (the middle of a pond wider than they reach) has the rings go on out to 15 m, to the first with one: the walk ends on
   its nearest bank, and only a target with none within 15 m is refused `spot-none-near` (0.133). Both refusals say
   in their words (field 8) what keeps the walker from a place (no ground under it, no place there it can reach on
   foot, no place there free to it; not yet which body or way keeps it off) and what to do next; so do a birth's
   refusals, `birth-off-surface` and `birth-no-free-place` (#5582).
   The open ground reaches as far as its terrain's tiles, whether or not anything stands there (#5582). It is cut in
   16 m squares; a point on a line between two (or within half a millimetre of it, rounded to the millimetre) is
   found on the ground of either square that reaches it, so a body on the ground's far edge, or beside ground taken
   away just past a square's line, stands and walks as anywhere else (#5594). Whatever put it there (a birth, a walk,
   a step aside), the lookup reads only the point. A point with no ground on either side is still refused. A done walk's
   `souls:move-ended` carries field 7: how far from its target the body ended, mm (0 on or inside its area; to a body,
   from that body), which the client gives as `away_m` on the walk's receipt. A walk that ends any other way
   (refused, stopped, replaced, timed out) carries none. **A goal in a doorway or on a stair (#5254).** A point within
   0.7 m of a doorway's or a stair's end, or of its width along its line, is no place a walker stops; a walk sent to
   one is granted the nearest point 0.7 m clear of the passage, so no Soul stands where it narrows a doorway or a stair
   for others (others sent there take the next nearest, a body's room apart), and ends `walk.goal-moved` within 2.8 m of
   the point (farther off, `walk.stopped-short`): field 7 how far, mm, field 9 the thing the passage
   belongs to, field 10 its kind (`doorway`, `stairs`, `ramp`, `ladder` or `step`). A walk to a point off the ground
   ends `walk.goal-moved` when it stands within 0.4 m of it, else `walk.stopped-short` (on the open ground, a point
   with no ground within 0.4 m is refused at the start, below). **A point on the open ground
   (FOR-FABLE 14, the client's `walk x,z`).** A walk to a point of the open ground, its height not read, goes to the
   ground a body may stand on at that point on the plan, the open ground's own (at its terrain's height) or a floor's
   (a deck's top, a room), whichever is nearest the walker's own level, those its walk may reach first: a Soul on
   a deck sent to a point beside a frame's foot climbs down to it; one sent to a point on the deck stays up. A point with no such
   ground under it but some within 0.4 m (in a wall's clearance on a raised floor) is walked to on the level of that
   ground, the floor and not the open ground cut out under it (#5596: the Mars kitchen). **A point where a thing
   stands (#11675)**, a table, a bed or a counter, with no such ground of that storey within 0.4 m, is walked to beside
   that thing: on the storey at the point nearest
   the walker's own height (a table indoors is the room's, not the roof's over it; a bed upstairs is the upper
   floor's for one who is upstairs), at the nearest place to the point the walk may reach, at most 1.5 m from it and
   with no wall (nor a window's sill) and nothing else over 1 m high between. It ends `walk.goal-moved`: field 7 how far from the point,
   mm, field 9 the thing, field 10 `thing`. **A point too close to a wall or to a floor's edge for the walker's size
   (#11757)** is walked to in the same way on the storey the point is on, never on a roof or a floor over it, through
   the wall or over the edge; its end says how far from the point (field 7) and names no thing. A walk that names its
   floor goes to that floor. **A walk whose goal is known to be on the open ground (#11941)** ends on the ground, however
   high the walker stands: after one it follows, to its place in an activity or at a seat. Any other point with no such
   ground under it and none within 0.4 m is refused `walk.no-ground-there`, naming the nearest point the walker may
   stand on and reach on the spot tables' rings out to 7 m, or that there is none; a point in a doorway's or a
   stair's clearance is moved out of it as above.
9. **What survives a restart is the log.** Nodes and links survive, so a joint activity and a moving group do. A
   skill in progress is not stored: on a restart each active intent is handed to its skill again, or ended with a
   named reason (K13, `sim::host::restart`). A body is logged where it stands, never mid-crossing: while it is carried across a
   link its row keeps where it last stood. **Every body a restart starts stands at a point it may stand on, and its
   next move is answered from there.** A logged body where it may not stand (an older log, a kill mid-climb out of a
   seat, an edit since) is resumed by one rule, in order: carried on along a clean way, never through a cut, to where
   the step off or the climb out it was in the middle of was going (#10249), else to the nearest landing or the floor's
   nearest legal point (`climb-out`, `resume-nearest`), its height kept and no faster up or
   down than a walk climbs (`slots::step_down_track`), so a body logged over its floor but more than 35 mm above it
   (killed during a step down from a raised standing slot, #5695) is carried on down to the floor under it
   (`climb-out`), never set down at once; a body logged over its floor but more than 35 mm below it (its ground
   corrected since the log was written, as #5984 raised dry ground beside water, #5993) is placed on it at once and
   named (`resume-lifted`, from the height the log had to the one it stands at); a body off its floor over no seat it
   could be climbing out of (inside a thing's boxes, as a load set down where it stood) is never moved by the restart:
   it is left where the log had it and named (`resume-overlap`, #7129), held until its own next walk, which first
   walks it out at walking speed (the ladder's last rung: to the nearest point it may stand on that is out of every
   sealed pocket, at least a body's room from every other body and from where another walk-out or step aside is
   going, by a straight line that leaves only the cut it stands in and never crosses ground it may stand on into
   another; with none within 5 m it waits, held, and is asked again a second later, #7145); else, near a seat, seated again in the seat it was
   climbing out of when that seat is free and, moving with a cabin, at the stop it is by (`resume-seated`,
   `resume-seated-other`); else, still near a seat, placed at once at its floor's nearest legal point at least a body's width from every
   other body there (`resume-placed`). A body logged seated whose seat is still there sits in it again; with its seat
   taken it stands at the seat's stand point, or the nearest legal point to it (`resume-stood`). A body that cannot be
   placed on its own ground at all (its floor or seat gone, no legal point on it) is placed at the world's entry, where
   Souls are born (`resume-entry`). A legal point or a landing here is never ground sealed off from the main ground:
   dry ground no walk from the world's entry reaches, read on the map for the body's own size
   (`sim::mover::Floors::sealed`). A body logged in such a pocket is placed out of it; with no entry known, no ground
   is sealed. None is silent:
   each is an entry on the body, `souls:restarted` (fields 1 body, 2 how, 3 node, 4 from, in the frame the log had it
   in, 5 to), written with the first tick, which its Soul's client
   reads as it reads the ladder's; the next row heals the log. Left out, by name, while the others start: only a body
   with no recorded build, or one whose ground holds no legal point for its build at all (a world with no ground).
   One bad row never leaves a world refusing every move.
   A load a restart finds riding its carry is set down where it was (`souls:carry-set-down`, why
   `souls:world-restarted`), and its crew's node says so (`sim::activity::carry::F_SET_DOWN`, #5665) until the crew
   holds anything again or its own lift, take, put or set-down runs. A walk that still names that crew, sent before the restart or after, is refused, never walked
   as its Soul's own: `in-a-crew` while the load goes down, `crew.load-set-down` once it is down, each saying the load
   was set down, with `activity:leave <crew>` as the next step.

## The controller (B1)

The controller (`v2/crates/sim/src/controller`, B1 #2680) is the only way a body is moved or posed: it holds each
body's mover state and is the one caller of the mover. It also carries a body across a link along the link's line
(T9b #3120, `sim::host::carry`), and answers a dry run (what one step would do to a copy, moving nothing) for the
world's geometry answers. By its own rule, with no driver, it carries a body found on illegal ground to the nearest
legal point (N10's walk-out, T9c #3127). Skills run on its bodies through `sim::host::Runner`, a tick at a time; N7's
`Crowd` is retired (T9c). A driver is a claim
made by rule 4's rules, so a second driver asking for a held resource is refused by name and the first driver's input
stands. A driver is a skill, its staged inputs handed on by `sim::host::hand_on` under its run's driver, or a script
(`v2/tools/body-script`). One input type serves every family: velocity and mode (T4), facing and stance, set only by
the driver holding all the body's locomotion, and one move per resource, set by that resource's driver; anything else
is `resource-not-held` or `resource-missing`. An unheld resource gets the neutral input (still, hands down, facing
kept), which never moves a body. An input is logged only when it changes.

**A body stands the way it came.** One that walked stops facing the way of its last step (of a millimetre or more), as
whoever watched saw it go: the page draws a standing body the way of its last step too, down to the same millimetre. It
is a facing input as any other, written by the controller itself with the stop: the stop's own record carries it, and
none is added. A turn made since its last step wins (a hold, a form's stand point), and so do a seat and a glide, which
have no way; a walk that ends at a thing or another Soul turns to it from there. A restart reads each body's facing back
and turns nobody.

Gaze and voice (B11 #2742). Where a body looks is part of its input (a node, a point or ahead, record field 8), set
by the driver holding its gaze and logged when it changes. Its voice carries one utterance at a time: a new one
replaces the one under way or waits behind it, by the intent's `replace`, and lasts its length from its words, one
timer. The world writes each as `souls:said {1: {21: words}, 2: reach mm, 3: [hearer, ...], 4: length µs}` in an
entry whose audience says who may read it ([audience.md](audience.md) rule 4, `replica::speech`). Its hearers are
resolved when it is written and recorded (`sim::speech`): for ordinary talk, the Souls whose interest set (R4) holds
the speaker, found from the bodies within the set's leave distance, never a scan. So a body walks, carries and talks
at once, each under its own driver. Each tick the world brings the interest sets up to date after the controller's step and
writes the utterances it started (`sim::speech::heard`, #3231); the view tier addresses each utterance's entry to the
subscriptions that follow one of its recorded hearers, and to no other.

## Moves (B2)

A move (`v2/crates/replica/src/moves.rs`, B2 #2681) is data: its claims, blocks and cancels in rule 2 to 4's terms,
named phases in µs (a phase includes its start and excludes its end; contact is the instant the first phase ends), an
effector (the body, the resource it holds, or a named point of the thing held), a reach in µm (at most 700 mm) and a
contact point by name. Fixtures: `v2/crates/replica/fixtures/moves/`. `v2/crates/sim/src/moves` runs it: the reach is
asked of the geometry first (`out-of-reach` with the distance), the claim is a controller driver with the move set on
each resource it holds, and each phase end is one timer in K9's due list. Nothing polls; a later claim that takes the
move's resources cancels it at its next phase end (`claim-taken`). worldd measures a thing where the world's tree has
it as committed, up to the floor under it, from the point of each slot it stands in (#4120): a thing made into a slot
or set down a tick ago is reached where it is, not where the walkers' town last saw it (the town takes only parts that
change its ground), and a form's approach to a thing in a slot walks to the slot's point, not its holder's origin.

**Aimed moves** (0.134 B1). A move that touches nothing says so with the effector `aim` (`{1: 4}`): a point, a wave, a
nod, a bow and a look aim at their target instead of reaching it. An aimed move that takes one hand takes the free hand
on its target's side (P4e, `Reach::side`): worldd compares the body's forward (its facing turning +x; in a slot, the
thing's +z turned by the slot's own yaw, the way it faces) with the line to the thing it aims at; within about 10° of straight ahead or behind,
for a body in a slot of a thing whose entry has a `ride` (a thing with only a `vehicle` is not excluded), or when a
running move holds that hand (a thing carried in it does not), it takes the first free hand as before. A one-hand move
that reaches with its hand (`hand`) and whose content names a hand as its `contact` (a handshake, a high five and a
fist bump name `hand_right`, holding hands `hand_left`), started by a form or an activity's role, takes that hand of its
own when no running move holds it and it holds nothing; else the first free, then an empty one as below (with both
hands full, the first free as before). A move whose content names no hand (a
hug's `chest`) takes the first free hand. The record's `limbs` name the hand, and the page raises that arm. **An empty hand first** (#5608): a move a form or an activity's role starts that
claims one hand and reaches with it or aims it (`hand`, `aim`), when the hand it would get holds something, is given a
hand that holds nothing (`free_hands`: a two-handed thing fills both) and that no running move holds, the one on its
target's side first, if the move is accepted so; else the hand it gets as above. A move whose form needs a thing in
the hand (a `hand` need that `holds` a kind, or `held_by_actor`: a planter's `pour` from the can, a book slid back), a
move at a thing the body holds (a `consume`), a move from a held tool's tip and a move from a named held point
(`HeldPoint`) are not steered, and a hand an activity holds (a crew's carry) stays the activity's. An aimed move has no contact, and its reach is the
target's distance, as the geometry measures it, up to `AIM_MOST` (20 m). The two ends of a
distance are always read in one frame (#11715): the body's floor's when that floor reaches the thing, else the
world's, with every turn and course on the way up. A touch at what stands on another floor counts only where a
doorway or stair joins the two there; past a shut wall or a storey it is refused with the true distance. Every other move touches, and its reach
stays at most `REACH_MOST` (700 mm), so a hand still reaches no farther than an arm. Within 20 m distance alone is
checked; a wall between does not block an aim. Beyond it, up to `SIGHT` (60 m, the client's sight), an aim at a thing
the body sees is made from afar (#5063): the geometry's `Reach::seen` says so (worldd: the thing stands on the floor
the body stands on, the open ground or its own storey, found where it stands, not by what holds it in the tree), and the act's `souls:act-ended` carries its words in field 8
(`look: from afar, 30000 mm to <id>, reach 20000 mm`), which the client gives as `from_afar` on the act's receipt (and
`act --wait`'s answer). Field 8 of an act that is done also says that nothing was needed, when what it was to fill was full
already (#11753). A thing inside a building
seen from outside it (or the reverse), on another storey or past 60 m is refused `out-of-reach`, its words adding `not
in sight` or `sight 60000 mm`; one in a closed container is refused without its distance or its name (#4339). On the
open ground a building standing between the two is not checked yet. A form's move toward its thing turns the standing
body to face it first (worldd's `face_to`), near or far; the page draws that turn and the move's pose.

## Postures and seats (B3)

`v2/crates/sim/src/slots` (B3 #2682) seats bodies. A seat is one slot of a thing, with its kind's data
(`replica::moves::Place`, fixture `v2/crates/replica/fixtures/seats/`): the slot's height above the floor, taken from
the model geometry, and a point to stand at. Sitting and lying are moves (`sit.diag`, `lie.diag`). At a move's contact
instant the controller hands the body from the floor into the slot (`Controller::slot_in`, T4's hand-off from mover to
slot) with the stance the request named. Postures are the controller's stance input: stand, sit, lie. Rising
(`rise.diag`) is the reverse: at contact the body is handed back onto the floor where it sat (`Controller::stand`).

Neither is a jump (P4d). Over the sit's start-up the world glides the body from where it stands onto its place in the
seat (`Controller::glide`: a short straight move of the root by a time, eased `u²(3 - 2u)`, with no driver), so
contact finds it there; from the rise's contact it glides it to the stand point over `slots::STEP_OFF` (0.6 s, as
long as a sit's lowering), or for a longer step 1.5 times as long as a walk takes over it, so at its fastest it moves
at a walk (`slots::step_off_time`, #6823: a boat's seat and the bank it is boarded from; #9030), outlasting the rise's move: a walk asked meanwhile waits for the landing.
A seat far below or above the floor it is taken from (a boat's bench below its jetty, #11089) is gone down or up to on
the way, no faster than a walk climbs (`slots::climb_glide`), so the start-up or the step off lasts as long as the
longer of the two; each glide ends or begins where the feet are on the seat: at its thing's foot, or
`slots::LEGS_HANG` below a higher seat. Where the floor ends on the way down to a seat more than a step below it, the
way goes level to the floor's rim first and then down, and comes back by the same rim (`slots::rim`), so nobody sinks
into a deck. The feet's support stays the floor throughout. Each glide's line is a way out, as a climb out's is; where it is not (a chair
pushed under a table) the body is handed over at contact as before. A body that stood in a standing slot (its point
is where the feet are, perhaps raised: a lectern 100 mm, a phone box 120 mm, a stage 940 mm) is neither glided nor
handed over at once (#5669): at the rise's contact it is on the floor's frame at the slot's point, its height kept,
and the world carries it to the stand point at walking speed and no faster up or down than a walk climbs the
steepest ground (`slots::step_down_track`, `slots::CLIMB_RATE`): at most 70 mm sideways and 35 mm up or down a tick.
While its line is over the floor's cut (its thing's own boxes, the solids a thing is registered with) it keeps the
slot's height, and it comes down only where the line first stands on the floor, so it never sinks into a collider.
With no way out along that line it climbs out by the same carry, else it stays in its slot, refused `off-surface`.
A form's rise (#7472) asks that first without moving anything (`Slots::way_out`). With no way out, it does not start:
the body stays held standing in its place. The run waits, named once on its receipt (`souls:way-out-blocked`; field 8
says what is in the way). It is due by its intent's expiry, and steps out once a spot clears. A form that is not a
leave waits the same way, and its act ends `act.timed-out` if no spot clears. A gateway rise is unchanged.
A leave of a place alone (a rise, the actor handed `here`, no link written: a wardrobe's or a phone box's
`step_out`) asked by a body that holds no place of the thing is refused `not-in-place` (#7485), with nothing written.
If that body's own run is still on its way into a place of the thing (a sit still to come), the leave stops that run
as a cancel does, and is accepted with nothing more written (#7494). If its own run on the thing goes into no place,
the refusal's words say to cancel that run. A
stage whose entry gives no solids (only `geometry.bounds_mm`) has no cut under it, so its step down is one straight
line through its drawn deck: steps or a ramp are content. A place reached by a line of holds (its slot's `holds_mm`, #7373: a stepladder's top, a bunk's upper berth) is
climbed instead (`slots::holds`): the sit, lie or stand glides the body from where it stands through each hold in turn
into its place, never straight across, the start-up long enough that no tick moves it more than 35 mm along the line;
the rise hands it onto the floor's frame at its place and carries it back down the holds to its stand point at that
rate. A cut climb comes back down the holds below it. A line may name **grips** (`grips_mm`, #7525): points only the
hands hold, never stood on or passed through (a ladder's rails above its top rung, a bunk's guard rail). Each lies on
the thing and at least 150 mm from the line the feet take (the stand point, each hold, the place); a nearer one is in
the body's path and refused `kind.grip-in-path`. Each is reached: some point the feet take is 600 to 1400 mm below it
(a standard body's hand band) and within 500 mm across of it, else it is refused `kind.grip-out-of-reach`. Each climb's move record carries field 11, the line (each hold's
point, then each grip's, then the place's, in one node's frame) and its contacts (`[at, limb, hold]`: a leg on each
hold as the feet reach it, never a grip; a hand on the highest free hold or grip in its band over the feet, 600 to
1400 mm for the standard 1.75 m body and scaled by height (#7502), a grip only within 500 mm across of the feet's
point (scaled the same way), two hands sharing a grip when no free point is in
reach; a hand whose point leaves the band moves to one in it, and lets go when none is in it, so near the top of a
line with no grips the hands are free; `[at, limb]` lets go),
so the page puts hands and feet where the world says. A ladder link is climbed the same way (#5563, `links::climb`,
`worldd::climbs`): the tick a body steps onto it, the record `souls:climb` is written with the ladder's rungs as the
line. A saved row uses its recorded holds. Only a missing field can take the current entry's `holds_mm`, and only
from one matching ladder (#9283). An empty list keeps the default spacing of 250 mm up and then each 350 mm.
The foot comes first and the landing last,
and the contacts for the whole way, since the world carries the body at one speed. It is written again only when that
turns out otherwise: held up (every limb stays on its rung), going on, or off the ladder before it lands (the same
start, cut short, every limb let go), or a hand filled or emptied. In either climb a hand that holds something, or that
a carry's grip takes, is given no hold (#9282, `Controller::climbing_hands`, from the world's tree before each step):
the other hand climbs alone, or the feet do. Its reach is its lowest hold's. While a body climbs down, its thing is in use (a take is
refused `thing-occupied`, a god edit refused). A restart that finds a body on a line of holds, part-way up or down
it (`Slots::line_at`), carries it down each hold below it to the foot (`Slots::resume_on_holds`, from `Bodies::begin`),
never straight down through the thing; its `souls:restarted` entry, `resume-holds`, carries the line and the contacts
as field 6. With the foot taken (another body within the pair's least distance of where it would land) or blocked (no
floor there), it is never brought down into them (#7478): it is held on the line's lowest point clear of every other
body (a hold, or the place while free), its entry named `holds-foot-taken` or `holds-foot-blocked` with the line and
contacts, and it comes down the holds, `resume-holds` again, on the first tick the foot is clear. Getting on is its mirror (#5695): a body handed in
standing to a place more than 35 mm above it (`slots::RESUME_ABOVE`) rises with its glide to the place's height, and
the move's start-up, so its contact and the hand-in, lasts at least `slots::climb_glide` (2.05 s for 940 mm), so no
tick lifts it more than 35 mm; a hand-in cut part-way up glides it back down as slowly. A sit (not a lie) turns the body the way the seat
faces at its start (a body faces along its own +x, so its facing is the seat's turned a quarter,
`PlaceAt::sat_facing`), a form's walk to a sit ends with the body's back to the seat, and a body stood up from a sit
faces that way too. A seat faces its thing's +z turned by the slot's own `yaw_mdeg` (`PlaceAt::front`, #9310), read from
the slots field the thing carries, else from its entry (`replica::kinds::defined::slot_yaw`): the row the page faces a
sitter by. So a seat on another side of its thing (a card table's far seats, a drummer's stool) names the turn that
faces it in. The turn is the front's alone: the stand point and a slot's other places stay in the thing's axes, and a
body in a slot is held in those axes too, its pose without the slot's turn, which the page adds. A sit cut before contact (a walk took its legs) glides the body back to where its glide began.
Each sit, lie and rise is written as a `souls:form-move` record (the move, the seat's thing as its target, its start
and phase ends), and again with how it ended when it is cut short, so a viewer plays its clip over the world's time.

- **Reserved at commit.** One tick's requests are taken together and ordered by a stable key: the body's id, then the
  seat's. The first takes the seat. Each later request is refused `place-taken`, and the refusal names the holder. The
  hold is keyed by the seat's thing, so finding the holder is one lookup, never a scan.
- **A sit keeps clear of other bodies** (P4e). Another body on the seat's floor, nearer the seat's place than the
  sitter (at the same distance, a lower id, so two side by side never refuse each other for good), standing still
  within the landing room (315 mm, `controller::LANDING_ROOM`) of the line from the sitter to its place is in its way.
  The sit, lie or standing slot then waits (#8853): it is held and asked again each tick, nothing reserved and nothing
  moved, for at most 60 s from the first tick the way was found so taken (`forms::WAY_WAIT`), whatever that body does
  next. The one who waits is told once in its receipt (`souls:place-way-waits`; field 8 names the thing and the body
  and says the sit starts by itself), and again only when the body in the way changes. A sit whose cabin is not at a
  ride's platform yet waits there and is told the same way, once, with the seconds until it comes (#11813). Each body
  the wait names is told once by `souls:make-way`, written on the one who waits: 1 who waits, 2 its intent, 3 the still body, 4 the
  thing, 5 until (world time, µs), 6 the place the line runs to (#8941: `{1: floor, 2: [x, y, z] µm in its frame}`,
  a place to stand's value without `again`; left out when that floor or the thing is a closed container or in
  one, `Closed::holds`, and field 4 too when the thing is), so its Soul steps off
  that line. The world moves nobody. One held off its place farther out, out of the sit's reach, walks on to it by
  itself for as long (#10315); held twice by the same still body with less than 0.25 m gained between, its next walk
  goes round that body and comes to the same place from another side, once, where the dry floor has such a way at most
  14.4 m long (#11717: only while that body is the only one near it; in a thicker crowd it waits as before). At the bound the request is refused `place-way-taken`,
  naming the body then in the way. A queue's head keeps its own wait (`souls:order-waits`), and the still body is
  told by the same `souls:make-way`, 5 being its order's expiry, the head's longest wait (#8995). With either body
  kept from the other by a closed kind's rule (read in the world's tree as it is now) no `souls:make-way` is
  written, and the words say "somebody", those of the
  `place-way-taken` at the bound too. A form whose sit so waits holds its thing while it waits; another's form refused
  for it (`thing-reserved`) is told for how long at most, in plain seconds ("is held by <holder> for at most N s more,
  while its sit waits on a body in its way; next: ask again then, or once it is free").
  A restart resumes no wait. One moving across that line (a
  glide or a carry in progress, or any velocity: a walk) holds the request in place the same way, unanswered
  (`slots::WAY_CROSSING`, `place-way-crossing`, asked again each tick by the gateway's sits and a form's sit step, and
  ended `left` if the Soul leaves meanwhile), until the line is clear; if it stops in the way it is standing still, and
  the wait above begins. A walker paused for a tick counts as still. The room is round both ends of the line, so a body standing
within it behind or beside the seat's place is in the way too. A crossing alone adds no timeout. A sit beyond the move's reach is refused
  `out-of-reach` by the move, never for its way, and boarding a cabin at its stop is never judged for the way. A
  gateway's bare sit or lie beyond its reach (on a thing whose entry has no walk-then-sit form of its own) first walks,
  under its own intent, to its place's stand point, as a form's sit walks to its seat, and is asked again where that
  walk ends; refused `out-of-reach` then, it is answered so (#7253). That walk is watched as a gateway walk is: its
  act is due at its route's own deadline, and it is answered in progress once planned. A form's walk to a place that
  the crowd ended short of it (field 49), out of the place's reach, ends nothing yet (#10315): the Soul stands a
  second, its way is planned again from there, and it walks on until it is in its place or leaves, also where that later
  way stalls. No new way is begun later than 60 s after the first time (`forms::WAY_WAIT`); the last one walks to its
  end, and the place's own refusal is the answer. What its act needs of the thing is asked again at the end of each way.
  Meanwhile it keeps its place, and holds off no other act of the thing but one that carries it off or removes it. A run that holds its thing whole does not wait
  so, and a first way that stalls ends the act `walk.blocked`, as every walk. A
  queue's head is not offered its freed seat while its sit would be refused for its way (the head before it just
  risen onto the stand point): it waits at the head of its line, legs held, logs `souls:order-waits` with that refusal
  (its name as `souls:place-way-taken` or `souls:place-way-crossing`: before #9020 the bare name was refused by the
  world, and the entry and its make-way were never written) when the reason changes (its last reason, for the log), and is offered the seat once the way is clear
  (`Slots::way_refused`). That entry and the head's `souls:order-take` are public and logged, so where the thing is a
  closed container or in one they name it nowhere, by the make-way's rule: field 2 is left out of both, and the wait's
  words begin with who is in the way (#9020). The order's own record (`souls:order`), which a restart reads the order
  back from, names its thing in field 3 and in its intent (field 6). Where the thing is such a container, or is in one, the record is
  for the queueing body alone, as an act's words are, and the world's log keeps it whole (#9055). A thing carried into
  such a container while a queue for it is open, where the container's audience leaves out the queueing Soul, is gone
  for that Soul: its queue ends `souls:order-target-gone`, as for a thing taken away. A queue whose Soul sees in
  follows the same rule as sitting there directly (#3915): to sit or lie there it ends `souls:place-out-of-sight`, and
  one that only stands in line goes on. Either way, every entry an order writes once its target may not be named (its
  waits, make-ways, take and end) is for its body alone, as the record is, so no public entry ties the thing to the
  container (#9076).
- **Who is sent an order's entries (#9143).** An order's record, its place in a line, its offer and its end
  (`sim::orders::TO_ITS_SOUL`) are written on its body, change nothing and name the order, not a body, in field 1.
  The view tier sends these to that body's own Soul and to no other, however near (`worldd::views::subscription`,
  rules 2 and 5): what a Soul asked for and waits for is its own affair. They go in the queue of things addressed to
  one Soul, so they arrive once at every level of its view, a crowd's lowered one included (#9271), and name a thing in
  a closed container only where that container shows it to this Soul. They stay in the public log where their audience
  is everyone. An order's inputs and waits are in the log only. A make-way names the body it asks and goes to
  those near, as before.
- **A line for a role (#9143).** `souls:queue` also waits for a role that is full: parameter 1 is then an act the
  world does not commit itself (any verb but a slot's sit or lie, here the role's own join), parameter 2 the role's
  link as the tree names it (`<namespace>:<link>`) and parameter 3 how many the link takes; both are checked against
  the thing's entry at intake (`order-queue-role`), and an act of that sort without them is refused
  `order-queue-act`. The thing needs a place, as any queue's does: the line stands back from its lowest place's stand
  point. Each body of the line is told its place when it joins and when it changes (`souls:order-place`,
  `{1: order, 2: place}`, 1 the head), for everyone, as its other entries are. The role has room when fewer hold its
  link than it takes and, where the thing has places, one is free; the world reads that from its tree each tick for
  the things that have such a line. With room, the head is offered the act where it stands: `souls:order-take` with
  the act and field 5, the world time the offer stands until (20 s, `sim::orders::OFFER`, or the order's expiry). It
  is offered once; an offer withdrawn because the room went is made anew. The head's own act takes the role by the
  ordinary path: when it arrives, the order ends `souls:done` and the role is kept for that body until its link is
  seen or 20 s have passed, and nobody behind it is offered meanwhile. A head whose act is then refused for another
  reason (a need of the form unmet) has used its turn: its order has ended, and to wait again it sends a new
  `souls:queue` and stands at the back. A head that sends nothing is ended
  `souls:order-offer-lapsed` when the offer ends, and the next is the head: it costs the line that long and no more.
  While others wait, an act that would take the role (a form whose effects link it from its actor) is refused
  `place-line-waits` to any body that is not the offered head or the one the role is kept for, in the line or not,
  unless the role has more room than those waiting; nothing is said of who waits at a thing kept from the asker.
  Leaving the line is as for any order: a cancel, a walk or any act that takes the legs ends it at once, and those
  behind move up and are told. A body whose Soul's client has been away `GONE_AFTER` is taken out too
  (`souls:order-away`), wherever it stands in the line. One thing has one line, for one role or for its seat: another is refused
  `order-line-role`. A restart reads the orders back and offers anew; a role being kept at that moment is not
  (the entry's own `most` still holds). Tests: `sim::orders::tests::i9143_*`, `worldd/tests/acts/line_role.rs`.
- **A seat above standing reach is refused** `place-out-of-reach`. Its height alone is compared with the body's
  standing reach: 2.06 m for the standard 1.75 m body, scaled by the admitted build's height, unscaled for a hovering
  body (`sim::slots::standing_reach`, today's SEATDEF). The move's own reach is horizontal, to the seat's stand point.
- **A seated body has no timer and no mover.** A driver with no timer holds its legs and its stance, and the
  controller keeps it apart from the bodies it steps, so a tick never visits it. A form's move made from a seat
  (`seated` in `content/moves`: a stretch, a slump) by a body in a slot leaves the legs to the slot: it neither claims
  nor blocks them, so the seat's hold never refuses it `resource-held` (#4143). A body the slot holds standing
  (handed in on its feet, `Stance::Stand`, once it is in the slot) makes any move so (a move changes no place and no support): its legs stay the slot's, so it
  stays on its point and standing (#5430: a speaker at a lectern gestures, a Soul on a floor's place dances). A move
  done on the ground (`ground` in `content/moves`: push-ups, sit-ups, stargazing, yoga) is refused it
  `move-needs-ground`, the move and the slot's thing in its words (#5729): the slot keeps it on its feet. One marked `lying` as well (sit-ups, stargazing) is made by a body lying in a slot, on a
  bench or in a hammock, its legs the slot's; a body that sits is refused it `resource-held`. On open ground
  or a floor, not in a slot, it makes them as any move, on ground that is free: as long as the body is tall and as wide
  as it is, with nobody else and no thing in it (#11864, `sim::forms::free_ground`). Where that is not free the body turns,
  or walks at most 3 m by a walk of its own act; with no such place it is refused `no-free-ground`. An act of its own that
  ends in a posture on the ground (`sit`, `kneel`, `lie`) does the same before it ends. A form
  whose last walk is to the standing slot it hands the actor into, followed only by moves with no point and pauses,
  is handed in right after that walk, before its moves; its effect lands at that hand-off, and its run holds only that
  slot, not the whole thing (#5873: each dancer's turn holds its own spot, so several dance at once). A standing slot
  of several places (E16, its `most` above one, its places a grid `apart_mm` apart: a dance floor's one slot of 120)
  is taken where the body walked to: a form's walk to it aims at the walker's own place (the slot's free places, lowest
  first, to its walkers by body id, `worldd` `Acts::with`), and the hand-off takes the free place nearest the body
  (`sim::slots` `take`, #5883); a seat or bed of several places keeps the lowest free one. This is
  wider on purpose: a ground move (push-ups, yoga) is made there too, and the page drawing it lying down at the slot's
  point is a known stand-in until moves say in their data which ones lie on the ground. Every
  other move that claims the legs (a jump, a bow) by a body held sitting or lying is still refused `resource-held`
  there: a gateway sit writes no `posture`, so a form's posture need alone would not stop it. A rise during a seated stretch does not cancel the stretch, which holds no
  leg; it plays out its hand phases. A form at another thing that walks (the lamp across the room, asked from the
  sofa) rises from the seat first (`Forms::open`), once settled in it, unless the seat's thing moves (a ride, a boat):
  its rides are left by their own forms. A take of a thing within reach of the seat is done from the seat. A gateway
  walk (`<ns>:walk`) asked while seated is still refused `resource-held`; the client's answer offers the rise.
- **The engine releases the seat, never the skill.** It does so when the holder rises (at the rise's contact), and
  when the sit is cancelled before contact by a later claim on its legs.
- **Never stuck.** A later claim on the legs can cancel a sit after contact, or a rise before contact. The body is
  then handed back onto the floor at the stand point, under the new claim's driver, and the seat is released. Left in
  the slot, it would be stuck, because a tick never steps a body in a slot.
- **Climbing out** (E11d). A rise whose stand point, and the short search out from it (the body's own radius), are
  all off the floor (a boat moored with its stand point's side away from the bank, the floor changed under a seat)
  climbs out instead (`slots::climb_point`): to the thing's other stand points first, then the nearest floor within
  3 m of the seat (`CLIMB_BOUND`). A target is a dry floor point within a step's height (220 mm) of the seat's own
  floor, with no body standing within the landing room (315 mm). The straight line from the seat to it may pass off
  the floor only over water or wading ground (`Floors::wet`, the map's wet pieces) or over the seat's thing's own
  boxes (`Slots::footprint`, given by `worldd` from the tree), and once on the floor it stays on it. So it never
  crosses a wall, a fence, a box or another hull. At the rise's contact the body is handed onto the floor's frame at
  the seat's point, and the world carries it along that line at walking speed, as N10's walk-out does, waiting at the
  end while someone stands there (#4215). It never appears there. The climb is named `climb-out`
  (`slots::ClimbOut`), and the rise's run goes on once the body stands on the floor. With no such floor the rise ends
  `off-surface` at contact. The body is not stuck: it stays seated with its seat held, does what a seated body does,
  leaves the world as one does, and rises once there is floor near again. A restart that finds a body off its floor (killed mid-climb) places it where it was and
  never refuses it, so one body never stops the others starting (`Slots::resume`). It goes on
  along the line of the step off or climb out it was on, out of the places of the things it is over, when the rest of
  that line is a way out with no body standing too near it (`Slots::way_begun`, #10249); else it climbs on by the
  climb's own rule from where it is, over water or the boxes of the thing it is over (both `climb-out`); else to the floor's nearest
  legal point when that line is as clean (`resume-nearest`); else it is never carried through a cut: it is seated
  again in the seat it was climbing out of, so its next rise climbs out or is refused by name, or, with no such seat
  free (a seat moving with its cabin counts only at the stop the body is by, `Slots::at_stop`), placed at the floor's nearest
  legal point (`resume-placed`), where its next walk is answered. Rule 9 above has the whole restart rule. A thing's
  boxes are refreshed when an edit changes anything under it.
- **A taken stand point.** A rise never lands on a standing body (P4e): `slots::rise_point` passes over each point
  within the landing room of another body standing there, so with one at the stand point the rise climbs out as
  above, to the nearest clear floor (`climb-out`), or ends `off-surface` with the body seated when there is none, its
  words naming the body that stands there. A body moving across the stand point when the rise is asked holds it in
  place, seated and unanswered (`place-way-crossing`), until it is clear; riders leaving a cabin at its stop are not
  held.
  `slots::clear_spot` finds the nearest clear point for a body that walks there. It never appears there.

**A place on a thing that has fallen over is not offered** (#11559). Where a thing is turned so far that its top points
more to the side, or down, than up (more than 45 degrees off level, `PlaceAt::overturned`), none of its places is offered,
counted free or chosen; named, it is refused `place-overturned`, and so is a queue for it. A thing that only leans is
used as it is. Read from the thing's turn as its places are filed, so one set upright again offers them at once; a body
in such a place keeps it and leaves it as any. A place on a course (a wheel's cabin, a boat) is never judged so.

**A place nobody can stand at is not offered** (#8794). Where no body the world has a walk map for finds ground that a
walk reaches within a sit's reach of a place's stand point (`places::ground_at`: that point already stepped clear,
moved to its own side of a doorway or to ground it is boarded from), the place is not offered, not counted free and not
chosen (`Slots::set_ground`); its thing's other places stay as they are. Named, it is refused at once
`place-no-ground`, with the next step: move the thing away from what is next to it (water, a wall, a door, other
furniture). Ground counts only where the step from it onto the place crosses nothing solid but the thing itself (#8852): a
seat against a thin wall is not taken from the wall's far side, and one whose own step a wall built since stands across
is taken from other clear ground. Ground with room for half a body beside the whole step goes first; where there is none
in reach, ground whose step's own line is clear does (a stool with a chair close beside the way to it), so a place is
withheld only when every step to it goes through something. What could not be looked at (a
floor no map holds, a place whose thing moves on a course) stays offered, and so does a place whose ground is sealed
off from the world's entry, as a body in there can use it. Who sits there keeps the seat and leaves it
as any, and a body seated in another place of the thing moves over to it, as it stands nowhere on the way (#7265). It is judged at the world's first tick for every place, then when its thing is moved or edited, and when a
commit cut the ground it is taken from again (`Town::take_recut`), so it is offered again as soon as the thing, or what
stood in the way, has moved. The places on that ground are looked up by its squares and floors (`Slots::on_ground`),
never by going through all of them. Nothing of it is stored: a world opened again works it out again, from its first
tick. The looks are bounded each tick (#8871, `edit_places::GROUND_LOOKS`, one walk map lookup for each body size tried;
a thing's places read again whole cost `edit_places::READ_AGAIN_LOOKS` more): the places due wait in the order they
came (`edit_places::GroundDue`) and are judged a few a tick, the rest in the next ticks; a place that waits keeps its
last answer, and none is judged by a weaker rule. A place keeps its turn however often it is put in again, and one put
at the front with its thing's read again is never read again from there, so each is answered within the ticks its turn
takes. A run from the same start, fed the same inputs at the same ticks, judges the same places at the same ticks. A
world opened again starts a new run: each place is offered, as if somebody could stand at it, until its turn comes.
**A place asked for does not wait** (#8933): the places of a thing that an intent starting this tick names (a form, a
sit, a lie or a walk at any rank, an order at its intake) are judged first, by the same rule, beyond the tick's
lookups if need be, and what they cost is taken from what the tick has left. So an answer about a named thing never
rests on an answer its place waits to have judged again. An intent that names no thing (a seat by kind, a bare act
word) still picks among the places as they are marked, and so does what a view lists as offered. Those judged for intents are bounded too (#9009, `ASKED_LOOKS`, 32 lookups a tick, the calls of one tick together): a place asked for past that waits its turn and is neither offered nor refused on its old answer, but refused `place-judging` by name, with the next step to ask again in a moment, until it is judged. Places asked for are taken in their turns, so one asked tick after tick is never passed over; a queue for a thing whose place so waits is woken when it is judged, and is never ended `place-no-ground` on the old answer meanwhile. The queue's own first place of a tick is judged whatever was asked for before it, a read again whole included (#9046), so places asked for tick after tick never hold the queue still. A
place whose thing moves on a course is never looked at. A queue for a thing nobody can stand at any place of is refused `place-no-ground` at once,
and one already in its line when the last place loses its ground ends so (`worldd::orders`), not left to wait.

**Which classes cannot take a seat** (#7671, `v2/crates/worldd/src/place_classes.rs`). A seat's stand point is placed
for a standard body; a larger class keeps its radius from every solid, so a stand point between a table and a wall can
have places to stand for a medium body and none for a large one, and a large body sent there is refused
`souls:no-way`. At each start `worldd serve` judges every seat for each class it has a walk map for, by the planner's
one rule for where a walk before a sit ends (`View::walk_end`, from `PlaceAt::walk_end`, within the sit's reach), and
writes `place-classes.json` (`souls-place-classes/1`) beside the entries, served by `gatewayd --entries` after them:
the classes judged, then each seat some class cannot take, with its thing, its slot's name and those classes
(`cannot`). A class whose body the place would not let out again is listed too (#8476): the hand-in's own rule
(`sim::slots::rises_out`, which refuses it `place-no-stand-point`), asked on the class's surfaces in the stance a form
takes the place in (standing for a standing slot), so a standing place by a wall is listed for the classes too large to
step out of it. Unusable is certain; usable is not proved, as no route is searched (`"proves": "cannot"`). A seat not
listed is one every judged class can use, as far as the fact proves. An agent does not offer its body a seat its class
cannot take. After a god's edit or its undo (#7688), the edit checker's thread, never the clock, judges again the
places the edit touched and those near ground it cut again, and writes the file again when the fact changed; a
failed write is tried again and counted as the fault `place-classes.failed`. A Soul's set-down or an assembly's parts
do not have it judged again until the next start or edit near them.

## Moves from the gateway (I4b)

`v2/crates/worldd/src/bodies.rs` (I4b #3156) lets an intent from the gateway drive a body. A form's verb named `walk`,
`sit` or `rise` (`eden:sit`, as T10's fixtures) is taken like any act (I4), then committed at the next tick by what
already moves bodies: a walk is N7's walk behind the host, sent to a point (`Runner::send`, N9), to a target's point
(parameter 1, `[x, y, z]` µm) or a seat's stand point, at the gait parameter 2 names (`gait:walk`, `gait:jog` or
`gait:run`, `sim::gaits`' speeds, 0.135 G1; any other is refused `move.unknown-gait`; none walks), and for a lifted
carry's front, the carry's heading at its goal (parameter 3, `[x, z]`: the crew turns with it, `moving-group.md`; read
from no other walker); a sit is B3's `Slots::commit`, one tick's sits together; a
rise is B3's `Slots::rise`. The checks are the moves' own, made as they start: claims, reach, the seat, the route.
Bodies step in ticks caught up to world time. A move writes an entry when it starts and one when it ends, both caused
by the intent, and is answered once, at its end: a receipt naming both when done, else a refusal naming how it ended
(`claim-taken`, `resource-held`, ...). A new move ends a walk still going for an earlier intent as `claim-taken`. A
sit or a rise past its act's deadline runs to its end, so a seat is never left half taken.

A form's run on the same body yields to its Soul's own walk (intents rule 10). A run whose walk is running when the
Soul's walk takes the claim on its legs ends `claim-taken` in the next tick, as one waiting for its plan does; a run
in a hand move is left (`left`) at the move's phase end. Only a running walk holds a route claim: a run that awaited
its plan with one and then goes straight to a move (an approach with no way) gives it back (S11, 0.133).

A form walker asks the planner for its line once while it is on the same floor (S11): pushed along by the bodies
round it while it waits, it keeps its question, and the line that comes back is followed from where it now is, or
asked again when it is pushed off it. A walk's place and legs are still asked for the body exactly as it stands.

C14 (#3442): a walk to a node that is neither a point nor a seat (a room, the square, an area) goes to a free standing
spot in it: its middle by E2's shared library (`replica::select`), granted by N9's table, the same every run. A walk,
sit or lie with ranked fallbacks (other targets of the same form) takes the first that holds: a sit's or a lie's
through I5's `sim::commit::bind` (the first free seat), a walk's the first with somewhere to go; none is refused by
name (`place-taken`). 0.133 Q2: a walk to a building (a node with rooms under it, not a room, the ground or a
place) ends in its main room: of its rooms at most three levels down, the one with the largest outline, the first by id
on a tie; a building whose main room the walker cannot reach is refused like any target out of reach. A walk to
another body ends 1.2 m beside it on the walker's side (along +z when they stand on different floors), and to a seated
body at the thing it sits in. That point is fixed when the walk starts: a body that moves on meanwhile is not followed,
and `away_m` is measured from where it stands at the end. A walk to the world's root is refused `move.whole-world`.
A walk to a place on the open ground (a child of the ground with an outline or a line and nothing built on it: a
range, a sea, a lake, a wood, a square, a path) goes to its edge nearest the walker, worked out on the ground's frame
from wherever the walker stands: first on it there when its middle is ground the walker may stand on and reach, or would be but for what stands there (an area 0.6 m inside its outline, a line on itself). Where something stands at that point (a house on a lawn's corner), on it at the free point nearest that one, of rings 0.7 m apart out to 30 m, else at its middle, else at the free point nearest that, else on a floor over it at the first point or the middle (a deck that covers it whole). Where none of these can be reached and things stand at every one of those points it is refused `walk.no-ground-there`: a walk to a place that can be stood on is never done from outside it. A place that one thing alone covers whole (a tower's own plot) is walked to as from outside, beside that thing. An area whose middle is not (a harbour round its water) is walked into by the nearest area within it whose middle is (its boardwalk), the same way, when that area lies within 20 m of the edge the walker comes to (a river's bridge 200 m along it does not). Else, where
that cannot be stood on or the walker's part of the map does not reach it (a sea, a ridge), the first point a body may
stand on that the walker may reach, stepping back toward the walker a metre at a time from 0.6 m outside the edge. A
walker already within it, or with no such point nearer it, is there. It ends facing the nearest point of the place, or its middle when it stands on
its edge.
The started entry names what was taken: field 5 its rank, field 6 its target. Before starting,
the move is checked by `replica::move_check`, the function a client's `can` runs (R8) on its copy and its own
receipts, so its `no` is the world's name: `move.no-target`, `move.bad-point`, `resource-held` (a walk while seated),
`place-already-held`, `place-taken`, `not-seated`. A seat's holds are not in a client's copy, so its verdict on a sit
on a free-looking seat stays `unknown`.

## The wind-down (B16)

The one move the world starts on a body (TRUNK T10, Gene 17 Nov; today's `wind-down/1`): `skills::wind_down` decides,
`worldd::bodies` carries it out. A Soul whose agent has not acted for an hour (an intent with `Intent::agent_act`: a
reflex its client sends never counts) stands up and wanders (`idle`: a walk of 5 to 15 m every 2 to 4 minutes, each
ending farther from the town's centre), becomes a `zombie` 30 minutes later and walks to its sleeping spot (the
nearest open ground with 3 m of open ground round it, 3 m from another Soul's spot, within 80 m), then lies down there
`asleep`, held by a driver of its own, at the latest 50 minutes after it began wandering. Its agent's next act lets it
go on that tick (`awake`) and runs. Who lies in a place of a thing when that hour is over (a bed, a bunk, a hammock, a mat)
is `asleep` there at once and is not moved (#11972), unless others build on that ground; who sits there winds down like
anybody else, and so does one who is got up from it by something other than its agent's act. Each move goes through
`Bodies::start` like any move intent (N7's walk, B3's rise) and is written as the world's record (cause and actor the world,
event `souls:idle|zombie|asleep|awake` with the rule's state); a restart rebuilds the rule from those records. Choices come
from a hash of the body's id, never the world's
random source. It never moves a body something else holds (an open act, an order, a carry). Whoever takes part in a joint
activity is silent only from the last thing done in it, by whomever (`worldd::taking_part`): somebody joined or left it,
something taken up in it was set elsewhere than it lay (by half a metre, on something else, or in another place), one who takes part acted on
it, or in a conversation said something another of them heard. So a build at work keeps its silent members, and an hour
after its last move they are wound down like anybody else; a crew that comes to nothing, a wait and an act elsewhere are no
move of it. A restart reads those moments from the log again. Nor does the rule lay anybody down on
ground a joined build works on (#11441, `sim::slots::worked`): the body walks off that first, also past its bound, and with
no way off it stays standing and looks again every `leg_min`, or 10 s after that ground changed. A sleeping body is on no
due list. BUILDSAFE judges it as any body on the ground, so an edit cannot bury it. `WORLDD_WIND_DOWN=wander,zombie,
leg_min,leg_max,bound` (seconds) shortens the clocks in a test world. The page's Soul card reads its word from the
records. The body says it too (#10989): field 171 (`replica::wind_down::F_AWAKE`), `[state, since]`, 0 awake, 1 idle, 2
zombie, 3 asleep, and the world time that state began. It is set in the record whose event says the word, once a state,
so every copy of the world holds it, also one made long after. No field, or a state a reader does not know: awake. A
start sets it, in a record without an event, on each body that does not say what the rule holds of it (a world from
before the field; an hour that ran out while the world was down); one already asleep then says since when it went to
lie down. The world alone writes it: an edit that sets it is refused `edit.wind-down`. A restart rebuilds it from the records after its checkpoint; a body the checkpoint has lying on the ground
sleeps on, and one wandering or walking out starts its hour again.

**Out of the way in one's sleep (#11528).** Whoever sleeps on a floor before the only way of somebody's walk (a doorway, a
step or stairs, at its near end or its far one, with no room beside) is walked aside by the world. Once that walk has come
no nearer for 3 s it is planned again round the shut way (`Town::plan_off`), so a second way out is taken first; with none,
the ladder names who lies there (`sim::unstick::lying`), and `Bodies::sleepers_aside` has the sleeper rise, walk a few steps
in a straight line and lie down again. The place is the nearest on that floor whose middle, head and feet are clear of every
way's end near it, and never ground others build on (#11441), so whoever is moved is moved once; nobody goes twice for one walk, and a second walk that waits meanwhile
waits for the same sleeper. The walk's clock stands while it waits, 20 s at most, and its act is timed anew from there. The
sleeper stays `asleep` since when it was and keeps what it holds; its agent's next act has the body at once, and a restart
on the way leaves it lying where it is. Written on the sleeper as `souls:step-aside`: 1 the walker, 2 its order, 3 the
sleeper, 4 from, 5 to, and 7 the way it slept before. Never moved: one awake, in a place of a thing, held by an act, an order
or a carry, or who takes part in an activity or holds somebody. With one of those in the way, or nowhere to lie, the walk ends
`goal-unreachable` and says who is there. The wind-down lays nobody down before a way either: one whose time runs out there
walks those few steps first.

## The code hatch, shape only

10. **The hatch is one pure function named by the hash of its module** (SA-F9, #3000): `{1: module (its SHA-256
    multihash), 2: [read, ...], 3: steps most, 4: answers, 5: why}`. Reads are declared, whole values only: a field
    of the thing `{1: 1, 2: field}` or an argument of the form `{1: 2, 2: name}`; it reads nothing else. It answers a
    verdict `{1: 1}`, one field's new value `{1: 2, 2: field}`, or a verdict and, with a yes, the new values of up to
    eight fields `{1: 3, 2: [field, ...]}` (a board's pieces, whose turn, the phase). Its steps are 1 to 1,000,000, counted by F8's own
    meter, never a runtime's. `why` is its text key. Refusals: `hatch-not-a-record` (unknown fields included),
    `hatch-module-not-hash`, `hatch-reads-nothing`, `hatch-steps-out-of-range`. One read is the engine's floor; SA-F9's
    gate asks for two, against hatches that bypass the closed lists. It sits on a form (`forms.<name>.hatch`), inside
    the kind's hash.
11. **No scripting language is embedded.** F8 (#2823) runs a hatch in one WASM interpreter inside `replica`
    (`wasmi`, `v2/crates/replica/src/hatch`), with no imports, so the world, the daemon and a page give the same
    verdict at the same counted steps. That is an interpreter of a pure function, not a language a world is written
    in. A module is refused at load by name: `hatch-module-hash-differs`, `-invalid`, `-float` (any float
    instruction), `-imports`, `-memory` (over 1 MiB), `-shape`. It exports `memory`, an `i32` global `input` and
    `run: (i32) -> i64`; the host writes each read at `input` as a count of i64 words and the words (a list or a
    record flattened in order, an enum's value as its place in the field's `values`). A hatch that answers fields
    also exports an `i32` global `output`: when `run` answers 1 it has written there, for each answered field in
    order, a count of words (at most 1,024) and the words, the same shape as a read; the form runner turns them into
    the fields' values by their definitions and refuses a misfit `hatch-answer-malformed` (past a bound, not one of
    an enum's values, the wrong number of words, more records than the list's `most`), a bad count
    `hatch-output-malformed`. Over its budget a call ends `hatch-over-budget`; any other fault `hatch-trapped`, in
    that call only. The form runner binds and calls it (`bind_hatch`, `run_hatch`); a no refuses the act
    `hatch-said-no` with its `why`.

**Step 0.** A throwaway skill crate depending on `replica` alone, naming `sim::walk::Walker`, does not compile:
`error[E0433]: failed to resolve: use of unresolved module or unlinked crate 'sim'`. The same crate using only
`replica` compiles. The boundary is a wall.

## What would quietly break this

- **A body plan in the engine** (legs, two hands, gaze, voice). Four-legged, handless or many-armed bodies need a
  rewrite.
- **A skill that names a limb.** It runs on one family only.
- **An end that does not release.** A cancelled walk keeps the legs, and the body is stuck.
- **A skill inside `sim`, or a `pub(crate)` door.** Inside one crate a later `pub(crate)` reopens state silently; a
  crate boundary cannot.
- **A pointer's address in a skill** (`&x as *const u8 as usize`). It differs from run to run; no scan sees it.
- **A static, a thread-local or a clock in a skill.** Two runs of one log would differ; the scan catches the ones the
  compiler allows.
- **A skill's progress stored as state.** A restart would resume a half-step against a changed world.
- **A hatch that reads what it did not declare, or is metered by its runtime's own count.** Clients and the server
  would answer differently.
- **A hatch named by a name rather than a hash.** A changed module would change history.
- **A trusted value a skill can make up** (a claim, a grant). The host must make those; a skill only asks.


## Released body choices

`node v2/tools/import-body/presets.ts --out <prepared> --media <checkout>` prepares every released Little Martian,
Pip, monster, ghost, centaur and procedural duck, snail and dog. Ordinary uploads keep their existing size, texture
and validation limits. Released scans require their exact manifest pin; authored examples require their existing
normalized revision pin. Procedural models were sampled once from the released source into shared model bakes, rather
than creating a rig for each Soul. The released bakes and their simple meshes are installed byte for byte from their
manifest pins (`v2/tools/import-body/released/`), never baked again: the rig's sines and exponentials differ in the
last bit between machines, and a changed byte would change the preset's hash. A changed creature is a new preset.
Meshes and sampled clips determine the admitted Small (200 mm), Standard (280), Medium (390), Large (500) or Giant
(1300) class, the smallest at or above the footprint: the widest the body reaches while it stands and walks (its
`Idle`, `Walk` and `Run` clips, #6265); a gesture such as a dance plays but does not widen it. A preset re-measured
this way is a new revision worn by its name; its earlier revision stays in the catalogue as `<preset>@<k>` (`pip@1`,
`monster@1`), bytes unchanged, so a Soul wearing it keeps it. Medium (#6268) fits a body about 0.78 m wide through
Eden's 900 mm doors and up its stairs (its cottages' from `core/cottage@5`, #8883: before it their landings and stair
lines left room for a standard body only; a large body, 1,120 mm with its clearance, is told a 950 mm flight is too
narrow. Its walk upstairs is answered `spot-none-free` with the route's words, #8950: "link <id>: link-too-narrow: the
flight of stairs is 950 mm wide; a large body needs 1120 mm with its clearance; next: walk somewhere else, or wear a
smaller body: wear dark-blue or wear pip"; #9040: only when its own route's refusal is a missing way, not a body off
its ground or one lacking an ability; #9074: the step names up to three of the world's own presets whose class has
its own way there (not only one that fits this flight: a later, narrower link or ground that ends short leaves it
out), the largest class first, then by name, never an earlier revision `<preset>@<k>`, as many as the answer's 240
bytes hold whole; where none has, it ends "walk somewhere else; no body this world has fits it", as it does in a
served world with no catalogue, whose list is empty. A route's own refusal ends "or wear a smaller body"): the twelve Little Martians up to 381 mm, Pip (384) and the
ghost (315) each became a medium revision (`pip@2`, `ghost@1` and `<martian>@1` stay large). A kind made before Medium lists the four
older classes in its `size` enum and keeps those bytes; a body whose class Medium does not change keeps its kind.

A released core revision is never re-pinned: a changed body is a new entry with a new hash. The ledger is
`tools/make/body-authoring/admit/core-revisions.ts`, and `.github/scripts/guards.mjs ledger` passes only an append.
A missing entry must not silently imply support, and bodies without hands must not acquire imaginary grips. World rules
may narrow platform limits and choose supported families; they cannot relax global safety limits. Client animation
observes the authoritative body; it cannot move it. No runtime author script is required.

A Soul uses `wear <preset-or-hash>`. Successful native admission records field32's content hash; refused fit keeps
the previous body, and so does a change that would shut its wearer in: `size-no-way-out` where the old body walks to the
open ground and the new one has no way there (#11969). Both live and history workers carry that field to the same crowd renderer. Only an absent hash
selects the default person. A requested model is hidden while loading, then becomes ready or named unavailable;
it never substitutes another preset. Materials, maps and UV seams remain model-specific instanced batches.

Install and release publish the prepared directory without building the page: `node v2/tools/ops/release/bodies.ts
--from <prepared> --out <page folder>` validates regular files, source pins and the complete
catalogue/model/default/decoder closure against its fixed manifest and writes the install's page folder
(`assets/bodies/`), which the front door serves at `/assets/bodies/` (X2).
Install and release callers prepare that input through the existing verified asset pull. No runtime model fetch
comes from a recorded arbitrary URL. Optional public-boot field7 pins the regular `bodies.json`; template creation
and fork carry only its validated bytes. Without field7 the legacy support encoding is unchanged.

The prepared catalogue also pins canonical released BODY-v1 definitions for account migration. Mapped `import-accounts --bodies` (removed in 0.134 D3) recorded choices only in the private per-world birth file. Serve validates that fixed `births.json` against its actual header and catalogue before handing choices to the existing C3 path. Existing bodies and subsequent wear are unchanged; private birth choices are never public boot support. A look the catalogue cannot carry (a custom humanoid look, an unknown definition, another URL form) is born in the default body, counted by reason in the import's row, and kept whole in the private account store for a later migration; it never silently becomes the default and never drops the Soul. A `births.json` row with no body may carry `look`, a humanoid look's params as JSON text (one object, at most 2,048 bytes, as `life:look` takes): that Soul's body is born on the default body wearing it, as if its first act had been `life:look` (Eden's old residents, `v2/tools/ops/cutover/eden-residents.mjs`). A row with both, or a look that is not one object or is too long, refuses the file.

A Soul that leaves the world and comes back is born in what it left in (#11034, `worldd::worn`): the hash of its body
or the params of its look, kept at the leave in the world's text store as a record for that Soul alone, which nothing
in the log or a checkpoint names. A body the join itself names goes first (`life:join`'s parameter 4), then a look its
owner paired it with since it left, then a look the join carries (parameter 3; the paired one in its place, where there
is one), then that record, then what a new Soul is born in. The join the world records carries it. What a Soul wears
never keeps it out: with a body that is no longer among the world's it is born as a new Soul, with one too large for
where Souls arrive in the usual size with its look, and the join's receipt says so (`souls:worn-gone`). Retiring a Soul
for good erases its records; a fork reads none of its parent's.

So a Soul gets out of a body it wears by leaving and joining with a look and a body of no bytes (#11615; the client's
`look set <look> --rejoin`): it is born a person, also where the world names a body for it, and its new body never had
field 32. A field 32 of no bytes reads as none (`skills::wear::worn`, and on the page); no world writes it yet.

A humanoid look made in today's editor (core/humanoid@2 params: hair, skin, top, ...) rides on the default body as the
body node's field 33 (`skills::wear::LOOK`, engine-reserved on bodies in `replica::fields`), the params as UTF-8 JSON.
It is written only by the Soul's own `life:look` (parameter 1: the params' bytes, one JSON object of at most 2 KiB), one
`Change::Set` by the body answered with a receipt; refused `look.wears-body` while field32 holds a hash, `look.worn`
when it already carries those bytes and `look.malformed` otherwise. The world reads one field of it, `height` (#7427):
metres as decimal digits to whole millimetres (no float parsing), clamped to 1500-2000, absent, malformed or not above
zero meaning 1750. That height is the body's admitted build (the default class and hover), on the write, at a birth
in a look and on every restart, so its standing reach scales with it; a new height is refused
`body-change-in-use` while the body is busy, as a wear is. The rest of the look is a costume a page draws over the
default body. A worn hash always wins.

Seat, carry, take and raise reach follow each body's own admitted build, presets included
(`sim::slots::standing_reach`, `Slots::shared_reach`): a seat is refused `place-out-of-reach` above the sitter's
reach, and a crew holds a part only where its shortest member reaches.
