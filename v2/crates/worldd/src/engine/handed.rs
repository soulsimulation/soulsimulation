//! #9142: a part on its way between two levels never hangs in the air with nobody at it. Its way in is judged whole
//! before anyone moves ([`crate::held_way`]); this is what happens when one of those who hold it goes.
//!
//! 1. **One who leaves holds on until others have the part** ([`Engine::leaves_once_handed_back`]). Where the rest
//!    hold it, on the rest of the way or on the way back, the leave is taken at once (#9274). Where they do not, it is
//!    accepted and kept, its Soul is told why, the part goes back at the next tick with the leaver still holding, and
//!    the leave goes through once the crew has its part again.
//! 2. **One who is gone otherwise** (moved by a creator, its body out of the world) holds nothing: who holds is read
//!    each tick from where everybody stands. With too few left the part goes back no further. From where it is it comes
//!    down as a load does that a restart finds on its way ([`Engine::way_let_down`]): straight down, else beside.
//! 3. **A way back that is held up ends**, also where the crew does not reach its part: as in 2.
//!
//! Nothing here names a kind or a role.
use super::*;

/// Why the leave waits of one who holds a part on its way that too few would hold without it.
const LEAVE_HOLDING: &str = "member.leave-holding";

impl Engine {
    /// The bodies that carry crew `activity`'s part as its way in began.
    pub(super) fn way_crew(&self, activity: Id) -> Vec<Id> {
        let held = self.fed_holds.get(&activity);
        held.map(|h| h.holds.iter().map(|h| h.body).collect())
            .unwrap_or_default()
    }

    /// Whether crew `activity`'s part, its node there, rests on something fixed of what it is set in on.
    pub(super) fn way_bears(
        &self,
        tree: &Tree,
        activity: Id,
    ) -> impl Fn((Vec3, replica::pose::Quat)) -> bool + use<> {
        let way = self.asm.as_ref().and_then(|s| s.way_from(activity));
        let fixed =
            way.zip(self.set_held.get(&activity))
                .and_then(|((from, ground, to), (load, ..))| {
                    let floor = from.y - load.carried;
                    let fixed = bay_fixed(tree, &self.loads, ground, to, activity, floor)?;
                    Some((fixed, *load, floor))
                });
        move |at| {
            fixed.as_ref().is_some_and(|(fixed, load, floor)| {
                sim::activity::carry::node_bears(fixed, load, *floor, at).unwrap_or(false)
            })
        }
    }

    /// Whether `n` are enough to hold crew `activity`'s part, brought by `crew`, with its node at `at`.
    pub(super) fn held_by_enough(
        &self,
        tree: &Tree,
        activity: Id,
        n: usize,
        crew: usize,
        at: (Vec3, replica::pose::Quat),
    ) -> bool {
        crate::held_way::enough(n, crew, || self.way_bears(tree, activity)(at))
    }

    /// `body`, apart from crew `activity`, at `grip` of its part from where it stands now, in the crew's ground's frame.
    pub(super) fn apart_reach(
        &self,
        tree: &Tree,
        c: &Controller,
        slots: &Slots,
        activity: Id,
        body: Id,
        grip: &crate::held_way::Grip,
    ) -> Option<crate::assembly::Carrier> {
        let ground = self.crew_ground(tree, activity)?;
        let reach = slots.reach_of(body);
        Some(crate::assembly::Carrier {
            body,
            feet: stands_on(tree, c, ground, body).ok()?,
            more: reach_more(c, body),
            reach: crate::assembly::reach_standing(stands_to_hold(c, body), reach),
            grip: grip.at,
            hands: grip.hands,
        })
    }

    /// The bodies apart from crew `activity` whose leaves wait while they hold its part on its way: the way is judged
    /// without them. None in a joined build, whose members' leaves wait for the step's end.
    pub(super) fn leaving_the_way(&self, tree: &Tree, activity: Id) -> BTreeSet<Id> {
        match steps::member_parent(tree, activity) {
            Some(_) => BTreeSet::new(),
            None => self.leavers(tree, activity).into_values().collect(),
        }
    }

    /// Whether `body`, apart from crew `activity`, has no hand on its load, those who carry it there: it leaves the carry
    /// as it is.
    pub(super) fn apart_empty_handed(&self, tree: &Tree, activity: Id, body: Id) -> bool {
        let everyone = self.activities.everyone(activity).unwrap_or_default();
        let own = everyone.iter().find(|m| m.body == body);
        own.is_some_and(|m| self.activities.is_apart(&m.role))
            && (self.activities.members(activity)).is_some_and(|crew| !crew.is_empty())
            && holds_on(tree, activity).is_none_or(|h| h.of(body).is_none())
    }

    /// Keeps leave `a` of a member apart from crew `activity` who has to go on holding its part
    /// ([`crate::assembly::Assembly::has_to_hold`]) and says why, once. False when it need not: nothing is kept.
    pub(super) fn leaves_once_handed_back(
        &mut self,
        live: &Tree,
        activity: Id,
        a: &Act,
        now: Micros,
    ) -> R<bool> {
        let Some(asm) = self.asm.as_ref() else {
            return Ok(false);
        };
        if !asm.due_to_hold(activity, now).contains(&a.body) {
            return Ok(false);
        }
        let everyone = self.activities.everyone(activity).unwrap_or_default();
        let members: Vec<Id> = everyone.iter().map(|m| m.body).collect();
        let (crew, bears) = (self.way_crew(activity), self.way_bears(live, activity));
        if !asm.has_to_hold(activity, a.body, (&crew, &members), now, &bears) {
            return Ok(false);
        }
        let mut tree = live.frozen();
        let request = a.target.unwrap_or(activity);
        self.keep_parked_leave(&mut tree, request, a, now)?;
        self.leave_waits.insert(a.id, request);
        let part = holds_on(live, activity).map_or_else(|| "a part".to_owned(), |h| show(h.load));
        let why = refusal(
            LEAVE_HOLDING,
            format!(
                "you hold {part} on its way, and without you too few would hold it: you go as soon as others have it"
            ),
        );
        self.say_leave_wait(&mut tree, activity, a.id, Some(&why), now);
        self.collect(None);
        Ok(true)
    }

    /// Crew `activity`'s part is held by its carriers again (#9131). One apart who held it on the way holds it no more:
    /// a carry's holds name its carriers, who are what turns to the load and what its next put is judged on.
    pub(super) fn held_by_crew_alone(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        by: (Id, Id),
        now: Micros,
    ) {
        let (Some(mut h), Some(crew)) =
            (holds_on(tree, activity), self.activities.members(activity))
        else {
            return;
        };
        let all = h.holds.len();
        h.holds.retain(|x| crew.iter().any(|m| m.body == x.body));
        if h.holds.len() == all {
            return;
        }
        h.since = now;
        self.activities.next = tree.next();
        let word = (now, Actor::Soul(by.1), Cause::Intent(by.0));
        if let Err(r) = self.activities.carry_grips(tree, activity, &h, word) {
            eprintln!("worldd: the grips of {} were not said: {r}", show(activity));
        }
    }

    /// Whether everybody who carried crew `activity`'s part as its way in `s` began reaches its own hold where the part
    /// is now.
    pub(super) fn crew_has_it(
        &self,
        tree: &Tree,
        c: &Controller,
        slots: &Slots,
        activity: Id,
        s: &crate::assembly::Setting,
    ) -> bool {
        self.fed_holds.get(&activity).is_some_and(|full| {
            let near = self.reaches_of(tree, c, slots, activity, full);
            near.len() == full.holds.len()
                && crate::assembly::out_of_reach(&near, s.checked.1).is_ok()
        })
    }

    /// Ends the way back of crew `activity`'s part, which too few hold where it is: the part comes down from there as a
    /// load does that a restart finds on its way ([`Engine::rider_held`]), its holder gone: straight down where it is
    /// borne and nobody is, else beside, and never kept in the air while a place takes it ([`Engine::gone_down`]).
    pub(super) fn way_let_down(
        &mut self,
        tree: &mut Tree,
        c: &Controller,
        activity: Id,
        now: Micros,
    ) {
        let ended = (self.asm.as_mut()).and_then(|s| s.end_return(tree, activity, now));
        let Some((s, effects)) = ended else { return };
        self.send(vec![(s.by, effects)]);
        self.walk_back.retain(|(a, ..)| *a != activity);
        self.set_held.remove(&activity);
        self.set_sides.remove(&activity);
        self.held_by_crew_alone(tree, activity, s.by, now);
        let load = (activity, s.part);
        if self.rider_held(tree, c, load, now, None, "souls:partner-left") {
            self.rider_down(tree, c, activity, now);
        }
        self.collect(None);
    }
}
