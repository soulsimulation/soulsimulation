//! A lift that ends: its load set down, or kept until there is room.

use super::*;

impl Engine {
    /// The body that holds carry `crew`'s begun lift, when it is known (#9219).
    pub(crate) fn lift_held_by(&self, crew: Id) -> Option<Id> {
        self.lift_holds.get(&crew)?.2
    }

    /// #9201: for how long a body has held carry `crew`'s begun lift, when one holds it now.
    pub(crate) fn lift_held_for(&self, crew: Id, now: Micros) -> Option<Micros> {
        let (since, last, _) = *self.lift_holds.get(&crew)?;
        // Broken off already (its landing judged, or waiting for its commit), it is held no more.
        (self.carries.get(&crew).is_some_and(Carry::lifting)
            && !self.judging(crew, now)
            && !self.carry_landings.contains_key(&crew)
            && now - last <= LIFT_HELD_GAP)
            .then_some(now - since)
    }

    // The minute crossed, but clearance or a judgment still holds
    // the pickup at its last sample. Never resume a forward lift.
    pub(super) fn waiting_at_pickup(&self, k: &Carry) -> bool {
        k.back
            && k.lifting()
            && self
                .kept
                .get(&k.activity)
                .is_some_and(|r| r.0 == LIFT_RETURN)
    }

    pub(super) fn returning_pickup(&self, k: &Carry) -> bool {
        self.waiting_at_pickup(k)
            || k.hoist
                .is_some_and(|h| h.phase == sim::activity::carry::Phase::Release(LIFT_RETURN))
    }

    /// #9219: ends carry `crew`'s begun lift, held for `why`: broken off as every break-off of the world is
    /// ([`Engine::kept_over`]), so its load goes down where it was taken up, never onto a body. While one stands there it
    /// is kept, the lift over, and goes down once that ground is clear. #11174: one that also drew its load in to its
    /// carriers has no straight way back: it comes down from where it is, below or beside.
    pub(crate) fn end_lift(&mut self, c: &Controller, tree: &mut Tree, crew: Id, now: Micros) {
        let hoist = self.carries.get(&crew).and_then(|k| k.hoist);
        let straight = hoist.is_none_or(|h| Carry::straight_up(h.from, h.to) == h.to);
        let why = if straight { LIFT_RETURN } else { LIFT_ENDED };
        self.end_lift_for(c, tree, crew, why, now);
    }

    fn end_lift_for(
        &mut self,
        c: &Controller,
        tree: &mut Tree,
        crew: Id,
        why: &'static str,
        now: Micros,
    ) {
        let world = (now, Actor::World, Cause::World);
        let Some(mut carry) = self.carries.remove(&crew) else {
            return;
        };
        carry.back &= why == LIFT_RETURN;
        if let Some(h) = carry.hoist {
            carry.check_released_box(tree, &self.entries, h.from.1);
        }
        let Some(mut carry) = self.kept_or_down(c, tree, carry, None, why, world) else {
            return;
        };
        if let Err(r) = self.broke_off(c, &mut carry, tree, now, None, why, None) {
            eprintln!("worldd: a held lift was not set down: {r}");
        }
        self.carries.insert(crew, carry);
        self.collect(None);
    }

    /// #11174: whether somebody has held ordinary crew `crew`'s lift up for so long that a set-down asked of it ends it.
    /// A build ends its own by itself ([`Engine::lift_waits`]).
    fn lift_given_up(&self, tree: &Tree, crew: Id, now: Micros) -> bool {
        steps::member_parent(tree, crew).is_none()
            && !self.kept.contains_key(&crew)
            && (self.lift_held_for(crew, now)).is_some_and(|held| held >= LIFT_GIVEN_UP)
    }

    /// #11174: whether crew `crew`'s ended lift keeps its load held, as no ground near takes it now.
    pub(super) fn ended_with_no_room(&self, crew: Id) -> bool {
        self.no_ground.contains(&crew) && self.kept.get(&crew).is_some_and(|k| k.0 == LIFT_ENDED)
    }

    /// #11174: ends each lift that somebody holds up and a set-down waits for. The set-down is answered once the load lies,
    /// or at once where no ground near takes it.
    pub(super) fn lifts_given_up(&mut self, c: &Controller, tree: &mut Tree, now: Micros) {
        let asked = |acts: &[Act]| acts.iter().any(|a| a.verb == Verb::SetDown);
        let crews = self.held.iter().filter(|(_, acts)| asked(acts));
        for crew in crews.map(|(crew, _)| *crew).collect::<Vec<_>>() {
            if self.lift_given_up(tree, crew, now) {
                self.end_lift_for(c, tree, crew, LIFT_ENDED, now);
            }
            if self.ended_with_no_room(crew) {
                self.unhold(crew);
            }
        }
    }

    /// The bodies kept off a crew whose load is kept held, as they stand where it would come down (#9219): none while its
    /// landing is judged.
    pub(crate) fn kept_from(&self, crew: Id) -> Option<BTreeSet<Id>> {
        self.kept.get(&crew)?;
        Some(self.waiting_said.get(&crew).cloned().unwrap_or_default())
    }

    /// The bodies outside `activity`'s crew standing where its load would rest if member `body` left now (#7250): its
    /// carry broken off and lowered straight down ([`Engine::carrier_leaves`], [`Carry::release_landing`]). Empty when
    /// the leave breaks no carry off: no carry, one already on its way down, a side carrier the carry goes on without, or
    /// one apart who does not hold the load.
    pub(super) fn leave_lands_on(
        &self,
        c: &Controller,
        tree: &Tree,
        activity: Id,
        body: Id,
        now: Micros,
    ) -> BTreeSet<Id> {
        let Some(carry) = self.carries.get(&activity) else {
            return BTreeSet::new();
        };
        let member = self
            .activities
            .everyone(activity)
            .is_some_and(|m| m.iter().any(|m| m.body == body));
        if !member
            || side_goes_on(carry, body).is_some()
            || self.apart_empty_handed(tree, activity, body)
        {
            return BTreeSet::new();
        }
        self.release_onto(c, tree, carry, None, now)
    }

    /// The bodies outside `carry`'s crew standing where breaking it off now would rest its load (#7250, #7259): lowered
    /// straight down ([`Carry::release_landing`]), each body by its own class's radius ([`under`], as an asked set-down
    /// is judged, #7129), from `here` when it has no sample ([`Carry::release_landing`]). Empty when it keeps a track
    /// already, or when its landing cannot be worked out (not judged).
    pub(super) fn release_onto(
        &self,
        c: &Controller,
        tree: &Tree,
        carry: &Carry,
        here: Option<(Vec3, replica::pose::Quat)>,
        now: Micros,
    ) -> BTreeSet<Id> {
        let holders: Vec<Id> = self
            .activities
            .members(carry.activity)
            .map(|m| m.iter().map(|m| m.body).collect())
            .unwrap_or_default();
        match carry.release_landing(here) {
            Ok(Some(outline)) => {
                let on = (carry.ground, level_of(carry, here));
                let points = self.slot_points();
                let places = carry_room::PlacesNow {
                    points: &*points,
                    now,
                };
                under(c, tree, on, &outline, &holders, places)
            }
            _ => BTreeSet::new(),
        }
    }

    /// #5665: crew `activity`'s node says the world set its `load` down (`why`, at a restart), so a walk that still names
    /// the crew is refused with it, even after another restart.
    pub(super) fn set_down_by_world(
        &mut self,
        tr: &mut Tree,
        now: Micros,
        activity: Id,
        load: Id,
        why: &'static str,
    ) {
        let said = Value::Array(vec![
            load.to_value(),
            Value::Text(Name::new(why).expect("a name")),
        ]);
        let sets = vec![(sim::activity::carry::F_SET_DOWN, said)];
        match self.set_goal(tr, now, activity, sets) {
            Ok(()) => {
                self.set_down.insert(activity);
            }
            Err(r) => {
                eprintln!("worldd: {}'s set-down was not said: {r}", show(activity));
            }
        }
    }

    /// The world's own break-off of `carry` (`why`: its carriers apart, a blocked step, a part brought back to carriers
    /// apart, a restart) never sets its load down on a body outside its crew (#7259): when [`Engine::release_onto`] finds
    /// one, the carry is kept, put back among the carries with its crew holding its load where its last sample had it
    /// (or `here`), the world says why ([`Engine::say_waiting`]), and None is returned. A kept carry never steps: each
    /// tick judges it again ([`Engine::kept`]) and breaks it off as `why` once the place is clear. Otherwise the carry is
    /// handed back, to be broken off as before. `here` is [`Carry::release`]'s: the node's pose for a carry with no
    /// sample (after a restart), and its carriers' floor.
    pub(super) fn kept_over(
        &mut self,
        c: &Controller,
        tree: &mut Tree,
        mut carry: Carry,
        here: Option<Here>,
        why: &'static str,
        by: (Micros, Actor, Cause),
    ) -> Option<Carry> {
        let in_way = if why == LIFT_RETURN {
            match self.reverse_lift(tree, c, &carry, by.0) {
                Ok(v) => v,
                Err(r) => return self.keep_lift(tree, carry, r.name, by),
            }
        } else {
            self.release_onto(c, tree, &carry, here.map(|h| h.0), by.0)
        };
        let (activity, load) = (carry.activity, carry.board);
        // #7353, #7408: never comes down where its landing would be refused (a Soul it would cut off): judged off the
        // clock first, kept held meanwhile.
        if in_way.is_empty() {
            // No body below. If this spot would leave the load balanced
            // on one end, use the same geometry for a search beside it.
            if why != LIFT_RETURN {
                let fixed = Fixed::of(tree, carry.ground).ok();
                let borne = fixed.as_ref().is_some_and(|f| carry.release_borne(f, here));
                // #9142: nor is a build's load left where nobody can take it up again.
                if !borne || !self.taken_up_below(tree, &carry, here, fixed.as_ref()) {
                    return self.down_beside(c, tree, carry, here, why, by, (fixed, borne));
                }
            }
            let now = by.0;
            let ground = carry.ground;
            let judged = self.judge_landing(tree, &carry, now, |p, t| {
                p.release(t, now, ground, here, why).map(|_| ())
            });
            match judged {
                Err(_) if why == LIFT_RETURN => {
                    return self.keep_lift(tree, carry, "carry.landing-state", by);
                }
                Ok(Judged::Clear) | Err(_) => return Some(carry),
                Ok(Judged::Pending) if why == LIFT_RETURN => {
                    if self
                        .unjudged
                        .get(&activity)
                        .is_some_and(|n| *n >= PROBE_TRIES)
                    {
                        self.say_waiting(
                            tree,
                            (activity, load),
                            ("carry.landing-state", why),
                            (None, None),
                            BTreeSet::new(),
                            by,
                        );
                    } else {
                        self.waiting_said.remove(&activity);
                    }
                }
                Ok(Judged::Pending) => {}
                Ok(Judged::Failed) => self.not_worked_out(c, tree, &mut carry, here, why, by),
                Ok(Judged::Refused(v)) => self.say_refused(tree, (activity, load), why, &v, by),
            }
            self.carries.insert(activity, carry);
            self.kept.insert(activity, (why, here));
            self.kept_judged.insert(activity);
            return None;
        }
        self.carries.insert(activity, carry);
        self.kept.insert(activity, (why, here));
        // #6501: bodies under the load: no landing is out to be judged, so a set-down waits for nothing; it is refused
        // at once, naming them.
        self.no_break_off(activity);
        self.say_waiting(
            tree,
            (activity, load),
            (replica::edit::BURIES, why),
            (None, None),
            in_way,
            by,
        );
        None
    }

    /// Whether a set-down asked of crew `activity` waits for the world's break-off (#6501): its carry is kept while
    /// that landing is judged (#7408) and was not refused (a refused one stays held, so its set-down is judged as any
    /// other).
    pub(super) fn waits_for_break_off(&self, activity: Id) -> bool {
        self.kept_judged.contains(&activity) && !self.refused.contains(&activity)
    }

    /// Crew `activity`'s carry is no longer kept for a landing being judged (#7408): a set-down that waited for its
    /// break-off ([`Engine::waits_for_break_off`]) runs again now, never left to its deadline. Whether it was kept so.
    pub(super) fn no_break_off(&mut self, activity: Id) -> bool {
        let was = self.kept_judged.remove(&activity);
        if was {
            self.unhold(activity);
        }
        was
    }

    /// Says on crew `activity` that its `load` is kept held, as its landing where breaking its carry off (`why`) would
    /// rest it was refused by the guard (#7353), by the first finding's rule, naming the bodies it found (`souls:set-down-
    /// waiting`), when that is due ([`Engine::say_waiting`]).
    fn say_refused(
        &mut self,
        tree: &mut Tree,
        (activity, load): (Id, Id),
        why: &'static str,
        found: &[replica::edit::Unsafe],
        by: (Micros, Actor, Cause),
    ) {
        let in_way: BTreeSet<Id> = found.iter().map(|u| u.soul).collect();
        let rule = found.first().map_or(replica::edit::BURIES, |u| u.name);
        self.say_waiting(
            tree,
            (activity, load),
            (rule, why),
            (None, None),
            in_way,
            by,
        );
    }

    /// #10427: whether kept `carry`'s load may come down could not be worked out. Its crew is told so by [`EDIT_FAILED`],
    /// naming nobody, and until it can be, it is as with no ground near that takes the load ([`Engine::down_beside`]):
    /// its crew may carry it on, its last holder may let go, and it is judged again ever more seldom.
    fn not_worked_out(
        &mut self,
        c: &Controller,
        tree: &mut Tree,
        carry: &mut Carry,
        here: Option<Here>,
        why: &'static str,
        by: (Micros, Actor, Cause),
    ) {
        let (activity, load) = (carry.activity, carry.board);
        if why == RESTARTED
            && carry.span == 0
            && let Some((at, _)) = here
        {
            let _ = self.ready_to_walk(tree, c, carry, at, by.0);
        }
        self.between.remove(&activity);
        self.barred = Some(lowering::Barred::default());
        if self.no_ground.insert(activity) {
            self.unworked.insert(activity);
            eprintln!(
                "worldd: carry.no-clear-ground: {} stays where it is, unsupported: whether it may come down could not \
                 be worked out",
                show(load)
            );
        }
        let rule = (EDIT_FAILED, why);
        self.say_waiting(
            tree,
            (activity, load),
            rule,
            (None, None),
            BTreeSet::new(),
            by,
        );
    }

    /// A carry broken off as a carrier is gone from the world (`why`, #7270): nobody holds that end, so it is never
    /// kept while it could come down. Straight down when no body outside the crew is there ([`Engine::release_onto`]);
    /// else on the nearest clear ground beside it ([`Carry::clear_aside`]: no body its landing would bury or touch there,
    /// judged by [`crate::setdown::landing_blockers`], and no fixed box over it), the
    /// world saying why on the crew with where ([`Engine::say_waiting`]). The carry is handed back to be broken off.
    /// With no clear ground within the load's own length it stays where it is, unsupported, kept as
    /// [`Engine::kept_over`] keeps one, and the world says so by name (`carry.no-clear-ground`, once): None.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn gone_down(
        &mut self,
        c: &Controller,
        tree: &mut Tree,
        carry: Carry,
        here: Option<Here>,
        why: &'static str,
        by: (Micros, Actor, Cause),
        straight: bool,
    ) -> Option<Carry> {
        let fixed = Fixed::of(tree, carry.ground).ok();
        let borne = fixed.as_ref().is_some_and(|f| carry.release_borne(f, here));
        if !straight
            && borne
            && self.taken_up_below(tree, &carry, here, fixed.as_ref())
            && self
                .release_onto(c, tree, &carry, here.map(|h| h.0), by.0)
                .is_empty()
        {
            return Some(carry);
        }
        self.down_beside(c, tree, carry, here, why, by, (fixed, borne))
    }

    /// `carry`, kept from a break-off or owed one, judged as it was first: #7353, one broken off as a holder is gone
    /// straight down, else beside ([`Engine::gone_down`]), never in [`Engine::kept_over`]'s way, which waits for the
    /// place below.
    pub(super) fn kept_or_down(
        &mut self,
        c: &Controller,
        tree: &mut Tree,
        carry: Carry,
        here: Option<Here>,
        why: &'static str,
        by: (Micros, Actor, Cause),
    ) -> Option<Carry> {
        match matches!(why, "souls:partner-left" | LIFT_ENDED) {
            true => self.gone_down(c, tree, carry, here, why, by, true),
            false => self.kept_over(c, tree, carry, here, why, by),
        }
    }

    /// #9719: whether places between the rings are still to be looked at for crew `a`'s kept load.
    pub(super) fn looks_on(&self, a: Id) -> bool {
        self.between.get(&a).is_some_and(|n| *n < SHIFTS)
    }

    /// #9719: whether crew `a`'s load is kept as no place near takes it, or none has been found yet.
    pub(super) fn without_ground(&self, a: Id) -> bool {
        self.no_ground.contains(&a) || self.looks_on(a)
    }

    /// #9719: whether those in crew `a` can carry its load on from where it is held: as many as it takes, their
    /// distance known, and still at both its ends. One left alone cannot, nor a crew a restart found not holding it
    /// ([`Engine::ready_to_walk`]), nor one whose front or back has left: a side would be read as that end, and the
    /// carry break off at its first step.
    pub(super) fn carries_on(&self, a: Id) -> bool {
        let Some([front, back, rest @ ..]) = self.activities.members(a) else {
            return false;
        };
        self.carries.get(&a).is_some_and(|k| {
            let side = |b: Id| k.sides.iter().any(|(s, _)| *s == b);
            k.span > 0
                && rest.len() as u64 + 2 >= k.load.crew
                && !side(front.body)
                && !side(back.body)
        })
    }

    /// #9719: carry `k`, found at `here` by a restart and with no ground near, is made ready for its crew to walk it to
    /// some ([`Engine::held_as_lifted`]): only by a whole crew whose every member holds it.
    fn ready_to_walk(
        &self,
        t: &Tree,
        c: &Controller,
        k: &mut Carry,
        here: (Vec3, replica::pose::Quat),
        now: Micros,
    ) -> Option<()> {
        let crew = self.activities.members(k.activity)?;
        let h = holds_on(t, k.activity)?;
        if h.phase != grips::CARRY
            || h.load != k.board
            || h.holds.len() != crew.len()
            || crew.iter().any(|m| h.of(m.body).is_none())
            || (crew.len() as u64) < k.load.crew
        {
            return None;
        }
        let reach = |b| {
            let build = c.build(b).unwrap_or(replica::kinds::sizes::Build::STANDARD);
            sim::slots::standing_reach(build)
        };
        self.held_as_lifted(t, c, reach, k, (crew, &h), here, now)
    }

    /// Probe the unshifted landing only if it balances, then nearby alternatives: on the rings first, and once they
    /// have none, at each later judging one of the looks between them too (#9719), each place by the same checks. That
    /// there is no ground is said once every look found none.
    #[allow(clippy::too_many_arguments)]
    fn down_beside(
        &mut self,
        c: &Controller,
        tree: &mut Tree,
        carry: Carry,
        here: Option<Here>,
        why: &'static str,
        by: (Micros, Actor, Cause),
        (fixed, borne): (Option<Fixed>, bool),
    ) -> Option<Carry> {
        let in_way = self.release_onto(c, tree, &carry, here.map(|h| h.0), by.0);
        let (activity, load) = (carry.activity, carry.board);
        let straight = in_way.is_empty() && borne;
        // Said once judged: where it goes down, or that nowhere is clear.
        let rule = if !in_way.is_empty() {
            replica::edit::BURIES
        } else if !borne {
            sim::activity::carry::UNBALANCED
        } else if !self.taken_up_below(tree, &carry, here, fixed.as_ref()) {
            taken_up::NO_ROOM_TO_TAKE
        } else {
            replica::edit::BURIES
        };
        let still: &Tree = tree;
        let beside = Fixed::at_one_time(still, || {
            self.place_beside(c, still, carry, here, why, by, (fixed, straight))
        });
        let (mut carry, refused) = match beside {
            Beside::Goes(carry) => {
                if let Some(d) = carry.aside {
                    let to = (None, Some(d));
                    self.say_waiting(tree, (activity, load), (rule, why), to, in_way, by);
                }
                return Some(carry);
            }
            Beside::Judging(carry) => {
                self.carries.insert(activity, carry);
                self.kept.insert(activity, (why, here));
                return None;
            }
            Beside::Failed(mut carry) => {
                self.not_worked_out(c, tree, &mut carry, here, why, by);
                self.carries.insert(activity, carry);
                self.kept.insert(activity, (why, here));
                return None;
            }
            Beside::Nowhere(carry, refused) => (carry, refused),
        };
        let between = self.between.get(&activity).copied();
        // A place out to be judged is looked for again at the same look: only one that took nothing is passed over.
        // One of the rings that is refused for somebody needs no other: it is said, and free once they have gone.
        let all = if refused.is_empty() {
            let looked = between.map_or(0, |n| n.saturating_add(1));
            self.between.insert(activity, looked);
            looked >= SHIFTS
        } else {
            self.between.remove(&activity);
            true
        };
        // Only its crew can bring it to ground now: its walk is taken from here on ([`Engine::restart_holds`]).
        if all
            && why == RESTARTED
            && carry.span == 0
            && let Some((at, _)) = here
        {
            let _ = self.ready_to_walk(tree, c, &mut carry, at, by.0);
        }
        if all && self.no_ground.insert(activity) {
            eprintln!(
                "worldd: carry.no-clear-ground: {} stays where it is, unsupported: no ground below it or beside it \
                 within its own length is clear ({})",
                show(load),
                named(
                    tree,
                    &in_way
                        .iter()
                        .copied()
                        .chain(refused.iter().map(|u| u.soul))
                        .collect()
                ),
            );
        }
        self.carries.insert(activity, carry);
        self.kept.insert(activity, (why, here));
        if in_way.is_empty() && !refused.is_empty() {
            self.say_refused(tree, (activity, load), why, &refused, by);
        } else if all || !in_way.is_empty() {
            self.say_waiting(
                tree,
                (activity, load),
                (rule, why),
                (None, None),
                in_way,
                by,
            );
        }
        None
    }

    /// Where `carry`'s load goes down: straight down first when `straight`, then the nearest places beside, each judged
    /// in turn by its landing's own guard off the clock. Says and keeps nothing. A build's load goes where it can be
    /// taken up again before it goes anywhere else, straight down too (#9142, [`Engine::taken_up_at`]).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn place_beside(
        &mut self,
        c: &Controller,
        tree: &Tree,
        mut carry: Carry,
        here: Option<Here>,
        why: &'static str,
        by: (Micros, Actor, Cause),
        (fixed, straight): (Option<Fixed>, bool),
    ) -> Beside {
        if self.test_no_ground.as_deref() == Some("all") {
            return Beside::Nowhere(carry, Vec::new());
        }
        let from = here.map(|h| h.0);
        let (activity, load, ground) = (carry.activity, carry.board, carry.ground);
        let level = level_of(&carry, from);
        // The places beside are judged for burying and contact as their landing will be (`landing_blockers`: a body's
        // contact and the walkers' ground cut round the load where it rests); unjudged, a place is not clear.
        let t = tree;
        // Every body counts where it is set down, its own carriers' too; with no map of the ground, nowhere is clear.
        let points = self.slot_points();
        let places = carry_room::PlacesNow {
            points: &*points,
            now: by.0,
        };
        // #10083: who bars a place is kept: it is not free before one of them has moved.
        let barred = std::cell::RefCell::new(lowering::Barred::default());
        let bodies = |q: &sim::activity::carry::Quad| {
            let there = under(c, t, (ground, level), q, &[], places);
            barred.borrow_mut().by.extend(&there);
            there
        };
        let entries = Arc::clone(&self.entries);
        let with = (&*entries, by.0);
        let around = fit_return::Around::default();
        let rests = |q: &sim::activity::carry::Quad, [y0, y1]: [i64; 2]| {
            let q = replica::kinds::solid::Solid { ring: *q, y0, y1 };
            let there = (around.standing(t, with, c, ground))
                .and_then(|standing| crate::setdown::blockers_among(standing, &[q], 0).ok());
            let mut barred = barred.borrow_mut();
            barred.more |= there.is_none();
            barred.by.extend(there.iter().flatten());
            there.is_some_and(|v| v.is_empty())
        };
        // #7353: straight down when no body outside the crew is there, then the nearest places beside: each judged in
        // turn by its landing's own guard, off the clock, before the load goes down (a Soul it would cut off too). The
        // first clear one is where it goes down; while one is out, the load is kept held.
        let named_places = places;
        let mut places: Vec<Option<[i64; 2]>> = Vec::new();
        let up = self.taken_up_at(tree, &carry, here);
        let below = self.taken_up_below(tree, &carry, here, fixed.as_ref());
        let mut checked_offset = false;
        let mut bends = BTreeMap::new();
        let between = self.between.get(&activity).copied();
        // `freely`: as where several hold it, wherever its one holder reaches.
        let mut look = |shift: Option<[i64; 2]>, up: Option<&taken_up::TakenUp>, freely: bool| {
            fixed.as_ref().and_then(|f| {
                let seen = up.map(|up| (up, f.seen_from(up.floor)));
                let room = |d: [i64; 2]| seen.as_ref().is_none_or(|(up, f)| up.room(f, d));
                let reached = |[low, _]: [i64; 2]| up.is_none_or(|up| up.reached(low));
                // The leave can be judged before it has removed the old hand.
                // A later retry sees the actual remaining assignments instead.
                let mut held = holds_on(tree, activity);
                if why == "souls:partner-left"
                    && let Actor::Soul(id) = by.1
                    && let Some(h) = &mut held
                {
                    let members = self.activities.everyone(activity)?;
                    h.holds
                        .retain(|x| !members.iter().any(|m| m.body == x.body && m.soul == id));
                }
                let start = carry
                    .hoist
                    .map(|h| h.at)
                    .or_else(|| carry.track.last().map(|t| (t.1, t.2)))
                    .or(from);
                let selected = held.filter(|h| {
                    !freely && h.holds.len() == 1 && h.load == load && h.phase == grips::CARRY
                });
                let Some((h, start)) = selected
                    .zip(start)
                    .filter(|(_, (_, q))| matches!(q.parts(), [_, 0, _, 0]))
                else {
                    return match (shift, up) {
                        (None, None) => carry.clear_asides(here, f, bodies, rests, PROBE_PLACES),
                        (None, Some(up)) => {
                            let rests = |_, q: &sim::activity::carry::Quad, band| {
                                reached(band) && rests(q, band)
                            };
                            let (most, far) = (PROBE_PLACES, up.far);
                            carry.asides_where(here, f, bodies, rests, most, far, &room)
                        }
                        (Some(by), _) => {
                            carry.asides_between(here, f, bodies, rests, PROBE_PLACES, by)
                        }
                    }
                    .ok();
                };
                checked_offset = true;
                let holder = self.offset_holder(tree, c, &carry, &h, start)?;
                let check = |d: [i64; 2], q: &sim::activity::carry::Quad, band: [i64; 2]| {
                    room(d)
                        && reached(band)
                        && holder.leg([0, 0], d)
                        && holder.can_lower(d, band[0] + carry.load.rest - carry.load.above)
                        && rests(q, band)
                };
                let mut corner = |d: [i64; 2],
                                  id: Id,
                                  q: &sim::activity::carry::Quad,
                                  band: [i64; 2]| {
                    let p = beside_in(
                        tree,
                        c,
                        (&Onto::with_places(ground, named_places), level),
                        id,
                    )?;
                    let r = c.build(id)?.size.radius_mm() * 1000;
                    let via =
                        holder.corner(p, r, d, q, band[0] + carry.load.rest - carry.load.above)?;
                    bends.insert(d, via);
                    Some(via)
                };
                carry
                    .around_body(
                        here,
                        f,
                        bodies,
                        check,
                        PROBE_PLACES,
                        &|d| holder.reaches(d),
                        &mut corner,
                        shift,
                    )
                    .ok()
            })
        };
        let mut found = |shift, up, freely| {
            let found = look(shift, up, freely);
            // A look that could not be made says nothing of what barred it.
            barred.borrow_mut().more |= found.is_none();
            found.into_iter().flatten().map(Some)
        };
        if straight && below {
            places.push(None);
        }
        if up.is_some() {
            places.extend(found(None, up.as_ref(), false));
            // One who alone has it, being handed up, may reach no place where it can be taken up again: after a restart,
            // or with the others gone, it goes there all the same, past nobody and out of their hands
            // ([`Engine::out_of_hands`]).
            if places.is_empty() && taken_up::leaves_hands(why) {
                places.extend(found(None, up.as_ref(), true));
            }
        }
        if straight && !below {
            places.push(None);
        }
        if places.len() < PROBE_PLACES {
            for more in found(None, None, false) {
                if !places.contains(&more) {
                    places.push(more);
                }
            }
        }
        let rings = places.len();
        if let Some(n) = between {
            places.extend(found(Some(shift_of(n)), None, false));
        }
        let now = by.0;
        let mut refused: Vec<replica::edit::Unsafe> = Vec::new();
        let mut occupied = None;
        for (n, place) in places.into_iter().enumerate() {
            carry.aside = place;
            carry.bend = place.and_then(|d| bends.get(&d).copied());
            if checked_offset && place.is_some() {
                let mut plan = carry.planning_copy();
                let mut free = || -> Result<(), Option<Id>> {
                    let planned = plan.release(tree, now, ground, here, why);
                    planned.ok().flatten().ok_or(None)?;
                    // At this point one grip can still be leaving. Check
                    // the planned landing for the remaining assignment.
                    let there = match plan.ground == ground {
                        true => self.blockers_about(&around, tree, &plan, c, now, 0),
                        false => self.physical_blockers(tree, &plan, c, now, 0),
                    };
                    if let Some(id) = there.map_err(|_| None)?.first() {
                        return Err(Some(*id));
                    }
                    let places = occupied
                        .get_or_insert_with(|| carry_room::places_at(tree, c, Some(&*points), now));
                    let pair = self.offset_contacts.get(&activity);
                    carry_room::offset_barred(tree, c, &plan, places, pair)
                };
                if let Err(by) = free() {
                    let mut barred = barred.borrow_mut();
                    barred.more |= by.is_none();
                    barred.by.extend(by);
                    continue;
                }
            }
            let judged = self.judge_landing(tree, &carry, now, |p, t| {
                p.release(t, now, ground, here, why).map(|_| ())
            });
            match judged {
                Err(_) if carry.bend.is_some() => barred.borrow_mut().more = true,
                Ok(Judged::Clear) | Err(_) => return Beside::Goes(carry),
                Ok(Judged::Pending) => {
                    carry.aside = None;
                    carry.bend = None;
                    return Beside::Judging(carry);
                }
                Ok(Judged::Failed) => {
                    carry.aside = None;
                    carry.bend = None;
                    return Beside::Failed(carry);
                }
                Ok(Judged::Refused(v)) => {
                    // The guard reads more of the world than is looked at here.
                    let mut barred = barred.borrow_mut();
                    barred.more = true;
                    barred.by.extend(v.iter().map(|u| u.soul));
                    // Those of the rings are said: the looks between change from one judging to the next.
                    if n < rings {
                        refused.extend(v);
                    }
                }
            }
        }
        self.barred = Some(barred.into_inner());
        carry.aside = None;
        carry.bend = None;
        Beside::Nowhere(carry, refused)
    }

    /// The bodies `in_way` as the members of crew `activity` are told of them (#8109): None for one that any of them may
    /// not see. Who is in the crew they all know.
    fn shown_in_way(&self, tree: &Tree, activity: Id, in_way: &BTreeSet<Id>) -> Vec<Option<Id>> {
        let known = |id: Id| self.member(activity, id) || self.visible_beside(tree, activity, id);
        in_way.iter().map(|&id| known(id).then_some(id)).collect()
    }

    /// Says on crew `activity` that its `load` is kept held, as breaking off its carry (`why`, by `leaver` when a
    /// member's leave) would set it down on the bodies `in_way` (#7250, #7259: `souls:set-down-waiting`), or (#7270) is
    /// set down `aside` of them. Asked each time it is judged, it is said when it is due ([`wait_told::LoadSaid`],
    /// #9914), where it is set down aside always. Who is in the way is kept either way, for what the engine does by it.
    /// A word not said is logged and changes nothing else. When the spot lacks support the rule names that instead of
    /// blaming a body (#9306).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn say_waiting(
        &mut self,
        tree: &mut Tree,
        (activity, load): (Id, Id),
        (rule, why): (&'static str, &'static str),
        (leaver, aside): (Option<Id>, Option<[i64; 2]>),
        in_way: BTreeSet<Id>,
        by: (Micros, Actor, Cause),
    ) {
        let who = self.shown_in_way(tree, activity, &in_way);
        self.waiting_said.insert(activity, in_way);
        if !self.load_wait_due(activity, rule, &who, by.0) && aside.is_none() {
            return;
        }
        // #9552: the one who leaves, too, is named only when everyone told may see it.
        let what = (leaver.map(|b| self.as_told(tree, activity, b)), aside);
        let e = &mut self.activities;
        e.next = tree.next();
        if let Err(r) = e.set_down_waiting_for(tree, activity, load, (rule, why), what, &who, by) {
            eprintln!(
                "worldd: why {} keeps holding was not said: {r}",
                show(activity)
            );
        }
    }
}
