//! Steps authorized by a current activity membership. The next step is read from the world and its entry;
//! a member's join remains the cause of each world-authored move until that member leaves.
use super::*;

#[path = "engine/required_leave.rs"]
mod required_leave;
pub(super) use required_leave::Departures;
#[path = "engine/asks_aside.rs"]
mod asks_aside;
pub(super) use asks_aside::AskedAside;
#[path = "engine/carried_aside.rs"]
mod carried_aside;
use carried_aside::Because;
pub(super) use carried_aside::{Aside, Turns};
#[path = "engine/lies_there.rs"]
mod lies_there;
pub(super) use lies_there::{Lies, OwnWay};
#[path = "engine/quiet.rs"]
mod quiet;
pub(super) use quiet::Quiet;
#[path = "engine/backs_out.rs"]
mod backs_out;
#[path = "engine/stands_back.rs"]
mod stands_back;
#[cfg(debug_assertions)]
pub(super) use backs_out::Stops;
#[path = "engine/who_carries.rs"]
mod who_carries;
pub(super) use who_carries::Failed;
use who_carries::Whose;
#[path = "engine/lies_above.rs"]
pub(crate) mod lies_above;
use lies_above::lies_above;
#[path = "engine/site_free.rs"]
mod site_free;
pub(super) use site_free::Grounds;

/// How long a crew that holds its part may have a carrier still on its way to its place by it before its build says
/// so, µs of world time (#8717): the carrier goes on, and the build says why it waits.
const SETTLING_SAID: Micros = 5_000_000;
/// How long the leader of a crew that has lifted its part may come no nearer the place it walks to before its build
/// says so, µs of world time (#9201): the walk goes on, and the build says why it waits.
pub(super) const LED_SAID: Micros = 10_000_000;
/// How far past touching a body that held a crew's walk up stands from each of its carriers when the way counts as
/// clear of it and the walk is asked again, µm (#9201).
const HELD_CLEAR: i64 = 300_000;
/// How long before the world gives that walk up, sets the part down and passes its place over (#9201): two of a
/// walk's own limits without progress (15 s each), so a crowd that passes, or one body that steps aside when told,
/// has had a whole second try; the place walker's own retries would hold the part up for 90 s.
pub(crate) const LED_GIVEN_UP: Micros = 30_000_000;
/// How far beyond the room a carried part's way takes a body may stand to be the one whose move has the place tried
/// again, µm.
const LED_NEAR: i64 = 1_000_000;
/// How much nearer its place a leader has to come for that to count as progress, µm.
const LED_NEARER: i64 = 100_000;
/// A first sample well before the settling notice. Renew it when the lead makes progress.
const LED_SAMPLE: Micros = 1_000_000;

/// Distance left to a carried place once the leader stops, using the offset
/// the accepted Follow ends at (including a turn or an extended span).
fn follow_gap(
    order: &sim::orders::What,
    front: Id,
    at: Vec3,
    here: Vec3,
    occupied: bool,
) -> Option<(i64, Vec3)> {
    let sim::orders::What::Follow {
        leader,
        at: Some(offset),
        turn,
        ..
    } = order
    else {
        return None;
    };
    if occupied || *leader != front {
        return None;
    }
    let [dx, dz] = turn.map_or(*offset, |(_, end)| end);
    let goal = at.plus(Vec3::new(dx, 0, dz)).ok()?;
    let gap = apart(here, goal);
    (gap > skills::close::THERE).then_some((gap, goal))
}

#[test]
fn i9242_only_a_follower_short_of_its_own_place_counts() {
    let front = Id::new(replica::ids::Scope([7; 16]), 1).unwrap();
    let order = sim::orders::What::Follow {
        leader: front,
        band: (0, 0),
        beside: None,
        at: Some([-500_000, 0]),
        turn: Some(([0, 0], [0, 500_000])),
    };
    let gap = |z, busy| follow_gap(&order, front, Vec3::ZERO, Vec3::new(0, 0, z), busy);
    assert_eq!(gap(500_000, false), None);
    assert_eq!(gap(500_000 - skills::close::THERE, false), None);
    assert_eq!(gap(0, true), None);
    assert_eq!(gap(0, false), Some((500_000, Vec3::new(0, 0, 500_000))));
}

/// `mover` carries its crew's part and has not come to its place by it, `waited` µs since.
fn unsettled(mover: Id, waited: Micros) -> Refusal {
    refusal(
        "member.crew-settling",
        format!(
            "{} holds its crew's part and has not come to its place by it for {} s",
            show(mover),
            waited / 1_000_000
        ),
    )
}

/// `r` with who stands beside the way it tells of, where somebody does (#9242): a fact, not a cause.
fn beside_its_way(mut r: Refusal, near: Option<Id>) -> Refusal {
    if let Some(id) = near {
        r.detail = format!("{}; {} stands beside its way", r.detail, show(id));
    }
    r
}

fn led_held_up(leader: Id, goal: Vec3, secs: Micros) -> Refusal {
    refusal(
        "member.crew-held-up",
        format!(
            "{} leads its crew's lifted part to ({}, {}) mm and has come no nearer for {secs} s",
            show(leader),
            goal.x / 1000,
            goal.z / 1000,
        ),
    )
}
/// #8774: how long a body on the part a crew is about to take, whom the build does not walk off, is given to go by
/// before the place is passed over, µs of world time.
const CROSSING: Micros = 5_000_000;
/// How long a working place a body kept a member off is left before it is tried again though that body has not moved,
/// µs of world time (#9185): only while its build has nothing else to do.
const STATION_AGAIN: Micros = 60_000_000;

/// Where `body` stands over the ground now, µm: one in a seat at that seat's point where the seat is, so a chair carried
/// off with its sitter takes the sitter along (#9185).
pub(super) fn stands_at(
    tree: &Tree,
    entries: &Json,
    c: &Controller,
    body: Id,
    now: Micros,
) -> Option<Vec3> {
    let (_, [x, z]) = feet_of(tree, entries, &c.body(body)?.pose, now);
    Some(Vec3::new(x, 0, z))
}

/// What kept a member off its working place once the walk to it was given up (#9185), and when it is tried again: as
/// soon as the body it names has moved, and by [`Until`].
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct KeptOff {
    /// The body on the place, standing or in a seat there, else the one across the straight way to it. None when the
    /// world sees none, or only one in a closed container, which is never named.
    by: Option<InTheWay>,
    until: Until,
    /// How often it was tried again with the same one there, who keeps its place (#11082).
    rounds: u32,
    /// Whether the one it names, a member with nothing to do, stands back for it now (#11082).
    back: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct InTheWay {
    body: Id,
    /// Where it stood or sat, over the ground ([`stands_at`]).
    stood: Vec3,
    /// A member of the build: the world walks it, and nobody is asked to.
    member: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Until {
    /// No walk leads there over the ground: something at rest is there, a seat as well as a wall. Tried again once the
    /// ground there has changed so that one does ([`leads_to`]); until then it is stated once, whatever else on that
    /// ground changes.
    Ground,
    /// A walk does lead there: tried again at this time at the latest.
    At(Micros),
    /// The ground leads there, but something hangs too low for this one's head (#8145): at the place itself (true), or
    /// about where its walk ended, so that whoever stood still beside that shut its way. Others go there meanwhile. It is
    /// tried again once the place is clear, at this time at the latest.
    Low(Micros, bool),
    /// Only nearby ground is usable. Remember an occupant for movement
    /// independently of whether it can be named in a public wait.
    Near(Micros, Option<InTheWay>),
}

impl KeptOff {
    /// Whether what kept it has changed: the body it names has moved off or is gone, by the rule a passed-over place
    /// is tried again by ([`crate::assembly::moved_off`]), or the ground `leads` there now.
    fn changed(&self, leads: impl FnOnce() -> bool, body_at: impl Fn(Id) -> Option<Vec3>) -> bool {
        let moved = match self.until {
            Until::Near(_, kept) => kept,
            _ => self.by,
        }
        .is_some_and(|w| crate::assembly::moved_off(w.stood, body_at(w.body)));
        moved || (matches!(self.until, Until::Ground | Until::Low(_, true)) && leads())
    }

    /// Whether its time is up.
    pub(crate) fn due(&self, now: Micros) -> bool {
        matches!(self.until, Until::At(again) | Until::Low(again, _) | Until::Near(again, _) if now >= again)
    }

    /// #11082: kept again, now, as `was` has it, by the same one, who keeps its place: each such wait is longer than the
    /// last ([`crate::assembly::minutes_after`]).
    fn again(&mut self, was: &KeptOff, now: Micros) {
        if self.by.is_some() && self.by == was.by && matches!(self.until, Until::At(_)) {
            self.rounds = was.rounds + 1;
            self.until = Until::At(now + self.minutes() * STATION_AGAIN);
        }
    }

    fn minutes(&self) -> i64 {
        crate::assembly::minutes_after(self.rounds)
    }

    /// The body it names, as the fact a refusal was tested against.
    fn tested(&self) -> Option<sim::activity::Tested> {
        self.by.map(|w| sim::activity::Tested::Body(w.body))
    }
}

/// A working place of a build that a member was kept off (#9185): the build does what needs another place meanwhile. In
/// memory only: after a restart the place is simply tried. `body` was kept off it; `joins`: the build's members then,
/// of whom another may reach it.
pub(super) struct StationOff {
    body: Id,
    node: Id,
    at: Vec3,
    kept: KeptOff,
    joins: BTreeSet<Id>,
    said: Refusal,
}

impl StationOff {
    /// Whether it is off for its body's head alone (#8145).
    fn low(&self) -> bool {
        matches!(self.kept.until, Until::Low(..))
    }

    /// Whether it is the place at `at` on `node` that `who` was kept off, though the ground leads there and nobody but its
    /// build's own members is in the way (#9142): another of them may go there in its stead.
    fn lets_another(&self, who: Id, node: Id, at: Vec3) -> bool {
        (self.body, self.node, self.at) == (who, node, at)
            && self.kept.by.is_none_or(|w| w.member)
            && matches!(self.kept.until, Until::At(_) | Until::Low(..))
    }

    /// Whether it is off for `who`: what is too low for one's head is no reason for another.
    fn shuts(&self, who: Option<Id>) -> bool {
        !self.low() || who.is_none_or(|w| w == self.body)
    }
}

/// Whether the ground leads `body` to `at` on `node` for its size, by the map as it is now: two lookups in it. Yes of a
/// body that is gone, for the next one to find out.
fn leads_to(b: &crate::bodies::Bodies, body: Id, node: Id, at: Vec3) -> bool {
    b.runner
        .controller
        .body(body)
        .is_none_or(|m| match m.pose.frame.node == node {
            true => b.town.may_walk_to(m, at),
            // #9142: up a ladder onto a floor of the build, and down again.
            false => (b.town.walk_spot(m, node, at))
                .is_some_and(|p| apart(p, at) <= crate::bodies::ON_PLACE),
        })
}

/// Nearby fine points on the worker's own connected walking map, if any.
/// Require a map start explicitly. The walker's general spot lookup also
/// serves people getting up from a seat, who can start off the map.
pub(crate) fn station_points(
    b: &crate::bodies::Bodies,
    body: Id,
    node: Id,
    at: Vec3,
) -> Option<Vec<Vec3>> {
    let c = &b.runner.controller;
    let m = c.body(body)?;
    if node != b.town.ground
        || m.pose.frame.node != node
        || m.pose.frame.slot.is_some()
        || c.carried(body)
        || b.town.in_passage_by(m, node, at, 0)
        || !b.town.may_walk_to(m, m.pose.position)
    {
        return None;
    }
    let points: Vec<_> = sim::spots::fine_places(at, crate::bodies::ON_PLACE)
        .filter_map(|p| b.town.walk_spot(m, node, p))
        .filter(|p| apart(*p, at) <= crate::bodies::ON_PLACE)
        .collect();
    (!points.is_empty()).then_some(points)
}

/// The turn a part lies at to be raised into a place it stands in at `stands`, from the side `yaw` (mdeg) away from the
/// place's own.
fn laid(stands: Quat, yaw: i64) -> Result<Quat, replica::pose::PoseRefusal> {
    stands
        .then(Quat::from_yaw_mdeg(yaw)?)?
        .then(Quat::new(759_250_125, -759_250_125, 0, 0)?)
}

/// Whether `p` lies on the ground behind one who looks from `at` along `toward`, less than `far` µm away.
fn behind((at, toward): (Vec3, Vec3), p: Vec3, far: i64) -> bool {
    let (x, z) = (
        i128::from(p.x) - i128::from(at.x),
        i128::from(p.z) - i128::from(at.z),
    );
    x * i128::from(toward.x) + z * i128::from(toward.z) < 0
        && x * x + z * z < i128::from(far).pow(2)
}

/// Whether `node` is a floor of a part that stands in a place of `plan` (#9142).
fn on_build(tree: &Tree, plan: Id, node: Id) -> bool {
    let of = |id: Id| tree.node(tree.handle(id)?);
    let part = of(node).and_then(|n| of(n.parent()?));
    part.is_some_and(|n| n.parent() == Some(plan) && n.slot().is_some())
}

/// Whether the ground leads `body` to the working place `at` or to a point near enough to it to work from.
pub(crate) fn comes_to(b: &crate::bodies::Bodies, body: Id, node: Id, at: Vec3) -> bool {
    leads_to(b, body, node, at) || station_points(b, body, node, at).is_some()
}

/// [`off_place`] for a crew whose walk with its part is given up (#9201): what kept its leader off, and the body that
/// names, with where it stood, as the fact stated beside it: both say the same one. A member of the build is
/// left anonymous, for nobody is asked to move it. When the place is tried again is said by what passes it over
/// ([`crate::assembly::Assembly::skip`]).
fn off_given_up(kept: &KeptOff, public: impl Fn(Id) -> bool) -> (Refusal, Option<(Id, Vec3)>) {
    if kept.by.is_some_and(|w| !public(w.body)) {
        return (
            refusal(
                "member.place-unreachable",
                "a carrier could not reach its working place",
            ),
            None,
        );
    }
    let place = "a carrier could not reach its working place";
    let detail = match (kept.by, kept.until) {
        (Some(w), _) if w.member => format!("{place}: a member is in the way"),
        (Some(w), _) => format!("{place}: {} is in the way", show(w.body)),
        (None, Until::Ground) => format!("{place}: no ground leads there for it"),
        (None, Until::Near(..)) => {
            format!("{place}, though there is standing room nearby on the map")
        }
        (None, Until::Low(_, there)) => format!("{place}: {}", too_low(there)),
        (None, Until::At(_)) => format!("{place}, though the ground leads there"),
    };
    let named = kept.by.filter(|w| !w.member).map(|w| (w.body, w.stood));
    (refusal("member.place-unreachable", detail), named)
}

/// An order to ask a build's free members in, by index, and the two who changed places in it, if it is only those two.
type StandIn = (Option<(usize, usize)>, Vec<usize>);

/// How far whoever stands in for another is from their own place in the work, -1 with none there; then how high their head
/// is, µm (#8145).
type Best = (i64, i64);

/// The orders to ask a build's free members in, by index, where some were kept off a place for their head alone (`kept`,
/// #8145): each of those changed with each of the others, by whom (the pair), and with several of them at last all of them
/// behind the others, for one change leaves another of them in front.
fn stand_ins(kept: &[bool]) -> Vec<StandIn> {
    let of = |is: bool| (0..kept.len()).filter(move |&k| kept[k] == is);
    let mut orders: Vec<_> = of(true)
        .flat_map(|i| of(false).map(move |j| (i, j)))
        .map(|(i, j)| {
            let mut order: Vec<usize> = (0..kept.len()).collect();
            order.swap(i, j);
            (Some((i, j)), order)
        })
        .collect();
    if of(true).nth(1).is_some() && !orders.is_empty() {
        orders.push((None, of(false).chain(of(true)).collect()));
    }
    orders
}

/// Who goes, of a build's free members, where all that is left needs a place that some were kept off for their head alone
/// (#8145). `once`: who was, however long ago; `still`: whose time is not up; `late`: whether anybody's is. `ask` gives an
/// order's work and what is to be least for it ([`Best`]); `fresh`: only work that sends nobody to where it was too low
/// for them once. Those whose time is up are asked again only after that: they would relieve each other there for good,
/// and somebody else would never be asked.
fn instead<W>(
    (once, still): (&[bool], &[bool]),
    late: bool,
    mut ask: impl FnMut(&StandIn, bool) -> Option<(Best, W)>,
) -> Option<W> {
    let mut best = |kept: &[bool], fresh: bool| {
        let orders = stand_ins(kept);
        let asked = orders.iter().filter_map(|o| ask(o, fresh));
        asked.min_by_key(|w| w.0)
    };
    best(once, true)
        .or_else(|| late.then(|| best(still, false)).flatten())
        .map(|w| w.1)
}

/// Why the follow of a carrier ends who has not come to their place: no way there, a place not kept, or the rule a follow
/// starts by (#3915).
const UNREACHED: [&str; 3] = [
    skills::close::NO_WAY,
    skills::close::LOST_PLACE,
    sim::orders::TARGET_GONE,
];

/// Whether follow `order` is the one that `ended` with its carrier short of their place (#8776).
pub(crate) fn short_of_its_place(ended: Option<(Id, &str)>, order: Id) -> bool {
    ended.is_some_and(|(of, why)| of == order && UNREACHED.contains(&why))
}

/// Where something hangs too low for one's head ([`Until::Low`]): over the place, or beside where it stood when its walk
/// ended. The ground leads there all the same then, so this says no more than that it had little room.
fn too_low(there: bool) -> &'static str {
    match there {
        true => "something hangs too low there for its head",
        false => "it has little room beside something too low for its head",
    }
}

fn off_place(body: Id, node: Id, at: Vec3, kept: &KeptOff) -> Refusal {
    let place = format!(
        "{} could not reach the working place at ({}, {}) mm on {}",
        show(body),
        at.x / 1000,
        at.z / 1000,
        show(node)
    );
    const WAIT: &str = "The builders have nothing to do for this: the place is tried again";
    let detail = match (kept.by, kept.until) {
        (Some(w), until) => {
            let by = show(w.body);
            let or = match until {
                Until::Ground => "the ground there has changed".to_owned(),
                Until::At(_) if kept.rounds > 0 => {
                    format!("{} minutes have passed", kept.minutes())
                }
                Until::At(_) | Until::Low(..) | Until::Near(_, _) => "a minute on".to_owned(),
            };
            let next = match (w.member, kept.back) {
                (true, true) => stands_back::stands_back(&by),
                (true, false) => " Next, both wait.".to_owned(),
                (false, _) => format!(" Next, {by} moves away."),
            };
            format!("{place}: {by} is in the way. {WAIT} once {by} has moved, or {or}.{next}")
        }
        (None, Until::Ground) => format!(
            "{place}: no ground leads there for it. {WAIT} once the ground there has changed or a member joins or leaves. Next, clear the place, or let another worker join."
        ),
        (None, Until::Near(..)) => format!(
            "{place}, though there is standing room nearby on the map. {WAIT} within a minute."
        ),
        (None, Until::Low(_, there)) => {
            let next = match there {
                true => format!(
                    " Next, one of no more than {} mm joins.",
                    sim::ground::BODY_HIGH
                ),
                false => String::new(),
            };
            let low = too_low(there);
            format!("{place}: {low}. {WAIT} by another member, or a minute on.{next}")
        }
        (None, Until::At(_)) => {
            format!("{place}, though the ground leads there. {WAIT} a minute on.")
        }
    };
    refusal("member.place-unreachable", detail)
}

/// A joined build's member's turn at its work ([`by_turn`]).
#[derive(Clone, Copy, Default)]
pub(super) struct Turn {
    /// The part its crew has, or had last and has not brought into its place: laid down to be taken up again, it is
    /// still this turn's.
    part: Option<Id>,
    /// When its last turn ended: a part of its crew's came into its place, and it let go of it.
    ended: Option<Micros>,
    /// It has not worked since, nor been sent back from the build ([`Engine::stand_back`]).
    stays: bool,
    /// #11082: the part, and its place, that it was sent onto its very working place for, from beside it.
    onto: Option<(Id, u64)>,
}

/// Puts first, of a build's `free` members in the order they joined, the `crew` whose turn it is: whose last turns
/// ended longest ago, one who has had none before all of them, equals as they joined. Turns are taken only while enough
/// have nothing in hand for two whole crews, those of the build who are `stepping` back from it among them, and a crew
/// stays in the order it joined.
fn by_turn(free: &mut [&Member], crew: usize, stepping: usize, turns: &BTreeMap<Id, Turn>) {
    if free.len() < crew || free.len() + stepping < 2 * crew {
        return;
    }
    let mut waited = free.to_vec();
    waited.sort_by_key(|m| turns.get(&m.body).and_then(|t| t.ended));
    free.sort_by_key(|m| !waited[..crew].iter().any(|w| w.body == m.body));
}

/// A build's `free` members with those whose turn it is first ([`by_turn`]) and what `ask` gives for them, where that is
/// another order than theirs. #8145: `ask` is told to send nobody by their turn to where it was too low for them once,
/// however long ago: turns stay as they are until a part is in its place, so it would send them there for good.
fn in_turn<'a, W>(
    free: &[&'a Member],
    crew: usize,
    stepping: usize,
    turns: &BTreeMap<Id, Turn>,
    ask: impl FnOnce(&[&'a Member], bool) -> Option<W>,
) -> Option<(Vec<&'a Member>, W)> {
    let mut turn = free.to_vec();
    by_turn(&mut turn, crew, stepping, turns);
    let other = turn.iter().zip(free).any(|(a, b)| a.body != b.body);
    let work = other.then(|| ask(&turn, true)).flatten()?;
    Some((turn, work))
}

/// The work `choose` gives without the working places in `off` (#9185): one that needs such a place is passed over
/// for the next, a part and its place at a time (what `choose` is told to avoid). With nothing else to do, a place
/// whose time is up is tried again; else the first such place's reason is the build's. The work's places are for `who`,
/// in that order ([`StationOff::shuts`]). `passed` is told of each place in `off` that work is passed over for.
fn around_stations<E: Into<crate::assembly::Stated>>(
    off: &[StationOff],
    who: &[Id],
    now: Micros,
    choose: impl Fn(&BTreeSet<(u64, Id)>) -> Result<Work, E>,
    crossing: impl Fn(&Work) -> Option<crate::assembly::Stated>,
    passed: impl Fn(&StationOff, u64),
) -> Result<Work, crate::assembly::Stated> {
    let without = |late: bool| {
        let (mut avoid, mut said) = (BTreeSet::new(), None);
        loop {
            let work = match choose(&avoid) {
                Ok(work) => work,
                Err(r) => return Err(said.unwrap_or_else(|| r.into())),
            };
            if let Some((part, slot)) = work.0
                && let Some(r) = crossing(&work)
            {
                if !avoid.insert((slot, part)) {
                    return Err(r);
                }
                said.get_or_insert(r);
                continue;
            }
            let kept = off.iter().find(|s| {
                !(late && s.kept.due(now))
                    && work.1.iter().enumerate().any(|(k, (n, p, _))| {
                        (*n, *p) == (s.node, s.at) && s.shuts(who.get(k).copied())
                    })
            });
            match (kept, work.0) {
                (Some(s), Some((part, slot))) if avoid.insert((slot, part)) => {
                    passed(s, slot);
                    said.get_or_insert_with(|| s.said.clone().into());
                }
                _ => return Ok(work),
            }
        }
    };
    without(false).or_else(|r| {
        if off.iter().any(|s| s.kept.due(now)) {
            without(true)
        } else {
            Err(r)
        }
    })
}

/// Whether `effects` put a thing into a place of another, or take one out of the world or from where it was, or say
/// whose hands a load is on: what a body's hands hold, or are on, may be other after them (#9223).
pub(super) fn changes_hands(effects: &[Effect]) -> bool {
    use replica::effects::{Body, Change, TransferRec};
    use sim::activity::carry::grips::F_GRIPS;
    effects.iter().any(|e| match &e.body {
        Body::Transfer(TransferRec::Leave { .. }) => true,
        Body::Changes(changes) => changes.iter().any(|c| match &c.change {
            Change::Create { pose, .. } => pose.frame.slot.is_some(),
            Change::Reparent { .. } | Change::Remove { .. } => true,
            Change::Set { field, .. } => *field == F_GRIPS,
            _ => false,
        }),
        _ => false,
    })
}

/// The nearest place on `ground` beside body `id` that it may walk to and that `cut` does not take, no other body within
/// its room there, and the way it faces as it goes (#9197). None where there is none within the rings searched.
fn clear_place(
    b: &crate::bodies::Bodies,
    ground: Id,
    id: Id,
    cut: impl Fn(Vec3) -> R<bool>,
) -> R<Option<(Id, Vec3, Quat)>> {
    let c = &b.runner.controller;
    let Some(body) = c.body(id).filter(|m| m.pose.frame.node == ground) else {
        return Ok(None);
    };
    let (at, radius) = (body.pose.position, class_radius(c, id));
    let vacant = |p| {
        c.bodies().all(|other| {
            other.id == id
                || other.pose.frame.node != ground
                || apart(other.pose.position, p) > (radius + class_radius(c, other.id)) * 1000
        })
    };
    for d in (1..=sim::spots::RINGS).map(|k| k * sim::spots::PITCH) {
        for (dx, dz) in [(d, 0), (-d, 0), (0, d), (0, -d)] {
            let p = at
                .plus(Vec3::new(dx, 0, dz))
                .map_err(|_| invalid_station())?;
            if check_delta(at, p).is_ok() && !cut(p)? && vacant(p) && b.town.may_walk_to(body, p) {
                let face = sim::controller::facing_toward(at, p).unwrap_or(Quat::IDENTITY);
                return Ok(Some((ground, p, face)));
            }
        }
    }
    Ok(None)
}

impl Engine {
    /// What kept `body`, a member of `build`, off its place `at` on `node` as its walk there was given up (#9185), read
    /// once then: whether the ground leads there for its size, then the bodies over that ground: the nearest on the place
    /// within the room the two keep, else, where the ground leads there, the nearest within that room of the straight way.
    /// Where no walk leads to the exact point, check the seat there first. For a station with
    /// nearby usable points, name a standing bystander only if it keeps all of those points.
    pub(crate) fn kept_off(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (build, body): (Id, Id),
        (node, at): (Id, Vec3),
        now: Micros,
        station: bool,
    ) -> KeptOff {
        let c = &b.runner.controller;
        let from = c
            .body(body)
            .filter(|_| leads_to(b, body, node, at))
            // In `node`'s frame, also from another floor: the way from there is compared with who stands by it.
            .map(|m| feet_on(tree, node, m).unwrap_or(m.pose.position));
        let low = c.body(body).is_some_and(|m| b.town.low_at(m, node, at));
        let size = body_class(c, body);
        let members = self.activities.members(build).unwrap_or_default();
        // One in a seat too, which [`Controller::bodies`] leaves out. #11082: and one on another floor level with this one,
        // each floor of a build has its own: where it is seen from here, and where it stands on its own.
        let over: Vec<(Id, Vec3, i64, Vec3)> = c
            .ids()
            .filter_map(|id| c.body(id))
            .filter(|o| o.id != body && (from.is_some() || o.pose.frame.slot.is_some()))
            .filter_map(|o| {
                let (floor, [x, z]) = feet_of(tree, &self.entries, &o.pose, now);
                let room = size.apart_mm(body_class(c, o.id)) * 1000;
                let stood = Vec3::new(x, 0, z);
                if floor == node {
                    return Some((o.id, stood, room, stood));
                }
                let here = feet_on(tree, node, o)?;
                ((here.y - at.y).abs() < skills::route::LEVEL).then_some((
                    o.id,
                    Vec3::new(here.x, 0, here.z),
                    room,
                    stood,
                ))
            })
            .collect();
        let nearest = |to: Vec3, met: &dyn Fn(Vec3, i64) -> bool| {
            over.iter()
                .filter(|(id, p, room, _)| {
                    met(*p, *room) && shown_as(tree, Some(&self.closed), *id) == *id
                })
                .min_by_key(|(id, p, ..)| (apart(*p, to), *id))
                .map(|&(id, _, _, stood)| InTheWay {
                    body: id,
                    stood,
                    member: members.iter().any(|m| m.body == id),
                })
        };
        let on_it = nearest(at, &|p, room| apart(p, at) < room);
        // Only an ordinary station can use the nearby places. Once per
        // refusal, at most two fine rings. These lookups grant no walk.
        // #9142: too low for its head, it is another's to go to, whatever room there is beside it.
        if station
            && !low
            && from.is_none()
            && on_it.is_none()
            && let Some(points) = station_points(b, body, node, at)
        {
            let by = c
                .ids()
                .filter_map(|id| {
                    let o = c.body(id)?;
                    if id == body
                        || o.pose.frame.node != node
                        || o.pose.frame.slot.is_some()
                        || c.carried(id)
                        || b.moving(id).is_some()
                        || members.iter().any(|m| m.body == id)
                    {
                        return None;
                    }
                    // Any one fine point outside the other body's room
                    // rules it out. Leave a mm on each axis for map rounding.
                    let other = body_class(c, id);
                    let room = sim::spots::still_room(size, other, true) + 1_000;
                    if (o.pose.position.x - points[0].x).abs() > room
                        || (o.pose.position.z - points[0].z).abs() > room
                        || o.linear != Vec3::ZERO
                    {
                        return None;
                    }
                    let p = b.town.walk_spot(o, node, o.pose.position)?;
                    points
                        .iter()
                        .all(|&q| sim::spots::kept_by_standing(size, q, true, other, p))
                        .then_some(InTheWay {
                            body: id,
                            stood: Vec3::new(o.pose.position.x, 0, o.pose.position.z),
                            member: false,
                        })
                })
                .min_by_key(|w| (apart(w.stood, at), w.body));
            return KeptOff {
                by: by.filter(|w| self.visible_beside(tree, build, w.body)),
                until: Until::Near(now + STATION_AGAIN, by),
                rounds: 0,
                back: false,
            };
        }
        // #11082: or whoever the walkers' own rule found across the way it took, as it came no nearer.
        let across = || {
            let shut = b.unstuck.ladder.shut.get(&body)?;
            shut.iter().find_map(|id| {
                let (.., stood) = over.iter().find(|(o, ..)| o == id)?;
                (shown_as(tree, Some(&self.closed), *id) == *id).then_some(InTheWay {
                    body: *id,
                    stood: *stood,
                    member: members.iter().any(|m| m.body == *id),
                })
            })
        };
        let by = on_it
            .or_else(|| {
                let from = from?;
                nearest(from, &|p, room| turning::near_chord(from, at, p, room))
            })
            .or_else(across);
        // #8145: one that stands beside what hangs too low for its head has less room to get by the others of its build
        // than they have: one of them may go there in its stead.
        // Not for one who carries the build's part: nobody takes a carrier's place.
        let shut_in = station
            && from.is_some()
            && by.is_none_or(|w| w.member)
            && (c.body(body)).is_some_and(|m| b.town.low_near(m, skills::route::RANGE));
        KeptOff {
            by: by.filter(|_| !shut_in),
            until: match from {
                Some(_) if shut_in => Until::Low(now + STATION_AGAIN, false),
                Some(_) => Until::At(now + STATION_AGAIN),
                None if low => Until::Low(now + STATION_AGAIN, true),
                None => Until::Ground,
            },
            rounds: 0,
            back: false,
        }
    }

    /// Read this tick's already written effects as well as the committed world, without a second world state: the
    /// forms' first, as they are written ([`Engine::forms_wrote`]).
    pub(crate) fn member_tree(&self, live: &Tree) -> R<Tree> {
        let mut tree = live.frozen();
        if !self.forms_out.is_empty() && self.applied_to(&mut tree, self.forms_out.clone()).is_err()
        {
            // One the world would refuse is written by its own intent's part (`Clock::write_forms`), and so is it read
            // here: it stands in no other act's way.
            let mut groups: Vec<(Cause, Vec<Effect>)> = Vec::new();
            for e in &self.forms_out {
                match groups.iter_mut().find(|(c, _)| *c == e.envelope.cause) {
                    Some((_, g)) => g.push(e.clone()),
                    None => groups.push((e.envelope.cause, vec![e.clone()])),
                }
            }
            for (_, group) in groups {
                let _ = self.applied_to(&mut tree, group);
            }
        }
        for e in &self.out {
            self.applied_to(&mut tree, vec![e.clone()])?;
        }
        Ok(tree)
    }

    /// `effects` applied to `tree` as one part, numbered from its next sequence; refused, nothing changes.
    fn applied_to(&self, tree: &mut Tree, mut effects: Vec<Effect>) -> R<()> {
        for (e, n) in effects.iter_mut().zip(tree.next()..) {
            e.envelope.sequence = n;
        }
        let part = replica::effects::Part::of_effects(self.header.hash().to_bytes(), effects)?;
        tree.apply(&self.header, &part)
    }

    /// The place walk `key` (activity, body) started, published as that member's step (`souls:member-step`) with
    /// its join as the cause: published only once the walk is under way.
    fn member_walk_said(
        &mut self,
        live: &Tree,
        (activity, body): (Id, Id),
        (soul, join): (Id, Id),
        (node, point): (Id, Vec3),
        now: Micros,
    ) -> R<()> {
        let mut tree = self.member_tree(live)?;
        self.activities.next = tree.next();
        self.activities.member_step(
            &mut tree,
            Ask {
                soul,
                intent: join,
                at: now,
            },
            activity,
            body,
            "souls:walk",
            node,
            Some(point),
        )?;
        self.collect(None);
        Ok(())
    }

    /// The activities whose entry gives their members their places and moves (`member_steps` is `moves`).
    pub(crate) fn member_activities(&self) -> BTreeSet<Id> {
        self.activities
            .memberships()
            .filter(|(_, kind, _)| self.member_mode(kind) == Some("moves"))
            .map(|(id, _, _)| id)
            .collect()
    }

    /// The joins of the members of [`Engine::member_activities`] among `places` ([`Engine::pending_places`]), by
    /// (activity, body): each such member walks to its place under its own join (`Bodies::take_places_by`), as every
    /// member walks to its place: the same arrival, the same bounded walks again, the same members left off theirs.
    pub(crate) fn member_joins(
        &self,
        places: &[(Id, Id, Id, Id, Vec3, replica::pose::Quat)],
    ) -> BTreeMap<(Id, Id), Id> {
        let owned = self.member_activities();
        if owned.is_empty() {
            return BTreeMap::new();
        }
        places
            .iter()
            .filter(|p| owned.contains(&p.0))
            .filter_map(|&(activity, body, ..)| {
                let m = self.activities.everyone(activity)?;
                Some(((activity, body), m.iter().find(|m| m.body == body)?.intent))
            })
            .collect()
    }

    /// Each place walk of such a member that `walked` names as just started, published as its step.
    pub(crate) fn member_steps_said(
        &mut self,
        live: &Tree,
        c: &mut Controller,
        places: &[(Id, Id, Id, Id, Vec3, replica::pose::Quat)],
        walked: &[(Id, Id)],
        joins: &BTreeMap<(Id, Id), Id>,
        now: Micros,
    ) {
        for &(activity, body, soul, node, point, face) in places {
            let key = (activity, body);
            let Some(&join) = joins.get(&key).filter(|_| walked.contains(&key)) else {
                continue;
            };
            // #9201: a step clear is its Soul's leave going on, not a step of the build's; nor is that of one who stands
            // back from the build and has left it by now.
            let gone = !self.member(activity, body);
            let left = |s: &StepClear| gone || matches!(s.why, Steps::Left(_));
            if !self.join_current(activity, body, join)
                || self.step_clears.get(&body).is_some_and(left)
            {
                continue;
            }
            if self.carries.contains_key(&activity) && member_parent(live, activity).is_some() {
                let heading = face
                    .rotate(Vec3::new(1_000_000, 0, 0))
                    .ok()
                    .map(|v| [v.x, v.z]);
                self.mark_walk(
                    join,
                    body,
                    &BTreeMap::from([(CREW_WALK, activity.to_value())]),
                );
                self.walked(live, c, body, join, now, true, Some((node, point)), heading);
            }
            if let Err(r) = self.member_walk_said(live, key, (soul, join), (node, point), now) {
                eprintln!("worldd: a member's step was not written: {r}");
            }
        }
    }

    /// The opt-in belongs to the hashed entry's state, never to an engine kind or role name.
    pub(crate) fn member_mode(&self, kind: &Name) -> Option<&str> {
        let name = plain(kind.as_str()).strip_suffix("_activity")?;
        let entries = self.entries.obj()?;
        mode_of(&entries.iter().find(|(k, _)| k == name)?.1)
    }

    /// #7793: whether the joined activity `kind` takes its plan apart: its entry's state says which way its parts go
    /// (`member_parts`, "out"), as it says that its members are given their moves. No kind is named here.
    pub(crate) fn member_takes_apart(&self, kind: &Name) -> bool {
        self.member_entry(kind)
            .and_then(|e| e.get("state")?.get("member_parts")?.get("default")?.str())
            == Some("out")
    }

    fn member_entry(&self, kind: &Name) -> Option<&Json> {
        let name = plain(kind.as_str()).strip_suffix("_activity")?;
        Some(&self.entries.obj()?.iter().find(|(k, _)| k == name)?.1)
    }

    /// #7793: the kind of the crews a joined activity of `kind` forms on the ground: the first child its entry lists,
    /// else its own kind, as a build's crews are.
    fn member_crew_kind(&self, kind: &Name) -> Name {
        let formed = formed_crew(&self.entries, kind.as_str());
        let known = self.kinds.iter().find(|k| plain(k.name.as_str()) == formed);
        known.map_or_else(|| kind.clone(), |k| k.name.clone())
    }

    /// Whether `part` is of a kind that stands in its assembly, as the structure's own facts say.
    fn part_stands(&self, tree: &Tree, part: Id) -> bool {
        tree.handle(part)
            .and_then(|h| tree.node(h))
            .zip(self.asm.as_ref())
            .is_some_and(|(n, asm)| asm.structure().stands(n.kind().as_str()))
    }

    /// How many hold a standing part of kind `kind` (its entry's `hold_crew`), two when it says nothing.
    fn hold_count(&self, kind: &str) -> usize {
        self.entries
            .obj()
            .and_then(|o| o.iter().find(|(k, _)| k == plain(kind)))
            .and_then(
                |(_, e)| match e.get("state")?.get("hold_crew")?.get("default")? {
                    Json::Int(n) => usize::try_from(*n).ok(),
                    _ => None,
                },
            )
            .unwrap_or(2)
    }

    /// #7793: how many hands of take-apart `activity`'s crews are on `part` now, and whether one of its crews is
    /// formed on it.
    fn member_holders(&self, tree: &Tree, activity: Id, part: Id) -> (usize, bool) {
        let mut found = (0, false);
        for a in self.activities.ids() {
            let on = tree
                .handle(a)
                .and_then(|h| tree.node(h))
                .and_then(|n| n.parent());
            if member_parent(tree, a) == Some(activity) && on == Some(part) {
                let held = holds_on(tree, a)
                    .filter(|h| h.load == part && h.phase == grips::HELD)
                    .map_or(0, |h| h.holds.len());
                found = (found.0 + held, true);
            }
        }
        found
    }

    /// An activity whose members are given their moves starts once its joins fill it: existing admission decides
    /// whether the listed roles and their resources are ready, as for a start a member asks.
    pub(super) fn start_member_moves(
        &mut self,
        live: &Tree,
        c: &mut Controller,
        now: Micros,
        tree: &mut Option<Tree>,
    ) {
        let ready: Vec<_> = self
            .activities
            .memberships()
            .filter(|(id, kind, _)| {
                !self.activities.started(*id) && self.member_mode(kind) == Some("moves")
            })
            .filter_map(|(id, _, members)| members.first().map(|m| (id, m.soul, m.intent)))
            .collect();
        for (activity, soul, intent) in ready {
            let tr = tree.get_or_insert_with(|| live.frozen());
            self.activities.next = tr.next();
            let _ = self.activities.start(
                tr,
                c,
                Ask {
                    soul,
                    intent,
                    at: now,
                },
                activity,
            );
        }
    }
}

/// The kind of the crews that the joined activity `kind` forms ([`Engine::member_crew_kind`]), as its entry names it.
pub(super) fn formed_crew<'a>(entries: &'a Json, kind: &'a str) -> &'a str {
    let entry = plain(kind).strip_suffix("_activity");
    let entry = entry.and_then(|name| entries.get(name));
    entry
        .and_then(|e| e.get("children")?.obj()?.first()?.1.get("kind")?.str())
        .unwrap_or(kind)
}

/// How an entry gives the members of its activity their steps, if it does.
fn mode_of(entry: &Json) -> Option<&str> {
    let steps = entry.get("state")?.get("member_steps")?;
    steps.get("default")?.str()
}

/// The activity kinds, by plain name, whose members the world gives their work on an assembly (`member_steps` is
/// `assembly`, [`Engine::member_mode`]).
pub(super) fn worked_kinds(entries: &Json) -> BTreeSet<String> {
    let all = entries.obj().unwrap_or(&[]).iter();
    all.filter(|(_, e)| mode_of(e) == Some("assembly"))
        .map(|(k, _)| format!("{k}_activity"))
        .collect()
}

use replica::activity::Member;
use replica::pose::Quat;

/// The membership scope whose joins formed this crew. It grants no authority by itself.
pub const F_MEMBER_ACTIVITY: u64 = 158;

/// Where one stands: the ground, the point on it and the way it faces.
pub(super) type Spot = (Id, Vec3, Quat);
pub(super) type Stations = Vec<Spot>;
type Work = (Option<(Id, u64)>, Stations);
/// The planned lying pose. A reverse approach carries the slot
/// position for checking the actual path again when the crew arrives.
/// The last names a reverse approach that would do if its ground were
/// clear, where the first has no rest (#6503).
type RaiseLay = ((Vec3, Quat), Option<Vec3>, Option<(Raise, Vec3)>);
type Carried<'a> = (&'a Carry, &'a [Member], (Id, u64));

type Place = (Id, Id, Id, Id, Vec3, Quat);

/// How far beyond the room a carried part's way takes a Soul that left its crew steps clear of it (#9201), µm.
pub(super) const STEP_CLEAR_MORE: i64 = 300_000;
/// How far that Soul stands off a place of the build and off the length of a loose part a crew may take next, µm:
/// a carrier stands within a hold's reach of the part, and a body its own room from that carrier.
pub(super) const STEP_CLEAR_WORK: i64 = sim::activity::carry::GRIP_REACH + 500_000;
/// The step of that search, µm, and how far out it looks at most.
pub(super) const STEP_CLEAR_PITCH: i64 = 250_000;
/// How far apart, middle to middle, the members of a build stand back from it, µm ([`Engine::stand_back`]).
const STAND_APART: i64 = 1_250_000;
pub(super) const STEP_CLEAR_MOST: i64 = 8_000_000;
/// How far one who only came to see is sent where nearer ground is taken (#9242), µm.
pub(super) const STEP_CLEAR_FAR: i64 = 2 * STEP_CLEAR_MOST;

/// On a fresh assignment the first worker stays when a part needs just one holder.
/// Keep that worker at the same end of the slot if an interchangeable part was
/// seated the other way round. Compare in the plan's frame, allowing one mm at a metre.
fn holder_ends(interchangeable: bool, slot: Quat, part: Quat) -> [i64; 2] {
    let axis = Vec3::new(1_000_000, 0, 0);
    if interchangeable
        && let (Ok(left), Ok(right)) = (slot.rotate(Vec3::new(-axis.x, 0, 0)), part.rotate(axis))
        && apart(left, right) <= 1000
        && (left.y - right.y).abs() <= 1000
    {
        [1, -1]
    } else {
        [-1, 1]
    }
}

#[test]
fn i7793_a_free_standing_screen_keeps_its_first_holder_at_the_same_end_of_a_turned_slot() {
    let yaw = |m| Quat::from_yaw_mdeg(m).unwrap();
    let slot = yaw(37_000);
    let other = yaw(-143_000);
    assert_eq!(holder_ends(true, slot, slot), [-1, 1]);
    assert_eq!(holder_ends(true, slot, other), [1, -1]);
    assert_eq!(holder_ends(false, slot, other), [-1, 1]);
    assert_eq!(holder_ends(true, slot, yaw(-120_000)), [-1, 1]);
    let end = |q: Quat| {
        let side = holder_ends(true, slot, q)[0];
        q.rotate(Vec3::new(side * 700_000, 0, 0)).unwrap()
    };
    assert!(apart(end(slot), end(other)) <= 1);
}

/// One of several a build sends to their places at the same work.
struct Sent {
    feet: Vec3,
    to: Vec3,
    /// Its walk there has begun.
    under_way: bool,
    /// It is on a ladder on its way there.
    climbs: bool,
    /// The corners it still goes by, its place last: its place alone where it walks there straight. None while no such
    /// way is known: they are searched once it is under way.
    way: Option<Vec<Vec3>>,
}

/// How long one lets others pass, in all, on its way to one place. Then it goes on all the same: what is in its way is
/// said, and its walk given up, as for any walk.
const LETS_PASS: Micros = 10_000_000;

/// How long a member has let others pass on its way to the place `to`: kept until it stands there, is sent elsewhere or
/// leaves its build, so that no wait there begins anew.
#[derive(Clone, Copy)]
pub(crate) struct LetPass {
    to: Vec3,
    spent: Micros,
    /// The last pass it stood for, if that was the last one.
    last: Option<Micros>,
}

impl LetPass {
    fn new(to: Vec3) -> Self {
        Self {
            to,
            spent: 0,
            last: None,
        }
    }

    /// Whether it stands on the pass at `now`, where it `would` let somebody pass.
    fn stands(&mut self, would: bool, now: Micros) -> bool {
        if let Some(last) = self.last.take() {
            self.spent += now - last;
        }
        self.last = (would && self.spent < LETS_PASS).then_some(now);
        self.last.is_some()
    }
}

#[test]
fn i7794_one_lets_others_pass_for_ten_seconds_in_all_on_its_way_to_a_place() {
    let sec = 1_000_000;
    let stood = |would: &dyn Fn(i64) -> bool| {
        let mut pass = LetPass::new(Vec3::ZERO);
        (0..120).filter(|&t| pass.stands(would(t), t * sec)).count()
    };
    assert_eq!(stood(&|_| false), 0);
    assert_eq!(stood(&|_| true), 10);
    // On and off, for whoever it is: no more than that, the last pass of each stand counted to the next one.
    assert_eq!(stood(&|t| t % 2 == 0), 10);
    assert_eq!(stood(&|t| t % 40 < 5), 10);
}

/// Which of the others the `i`th of `all` lets pass: one whose way leads so near the place the `i`th is to stand at that
/// both have no room there (`room` of the two), where the ground beside that place is not `free` to it on both sides (a
/// way along a wall, or round a build). It would find the `i`th in its way there, and may not come past. Of two in each other's way so, the one with less left to go waits. While another's way is not known yet, one
/// with less left that has not set out waits for that too: it could stand in it before it is. Everybody else sets out at
/// once, and nobody waits for one that is past, has arrived or has left, nor for one that is `waiting` itself: asked for
/// one after the other, somebody always goes. #9142: one on a ladder waits for nobody: it would hang there with no walk,
/// at no work of its build's, with the ladder shut to the others.
fn lets_pass(
    all: &[Sent],
    i: usize,
    waiting: &BTreeSet<usize>,
    room: impl Fn(usize, usize) -> i64,
    free: impl Fn(usize, Vec3) -> bool,
) -> Option<usize> {
    let left = |o: usize| apart(all[o].feet, all[o].to);
    // Whether the `o`th's way shuts at `at`, once the `n`th stands there.
    let shuts = |o: usize, n: usize, at: Vec3| {
        let Some(way) = all[o].way.as_ref() else {
            return false;
        };
        // Two places nearer each other than their room are no reason to wait.
        let room = room(o, n).min(apart(all[n].to, all[o].to));
        let from = std::iter::once(&all[o].feet).chain(way);
        from.zip(way).any(|(a, b)| {
            turning::near_chord(*a, *b, at, room)
                && beside(*a, *b, at, room).into_iter().any(|q| !free(o, q))
        })
    };
    if all[i].climbs || left(i) <= crate::bodies::ON_PLACE {
        return None;
    }
    (0..all.len()).find(|&o| {
        let further = (left(o), i) > (left(i), o);
        if o == i || waiting.contains(&o) || left(o) <= crate::bodies::ON_PLACE {
            return false;
        }
        if all[o].way.is_none() {
            return !all[i].under_way && (all[o].under_way || further);
        }
        shuts(o, i, all[i].to)
            // One that stands in that way already is no less in it for waiting.
            && !shuts(o, i, all[i].feet)
            && (further || !shuts(i, o, all[o].to))
    })
}

/// What is said of `who`, who lets `other` pass, once it has stood for that for [`SETTLING_SAID`].
fn lets_by(who: Id, other: Id) -> Refusal {
    refusal(
        "member.lets-pass",
        format!(
            "{} stands until {} is past on the way to its place, for {} s at most",
            show(who),
            show(other),
            LETS_PASS / 1_000_000,
        ),
    )
}

/// Where one whose way goes from `a` to `b` passes `at` with `room` between them, on either side.
fn beside(a: Vec3, b: Vec3, at: Vec3, room: i64) -> [Vec3; 2] {
    let (dx, dz) = (i128::from(b.x - a.x), i128::from(b.z - a.z));
    let long = (dx * dx + dz * dz).isqrt().max(1);
    let to = |d: i128| (d * i128::from(room) / long) as i64;
    [1, -1].map(|k| Vec3::new(at.x - k * to(dz), at.y, at.z + k * to(dx)))
}

#[test]
fn i7794_one_waits_only_where_the_others_way_has_no_room_beside_its_place() {
    let p = |x: i64, z: i64| Vec3::new(x * 1000, 0, z * 1000);
    let (east, west) = (p(1_254, 607), p(-1_254, 607));
    let sent = |feet, to, way: Option<&[Vec3]>| Sent {
        feet,
        to,
        under_way: way.is_some(),
        climbs: false,
        way: way.filter(|w| !w.is_empty()).map(<[Vec3]>::to_vec),
    };
    // A build 1.8 m by 3.8 m between the two places, nobody's ground.
    let build = |_: usize, q: Vec3| q.x.abs() > 900_000 || q.z.abs() > 1_900_000;
    let open = |_: usize, _: Vec3| true;
    // One after the other, as the build asks.
    let waits_on = |all: &[Sent], free: &dyn Fn(usize, Vec3) -> bool| {
        let mut waiting = BTreeSet::new();
        let one = |i| {
            let before = lets_pass(all, i, &waiting, |_, _| 560_000, free);
            waiting.extend(before.map(|_| i));
            before
        };
        (0..all.len()).map(one).collect::<Vec<_>>()
    };
    let waits = |all: &[Sent]| waits_on(all, &build);
    let round = [p(-938, 2_000), p(938, 2_000), east];
    let by = [p(-938, -500), round[0], round[1], round[2]];
    let near = |way| sent(p(-3_000, 1_400), west, way);
    let straight = [west];
    // Its way not known yet, the one with less to go waits, unless it is under way. Then along the build and past the
    // other's place: the other waits, under way itself or not, but not once the first is past or has arrived.
    let first = |way| sent(p(-2_000, -900), east, way);
    assert_eq!(waits(&[first(None), near(None)]), [None, Some(0)]);
    assert_eq!(waits(&[first(Some(&[])), near(None)]), [None, Some(0)]);
    assert_eq!(
        waits(&[first(Some(&[])), near(Some(&straight))]),
        [None, None]
    );
    assert_eq!(
        waits(&[first(Some(&by)), near(Some(&straight))]),
        [None, Some(0)]
    );
    assert_eq!(waits(&[first(Some(&by)), near(None)]), [None, Some(0)]);
    let past = sent(p(-900, 1_950), east, Some(&round[1..]));
    assert_eq!(waits(&[past, near(None)]), [None, None]);
    assert_eq!(waits(&[sent(east, east, None), near(None)]), [None, None]);
    // So too when its way goes by on the open side: walking round the other, it may get between it and the build.
    let out = [p(-938, 1_982), p(938, 1_982), east];
    let first_out = sent(p(-3_000, -1_200), east, Some(&out));
    let near_out = sent(p(-3_000, -400), west, None);
    assert_eq!(waits(&[first_out, near_out]), [None, Some(0)]);
    // The same two on open ground: the first goes round the other on either side, and nobody waits.
    let all = [first(Some(&by)), near(Some(&straight))];
    assert_eq!(waits_on(&all, &open), [None, None]);
    // One who stands in that way already goes on to its place.
    let there = sent(p(-1_100, 1_300), west, Some(&straight));
    assert_eq!(waits(&[first(Some(&by)), there]), [None, None]);
    // Each in the other's way: the one with less to go waits, never both.
    let on = [p(-938, 2_000), p(938, 2_000), p(938, 607), east];
    let back = [p(938, 2_000), p(-938, 2_000), p(-938, 607), west];
    let all = [
        sent(p(-938, -1_800), east, Some(&on)),
        sent(p(938, -900), west, Some(&back)),
    ];
    assert_eq!(waits(&all), [None, Some(0)]);
    // One walks straight along the build past the place of another, whose longer way there is not known yet: one of
    // them goes, whichever is asked first.
    let (far, short) = (p(-1_254, 1_200), p(-1_254, -1_200));
    let along = || Sent {
        under_way: false,
        ..sent(p(-1_500, -1_950), far, Some(&[far]))
    };
    let round_it = || sent(p(2_000, 0), short, None);
    assert_eq!(waits(&[along(), round_it()]), [Some(1), None]);
    assert_eq!(waits(&[round_it(), along()]), [Some(1), None]);
    // #9142: one on a ladder never stands for another, and the other then does, as for anybody whose way is not known.
    let climbing = Sent {
        climbs: true,
        ..round_it()
    };
    assert_eq!(waits(&[climbing, along()]), [None, Some(0)]);
    // Three, the place of each in the way of the next: two of them stand, and the third goes.
    let corners = [p(-1_254, -2_254), p(1_254, -2_254), p(1_254, 2_254)];
    let ring = [0, 1, 2].map(|k: usize| {
        let (at, by, to) = (corners[k], corners[(k + 1) % 3], corners[(k + 2) % 3]);
        // From beside its own corner, past the next one to the one after that.
        let from = Vec3::new(at.x + (by.x - at.x) / 3, 0, at.z + (by.z - at.z) / 3);
        sent(from, to, Some(&[by, to]))
    });
    let wall = |_: usize, _: Vec3| false;
    let ring = waits_on(&ring, &wall);
    assert_eq!(ring.iter().filter(|w| w.is_none()).count(), 1, "{ring:?}");
}

/// The public settling observation and the obstruction at the first
/// set-down are distinct. A body need not be named for its move to matter.
#[derive(Clone, Copy, Default)]
pub(super) struct Beside {
    named: Option<(Id, Vec3)>,
    obstruction: Option<(Id, Vec3)>,
    gave_up: bool,
}

impl Beside {
    fn give_up(&mut self, observe: impl FnOnce() -> Option<(Id, Vec3)>) {
        if !self.gave_up {
            self.obstruction = observe();
            self.gave_up = true;
        }
    }
}

#[test]
fn i9306_a_late_unnamed_bystander_is_watched_from_the_first_set_down() {
    let body = Id::new(replica::ids::Scope([7; 16]), 1).unwrap();
    let mut seen = Beside::default();
    seen.give_up(|| Some((body, Vec3::ZERO)));
    seen.give_up(|| panic!("one sample while stationary"));
    assert!(seen.named.is_none());
    let (id, at) = seen.obstruction.unwrap();
    assert_eq!(id, body);
    assert!(!retry_after_clearance(at, Some(at), || panic!(
        "still there"
    )));
    assert!(retry_after_clearance(at, None, || true));
}

/// Moving a little within the blocked route does not open it.
fn retry_after_clearance(was: Vec3, now: Option<Vec3>, clear: impl FnOnce() -> bool) -> bool {
    now.is_none_or(|at| apart(was, at) >= HELD_CLEAR) && clear()
}

#[test]
fn i9306_retry_a_walk_only_after_its_obstruction_has_cleared() {
    let was = Vec3::ZERO;
    let moved = Some(Vec3::new(HELD_CLEAR * 2, 0, 0));
    assert!(!retry_after_clearance(was, Some(was), || true));
    assert!(!retry_after_clearance(was, moved, || false));
    assert!(!retry_after_clearance(was, None, || false));
    assert!(retry_after_clearance(was, moved, || true));
    assert!(retry_after_clearance(was, None, || true));
}

/// A led walk's stall after what is seen `now`: its goal, the nearest its leader has come to it and since when it has
/// come no nearer. A new goal, or [`LED_NEARER`] nearer than the nearest so far, starts the count again (#9201). A
/// goal within [`LED_NEARER`] of the first is the same goal: a walk asked again may be given a point a little off.
pub(super) fn led_seen(
    was: Option<(Vec3, i64, Micros)>,
    goal: Vec3,
    off: i64,
    now: Micros,
) -> (Vec3, i64, Micros) {
    match was {
        Some((g, best, since)) if apart(g, goal) < LED_NEARER && off + LED_NEARER > best => {
            (g, best, since)
        }
        _ => (goal, off, now),
    }
}

/// Whether a leader `off` from where it leads its crew's part is counted as on its way there: its walk goes, or waits to
/// be tried again (`walks`), or it ended where a member counts as on its place and the part does not (#9142): its walk is
/// sent again and ends there again, for as long as nobody counts.
fn led_on(off: i64, walks: bool) -> bool {
    off > skills::route::AT_SPOT && (walks || off <= crate::bodies::ON_PLACE)
}

/// What a led walk that has come no nearer since `since` is owed `now` (#9201).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Stalled {
    /// Nothing yet.
    Going,
    /// The build says so ([`LED_SAID`]).
    Said,
    /// The walk is given up and the part set down ([`LED_GIVEN_UP`]).
    GivenUp,
}

pub(super) fn led_stalled(since: Micros, now: Micros) -> Stalled {
    match now - since {
        t if t >= LED_GIVEN_UP => Stalled::GivenUp,
        t if t >= LED_SAID => Stalled::Said,
        _ => Stalled::Going,
    }
}

#[cfg(test)]
mod led_tests {
    use super::*;

    #[test]
    fn i9142_a_leader_whose_walk_ends_beside_its_point_is_counted() {
        for (off, walks, counted) in [
            (0, true, false),
            (50_000, true, false),
            (99_000, false, true),
            (250_000, false, true),
            (250_001, false, false),
            (3_000_000, true, true),
        ] {
            assert_eq!(led_on(off, walks), counted, "{off}, {walks}");
        }
    }

    /// #9201: a leader that shuffles within 100 mm for half a minute is said at 10 s and given up at 30 s; one that
    /// comes 100 mm nearer, or is sent to another goal, starts the count again.
    #[test]
    fn i9201_a_led_walk_that_comes_no_nearer_is_said_at_10_s_and_given_up_at_30_s() {
        let goal = Vec3::new(5_000_000, 0, 0);
        let sec = 1_000_000;
        let mut stall = None;
        let mut said = Vec::new();
        for t in 0..=31 {
            // 70 mm in the first second, then a shuffle of under 100 mm, as the stalled crew of the joined bay did.
            let off = 2_000_000 - 70_000 - (t % 2) * 20_000;
            let seen = led_seen(stall, goal, if t == 0 { 2_000_000 } else { off }, t * sec);
            stall = Some(seen);
            said.push(led_stalled(seen.2, t * sec));
        }
        assert_eq!(
            stall.unwrap().2,
            0,
            "a shuffle does not start the count again"
        );
        assert!(said[..10].iter().all(|s| *s == Stalled::Going));
        assert!(said[10..30].iter().all(|s| *s == Stalled::Said));
        assert_eq!(said[30], Stalled::GivenUp);
        let off = Vec3::new(goal.x + 60_000, 0, goal.z);
        assert_eq!(
            led_seen(stall, off, 1_930_000, 31 * sec).2,
            0,
            "a goal 60 mm off is the same goal"
        );
        let nearer = led_seen(stall, goal, 2_000_000 - LED_NEARER, 31 * sec);
        assert_eq!(nearer.2, 31 * sec, "100 mm nearer starts the count again");
        let other = led_seen(stall, Vec3::new(0, 0, 5_000_000), 2_000_000, 31 * sec);
        assert_eq!(other.2, 31 * sec, "another goal starts the count again");
    }

    /// A place is passed over with the joins of everyone in the build, one in a role apart from its crew too: were that
    /// one left out, it would count as a member that has joined since, and the place be tried again on every pass.
    #[test]
    fn i9201_a_member_apart_from_the_crew_is_no_new_join() {
        let (mut e, _, _, act) = super::super::turning::support_tests::fixture(None, 400_000);
        let act = act.target.unwrap();
        let all = e.activities.everyone(act).unwrap().to_vec();
        assert!(all.len() > 1);
        e.activities
            .set_apart([all[1].role.clone()].into_iter().collect());
        assert!(e.activities.members(act).unwrap().len() < all.len());
        assert_eq!(
            e.build_joins(act),
            all.iter().map(|m| m.intent).collect::<BTreeSet<_>>()
        );
    }
}

/// A stretch on the ground and how far a body stands clear of it, µm (#9201).
pub(super) type Way = ([Vec3; 2], i64);

/// #9201: a Soul that left a joined build's crew steps clear of the part it carried, as the last part of its leave:
/// off the part where it is and its way to its place, off the build's places and off the loose parts a crew of the
/// build may take next, by the shortest clear walk, under its join, its leave's answer saying where to and how far. The leave is answered before it and never waits
/// for it: with no clear point, or once its Soul asks its body anything else, the step is dropped. A rise steps clear
/// of its seat's stand point the same way (#8853).
pub(super) struct StepClear {
    /// The build it left: its walk is one of that build's place walks while it lasts.
    build: Id,
    soul: Id,
    /// Its join: the cause of the walk, as of every move the world gives a member.
    join: Id,
    why: Steps,
    pub(super) ground: Id,
    /// It comes down to that from a floor of the build (#9142).
    down: bool,
    /// Where it steps to, chosen as the leave is carried out.
    pub(super) to: (Vec3, Quat),
    /// The walk is given, and said under its join.
    said: bool,
    /// When the leave was carried out: the step starts on a later pass, the leave's answer written.
    since: Micros,
}

/// Why one steps clear ([`StepClear`]).
#[derive(Clone, Copy)]
enum Steps {
    /// Its leave: its answer says the walk ([`sim::activity::Engine::stepping_clear`]).
    Left(Id),
    /// It has no more to do on the build for now ([`Engine::stand_back`]), whose middle is here: it turns to it there.
    Back(Vec3),
}

impl StepClear {
    pub(super) fn new(
        build: Id,
        (soul, join, leave): (Id, Id, Id),
        ground: Id,
        to: (Vec3, Quat),
        since: Micros,
    ) -> Self {
        Self {
            build,
            soul,
            join,
            why: Steps::Left(leave),
            ground,
            down: false,
            to,
            said: false,
            since,
        }
    }

    /// Member `m` of build `build` stands back to `at` and turns to its `middle`: a walk under its join, said
    /// as its others were.
    fn back(build: Id, m: &Member, (ground, at): (Id, Vec3), middle: Vec3, since: Micros) -> Self {
        Self {
            build,
            soul: m.soul,
            join: m.intent,
            why: Steps::Back(middle),
            ground,
            down: false,
            to: (at, turned_to(at, middle)),
            said: true,
            since,
        }
    }

    /// Whether act `q` of its Soul's is a leave this step goes on through.
    fn goes_on_through(&self, q: &Act) -> bool {
        match self.why {
            Steps::Left(leave) => q.id == leave,
            Steps::Back(_) => q.verb == Verb::Leave,
        }
    }

    /// What is left of it once its walk ended off its point, the body `at`: a member that stands back turns there.
    fn short_of_it(self, at: Vec3) -> Option<Self> {
        match self.why {
            Steps::Back(middle) if at != self.to.0 => Some(Self {
                to: (at, turned_to(at, middle)),
                ..self
            }),
            _ => None,
        }
    }
}

/// Turned at `at` to face `to`.
fn turned_to(at: Vec3, to: Vec3) -> Quat {
    sim::controller::facing_toward(at, to).unwrap_or(Quat::IDENTITY)
}

/// #9201: where `id`, standing on `ground`, steps to clear of `ways`: the nearest point clear of them and of every
/// other body that it may walk to, straight away from the first way first, then to its other side, then along it
/// either way, within [`STEP_CLEAR_MOST`]. None when it stands clear already, or there is no such point.
pub(super) fn step_clear_to(
    c: &Controller,
    town: &sim::walk::town::Town,
    id: Id,
    ground: Id,
    ways: &[Way],
) -> Option<(Vec3, Quat)> {
    let body = c.body(id)?;
    if body.pose.frame.node != ground || body.pose.frame.slot.is_some() {
        return None;
    }
    step_clear_from(c, town, (id, body.pose.position), ground, ways)
}

/// [`step_clear_to`], `most` µm off at most and only where `may` says that `id` may go.
pub(super) fn step_clear_where(
    c: &Controller,
    town: &sim::walk::town::Town,
    id: Id,
    ground: Id,
    ways: &[Way],
    (most, may): (i64, &dyn Fn(Vec3) -> bool),
) -> Option<Vec3> {
    let body = c.body(id)?;
    if body.pose.frame.node != ground || body.pose.frame.slot.is_some() {
        return None;
    }
    let at = (id, body.pose.position);
    step_clear_by(c, town, at, ground, ways, (most, may)).map(|(to, _)| to)
}

/// [`step_clear_to`] for `id` as if it stood at `at` on `ground`: right under it for one up on a floor of what is built.
fn step_clear_from(
    c: &Controller,
    town: &sim::walk::town::Town,
    (id, at): (Id, Vec3),
    ground: Id,
    ways: &[Way],
) -> Option<(Vec3, Quat)> {
    let any = |_: Vec3| true;
    step_clear_by(c, town, (id, at), ground, ways, (STEP_CLEAR_MOST, &any))
}

/// The search of [`step_clear_from`], among the points `most` µm off at most that `may` allows.
fn step_clear_by(
    c: &Controller,
    town: &sim::walk::town::Town,
    (id, at): (Id, Vec3),
    ground: Id,
    ways: &[Way],
    (most, may): (i64, &dyn Fn(Vec3) -> bool),
) -> Option<(Vec3, Quat)> {
    let body = c.body(id)?;
    let leads = |p: Vec3| match body.pose.frame.node == ground {
        true => town.may_walk_to(body, p),
        false => (town.walk_spot(body, ground, p))
            .is_some_and(|q| apart(p, q) <= crate::bodies::ON_PLACE),
    };
    let radius = class_radius(c, id);
    let more = radius * 1000 + STEP_CLEAR_MORE;
    let clear = |p: Vec3| ways.iter().all(|(way, by)| off_way(p, *way) >= by + more);
    if clear(at) {
        return None;
    }
    let &([a, z], _) = ways.first()?;
    let (dx, dz) = (z.x - a.x, z.z - a.z);
    let len = (((dx as i128).pow(2) + (dz as i128).pow(2)) as u128).isqrt() as i64;
    let along = if len == 0 {
        (1_000, 0)
    } else {
        (dx * 1_000 / len, dz * 1_000 / len)
    };
    let across = (-along.1, along.0);
    let side = (at.x - a.x) as i128 * across.0 as i128 + (at.z - a.z) as i128 * across.1 as i128;
    let own = if side < 0 {
        (-across.0, -across.1)
    } else {
        across
    };
    let back = (-own.0, -own.1);
    let mix = |p: (i64, i64), q: (i64, i64)| ((p.0 + q.0) * 707 / 1_000, (p.1 + q.1) * 707 / 1_000);
    let fore = (-along.0, -along.1);
    let dirs = [
        own,
        mix(own, fore),
        mix(own, along),
        fore,
        along,
        mix(back, fore),
        mix(back, along),
        back,
    ];
    let vacant = |p: Vec3| {
        c.bodies().all(|other| {
            other.id == id
                || other.pose.frame.node != ground
                || apart(other.pose.position, p) > (radius + class_radius(c, other.id)) * 1000
        })
    };
    (1..=most / STEP_CLEAR_PITCH)
        .flat_map(|k| dirs.map(|(wx, wz)| (k * STEP_CLEAR_PITCH, wx, wz)))
        .find_map(|(d, wx, wz)| {
            let p = Vec3::new(at.x + wx * d / 1_000, at.y, at.z + wz * d / 1_000);
            (clear(p) && vacant(p) && leads(p) && may(p)).then(|| {
                (
                    p,
                    sim::controller::facing_toward(at, p).unwrap_or(Quat::IDENTITY),
                )
            })
        })
}

/// Where each of `who`, standing on `ground` or, up on what is built, over it, stands clear of `ways` and [`STAND_APART`]
/// from the others: where it is when that is so already, or when it has no such point to step to ([`step_clear_from`]).
/// One up there with no such point is left out.
fn stand_apart(
    c: &Controller,
    town: &sim::walk::town::Town,
    ground: Id,
    mut ways: Vec<Way>,
    who: &[(Id, Vec3)],
) -> BTreeMap<Id, Vec3> {
    let more = |id: Id| class_radius(c, id) * 1000 + STEP_CLEAR_MORE;
    let mut who = who.to_vec();
    // Those who stand clear already keep where they stand; the others find their places round them.
    who.sort_by_key(|&(id, at)| ways.iter().any(|(w, by)| off_way(at, *w) < by + more(id)));
    let mut out = BTreeMap::new();
    for (id, at) in who {
        // Away from what it stands nearest to.
        ways.sort_by_key(|(w, by)| off_way(at, *w) - by);
        let on_it = (c.body(id)).is_some_and(|m| m.pose.frame.node == ground);
        let to = step_clear_from(c, town, (id, at), ground, &ways).map(|t| t.0);
        let Some(to) = to.or(on_it.then_some(at)) else {
            continue;
        };
        ways.push(([to, to], STAND_APART - more(id)));
        out.insert(id, to);
    }
    out
}

/// The loose parts on `ground` that a place of `plan` takes, each along its length by [`STEP_CLEAR_WORK`]: added to
/// `ways`, the one named `first` before all others. None when that one is not among them.
pub(super) fn loose_ways(
    (rules, loads): (&Rules, &BTreeMap<String, Load>),
    tree: &Tree,
    plan: Id,
    ground: Id,
    first: Option<Id>,
    ways: &mut Vec<Way>,
) -> Option<()> {
    let gh = tree.handle(ground)?;
    let site = tree.node(tree.handle(plan)?)?;
    let takes = rules.kinds.get(site.kind().as_str())?;
    let mut found = first.is_none();
    for h in tree.children(gh).unwrap_or(&[]) {
        let Some(n) = tree.node(*h).filter(|n| n.slot().is_none()) else {
            continue;
        };
        let kind = plain(n.kind().as_str());
        if !takes.slots.values().any(|allowed| allowed.contains(kind)) {
            continue;
        }
        let (Some(load), Some(place)) = (loads.get(kind), n.place()) else {
            continue;
        };
        let end = |sign: i64| {
            let off = Vec3::new(
                load.middle.x + sign * load.long.x,
                load.middle.y + sign * load.long.y,
                load.middle.z + sign * load.long.z,
            );
            place
                .orientation
                .rotate(off)
                .ok()?
                .plus(place.position)
                .ok()
        };
        if let (Some(a), Some(z)) = (end(-1), end(1)) {
            let way = ([a, z], STEP_CLEAR_WORK);
            if first == Some(n.id()) {
                found = true;
                ways.insert(0, way);
            } else {
                ways.push(way);
            }
        }
    }
    found.then_some(())
}

/// How long `v` is on the ground plane, µm.
fn level_len(v: Vec3) -> i64 {
    (i128::from(v.x).pow(2) + i128::from(v.z).pow(2)).isqrt() as i64
}

/// Half of each side of `load` turned by `rot`, from its middle: the two that lie level, the shorter first, and the one
/// that stands upright. None when it leans.
fn upright_sides(load: &Load, rot: Quat) -> Option<[Vec3; 3]> {
    let h = load.half;
    let own = [
        Vec3::new(h.x, 0, 0),
        Vec3::new(0, h.y, 0),
        Vec3::new(0, 0, h.z),
    ];
    let [a, b, c] = own.map(|v| rot.rotate(v).ok());
    let turned = [a?, b?, c?];
    let up = turned
        .iter()
        .position(|v| (v.x.abs() + v.z.abs()) * 50 <= v.y.abs())?;
    let (p, q) = (turned[(up + 1) % 3], turned[(up + 2) % 3]);
    let level = |v: Vec3| v.y.abs() * 50 <= level_len(v);
    if !level(p) || !level(q) {
        return None;
    }
    let [thin, wide] = match level_len(p) <= level_len(q) {
        true => [p, q],
        false => [q, p],
    };
    Some([thin, wide, turned[up]])
}

/// What the put `s` of crew `key`'s `load` needs clear (#9242): the part's middle on each leg of its track by half its
/// length, as it may turn on it, and each walk beside it. None where the part isn't in that crew's hands.
pub(super) fn put_ways(
    tree: &Tree,
    c: &Controller,
    (key, s): (Id, &crate::assembly::Setting),
    load: &Load,
) -> Option<Vec<Way>> {
    let part = tree.node(tree.handle(s.part)?)?;
    let slot = part.place().filter(|_| part.parent() == Some(key))?;
    let held = sim::ground::scene::Xform {
        pos: slot.position,
        rot: slot.orientation,
    };
    let middle = held.point(load.middle).ok()?;
    let over = |(pos, rot): (Vec3, Quat)| sim::ground::scene::Xform { pos, rot }.point(middle).ok();
    let mut at = over(s.start)?;
    let mut ways = Vec::new();
    for leg in s.legs() {
        let to = over(leg)?;
        ways.push(([at, to], load.half_length));
        at = to;
    }
    let walk = |w: crate::assembly::Walk| ([w.from, w.to], class_radius(c, w.body) * 1000);
    ways.extend(s.paths().map(walk));
    Some(ways)
}

/// What `load` takes up on the plan where it stands or lies at `x`: its own rectangle. None when it leans.
pub(super) fn own_outline(
    load: &Load,
    x: &sim::ground::scene::Xform,
) -> Option<sim::activity::carry::Quad> {
    let [a, b, _] = upright_sides(load, x.rot)?;
    let m = x.point(load.middle).ok()?;
    let corner = |s: i64, t: i64| [m.x + s * a.x + t * b.x, m.z + s * a.z + t * b.z];
    Some([corner(-1, -1), corner(1, -1), corner(1, 1), corner(-1, 1)])
}

/// A part's outline as it lies, `lay`, as the stretch along its middle and half its width.
fn middle_of_lay(lay: &sim::activity::carry::Quad) -> Way {
    let middle = |a: [i64; 2], b: [i64; 2]| Vec3::new((a[0] + b[0]) / 2, 0, (a[1] + b[1]) / 2);
    let at = |p: [i64; 2]| Vec3::new(p[0], 0, p[1]);
    let [p, q, r, s] = *lay;
    let (pq, qr) = (apart(at(p), at(q)), apart(at(q), at(r)));
    let (ends, wide) = match pq <= qr {
        true => ([middle(p, q), middle(r, s)], pq),
        false => ([middle(q, r), middle(s, p)], qr),
    };
    (ends, wide / 2)
}

/// The same, and how far from that a body stands clear of the part and of who carries it: [`STEP_CLEAR_WORK`] off its
/// long sides (#9242).
fn clear_of_lay(lay: &sim::activity::carry::Quad) -> Way {
    let (ends, half) = middle_of_lay(lay);
    (ends, half + STEP_CLEAR_WORK)
}

/// How far `p` is from the stretch `a` to `b`, on the ground plane, µm.
pub(super) fn off_way(p: Vec3, way: [Vec3; 2]) -> i64 {
    let [x, z] = beside_line(p, way);
    ((x * x + z * z) as u128).isqrt() as i64
}

/// Whether `p` is at least `by` µm off that stretch: [`off_way`], with no root to take.
pub(super) fn clear_of_way(p: Vec3, way: [Vec3; 2], by: i64) -> bool {
    let [x, z] = beside_line(p, way);
    x * x + z * z >= i128::from(by).pow(2)
}

/// Where `p` is on the plan from the nearest point of the stretch from `a` to `b`, µm.
fn beside_line(p: Vec3, [a, b]: [Vec3; 2]) -> [i128; 2] {
    let (dx, dz) = ((b.x - a.x) as i128, (b.z - a.z) as i128);
    let (px, pz) = ((p.x - a.x) as i128, (p.z - a.z) as i128);
    let len2 = dx * dx + dz * dz;
    if len2 == 0 {
        return [px, pz];
    }
    let t = (px * dx + pz * dz).clamp(0, len2);
    [px - dx * t / len2, pz - dz * t / len2]
}

/// An assembly being put up, as one step reads it for whoever comes to see it ([`Engine::put_up`], #9242).
pub struct PutUp<'a> {
    site: WorkSite,
    /// What its open and filled places take.
    takes: &'a BTreeMap<u64, BTreeSet<String>>,
    /// Who takes part in a build on it, or in any carry.
    workers: BTreeSet<Id>,
    /// What is kept clear of it ([`Engine::work_ways`]), and of the other assemblies beside it.
    ways: Vec<Way>,
    near: Vec<Way>,
}

impl PutUp<'_> {
    fn stand(
        &self,
        town: &sim::walk::town::Town,
        c: &Controller,
        body: Id,
        taken: &[(Id, [i64; 2])],
    ) -> Option<Vec3> {
        stand_beside(&self.site, (&self.ways, &self.near), town, c, body, taken)
    }
}

/// Where `body` may stand beside `site` ([`WorkSite::aside`]), clear of its `ways`, and of those `near` it where there is
/// such ground.
fn stand_beside(
    site: &WorkSite,
    (ways, near): (&[Way], &[Way]),
    town: &sim::walk::town::Town,
    c: &Controller,
    body: Id,
    taken: &[(Id, [i64; 2])],
) -> Option<Vec3> {
    let both = || {
        let all: Vec<Way> = ways.iter().chain(near).copied().collect();
        site.aside(town, c, body, &all, taken)
    };
    let clear_of_both = (!near.is_empty()).then(both).flatten();
    clear_of_both.or_else(|| site.aside(town, c, body, ways, taken))
}

/// One of a crew, and where it is to stand by the part, x and z.
type Walker = (Id, [i64; 2]);

/// What a joined build's crew is on its way to lift (#9142), until a crew has it: the walk there does not change the
/// choice, and how long it has come no nearer is counted. In memory only: after a restart the choice is made anew.
pub(super) struct Choice {
    /// Who had joined the build. Another set of members is counted anew.
    joins: BTreeSet<Id>,
    /// The place, the loose part for it, and where that part lay as it was chosen: one that has been moved since is
    /// chosen like any other.
    job: (u64, Id),
    at: Vec3,
    /// By place and part, for each of its crew and where that one is to stand (x, z): the least way it still had to go
    /// there, µm.
    nearest: BTreeMap<((u64, Id), Walker), i64>,
    /// When it last came nearer.
    since: Micros,
}

impl Choice {
    fn new(joins: BTreeSet<Id>, job: (u64, Id), at: Vec3, now: Micros) -> Choice {
        Choice {
            joins,
            job,
            at,
            nearest: BTreeMap::new(),
            since: now,
        }
    }

    /// The crew is to lift the part of `job`, which lies at `at`. `left`: how far each of them that walks still has to go
    /// to its place, by the way it takes, and 0 for one that stands there; one that stands elsewhere is not in it. One
    /// that has [`LED_NEARER`] less to go than it ever had to that place starts the count again. So a crew that walks to
    /// and fro between two parts, or stands, is counted, and one that goes round something is not.
    fn seen(&mut self, job: (u64, Id), at: Vec3, left: &[(Walker, i64)], now: Micros) {
        (self.job, self.at) = (job, at);
        for (who, far) in left {
            let nearest = self.nearest.entry((job, *who)).or_insert(i64::MAX);
            if *nearest > 0 && (*far == 0 || far.saturating_add(LED_NEARER) <= *nearest) {
                (*nearest, self.since) = (*far, now);
            }
        }
    }

    /// Whether the part of `job`, which lies at `at`, stays the crew's choice before one that lies nearer: while they come
    /// nearer to it. Once they have not for [`LED_SAID`] it is a part like any other again.
    fn keeps(&self, job: (u64, Id), at: Vec3, now: Micros) -> bool {
        (self.job, self.at) == (job, at) && now - self.since < LED_SAID
    }
}

/// What a build says of place `slot` with no loose part to take for it: why it is `passed` over, where it is, before
/// anything about the parts that lie there; then that what lies there is shown to others only (`hidden`).
fn none_loose(slot: u64, passed: Option<&Refusal>, hidden: bool) -> Refusal {
    match passed {
        Some(said) => said.clone(),
        None if hidden => refusal("object.private", ""),
        None => refusal("member.part-missing", format!("place {slot}")),
    }
}

#[test]
fn i9142_a_place_passed_over_keeps_its_reason_whatever_lies_there() {
    let over = refusal("carry-load-blocked", "place 5 is passed over until …");
    for hidden in [false, true] {
        assert_eq!(none_loose(5, Some(&over), hidden), over);
    }
    assert_eq!(none_loose(5, None, true).name, "object.private");
    assert_eq!(none_loose(5, None, false).name, "member.part-missing");
}

/// The [`Choice`] of each build whose crew is on its way, by build: two builds of one plan each have their own. Then the
/// parts each build has had in its crews' hands (#11082), and where each was when they first had it.
#[derive(Default)]
pub(super) struct Choices(BTreeMap<Id, Choice>, BTreeMap<Id, BTreeMap<Id, Vec3>>);

/// #11082: how much nearer to its place a part has to lie than where the build first took it, µm, to have been set down
/// on its way there. One laid back where it came from is a part like any other.
const NEARER_BY: i64 = 1_000_000;

impl Choices {
    /// [`Choice::seen`] for `build`, which those of `joins` have joined.
    fn seen(
        &mut self,
        (build, joins): (Id, BTreeSet<Id>),
        (job, at): ((u64, Id), Vec3),
        left: &[(Walker, i64)],
        now: Micros,
    ) {
        let new = || Choice::new(joins.clone(), job, at, now);
        let choice = self.0.entry(build).or_insert_with(new);
        if choice.joins != joins {
            *choice = new();
        }
        choice.seen(job, at, left, now);
    }

    /// Whether `build` has brought `part`, which lies at `at`, nearer to `place` ([`NEARER_BY`]) and set it down there.
    fn on_its_way(&self, build: Id, part: Id, at: Vec3, place: Vec3) -> bool {
        let from = self.1.get(&build).and_then(|had| had.get(&part));
        let far = |p: Vec3| level_len(p.minus(place).unwrap_or(Vec3::ZERO));
        from.is_some_and(|from| far(at) + NEARER_BY <= far(*from))
    }

    /// [`Choice::keeps`] for `build`.
    fn keeps(&self, build: Id, job: (u64, Id), at: Vec3, now: Micros) -> bool {
        self.0.get(&build).is_some_and(|c| c.keeps(job, at, now))
    }
}

/// #11082: only a part that was brought nearer to its place goes before others like it, not one laid back.
#[test]
fn i11082_a_part_laid_back_is_not_on_its_way() {
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).unwrap();
    let at = |x: i64, z: i64| Vec3::new(x * 1_000, 0, z * 1_000);
    let (build, part, place) = (id(9), id(1), at(0, 0));
    let mut c = Choices::default();
    assert!(!c.on_its_way(build, part, at(1_000, 0), place), "never had");
    c.1.entry(build).or_default().insert(part, at(4_900, 0));
    for (lies, is) in [
        (4_900, false),
        (4_000, false),
        (3_900, true),
        (-3_000, true),
    ] {
        assert_eq!(c.on_its_way(build, part, at(lies, 0), place), is, "{lies}");
    }
    let far = at(0, -6_000);
    assert!(
        !c.on_its_way(build, part, at(4_900, 0), far),
        "another place"
    );
    assert!(!c.on_its_way(id(8), part, at(0, 0), place), "another build");
}

/// #9142: a part laid for a place reaches out from it on the side it is raised from, and what lies behind that is on the
/// other.
#[test]
fn i9142_a_place_is_behind_one_whose_part_is_raised_from_the_other_side() {
    let far = 6_100_000;
    let at = Vec3::new(0, 0, 2_896_000);
    for (yaw, middle) in [(0, false), (180_000, true)] {
        let toward = laid(Quat::IDENTITY, yaw)
            .and_then(|q| q.rotate(Vec3::new(0, 1 << 20, 0)))
            .unwrap();
        let is = |z: i64| behind((at, toward), Vec3::new(0, 0, z), far);
        assert_eq!(is(0), middle, "{yaw}: {toward:?}");
        assert_eq!(is(2 * 2_896_000), !middle, "{yaw}: {toward:?}");
        assert!(!is(2_896_000 - far) && !is(2_896_000 + far), "too far off");
    }
}

/// #9142: two builds of one plan, each on its way to a part of its own, take their turn on every pass. Each is counted
/// by itself: both are given up 10 s after their crews last came nearer, and not one of them ever for the other.
#[test]
fn i9142_two_builds_of_one_plan_are_counted_each_by_itself() {
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).unwrap();
    let (sec, m) = (1_000_000, 1_000_000);
    let jobs = [(id(9), (1, id(1))), (id(8), (1, id(2)))];
    let mut c = Choices::default();
    for t in 0..12 {
        for (build, job) in jobs {
            let left = [((build, [0, 0]), 5 * m)];
            let joins = BTreeSet::from([build]);
            c.seen((build, joins), (job, Vec3::ZERO), &left, t * sec);
        }
        for (build, job) in jobs {
            let kept = c.keeps(build, job, Vec3::ZERO, t * sec);
            assert_eq!(kept, t < 10, "{t}");
        }
    }
    let (other, _) = jobs[1];
    assert!(
        !c.keeps(other, jobs[0].1, Vec3::ZERO, 0),
        "that is not its choice"
    );
}

#[test]
fn i9142_a_crew_that_walks_to_and_fro_between_two_parts_is_counted() {
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).unwrap();
    let (a, b, sec, m) = ((1, id(1)), (1, id(2)), 1_000_000, 1_000_000);
    let new = || Choice::new(BTreeSet::new(), a, Vec3::ZERO, 0);
    let up = |c: &Choice, now| !c.keeps(c.job, c.at, now);
    let [one, two] = [(id(5), [0, 0]), (id(6), [0, 9])];
    let seen =
        |c: &mut Choice, job, left: &[(Walker, i64)], now| c.seen(job, Vec3::ZERO, left, now);
    // One stands at its place, the other comes nearer all the time: the part is kept, however long the way is.
    let mut c = new();
    for t in 0..60 {
        seen(&mut c, a, &[(one, 0), (two, (90 - t) * m)], t * sec);
        assert!(!up(&c, t * sec), "{t}");
    }
    // It stops short: given up 10 s after it last came nearer.
    seen(&mut c, a, &[(one, 0), (two, 31 * m)], 68 * sec);
    assert!(!up(&c, 68 * sec) && up(&c, 69 * sec));
    // Until then no other part is kept, nor this one once it has been moved.
    let moved = Vec3::new(1, 0, 0);
    assert!(c.keeps(a, Vec3::ZERO, 68 * sec) && !c.keeps(a, Vec3::ZERO, 69 * sec));
    assert!(!c.keeps(b, Vec3::ZERO, 68 * sec) && !c.keeps(a, moved, 68 * sec));
    // It is kept again once it goes on, or another walks to that place in its stead, farther off as they are.
    seen(&mut c, a, &[(two, 30 * m)], 70 * sec);
    assert!(!up(&c, 70 * sec));
    seen(&mut c, a, &[((id(7), two.1), 60 * m)], 79 * sec);
    assert!(!up(&c, 88 * sec) && up(&c, 89 * sec));
    // Nobody walks, and not all stand at their places: given up 10 s after the last arrived.
    let mut c = new();
    for t in 0..12 {
        seen(&mut c, a, &[(one, 0)], t * sec);
        assert_eq!(up(&c, t * sec), t >= 10, "{t}");
    }
    // To and fro between two parts, 5 s each way, never nearer to either than the time before.
    let mut c = new();
    let mut first = None;
    for t in 0..60 {
        let (job, on) = if (t / 5) % 2 == 0 {
            (a, t % 5)
        } else {
            (b, t % 5)
        };
        seen(&mut c, job, &[(one, (20 - on) * m)], t * sec);
        first = first.or(up(&c, t * sec).then_some(t));
    }
    assert_eq!(first, Some(19), "10 s after its nearest to the second part");
}

/// Retain a refusal for as long as it applies. Once the place walker gives up, the same join cannot
/// launch another round of retries to that same place on the next tick.
#[derive(PartialEq, Eq)]
pub(super) enum BuildWait {
    /// The refusal, and what it was tested against where it states that (#8717).
    Refused(Refusal, Option<sim::activity::Tested>),
    /// No answer yet. Carries no fact about what stands in the way.
    CheckingRoom,
    /// Nothing has got done for long, and no other words say why (#11082, [`quiet`]).
    Quiet(Refusal),
    Held(Id, Vec3, Refusal),
    Off {
        join: Id,
        body: Id,
        node: Id,
        at: Vec3,
        kept: KeptOff,
    },
}

const CHECKING_ROOM: &str = "member.checking-room";

/// How often a build that too few have joined to begin is asked again how many more it needs (#10180), µs of world time.
const COUNTED_AGAIN: Micros = 1_000_000;

/// A first search, how long nothing got done and interrupted delivery counts live in memory only.
/// On recovery, remember the old wait just long enough to take it back.
pub(super) fn clear_after_restart(value: Option<&Value>) -> bool {
    let Some(Value::Map(fields)) = value else {
        return false;
    };
    let Some(Value::Bytes(name)) = fields.get(&2) else {
        return false;
    };
    [CHECKING_ROOM, quiet::NOTHING_DONE]
        .iter()
        .any(|n| name == n.as_bytes())
        || (matches!(fields.get(&8), Some(Value::Uint(_)))
            && matches!(
                name.as_slice(),
                b"souls:carry-blocked" | b"souls:carriers-apart" | b"member.place-unreachable"
            ))
}

#[test]
fn i9202_only_a_delivery_with_a_place_is_retracted_on_restart() {
    let why = refusal("member.place-unreachable", "the walk stopped");
    let mut fields = sim::activity::wait_record(&why, None);
    assert!(!clear_after_restart(Some(&Value::Map(fields.clone()))));
    fields.insert(8, Value::Uint(3));
    assert!(clear_after_restart(Some(&Value::Map(fields))));
}

impl BuildWait {
    /// Whether it says only that nothing got done: any other words go before it.
    pub(super) fn quiet(&self) -> bool {
        matches!(self, BuildWait::Quiet(_))
    }

    /// What the build says of it, and what that was tested against where it says so.
    fn said(&self) -> (Refusal, Option<sim::activity::Tested>) {
        match self {
            BuildWait::Quiet(r) => (r.clone(), None),
            BuildWait::Refused(r, tested) => (r.clone(), *tested),
            BuildWait::CheckingRoom => (
                refusal(
                    CHECKING_ROOM,
                    "The crew is checking where it can stand to fit the part.",
                ),
                None,
            ),
            BuildWait::Held(_, _, r) => (r.clone(), None),
            BuildWait::Off {
                body,
                node,
                at,
                kept,
                ..
            } => (off_place(*body, *node, *at, kept), kept.tested()),
        }
    }
}

/// Time spent on the first unanswered put, including ticks spent waiting for another crew's turn.
/// Seven seconds leaves room under the ten-second silence limit for the crew to stop walking.
pub(super) struct RoomCheck {
    crew: Id,
    asked: crate::assembly::Asked,
    since: Micros,
    last: Micros,
}

impl RoomCheck {
    fn waiting(&self, now: Micros) -> bool {
        self.last == now && now - self.since >= 7_000_000
    }

    fn observe(
        checks: &mut BTreeMap<Id, Self>,
        parent: Id,
        crew: Id,
        asked: crate::assembly::Asked,
        now: Micros,
    ) {
        if let Some(check) = checks.get_mut(&parent)
            && check.crew == crew
            && check.last + skills::close::TICK == now
            && check.asked.same(&asked)
        {
            check.last = now;
        } else {
            checks.insert(
                parent,
                Self {
                    crew,
                    asked,
                    since: now,
                    last: now,
                },
            );
        }
    }
}

#[test]
fn i9331_only_the_same_unanswered_put_is_announced() {
    let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
    let (parent, crew) = (id(1), id(2));
    let asked = crate::assembly::Asked {
        part: id(3),
        goal: (id(4), 1),
        held: Vec3::ZERO,
        crew: vec![(id(5), id(6), Some(Vec3::ZERO))],
    };
    let mut checks = BTreeMap::new();
    let tick = skills::close::TICK;
    for i in 0..=141 {
        let now = i * tick;
        RoomCheck::observe(&mut checks, parent, crew, asked.clone(), now);
        assert_eq!(checks[&parent].waiting(now), i >= 140);
    }
    let (notice, tested) = BuildWait::CheckingRoom.said();
    assert_eq!(notice.name, "member.checking-room");
    assert_eq!(
        notice.detail,
        "The crew is checking where it can stand to fit the part."
    );
    assert!(tested.is_none());
    // A break in the requests, a different goal, a changed join or another crew
    // has no claim on time spent in the previous search.
    let mut now = 143 * tick;
    let mut fresh = |child, request: crate::assembly::Asked| {
        for i in 0..=140 {
            RoomCheck::observe(&mut checks, parent, child, request.clone(), now);
            assert_eq!(checks[&parent].waiting(now), i == 140);
            now += tick;
        }
    };
    fresh(crew, asked.clone());
    let mut next = asked;
    next.goal.1 = 2;
    fresh(crew, next.clone());
    next.crew[0].1 = id(7);
    fresh(crew, next.clone());
    fresh(id(8), next);
}

/// A rejected waypoint belongs to just one reciprocal passage.
#[derive(PartialEq)]
struct Crossing {
    plan: Id,
    other: Id,
    child: Id,
    pose: (Vec3, Quat),
    members: Vec<Id>,
    walk: crate::assembly::Walk,
    until: Micros,
    slot: u64,
    ground: Id,
    stock: Id,
    join: Id,
    load: Id,
    goal: (Id, u64),
    joins: Vec<Id>,
}

pub(super) struct JoinedClearance {
    crossing: Option<Box<Crossing>>,
    child: Id,
    walk: Option<ClearanceWalk>,
    rejected: BTreeMap<(Id, Id, Vec3), ClearanceRejection>,
    /// The member with nowhere to stand clear, what that was read of, and when: not worked out again for a while (#6034).
    boxed: Option<(Id, Boxed, Micros)>,
}

/// What a member's want of a place clear of its crew's walk was read of: the ground, the walk, and where everyone of the
/// build stood.
#[derive(PartialEq)]
struct Boxed {
    ground_version: u64,
    walk: [Vec3; 2],
    face: Option<Quat>,
    stood: Vec<(Id, Option<Vec3>)>,
}

/// How long that holds with nothing of it changed, µs of world time: a body of no member may have made room.
const BOXED_AGAIN: Micros = 1_000_000;

impl JoinedClearance {
    fn full(&self, join: Id, ground: Id) -> bool {
        self.rejected
            .keys()
            .filter(|(j, g, _)| (*j, *g) == (join, ground))
            .count()
            >= sim::spots::RINGS as usize
    }

    fn retain(&mut self, ground: Id, present: impl Fn(Id) -> bool) {
        self.rejected
            .retain(|&(join, node, _), _| node == ground && present(join));
    }

    fn retry_points(&self, join: Id, ground: Id, version: u64) -> impl Iterator<Item = Vec3> + '_ {
        self.rejected
            .iter()
            .filter_map(move |(&(joined, node, point), r)| {
                (joined == join && node == ground && r.can_retry(version)).then_some(point)
            })
    }
}

struct ClearanceRejection {
    ground_version: u64,
    body_blocked: bool,
    tried_again: bool,
}

/// How long a take-apart's crew is walked to a place it was told before the build says it is not getting there.
const TOLD_WALK_WAIT: Micros = 10_000_000;

/// How long what a take-apart's next part is judged against in its crew's hands is kept before it is read again.
const TAKE_ROUND_KEPT: Micros = 5_000_000;

/// How far beside where it lay a part taken down is laid, in mm across its line, tried in this order.
const LAY_BESIDE: [i64; 7] = [0, 250, -250, 500, -500, 750, -750];
/// #7794: the same farther off, once none of those was free for a minute and the part cannot be set down where its crew
/// stands either.
const LAY_FARTHER: [i64; 8] = [1000, -1000, 1500, -1500, 2000, -2000, 2500, -2500];

/// The places a crew tries now to lay its part at.
fn lay_places(tries: &crate::engine::LayTries) -> &'static [i64] {
    if tries.kept_down.is_some() {
        &LAY_FARTHER
    } else {
        &LAY_BESIDE
    }
}

/// Whether what lies turned `q` in its ground's frame is turned as that ground is, within a degree.
fn turned_as_its_ground(q: Quat) -> bool {
    [Vec3::new(1_000_000, 0, 0), Vec3::new(0, 1_000_000, 0)]
        .into_iter()
        .all(|v| {
            let off = |r: Vec3| [r.x - v.x, r.y - v.y, r.z - v.z].map(i64::abs);
            q.rotate(v)
                .is_ok_and(|r| off(r).into_iter().all(|d| d <= 17_500))
        })
}

/// #9142: whether a crew whose first two stand at `feet` comes the other way round to `ends`, where they would stand to
/// lay their part as it lay. It is laid the other way round then: nobody swings a long part half round, between what
/// lies there, to cover the same ground.
fn the_other_way(feet: [Vec3; 2], ends: [Vec3; 2]) -> bool {
    let line = |[a, b]: [Vec3; 2]| [a.x - b.x, a.z - b.z].map(i128::from);
    let ([x, z], [u, v]) = (line(feet), line(ends));
    x * u + z * v < 0
}

/// A long part laid down with its first carrier at the south end, for a pile where that one stood at the north end.
#[test]
fn i9142_a_part_is_laid_the_way_its_crew_comes() {
    let p = |x: i64, z: i64| Vec3::new(x * 1000, 0, z * 1000);
    let pile = [p(2_900, 340), p(2_900, -6_436)];
    assert!(the_other_way([p(0, -9_332), p(0, -2_556)], pile));
    assert!(!the_other_way([p(0, -2_556), p(0, -9_332)], pile));
    // As it lay where that is the nearer way, up to a quarter turn off.
    for x in [3_000, -3_000] {
        assert!(!the_other_way([p(x, -5_000), p(0, -6_000)], pile));
        assert!(the_other_way([p(x, -7_000), p(0, -6_000)], pile));
        assert!(!the_other_way([p(x, -6_000), p(0, -6_000)], pile));
    }
}

/// Set down on the way and taken up again, a part is laid as its crew holds it then.
#[test]
fn i9142_a_part_taken_up_again_is_not_laid_by_how_it_was_held_before() {
    let mut tries = crate::engine::LayTries {
        other_way_round: Some(true),
        stood: Some((Vec3::ZERO, 0)),
        ..Default::default()
    };
    tries.took_up_again();
    assert_eq!((tries.taken_on, tries.other_way_round), (1, None));
    assert_eq!(tries.stood, None);
}

/// Whether a part `half` as long comes down between two of `radius` who carry it by its ends, `span` apart (all µm).
fn comes_down_past(span: i64, half: i64, radius: i64) -> bool {
    span / 2 >= half + radius
}

/// A part 1.829 m long: as two take it up off the ground, and as they stand with it in their hands from a floor above.
#[test]
fn i9142_a_part_is_put_down_only_where_its_own_carriers_leave_it_room() {
    let down = |each: i64| comes_down_past(2 * each * 1_000, 914_500, 280_000);
    assert!(down(1_254) && !down(1_082));
}

#[test]
fn i7794_a_part_on_its_side_is_not_turned_as_its_ground() {
    // A quarter turn onto its side.
    let side = Quat::new(759_250_125, 759_250_125, 0, 0).unwrap();
    assert!(turned_as_its_ground(Quat::IDENTITY));
    for yaw in [500, -500] {
        assert!(turned_as_its_ground(Quat::from_yaw_mdeg(yaw).unwrap()));
    }
    for yaw in [2_000, 90_000, 180_000] {
        assert!(!turned_as_its_ground(Quat::from_yaw_mdeg(yaw).unwrap()));
    }
    assert!(!turned_as_its_ground(side));
}

/// How often a take-apart's crew takes up again a part that lies on the way back to where it lay: laid down out of its
/// place first, or set down on the way. After that it stays where it is.
pub(super) const TAKEN_ON: u8 = 3;

/// #7793: how far round where a part lay counts as beside it, µm: the farthest place tried, half a long part and a
/// thing's own size.
const LAY_NEAR: i64 = 4_000_000;

impl ClearanceRejection {
    /// Called only after the new chord passed the current static and body checks.
    fn can_retry(&self, ground_version: u64) -> bool {
        !self.tried_again && (self.ground_version != ground_version || self.body_blocked)
    }
}

struct ClearanceWalk {
    body: Id,
    join: Id,
    ground: Id,
    point: Vec3,
    face: Quat,
}

impl Engine {
    /// Only the leader on this walk with its grip on the very load the crew carries.
    pub(crate) fn leads_held_walk(&self, tree: &Tree, crew: Id, body: Id, join: Id) -> bool {
        self.led
            .get(&crew)
            .is_some_and(|led| led.front == body && led.walk == join)
            && self.join_current(crew, body, join)
            && self.carries.get(&crew).is_some_and(|carry| {
                !carry.lowering()
                    && crate::assembly::in_slot(tree, crew, sim::activity::carry::SLOT)
                        == Some(carry.board)
                    && super::holds_on(tree, crew).is_some_and(|h| {
                        h.load == carry.board
                            && h.phase == sim::activity::carry::grips::CARRY
                            && h.holds.iter().any(|k| k.body == body)
                    })
            })
    }

    pub(crate) fn join_current(&self, a: Id, body: Id, id: Id) -> bool {
        self.activities
            .everyone(a)
            .is_some_and(|ms| ms.iter().any(|m| m.body == body && m.intent == id))
            || self
                .step_clears
                .get(&body)
                .is_some_and(|s| s.build == a && s.join == id)
    }

    /// A wait belongs to the parent. Check everyone who could read it, again
    /// when the place is passed over, even for an earlier observation.
    pub(super) fn visible_beside(&self, tree: &Tree, parent: Id, id: Id) -> bool {
        Self::visible_to_build(tree, &self.closed, self.activities.everyone(parent), id)
    }

    fn visible_to_build(
        tree: &Tree,
        closed: &BTreeSet<String>,
        everyone: Option<&[Member]>,
        id: Id,
    ) -> bool {
        shown_as(tree, Some(closed), id) == id
            && everyone.is_some_and(|ms| {
                ms.iter().all(|m| {
                    m.body != id && replica::who_may::private_to(tree, id, m.soul).is_none()
                })
            })
    }

    /// The body of no member of build `parent` that stands nearest the way of crew `crew`'s part to its place, within
    /// [`LED_NEAR`] of the room the part takes, and where (#9201).
    fn beside_way(
        &self,
        tree: &Tree,
        c: &sim::controller::Controller,
        crew: Id,
        parent: Id,
    ) -> Option<(Id, Vec3)> {
        let (ground, ways) = self.carried_way(tree, crew)?;
        let (way, half) = *ways.first()?;
        let members = self.activities.everyone(parent).unwrap_or_default();
        c.bodies()
            .filter(|o| o.pose.frame.node == ground && o.pose.frame.slot.is_none())
            .filter(|o| !members.iter().any(|m| m.body == o.id))
            .map(|o| (off_way(o.pose.position, way), o.id, o.pose.position))
            .filter(|(off, id, _)| *off <= half + class_radius(c, *id) * 1000 + LED_NEAR)
            .min_by_key(|(off, id, _)| (*off, *id))
            .map(|(_, id, at)| (id, at))
    }

    /// #9201: what one who leaves crew `activity` of a joined build steps clear of ([`StepClear`]): the ground, and
    /// each stretch with how far from it. First what the crew carries: from the part's middle now to its place, by
    /// half the part's length. Then the build's places, and each loose thing on the ground that one of its places
    /// takes, along its length, each by [`STEP_CLEAR_WORK`]. None when the crew carries nothing or names no place.
    pub(super) fn carried_way(&self, tree: &Tree, activity: Id) -> Option<(Id, Vec<Way>)> {
        let parent = member_parent(tree, activity)?;
        self.build_parent(tree, parent)?;
        let carry = self.carries.get(&activity)?;
        let (f, b) = carry.ends().ok()??;
        let (plan, slot) = goal_of(tree, activity)?;
        let gh = tree.handle(carry.ground)?;

        let places = sim::ground::scene::slot_points(tree, tree.handle(plan)?, gh).ok()?;
        let to = places.iter().find(|(k, _)| *k == slot)?.1;
        let from = Vec3::new((f[0] + b[0]) / 2, to.y, (f[1] + b[1]) / 2);
        let half = (((f[0] - b[0]) as i128).pow(2) + ((f[1] - b[1]) as i128).pow(2)) as u128;
        let mut ways = vec![([from, to], half.isqrt() as i64 / 2)];
        ways.extend(places.iter().map(|(_, p)| ([*p, *p], STEP_CLEAR_WORK)));
        self.loose_ways(tree, plan, carry.ground, None, &mut ways)?;
        Some((carry.ground, ways))
    }

    /// #7794: the same for one who leaves a standing part of a plan being taken apart, whose hold others take over:
    /// where that part comes down, to either side, when its kind is turned; along the part, where they take hold of it;
    /// from it to where it lay; where each held part of the plan would be laid down by one alone
    /// ([`Engine::lay_place`]), to either side; then the plan's places and what lies loose for them. None when it holds
    /// no such part.
    pub(super) fn stood_way(&self, tree: &Tree, activity: Id, body: Id) -> Option<(Id, Vec<Way>)> {
        let parent = member_parent(tree, activity)?;
        let (plan, _) = self.scope(tree, parent)?;
        if !self.member_takes_apart(tree.node(tree.handle(parent)?)?.kind()) {
            return None;
        }
        let held = holds_on(tree, activity).filter(|h| h.phase == grips::HELD)?;
        held.of(body)?;
        let ph = tree.handle(held.load)?;
        let part = tree.node(ph).filter(|n| n.parent() == Some(plan))?;
        let ground = tree.node(tree.handle(plan)?)?.parent()?;
        let gh = tree.handle(ground)?;
        let x = sim::ground::scene::xform_to(tree, ph, gh).ok()?;
        let kind = plain(part.kind().as_str());
        let load = self.loads.get(kind)?;
        let at = x.point(load.middle).ok()?;
        let [thin, wide, up] = upright_sides(load, x.rot)?;
        let along = |v: Vec3| -> [Vec3; 2] {
            [-1, 1].map(|s| Vec3::new(at.x + s * v.x, at.y, at.z + s * v.z))
        };
        let mut ways: Vec<Way> = Vec::new();
        if self.raise_specs.contains_key(kind) {
            // As far out as it is high, on the side it is turned to.
            let (len, far) = (level_len(thin).max(1), 2 * up.y.abs());
            let out = |v: i64| (i128::from(v) * i128::from(far) / i128::from(len)) as i64;
            let to = Vec3::new(out(thin.x), 0, out(thin.z));
            ways.push((along(to), level_len(wide)));
        }
        ways.push((along(wide), STEP_CLEAR_WORK));
        if let Some(home) = sim::activity::carry::origin(tree, held.load)
            .filter(|o| o.frame.node == ground && o.frame.slot.is_none())
        {
            ways.push(([at, home.position], load.half_length));
        }
        let alone = |id: Id| -> Option<Way> {
            let h = tree.handle(id)?;
            let n = tree.node(h).filter(|n| n.parent() == Some(plan))?;
            let x = sim::ground::scene::xform_to(tree, h, gh).ok()?;
            let load = self.loads.get(plain(n.kind().as_str()))?;
            let at = x.point(load.middle).ok()?;
            let [_, wide, _] = upright_sides(load, x.rot)?;
            let len = i128::from(level_len(wide).max(1));
            let by = |v: i64| (i128::from(v) * i128::from(load.half_length) / len) as i64;
            let ends =
                [-1, 1].map(|s| Vec3::new(at.x + s * by(wide.x), at.y, at.z + s * by(wide.z)));
            Some((ends, LAY_OUT + load.half_width))
        };
        let held = (self.activities.ids().into_iter())
            .filter(|&a| member_parent(tree, a) == Some(parent))
            .filter_map(|a| holds_on(tree, a).filter(|h| h.phase == grips::HELD));
        ways.extend(held.filter_map(|h| alone(h.load)));
        let places = sim::ground::scene::slot_points(tree, tree.handle(plan)?, gh).ok()?;
        ways.extend(places.iter().map(|(_, p)| ([*p, *p], STEP_CLEAR_WORK)));
        self.loose_ways(tree, plan, ground, None, &mut ways)?;
        Some((ground, ways))
    }

    /// #7794: whether nobody of the take-apart that crew `crew` is of can take over what a leaving member holds
    /// standing: each leave that waits there was refused the laying down of it, and the others are too few, or got
    /// nowhere for a minute ([`Engine::decide_bracing`]). Then what else lies near is read by its own outline
    /// ([`Engine::lay_place`]): it is the one way out that is left.
    pub(super) fn nobody_takes_over(&self, tree: &Tree, crew: Id) -> bool {
        let Some(parent) = member_parent(tree, crew) else {
            return false;
        };
        let out = (self.activities.memberships())
            .any(|(a, kind, _)| a == parent && self.member_takes_apart(kind));
        let crews: Vec<Id> = (self.activities.ids().into_iter())
            .filter(|&a| member_parent(tree, a) == Some(parent))
            .collect();
        out && self.bracing.contains_key(&parent)
            && self.goes_on_with(parent).is_none()
            && self.refused_leavers(tree, parent, &crews).is_some()
    }

    fn loose_ways(
        &self,
        tree: &Tree,
        plan: Id,
        ground: Id,
        first: Option<Id>,
        ways: &mut Vec<Way>,
    ) -> Option<()> {
        loose_ways((&self.rules, &self.loads), tree, plan, ground, first, ways)
    }

    /// What whoever only comes to see `site` stands clear of (#9242): its places and their loose parts
    /// ([`WorkSite::ways`]), and the ground on which a part is laid down to be raised at a place still open, where it then
    /// turns up through the air.
    fn work_ways(&self, tree: &Tree, site: &WorkSite) -> Option<Vec<Way>> {
        let mut ways = site.ways((&self.rules, &self.loads), tree)?;
        let lays = self.lays(tree, site.floor, (site.id, None));
        ways.extend(lays.iter().map(clear_of_lay));
        Some(ways)
    }

    /// `thing` as whoever comes to see it is kept clear of it, while it is an assembly with an open place (#9242): read
    /// once for all who are sent to it in a step ([`Engine::beside_work`]). None for any other thing, and once every place
    /// is filled.
    pub fn put_up(
        &self,
        tree: &Tree,
        town: &sim::walk::town::Town,
        thing: Id,
    ) -> Option<PutUp<'_>> {
        let site = self.unfinished(tree, town, thing)?;
        let node = |id: Id| tree.node(tree.handle(id)?);
        let works = |a: &Id| {
            node(*a).and_then(|n| n.parent()) == Some(thing) || self.carries.contains_key(a)
        };
        let ids = self.activities.ids().into_iter().filter(works);
        let workers = ids.flat_map(|a| self.activities.everyone(a).unwrap_or_default());
        Some(PutUp {
            takes: &self.rules.kinds.get(node(thing)?.kind().as_str())?.slots,
            workers: workers.map(|m| m.body).collect(),
            ways: self.work_ways(tree, &site)?,
            near: self.near_by(tree, town, &site),
            site,
        })
    }

    /// Where a walk of `body` to the assembly `up` ends (#9242): beside it ([`WorkSite::aside`]), so that nobody who comes
    /// to see it is sent to where its crews work. Clear of `taken` too, where others are sent now. None, and the walk ends
    /// as one to any other thing, for whoever goes there to work: one who takes part in a build on it or in a carry, or
    /// with a thing in hand that a place of it takes.
    pub fn beside_work(
        &self,
        tree: &Tree,
        (c, town): (&Controller, &sim::walk::town::Town),
        body: Id,
        up: &PutUp<'_>,
        taken: &[(Id, [i64; 2])],
    ) -> Option<(Id, Vec3)> {
        let brings = || {
            (tree
                .handle(body)
                .and_then(|h| tree.children(h))
                .into_iter()
                .flatten())
            .filter_map(|h| tree.node(*h))
            .any(|n| (up.takes.values()).any(|kinds| kinds.contains(plain(n.kind().as_str()))))
        };
        if up.workers.contains(&body) || brings() {
            return None;
        }
        let to = up.stand(town, c, body, taken)?;
        Some((up.site.floor, to))
    }

    /// The places of the other assemblies being put up on the floor of `site`, and where their parts are laid down to be
    /// raised, near enough for one who stands beside it to stand in them (#9242).
    fn near_by(&self, tree: &Tree, town: &sim::walk::town::Town, site: &WorkSite) -> Vec<Way> {
        self.others_within(tree, town, site, STEP_CLEAR_FAR + STEP_CLEAR_MOST)
    }

    /// The same of those that stand within `most` µm of a place of `site`.
    fn others_within(
        &self,
        tree: &Tree,
        town: &sim::walk::town::Town,
        site: &WorkSite,
        most: i64,
    ) -> Vec<Way> {
        let Some(asm) = self.asm.as_ref() else {
            return Vec::new();
        };
        let others = (tree.handle(site.floor))
            .and_then(|h| tree.children(h))
            .unwrap_or_default();
        (others.iter())
            .filter_map(|h| tree.node(*h))
            .filter(|n| n.id() != site.id && asm.is_assembly(n.kind().as_str()))
            .filter(|n| {
                let at = n.place().map(|p| [p.position.x, p.position.z]);
                at.and_then(|p| site.nearest(p)).is_some_and(|(gap, _)| {
                    // (its own places lie round where it is)
                    gap <= i128::from(most)
                })
            })
            .filter_map(|n| self.unfinished(tree, town, n.id()))
            .filter(|other| other.floor == site.floor)
            .flat_map(|other| {
                let lays = self.lays(tree, other.floor, (other.id, None));
                let places = other.places.into_iter().map(|p| ([p, p], STEP_CLEAR_WORK));
                places.chain(lays.iter().map(clear_of_lay).collect::<Vec<_>>())
            })
            .collect()
    }

    /// Assembly `thing` as a place of work, while one of its places is open (#9242).
    fn unfinished(&self, tree: &Tree, town: &sim::walk::town::Town, thing: Id) -> Option<WorkSite> {
        WorkSite::at(tree, self.asm.as_ref(), town, thing)
            .filter(|site| crate::assembly::filled(tree, thing) < site.places.len())
    }

    /// #9242: the assembly build `activity` works on and where `body` may stand beside it, for one who stands where its
    /// crews work. None for one who stands clear of that already, and where nobody works any more.
    pub(super) fn out_of_work(
        &self,
        tree: &Tree,
        (c, town): (&Controller, &sim::walk::town::Town),
        body: Id,
        activity: Id,
    ) -> Option<(Id, Id, Vec3)> {
        let thing = tree.node(tree.handle(activity)?)?.parent()?;
        let site = self.unfinished(tree, town, thing)?;
        let ways = self.work_ways(tree, &site)?;
        let own = class_radius(c, body) * 1000 + STEP_CLEAR_MORE;
        let (on, [x, z]) = sim::index::place_of(c.body(body)?);
        let here = Vec3::new(x, 0, z);
        if on != site.floor || (ways.iter()).all(|(w, by)| off_way(here, *w) >= by + own) {
            return None;
        }
        let near = self.near_by(tree, town, &site);
        let to = stand_beside(&site, (&ways, &near), town, c, body, &[])?;
        Some((thing, site.floor, to))
    }

    /// The ground of `plan`, what is to be kept clear there by whoever has no more to do on it (every part of the assembly
    /// and loose stock, by [`STEP_CLEAR_WORK`]), and the middle of what is built.
    fn site_ways(&self, tree: &Tree, plan: Id) -> Option<(Id, Vec<Way>, Vec3)> {
        let h = tree.handle(plan)?;
        let ground = tree.node(h)?.parent()?;
        let gh = tree.handle(ground)?;
        let places = sim::ground::scene::slot_points(tree, h, gh).ok()?;
        let mut ways: Vec<Way> = places
            .iter()
            .map(|(_, p)| ([*p, *p], STEP_CLEAR_WORK))
            .collect();
        for part in tree.children(h).unwrap_or(&[]) {
            let node = tree.node(*part)?;
            let Some(load) = self.loads.get(plain(node.kind().as_str())) else {
                continue;
            };
            let on = sim::ground::scene::xform_to(tree, *part, gh).ok()?;
            let a = on.point(load.middle.minus(load.long).ok()?).ok()?;
            let z = on.point(load.middle.plus(load.long).ok()?).ok()?;
            ways.push(([a, z], STEP_CLEAR_WORK));
        }
        self.loose_ways(tree, plan, ground, None, &mut ways)?;
        let n = i64::try_from(places.len()).ok().filter(|n| *n > 0)?;
        let sum = |of: fn(&Vec3) -> i64| places.iter().map(|(_, p)| of(p)).sum::<i64>() / n;
        let middle = Vec3::new(sum(|p| p.x), sum(|p| p.y), sum(|p| p.z));
        Some((ground, ways, middle))
    }

    /// #6499: the steps back of `who`, members of build `activity` with no more to do on `plan` for now: each to the
    /// nearest point it may walk to that is clear of every part of the assembly and of loose stock
    /// ([`STEP_CLEAR_WORK`]) and [`STAND_APART`] from the others, turned to the middle of what was built. One that
    /// stands clear already stays where it is, as does one with no such point, and only turns. #9142: one up on the build
    /// comes down for it, or stays there with no such point.
    fn stand_back(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (activity, plan): (Id, Id),
        who: &[&Member],
        now: Micros,
    ) -> Vec<(Id, StepClear)> {
        self.stand_back_off(tree, b, (activity, plan), (who, &[]), now)
    }

    /// The same, clear of `over` as well: where a crew has to go with its part (#11485).
    fn stand_back_off(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (activity, plan): (Id, Id),
        (who, over): (&[&Member], &[Way]),
        now: Micros,
    ) -> Vec<(Id, StepClear)> {
        let (c, town) = (&b.runner.controller, &b.town);
        let Some((ground, mut ways, middle)) = self.site_ways(tree, plan) else {
            return Vec::new();
        };
        ways.extend(over);
        let level = (tree.handle(plan))
            .and_then(|h| tree.node(h)?.place())
            .map(|p| p.position.y);
        let from = |m: &&Member| -> Option<(Id, Vec3)> {
            let (on, at) = stands(c, m.body).ok()?;
            if on == ground {
                return Some((m.body, at));
            }
            let at = (stands_on(tree, c, ground, m.body).ok()).filter(|_| on_build(tree, plan, on));
            Some((m.body, Vec3::new(at?.x, level?, at?.z)))
        };
        let bodies: Vec<(Id, Vec3)> = who.iter().filter_map(from).collect();
        let to = stand_apart(c, town, ground, ways, &bodies);
        who.iter()
            .filter_map(|m| {
                let at = (ground, *to.get(&m.body)?);
                let mut step = StepClear::back(activity, m, at, middle, now);
                step.down = stands(c, m.body).is_ok_and(|(on, _)| on != ground);
                Some((m.body, step))
            })
            .collect()
    }

    /// An act of its Soul's own ends a step clear ([`StepClear`]), a held dance too, since the step's walk would end the
    /// act or go on after it. `acts`: whether a body's Soul has one begun.
    pub fn step_clears_give_way(&mut self, acts: impl Fn(Id) -> bool) {
        self.step_clears.retain(|&id, _| !acts(id));
    }

    /// #9201: the places of the Souls stepping clear ([`StepClear`]), added to the build's place walks, each under
    /// its join. One whose Soul's body does anything else is dropped.
    fn step_clear_places(
        &mut self,
        live: &Tree,
        queued: &[Act],
        b: &crate::bodies::Bodies,
        now: Micros,
        todo: &mut Vec<Place>,
        joins: &mut BTreeMap<(Id, Id), Id>,
    ) {
        let c = &b.runner.controller;
        let mut steps = std::mem::take(&mut self.step_clears);
        steps.retain(|&id, s| {
            let Some(body) = c.body(id) else {
                return false;
            };
            let frame = body.pose.frame;
            // #9142: one who comes down is on a floor of the build first, then on its ladder.
            let on_way = s.down && b.moving(id) == Some(s.join);
            let starts = s.down && !c.carried(id);
            if !(frame.node == s.ground && !c.carried(id) || on_way || starts)
                || frame.slot.is_some()
                || self.activities.holder(id).is_some()
                || b.asking(id)
                || b.moving(id).is_some_and(|m| m != s.join)
                || queued.iter().any(|q| q.body == id && !s.goes_on_through(q))
            {
                return false;
            }
            if now <= s.since {
                return true;
            }
            let (to, face) = s.to;
            // The move itself names its join as the cause, as every move the world gives a member does: said once, as
            // the walk is given.
            if !s.said {
                s.said = true;
                let far = apart(body.pose.position, to);
                let by = (now, Actor::Soul(s.soul), Cause::Intent(s.join));
                match self.member_tree(live) {
                    Ok(mut tree) => {
                        let at = (s.ground, to, far);
                        match self.say_stepping_clear(&mut tree, s.build, id, at, by) {
                            Ok(()) => self.collect(None),
                            Err(r) => eprintln!("worldd: a step clear was not said: {r}"),
                        }
                    }
                    Err(r) => eprintln!("worldd: a step clear was not said: {r}"),
                }
            }
            todo.push((s.build, id, s.soul, s.ground, to, face));
            joins.insert((s.build, id), s.join);
            true
        });
        self.step_clears = steps;
    }

    /// The joins of everyone in build `parent`, one in a role apart from its crew too (#5434): what a place is passed
    /// over with. It is tried again once the build has a join that is not among these, and that reading is of everyone.
    fn build_joins(&self, parent: Id) -> BTreeSet<Id> {
        let all = self.activities.everyone(parent).unwrap_or_default();
        all.iter().map(|m| m.intent).collect()
    }

    /// The plan is the actual parent. An activity of the same kind on open ground is an ordinary crew.
    fn build_parent(&self, tree: &Tree, activity: Id) -> Option<Id> {
        let plan = tree.node(tree.handle(activity)?)?.parent()?;
        let parent = tree.node(tree.handle(plan)?)?;
        self.asm
            .as_ref()?
            .structure()
            .is_assembly(parent.kind().as_str())
            .then_some(plan)
    }

    /// Start the parent under the opening member's join and append only the places that still need a walk.
    /// A regular start owns its roles and never becomes a membership scope.
    #[allow(clippy::too_many_arguments)]
    pub fn member_builds(
        &mut self,
        live: &Tree,
        queued: &[Act],
        b: &mut crate::bodies::Bodies,
        now: Micros,
        todo: &mut Vec<Place>,
        joins: &mut BTreeMap<(Id, Id), Id>,
        busy: impl Fn(Id, Id) -> bool,
        walking: &BTreeSet<(Id, Id)>,
    ) {
        b.stand_by.clear();
        self.asked_aside.next_pass(&mut b.runner);
        self.hand_up_plans.next_pass();
        self.step_clear_places(live, queued, b, now, todo, joins);
        let candidates: Vec<_> = self
            .activities
            .memberships()
            .filter(|(_, kind, m)| !m.is_empty() && self.member_mode(kind) == Some("assembly"))
            .map(|(a, k, m)| (a, k.clone(), m.to_vec()))
            .collect();
        let active = |a: &Id| candidates.iter().any(|(id, _, _)| id == a);
        // #8717: a build its last member left waits no more; its wait is taken back on its node, not only forgotten.
        let left: Vec<Id> = self
            .build_waits
            .keys()
            .copied()
            .filter(|a| {
                !active(a)
                    || (!self.room_checks.contains_key(a)
                        && matches!(self.build_waits.get(a), Some(BuildWait::CheckingRoom)))
            })
            .collect();
        if !left.is_empty()
            && let Ok(mut tree) = self.member_tree(live)
        {
            for a in left {
                self.build_wait(&mut tree, a, None, now);
            }
        }
        self.build_waits.retain(|a, _| active(a));
        self.room_checks.retain(|a, _| active(a));
        self.told_walks.retain(|a, _| self.activities.started(*a));
        self.take_round.retain(|a, _| self.activities.started(*a));
        self.lay_tries.retain(|a, _| self.activities.started(*a));
        self.lay_ways.retain(|a, _| self.activities.started(*a));
        self.joined_clearances.retain(|a, _| active(a));
        self.stations_off.retain(|a, _| active(a));
        self.choices.0.retain(|a, _| active(a));
        self.choices.1.retain(|a, _| active(a));
        let c = &b.runner.controller;
        self.takes_left.retain(|_, left| match left.up {
            Some((id, at)) => !crate::assembly::moved_off(at, c.body(id).map(|m| m.pose.position)),
            None => now < left.until,
        });
        self.takes_tried.retain(|_, tried| active(&tried.by));
        self.hand_ups.retain(|a, _| active(a));
        self.failed.retain(live, now);
        self.fetches.retain(|a| self.activities.started(*a), now);
        let loose = |part| {
            let n = live.handle(part).and_then(|h| live.node(h));
            n.is_some_and(|n| n.slot().is_none())
        };
        self.own_way.retain(|a| self.activities.started(*a), loose);
        self.hand_up_plans
            .retain(|plan| live.handle(*plan).is_some());
        self.beside.retain(|a, _| self.carries.contains_key(a));
        self.counted.retain(|a, _| active(a));
        self.bracing.retain(|a, _| active(a));
        self.unfinished.retain(active);
        self.asked_aside.retain(active);
        let joined = |b: &Id| {
            let mut all = candidates.iter().flat_map(|(_, _, m)| m);
            all.any(|m| m.body == *b)
        };
        self.turns.retain(|b, _| joined(b));
        self.let_pass.retain(|b, _| joined(b));
        self.routes_kept();
        if candidates.is_empty() {
            return;
        }
        let Ok(mut tree) = self.member_tree(live) else {
            return;
        };
        let mut assigned = BTreeSet::new();
        for (activity, kind, members) in candidates {
            let Some(plan) = self.build_parent(&tree, activity) else {
                continue;
            };
            for m in &members {
                let crew = self.activities.holder(m.body);
                let crew = crew.filter(|&a| member_parent(&tree, a) == Some(activity));
                let turn = self.turns.entry(m.body).or_default();
                turn.part = crew.and_then(|a| named_load(&tree, a)).or(turn.part);
                turn.stays &= crew.is_none();
                let part = turn.part.and_then(|p| tree.node(tree.handle(p)?));
                if part.is_some_and(|n| n.parent() == Some(plan)) {
                    turn.ended = Some(now);
                    turn.stays = crew.is_none();
                    turn.part = turn.part.filter(|_| crew.is_some());
                }
            }
            if !self.activities.started(activity) {
                let first = &members[0];
                self.activities.next = tree.next();
                let ask = Ask {
                    soul: first.soul,
                    intent: first.intent,
                    at: now,
                };
                if self
                    .activities
                    .start_members(&mut tree, &mut b.runner.controller, ask, activity)
                    .is_err()
                {
                    let build = (activity, &kind, members.as_slice());
                    self.count_missing(&mut tree, b, build, plan, now);
                    continue;
                }
                self.collect(None);
            }
            if tree
                .handle(activity)
                .and_then(|h| tree.node(h))
                .and_then(|n| n.fields().get(&sim::activity::F_MEMBER_SCOPE))
                != Some(&Value::Uint(1))
            {
                continue;
            }

            self.decide_bracing(&tree, activity, now);
            self.asks_aside(&tree, b, (activity, plan), now, &busy);
            // A retained support may have no remaining placement goal. Its departure
            // still owns the scope until the physical checkpoint and leave have committed.
            let explicit = |act: &Act| {
                let owner = self
                    .activities
                    .holder(act.body)
                    .and_then(|a| member_parent(&tree, a));
                (act.target == Some(activity) || owner == Some(activity))
                    && self.member(activity, act.body)
            };
            if queued.iter().any(explicit) {
                continue;
            }
            if self.scope_leaving(&tree, activity) {
                // #7794: the crew's own way goes on, or back, before the leave: an idle member in it is still sent clear.
                if let Some(a) = self.crew_at_work(&tree, activity) {
                    let taken = |id: Id| {
                        assigned.contains(&id)
                            || busy(activity, id)
                            || todo.iter().any(|t| t.1 == id)
                    };
                    let free = self.idle(b, &members, taken, |_| false);
                    self.clear_pass(&tree, b, (activity, plan, a), &free, now);
                }
                // A crew whose load cannot rest where it stands is led back to where it lay (one walk a pass).
                if let Some((place, join)) =
                    self.rest_before_leave(&mut tree, b, activity, now, &busy)
                {
                    joins.insert((place.0, place.1), join);
                    todo.push(place);
                }
                continue;
            }
            if members.len() > 1 && self.release_workers(&mut tree, b, activity, now, queued) {
                continue;
            }
            let c = &b.runner.controller;
            let taken = |id: Id| {
                assigned.contains(&id) || busy(activity, id) || todo.iter().any(|t| t.1 == id)
            };
            // #9142: one on a ladder, on its way to a place of the build, is still at its work.
            let climbs = |id: Id| walking.contains(&(activity, id));
            let mut free = self.idle(b, &members, taken, climbs);
            // #9142: those on the plan's ground first, or in the order in which they are on their way to hand a part up.
            let site = tree.handle(plan).and_then(|h| tree.node(h)?.parent());
            let up = |m: &Member| {
                c.body(m.body)
                    .is_none_or(|b| Some(sim::index::place_of(b).0) != site)
            };
            free.sort_by_key(|m| up(m));
            if let Some(p) = self.hand_ups.get(&activity)
                && !p.first(&mut free)
            {
                self.hand_ups.remove(&activity);
            }
            let stepping = members
                .iter()
                .filter(|m| (self.step_clears.get(&m.body)).is_some_and(|s| s.build == activity))
                .count();
            let child = self.crew_at_work(&tree, activity);
            if child.is_some() {
                self.unfinished.insert(activity);
                self.choices.0.remove(&activity);
                self.hand_ups.remove(&activity);
            }
            // #9142: read on every pass, at work or not: a lift and a set-down can both fall between two looks below.
            let has = child.and_then(|a| {
                let held = self.carries.get(&a).map(|k| k.board);
                held.or_else(|| named_load(&tree, a))
            });
            if let (Some(asm), Some(part)) = (self.asm.as_mut(), has) {
                asm.lifted(plan, part);
            }
            if let Some(k) = child.and_then(|a| self.carries.get(&a)) {
                let at = |id| tree.handle(id);
                let lies = at(k.board).zip(at(k.ground));
                let lies = lies.and_then(|(p, g)| sim::ground::scene::xform_to(&tree, p, g).ok());
                if let Some(lies) = lies {
                    let had = self.choices.1.entry(activity).or_default();
                    had.entry(k.board).or_insert(lies.pos);
                }
            }
            // #8500: a part that waits on its way for a body in its arc is still its crew's work, and the build's wait
            // while it lasts, naming the body.
            let arc = child.and_then(|a| self.raise_waits_for(&tree, a));
            if arc.is_some() || self.waits_for_arc(activity, plan) {
                let wait = arc.map(|s| BuildWait::Refused(s.refusal, s.tested));
                self.build_wait(&mut tree, activity, wait, now);
            }
            let c = &b.runner.controller;
            let out = self.member_takes_apart(&kind);
            // #7793: a crew whose part is out of its place and out of its hands has done its work: its part's name
            // is taken off it, and it is released as a build's crew is. #9142: so is that of a crew too few for a part
            // that still stands: it holds on, and others come to it again.
            if out
                && let Some(a) = child
                && !self.carries.contains_key(&a)
                && !self.working(c, a, now)
                && !self.raise_parked(a)
                && let Some(part) = named_load(&tree, a)
                && (self.too_few_left(&tree, plan, a, part)
                    || self.left_there(&tree, plan, part)
                    || tree
                        .handle(part)
                        .and_then(|h| tree.node(h))
                        .is_none_or(|n| n.parent() != Some(plan)))
                && !self.taken_on(&tree, a, part)
            {
                let empty = Value::Array(vec![]);
                if let Err(r) = self.set_goal(
                    &mut tree,
                    now,
                    a,
                    vec![(sim::activity::carry::F_LOAD, empty)],
                ) {
                    eprintln!("worldd: a part taken down was not taken off its crew: {r}");
                }
                self.lay_tries.remove(&a);
                self.lay_ways.remove(&a);
                self.told_walks.remove(&a);
                self.collect(None);
                continue;
            }
            if let Some(a) = child {
                self.clear_pass(&tree, b, (activity, plan, a), &free, now);
                if self.working(c, a, now) {
                    self.lift_waits(&mut tree, c, (activity, a), now);
                    // One who steps clear already is sent nowhere else.
                    free.retain(|m| !self.step_clears.contains_key(&m.body));
                    // #9242: a lift that was ended waits for whoever stands beneath it, too.
                    let off = self.member_under_kept(&tree, b, a, &mut free);
                    for (m, (node, point, facing)) in free.iter().zip(off.unwrap_or_default()) {
                        let key = (activity, m.body);
                        assigned.insert(m.body);
                        if walking.contains(&key)
                            || c.body(m.body).is_some_and(|b| {
                                apart(b.pose.position, point) > crate::bodies::ON_PLACE
                            })
                        {
                            todo.push((activity, m.body, m.soul, node, point, facing));
                            joins.insert(key, m.intent);
                        }
                    }
                    continue;
                }
            }
            // #8717 part 1b: a passed-over place is tried again when what was in its way has moved or a member has joined,
            // or a minute on where its reason names nothing.
            if let Some(asm) = self.asm.as_mut() {
                let joins = members.iter().map(|m| m.intent).collect();
                let body_at = |id| stands_at(&tree, &self.entries, c, id, now);
                asm.retry_skipped(&tree, plan, &joins, &body_at, now);
            }
            // #9185: a working place a member was kept off is worth a try again once what kept it has changed, or a
            // member has joined or left.
            if let Some(off) = self.stations_off.get_mut(&activity) {
                let joins: BTreeSet<Id> = members.iter().map(|m| m.intent).collect();
                off.retain(|s| {
                    let leads = || leads_to(b, s.body, s.node, s.at);
                    let at = |id| stands_at(&tree, &self.entries, c, id, now);
                    joins == s.joins
                        && !s.kept.changed(leads, at)
                        && !(matches!(s.kept.until, Until::Near(..))
                            && s.kept.by.is_some_and(|w| {
                                !Self::visible_to_build(
                                    &tree,
                                    &self.closed,
                                    self.activities.everyone(activity),
                                    w.body,
                                )
                            }))
                });
            }
            // A grant or rejection is evidence about one particular pair of
            // jobs. Discard it before choosing work or continuing a walk
            // whenever either scope or its visibility has changed.
            if let Some(need) = self
                .joined_clearances
                .get(&activity)
                .and_then(|r| r.crossing.as_deref())
                && (child.is_some()
                    || self
                        .crossing_current(&tree, c, (activity, plan), &free, need, now)
                        .is_none())
            {
                self.joined_clearances.remove(&activity);
            }
            // #9142: whether others go to a place now that some had no way to.
            let mut others_go = false;
            // The places of which nobody can go to the part's working place, and who stands in the way of that.
            let left_for = std::cell::RefCell::new(BTreeMap::new());
            let work = match child {
                Some(a) => self
                    .member_landing_clearance(&tree, b, a, &mut free, now)
                    .and_then(|p| match p.is_empty() {
                        true => self.member_stock_clearance(
                            &mut tree,
                            b,
                            (activity, plan, a),
                            &mut free,
                            walking,
                            now,
                        ),
                        false => Ok(p),
                    })
                    .and_then(|p| {
                        if !p.is_empty() {
                            return Ok((None, p));
                        }
                        // The first clear sample during a walk does not end the
                        // worker's order. Keep its existing grant through arrival
                        // or refusal before a new placement can start.
                        if self
                            .joined_clearances
                            .get(&activity)
                            .is_some_and(|r| r.child == a && r.walk.is_some())
                            && let Some(place) = self.joined_approach_clearance(
                                &tree,
                                b,
                                (activity, a),
                                ClearancePath::Continue,
                                &mut free,
                                walking,
                                now,
                            )?
                        {
                            return Ok((None, vec![place]));
                        }
                        let next = match out {
                            true => {
                                let next = self.member_takes(&tree, b, a, now, &busy, walking);
                                let why = next.as_ref().err();
                                let c = Some(&b.runner.controller);
                                self.tried_where_it_is((&tree, c, plan), a, (why, None), now);
                                next
                            }
                            false => self.member_part(&tree, b, a, now, &busy, walking),
                        };
                        tree = self.member_tree(live)?;
                        let next = match next {
                            Ok(next) => next,
                            Err(r) => {
                                let off =
                                    self.member_under_clearance(&tree, b, (a, now), r, &mut free)?;
                                return Ok((None, off));
                            }
                        };
                        if next.is_none() && self.kept.contains_key(&a) {
                            return Ok((None, self.member_under_kept(&tree, b, a, &mut free)?));
                        }
                        if let Some(next) = next {
                            let path = match &next {
                                ApproachWalk::Lead(m, ground, at, _) => {
                                    ClearancePath::Travel(m.body, *ground, *at)
                                }
                                ApproachWalk::Passage(w, _) => ClearancePath::Passage(*w),
                                ApproachWalk::Leg(m, ground, at, q) => {
                                    ClearancePath::Leg(m.body, *ground, *at, *q)
                                }
                            };
                            let request = self.joined_approach_clearance(
                                &tree,
                                b,
                                (activity, a),
                                path,
                                &mut free,
                                walking,
                                now,
                            )?;
                            if let Some(place) = request {
                                return Ok((None, vec![place]));
                            }
                            let (m, ground, at, face) = match next {
                                ApproachWalk::Lead(m, g, p, q) => (m, g, p, q),
                                ApproachWalk::Leg(m, g, p, q) => (m, g, p, q),
                                ApproachWalk::Passage(_, r) => return Err(r),
                            };
                            todo.push((a, m.body, m.soul, ground, at, face));
                            joins.insert((a, m.body), m.intent);
                        }
                        Ok((None, p))
                    })
                    .map_err(crate::assembly::Stated::from),
                None if out => {
                    self.joined_clearances.remove(&activity);
                    let ground = site;
                    let site = (activity, plan);
                    self.hand_up_plans.found_none();
                    self.hand_up_plans.for_taller();
                    let mut work =
                        self.take_stations(&tree, b, site, &kind, (&members, &free), now);
                    // #9142: what those who come first find no way to hand down is asked for with others of them in their
                    // stead, as what goes up is.
                    if work.is_err()
                        && let Some((all, orders)) = self.other_orders(b, plan, &free, now)
                    {
                        let mut other = None;
                        for order in orders {
                            if self.hand_up_plans.waits() {
                                break;
                            }
                            let order: Vec<_> = order.into_iter().map(|k| free[k]).collect();
                            let found =
                                self.take_stations(&tree, b, site, &kind, (&members, &order), now);
                            if found.is_ok() {
                                other = Some((found, order));
                                break;
                            }
                        }
                        match other {
                            Some(other) => (work, free) = other,
                            None if self.hand_up_plans.waits() => {}
                            None => self.hand_up_plans.no_other(plan, all, now),
                        }
                    }
                    // #9142: a part handed down is taken by those who stand on the build's floors already, as one handed
                    // up is.
                    let below = |work: &Work| {
                        let on = work.1.iter().filter(|p| Some(p.0) == ground).count();
                        (on < work.1.len()).then_some(on)
                    };
                    if let Ok(found) = &work
                        && let Some(hands) = below(found)
                        && !self.hand_ups.contains_key(&activity)
                    {
                        let (on, off): (Vec<&Member>, Vec<&Member>) =
                            free.iter().copied().partition(|m| !up(m));
                        let (hands, rest) = on.split_at(hands.min(on.len()));
                        let order: Vec<_> = hands.iter().chain(&off).chain(rest).copied().collect();
                        let again =
                            self.take_stations(&tree, b, site, &kind, (&members, &order), now);
                        if !off.is_empty()
                            && let Ok(again) = again
                            && again.0 == found.0
                            && again.1.len() == found.1.len()
                        {
                            (work, free) = (Ok(again), order);
                        }
                    }
                    // With a plan for one of its places still to be made, it goes on as it is, in this pass.
                    if self.hand_up_plans.put_off() {
                        continue;
                    }
                    match &work {
                        Ok((Some((part, slot)), places))
                            if below(&(None, places.clone())).is_some() =>
                        {
                            let who = free.iter().take(places.len()).map(|m| m.body).collect();
                            let was = self.hand_ups.remove(&activity);
                            let planned = ground.and_then(|ground| {
                                hand_up::Planned::out((*part, *slot), (&tree, ground), who, places)
                            });
                            if let Some(mut planned) = planned {
                                if let Some(was) = was.filter(|was| was.is((*part, *slot))) {
                                    planned.follows(was);
                                }
                                self.hand_ups.insert(activity, planned);
                            }
                        }
                        _ => {
                            self.hand_ups.remove(&activity);
                        }
                    }
                    // One place for several who are free: the nearest goes, so nobody else stands on it.
                    let near = match &work {
                        Ok((_, places)) if places.len() == 1 => {
                            let off = |m: &Member| {
                                c.body(m.body)
                                    .map_or(i64::MAX, |b| apart(b.pose.position, places[0].1))
                            };
                            (0..free.len()).min_by_key(|&k| off(free[k])).unwrap_or(0)
                        }
                        _ => 0,
                    };
                    if near != 0 {
                        free.swap(0, near);
                        work = self.take_stations(&tree, b, site, &kind, (&members, &free), now);
                    }
                    // #9142: one who found no room past the others to its place finds none while they stand where they
                    // do. Another goes there in its stead, the one in its way or one at the same part first, and it to
                    // that one's place.
                    let off = |e: &Self, m: &Member, (node, at, _): &Spot| {
                        let off = e.stations_off.get(&activity)?;
                        off.iter().position(|s| s.lets_another(m.body, *node, *at))
                    };
                    let kept = match &work {
                        Ok((Some(_), places)) => (free.iter())
                            .zip(places)
                            .enumerate()
                            .find_map(|(k, (m, place))| Some((k, off(self, m, place)?))),
                        _ => None,
                    };
                    if let Some((k, n)) = kept {
                        let by = (self.stations_off.get(&activity))
                            .and_then(|off| off.get(n)?.kept.by)
                            .map(|w| w.body);
                        let floor = |j: usize| {
                            let there = c.body(free[j].body);
                            there.map(|b| sim::index::place_of(b).0)
                        };
                        let mut others: Vec<usize> = (0..free.len()).filter(|j| *j != k).collect();
                        others.sort_by_key(|j| (Some(free[*j].body) != by, floor(*j) != floor(k)));
                        for j in others {
                            if self.hand_up_plans.waits() {
                                break;
                            }
                            let mut order = free.clone();
                            order.swap(k, j);
                            // One handed down goes by its plan: that is as good for two alike on the same floor,
                            // whichever of them stands where. For two who are not it is planned anew.
                            let down = work.as_ref().ok().filter(|found| below(found).is_some());
                            let alike = down.is_some_and(|found| {
                                let on = |n: usize| found.1.get(n).map(|p| Some(p.0) == ground);
                                let of = |n: usize| {
                                    let who = free[n].body;
                                    (hand_up::is_short(b, who), hand_up::frame_of(c, who))
                                };
                                on(k) == on(j) && of(k) == of(j)
                            });
                            let other = match &work {
                                Ok(found) if alike => Ok(found.clone()),
                                _ => self.take_stations(
                                    &tree,
                                    b,
                                    site,
                                    &kind,
                                    (&members, &order),
                                    now,
                                ),
                            };
                            let Ok(other) = other else {
                                continue;
                            };
                            let same = (work.as_ref())
                                .is_ok_and(|w| w.0 == other.0 && w.1.len() == other.1.len());
                            let go = order.iter().zip(&other.1).all(|(m, place)| {
                                off(self, m, place).is_none()
                                    && comes_to(b, m.body, place.0, place.1)
                            });
                            if same && go {
                                // Whoever stood in its way goes now: that does not send them back.
                                if let Some(off) = self.stations_off.get_mut(&activity) {
                                    off[n].kept.by = None;
                                }
                                if let Some(planned) = self.hand_ups.get_mut(&activity)
                                    && alike
                                {
                                    planned.trade(free[k].body, free[j].body);
                                } else if let Some(job) = other.0
                                    && below(&other).is_some()
                                    && let Some(ground) = ground
                                {
                                    let who = order.iter().take(other.1.len());
                                    let who = who.map(|m| m.body).collect();
                                    let mut planned =
                                        hand_up::Planned::out(job, (&tree, ground), who, &other.1);
                                    if let (Some(planned), Some(was)) =
                                        (&mut planned, self.hand_ups.remove(&activity))
                                    {
                                        planned.follows(was);
                                    }
                                    self.hand_ups.extend(planned.map(|p| (activity, p)));
                                }
                                (work, free) = (Ok(other), order);
                                break;
                            }
                        }
                        // With a plan for one of them still to be made, it goes on as it is, in this pass.
                        if self.hand_up_plans.put_off() {
                            continue;
                        }
                    }
                    // #9142: a floor, or the way up to one, is taken once nobody is up there. Members with nothing to do
                    // come down for it by themselves; the build waits for anybody else, and says so.
                    let up = match (&work, ground) {
                        (Ok((Some((part, _)), _)), Some(ground)) => {
                            let mut who = lies_above::up_there(&tree, c, (plan, ground), *part);
                            // #11082: who had their time to come and stay up there lose neither, and are not waited for.
                            who.retain(|id| !self.asked_aside.does_without(activity, *id, now));
                            who.first().map(|first| (*part, *first, who.clone()))
                        }
                        _ => None,
                    };
                    if let Some((part, first, who)) = up {
                        let mut over = free.clone();
                        over.retain(|m| {
                            who.contains(&m.body)
                                && !c.carried(m.body)
                                && self.fetches.asked_off(m.body, now)
                        });
                        if !over.is_empty() {
                            let steps = self.stand_back(&tree, b, (activity, plan), &over, now);
                            self.step_clears.extend(steps);
                        }
                        let who = seen_as(&tree, &self.closed, first);
                        let part = show(part);
                        let said = format!(
                            "{who} is up there still, and {part} is what they stand on or climb down by; it is taken \
                             once nobody is up there"
                        );
                        Err(crate::assembly::in_the_way(
                            "member.floor-in-use",
                            &tree,
                            &self.closed,
                            first,
                            |_| said,
                        ))
                    } else {
                        work.map_err(crate::assembly::Stated::from)
                    }
                }
                None => {
                    let off = self.stations_off.get(&activity);
                    // #8145: a place under the edge of what hangs too low for the one who is to stand there is
                    // beside that edge.
                    let beside = |(job, mut places): Work, free: &[&Member]| {
                        for (m, (node, at, _)) in free.iter().zip(&mut places) {
                            if let Some(body) = c.body(m.body) {
                                *at = b.town.beside_low(body, *node, *at);
                            }
                        }
                        (job, places)
                    };
                    // Whether work was passed over for a place too low for the one it would send there.
                    let passed_low = std::cell::Cell::new(false);
                    let work = |free: &[&Member]| {
                        around_stations(
                            off.map_or(&[][..], Vec::as_slice),
                            &free.iter().map(|m| m.body).collect::<Vec<_>>(),
                            now,
                            |avoid| {
                                self.build_stations(
                                    &tree,
                                    (&*b, now),
                                    (activity, plan),
                                    &kind,
                                    (&members, free),
                                    (avoid, self.goes_on_with(activity)),
                                )
                                .map(|work| beside(work, free))
                            },
                            |work| self.crossing_station(c, activity, free, work),
                            |s, slot| {
                                passed_low.set(passed_low.get() || s.low());
                                if let Some(by) = s.kept.by {
                                    left_for.borrow_mut().insert(slot, by.body);
                                }
                            },
                        )
                    };
                    let low = |of: &dyn Fn(&StationOff) -> bool| {
                        off.is_some_and(|off| off.iter().any(|s| s.low() && of(s)))
                    };
                    // Whether each of `order` comes to its place in `work`; `fresh`: and none of those was too low for
                    // it once.
                    let go = |order: &[&Member], work: &Work, fresh: bool| {
                        order.iter().zip(&work.1).all(|(m, (node, at, _))| {
                            let was =
                                |s: &StationOff| (s.body, s.node, s.at) == (m.body, *node, *at);
                            !(fresh && low(&was)) && comes_to(b, m.body, *node, *at)
                        })
                    };
                    self.hand_up_plans.found_none();
                    self.hand_up_plans.for_others();
                    self.hand_up_plans.for_taller();
                    // No order of them has any of the work there is.
                    let mut nobody = false;
                    let mut next = work(&free);
                    if let Some((all, orders)) = self.other_orders(b, plan, &free, now) {
                        let mut other = None;
                        for order in orders {
                            if self.hand_up_plans.waits() {
                                break;
                            }
                            let order: Vec<_> = order.into_iter().map(|k| free[k]).collect();
                            let work = work(&order);
                            let none = self.hand_up_plans.found_none();
                            if work.is_ok() && (!none || next.is_err() && other.is_none()) {
                                other = Some((work, order));
                            }
                            if other.is_some() && !none {
                                break;
                            }
                        }
                        match other {
                            Some(other) => (next, free) = other,
                            None if self.hand_up_plans.waits() => {}
                            None => {
                                nobody = true;
                                self.hand_up_plans.no_other(plan, all, now);
                            }
                        }
                    }
                    // #8145: where all that is left needs a place that one was kept off for its head alone, another goes
                    // there in its stead: one with nothing to do, the lowest head first, else the one whose place is
                    // nearest to it, for that.
                    if next.is_err() && passed_low.get() {
                        let who = |still: bool| -> Vec<bool> {
                            let kept = |m: &&Member| {
                                low(&|s| s.body == m.body && !(still && s.kept.due(now)))
                            };
                            free.iter().map(kept).collect()
                        };
                        let late = low(&|s| s.kept.due(now));
                        let ask = |(swap, order): &StandIn, fresh: bool| {
                            let order: Vec<_> = order.iter().map(|&k| free[k]).collect();
                            let work = work(&order).ok()?;
                            let best = match *swap {
                                Some((i, j)) => {
                                    let at = c.body(free[i].body)?.pose.position;
                                    let far = work.1.get(j).map_or(-1, |(_, p, _)| apart(at, *p));
                                    (far, body_room(c, free[j].body).high)
                                }
                                None => (i64::MAX, 0),
                            };
                            go(&order, &work, fresh).then_some((best, (order, work)))
                        };
                        if let Some((order, work)) = instead((&who(false), &who(true)), late, ask) {
                            (next, free) = (Ok(work), order);
                        }
                    }
                    // #9142: a part handed up is taken over by those who stand on the build's floors already.
                    let handed = |next: &Result<Work, _>| {
                        let (job, places) = next.as_ref().ok()?;
                        let (part, slot) = (*job)?;
                        let below = places.iter().filter(|p| Some(p.0) == site).count();
                        let who: Vec<Id> = free.iter().take(places.len()).map(|m| m.body).collect();
                        let goes = self.handed_up(&tree, b, (plan, slot), part, (below, &who))?;
                        Some((goes.lies, below))
                    };
                    let hung = handed(&next);
                    if let Some((_, below)) = hung
                        && !self.hand_ups.contains_key(&activity)
                    {
                        let (on, off): (Vec<&Member>, Vec<&Member>) =
                            free.iter().copied().partition(|m| !up(m));
                        let (hands, rest) = on.split_at(below.min(on.len()));
                        let order: Vec<_> = hands.iter().chain(&off).chain(rest).copied().collect();
                        if !off.is_empty()
                            && let Ok(work) = work(&order)
                            && next
                                .as_ref()
                                .is_ok_and(|n| n.0 == work.0 && n.1.len() == work.1.len())
                        {
                            (next, free) = (Ok(work), order);
                        }
                    }
                    // Whole crews take turns. Nobody waits for one: with no such work for those whose turn it is, or no
                    // ground that leads one of them to its place, the others go.
                    if let Ok((_, places)) = &next
                        && hung.is_none()
                    {
                        let crew = places.len();
                        let ask = |turn: &[&Member], fresh: bool| {
                            let work = work(turn).ok()?;
                            (work.1.len() == crew && go(turn, &work, fresh)).then_some(work)
                        };
                        if let Some((turn, work)) = in_turn(&free, crew, stepping, &self.turns, ask)
                        {
                            (next, free) = (Ok(work), turn);
                        }
                    }
                    // #9142: with a plan for one of its places still to be made, the build goes on as it is, in this pass.
                    if self.hand_up_plans.put_off() {
                        continue;
                    }
                    if nobody {
                        self.failed.no_turn(plan);
                    }
                    match (&next, hung) {
                        (Ok((Some(job), places)), Some((lies, _))) => {
                            let who = free.iter().take(places.len()).map(|m| m.body).collect();
                            let mut planned =
                                hand_up::Planned::new(*job, lies, who, places.clone());
                            if let Some(was) = self.hand_ups.remove(&activity)
                                && was.is(*job)
                            {
                                planned.down = was.down;
                            }
                            self.hand_ups.insert(activity, planned);
                        }
                        _ => {
                            self.hand_ups.remove(&activity);
                        }
                    }
                    // #9142: the part a crew is to lift is its choice until a crew has it.
                    if let Ok((Some((part, slot)), places)) = &next
                        && let Some(at) = (tree.handle(*part))
                            .and_then(|h| tree.node(h))
                            .and_then(|n| n.place())
                    {
                        // By the way each takes: before it has one, how far it is to go is not known.
                        let left = |(m, (node, p, _)): (&&Member, &Spot)| {
                            let body = c.body(m.body)?;
                            // On its way to another floor: the two are not in one frame.
                            if body.pose.frame.node != *node {
                                return None;
                            }
                            let mut from = body.pose.position;
                            let who = (m.body, [p.x, p.z]);
                            if apart(from, *p) <= crate::bodies::ON_PLACE {
                                return Some((who, 0));
                            }
                            let corners = b.town.corners_left(m.body)?.1;
                            let mut far = 0i64;
                            for q in corners.iter().map(|q| Vec3::new(q[0], 0, q[1])).chain([*p]) {
                                far = far.saturating_add(apart(from, q));
                                from = q;
                            }
                            Some((who, far))
                        };
                        let left: Vec<_> = free.iter().zip(places).filter_map(left).collect();
                        let joins: BTreeSet<Id> = members.iter().map(|m| m.intent).collect();
                        let job = ((*slot, *part), at.position);
                        self.choices.seen((activity, joins), job, &left, now);
                        let who: Vec<_> = (free.iter())
                            .map(|m| hand_up::frame_of(c, m.body))
                            .collect();
                        let place = (plan, *slot);
                        let passed =
                            (self.asm.as_ref()).is_some_and(|a| a.skipped(plan, *slot).is_some());
                        let whose = self.failed.whose(place, &who, passed);
                        if passed && matches!(whose, Whose::Theirs) {
                            self.failed.has_turn(place, &who, now);
                        }
                        if let Some(asm) = self.asm.as_mut() {
                            // Those who had no way there make room, as those do whose turn is over.
                            if matches!(whose, Whose::Theirs) && asm.others_go(plan, *slot) {
                                for m in free.iter().skip(places.len()) {
                                    self.turns.entry(m.body).or_default().stays = true;
                                    others_go = true;
                                }
                            }
                            asm.taken_up(plan, *slot, *part, now);
                        }
                    }
                    next
                }
            };
            let before = work.as_ref().err().and_then(|r| match r.tested {
                Some(sim::activity::Tested::Body(who)) if child.is_none() => Some(who),
                _ => None,
            });
            self.asked_aside.chooses_past(activity, before);
            let c = &b.runner.controller;
            if child.is_none() && work.is_ok() {
                self.joined_clearances.remove(&activity);
            }
            let (job, places) = match work {
                Ok(v) => v,
                Err(r) => {
                    if child.is_none()
                        && let Some((index, (node, point, face))) =
                            self.clear_crossing(&tree, b, (activity, plan), &free, walking, now)
                    {
                        let m = free[index];
                        assigned.insert(m.body);
                        todo.push((activity, m.body, m.soul, node, point, face));
                        joins.insert((activity, m.body), m.intent);
                    }
                    let wait = match r.tested {
                        Some(tested) => {
                            let said = self.with_asked(activity, r.refusal, Some(tested));
                            BuildWait::Refused(said, Some(tested))
                        }
                        None => {
                            let by = self.under_crew(&tree, b, activity, &r.refusal, now);
                            let said = self.with_asked(activity, r.refusal.clone(), by);
                            match self.refused_wait(&tree, activity, r.refusal) {
                                BuildWait::Refused(_, None) => BuildWait::Refused(said, None),
                                wait => wait,
                            }
                        }
                    };
                    // #11082: nothing to begin with, and somebody who stays is why: whether all that is left waits for them.
                    let wait = match wait {
                        BuildWait::Refused(mut said, Some(sim::activity::Tested::Body(who)))
                            if child.is_none() =>
                        {
                            said.detail.push_str(&self.rest_waits(
                                &tree,
                                (activity, plan),
                                who,
                                &left_for.borrow(),
                            ));
                            BuildWait::Refused(said, Some(sim::activity::Tested::Body(who)))
                        }
                        wait => wait,
                    };
                    self.build_wait(&mut tree, activity, Some(wait), now);
                    continue;
                }
            };
            // Those whose turn is over stand back from the build while others go: nobody is in the way of the next part.
            let turns = others_go || free.len() + stepping >= 2 * places.len();
            if child.is_none() && job.is_some() && turns {
                let mut over = free[places.len()..].to_vec();
                over.retain(|m| {
                    let turn = self.turns.get_mut(&m.body);
                    turn.is_some_and(|t| std::mem::take(&mut t.stays))
                });
                if !over.is_empty() {
                    let steps = self.stand_back(&tree, b, (activity, plan), &over, now);
                    self.step_clears.extend(steps);
                }
            }
            // #9142: those up on the build with no part in what is handed up now come down, each asked once for it: its
            // floors are narrow, and nobody goes past another there.
            if child.is_none()
                && let Some(planned) = self.hand_ups.get(&activity)
            {
                let mut over: Vec<&Member> = free.iter().skip(places.len()).copied().collect();
                over.retain(|m| {
                    let up = stands(c, m.body).is_ok_and(|(on, _)| on_build(&tree, plan, on));
                    up && !c.carried(m.body) && !planned.down.contains(&m.body)
                });
                if !over.is_empty() {
                    let steps = self.stand_back(&tree, b, (activity, plan), &over, now);
                    self.step_clears.extend(steps);
                    if let Some(planned) = self.hand_ups.get_mut(&activity) {
                        planned.down.extend(over.iter().map(|m| m.body));
                    }
                }
            }
            // Nor is anybody idle up there in the way of a part that lies there and is fetched down.
            if child.is_none()
                && let Some((part, _)) = job
                && let Some(ground) = site
                && lies_above(&tree, part, (plan, ground))
            {
                let mut over: Vec<&Member> = free.iter().skip(places.len()).copied().collect();
                over.retain(|m| {
                    let up = stands(c, m.body).is_ok_and(|(on, _)| on_build(&tree, plan, on));
                    up && !c.carried(m.body) && self.fetches.sent_down(part, m.body)
                });
                if !over.is_empty() {
                    let steps = self.stand_back(&tree, b, (activity, plan), &over, now);
                    self.step_clears.extend(steps);
                }
            }
            // No place left to fill and nobody in a crew of it any more: the build is finished, and its members stand
            // back from it.
            let crewed = |&a: &Id| member_parent(&tree, a) == Some(activity);
            if job.is_none()
                && places.is_empty()
                && self.unfinished.contains(&activity)
                && !self.activities.ids().iter().any(crewed)
            {
                self.unfinished.remove(&activity);
                let steps = self.stand_back(&tree, b, (activity, plan), &free, now);
                self.step_clears.extend(steps);
            }
            // A take-down with nothing left in its places and nobody at work is over: its members are told so and may go.
            let bare = || {
                let parts = tree.handle(plan).and_then(|h| tree.children(h));
                parts.is_some_and(|parts| {
                    (parts.iter()).all(|h| tree.node(*h).is_none_or(|n| n.slot().is_none()))
                })
            };
            let over = out
                && job.is_none()
                && places.is_empty()
                && bare()
                && !self.activities.ids().iter().any(crewed);
            // A member at its station is still working for this scope, even without a pending walk.
            assigned.extend(free.iter().take(places.len()).map(|m| m.body));
            if let Some(BuildWait::Off {
                join,
                body,
                node,
                at,
                kept,
            }) = self.build_waits.get(&activity)
                // A build with nothing in its hands goes by the places it was kept off, which a join opens again too.
                && match child {
                    Some(_) => {
                        let leads = || leads_to(b, *body, *node, *at);
                        let stands = |id| stands_at(&tree, &self.entries, c, id, now);
                        !kept.changed(leads, stands) && !kept.due(now)
                    }
                    None => self.stations_off.get(&activity).is_some_and(|off| {
                        off.iter().any(|s| {
                            (s.node, s.at) == (*node, *at)
                                && s.shuts(Some(*body))
                                && !s.kept.due(now)
                        })
                    }),
                }
                && free
                    .iter()
                    .zip(&places)
                    .any(|(m, (n, p, _))| m.intent == *join && n == node && p == at)
            {
                continue;
            }
            // #9142: whoever stands only beside its place for a part that comes out goes onto it first. #11082: also where
            // the two who carry it take it from the ground: that far off, one would not reach its grip.
            let taken =
                job.filter(|(part, _)| out && child.is_none() && !self.part_stands(&tree, *part));
            let steps_on = |plans: &BTreeMap<Id, hand_up::Planned>,
                            turn: Option<&Turn>,
                            who: Id,
                            (at, to): (Vec3, Vec3)| {
                let off = apart(at, to);
                match plans.get(&activity).filter(|_| child.is_none()) {
                    Some(p) => p.steps_on(who, off),
                    None => {
                        off > skills::route::AT_SPOT
                            && taken.is_some()
                            && turn.is_none_or(|t| t.onto != taken)
                    }
                }
            };
            if let Some((stock, slot)) = job
                && free.iter().zip(&places).all(|(m, (node, point, _))| {
                    !walking.contains(&(activity, m.body))
                        && b.moving(m.body).is_none()
                        && c.body(m.body).is_some_and(|body| {
                            let at = body.pose.position;
                            body.linear == Vec3::ZERO
                                && body.pose.frame.node == *node
                                && apart(at, *point) <= crate::bodies::ON_PLACE
                                && !steps_on(
                                    &self.hand_ups,
                                    self.turns.get(&m.body),
                                    m.body,
                                    (at, *point),
                                )
                        })
                })
            {
                let crews = self.member_crew_kind(&kind);
                // #7793: a take-apart's crew on a part that stands holds it where it stands: it is formed on the part.
                let holds = out && self.part_stands(&tree, stock);
                let formed = holds
                    .then(|| self.holding_crew(&tree, activity, stock))
                    .flatten();
                let below = places.iter().filter(|p| p.0 == places[0].0).count();
                let hands = &free[..places.len()];
                let result = match formed {
                    // #7794: one that is held already is given the hands its way out needs.
                    Some((crew, _)) => {
                        let hands: Vec<Member> = hands.iter().map(|m| (*m).clone()).collect();
                        self.fill_crew(&mut tree, b, (crew, stock), &hands, now)
                    }
                    None => self.start_work(
                        &mut tree,
                        (&mut b.runner.controller, &b.town),
                        &crews,
                        (
                            activity,
                            if holds { stock } else { places[0].0 },
                            plan,
                            (!out).then_some(slot),
                            stock,
                        ),
                        hands.split_at(below),
                        now,
                    ),
                };
                self.build_wait(
                    &mut tree,
                    activity,
                    result.err().map(|r| BuildWait::Refused(r, None)),
                    now,
                );
                continue;
            }
            // #8717: a crew with a carrier still on its way to its place by the part says so while it goes on.
            // #9201: a crew whose leader has come no nearer its place for [`LED_SAID`] says so too, no fact stated.
            let led = child.and_then(|a| {
                // #11082: on its way aside with its part it says that, and not in turns why it goes aside.
                if let Some(said) = self.asides.get(&a).and_then(Aside::goes) {
                    return Some(said);
                }
                let (goal, _, since) = *self.led_stalls.get(&a)?;
                let front = self.activities.members(a)?.first()?.body;
                if out {
                    return (led_stalled(since, now) >= Stalled::Said)
                        .then(|| led_held_up(front, goal, LED_SAID / 1_000_000));
                }
                let stalled = now - since;
                if stalled < LED_SAMPLE {
                    return None;
                }
                // A stopped lead settles like a stopped follower if the same
                // bystander stays beside the way. A passing body or an empty
                // sample must not mask a later arrival at the ordinary notice.
                let stationary = |e: &Self, id, at| {
                    c.body(id).is_some_and(|p| {
                        p.linear == Vec3::ZERO && apart(at, p.pose.position) < LED_NEARER
                    }) && e.visible_beside(&tree, activity, id)
                };
                if !(SETTLING_SAID..LED_SAID).contains(&stalled) && !self.led_near.contains_key(&a)
                {
                    let near = self
                        .beside_way(&tree, c, a, activity)
                        .filter(|&(id, at)| stationary(self, id, at));
                    self.led_near.insert(
                        a,
                        Beside {
                            named: near,
                            ..Beside::default()
                        },
                    );
                }
                let near = self
                    .led_near
                    .get(&a)
                    .and_then(|s| s.named)
                    .filter(|&(id, at)| stationary(self, id, at));
                let why = if stalled >= LED_SAID {
                    led_held_up(front, goal, LED_SAID / 1_000_000)
                } else if stalled >= SETTLING_SAID {
                    if near.is_none() {
                        self.led_near.remove(&a);
                        return None;
                    }
                    unsettled(front, SETTLING_SAID)
                } else {
                    return None;
                };
                let near = near.map(|p| p.0);
                let by = near.map(sim::activity::Tested::Body);
                Some(self.with_asked(activity, beside_its_way(why, near), by))
            });
            // A change of route can restart the count for a goal while the carrier has stood still throughout.
            // Keep the parent informed across those searches, without interrupting the walker or guessing a cause.
            let stood = child.filter(|_| out).and_then(|a| {
                let part = self.carries.get(&a)?.board;
                let first = self.activities.members(a)?.first()?.body;
                let feet = c.body(first)?.pose.position;
                let tries = self.lay_tries.entry(a).or_default();
                let (at, since) = tries.stood.get_or_insert((feet, now));
                if apart(*at, feet) >= LED_NEARER {
                    *at = feet;
                    *since = now;
                }
                (now - *since >= LED_SAID).then(|| {
                    refusal(
                        "member.crew-held-up",
                        format!(
                            "{} leads its crew carrying {} back to its pile and has stood within {} mm of the same place for {} s",
                            show(first), show(part), LED_NEARER / 1000, LED_SAID / 1_000_000,
                        ),
                    )
                })
            });
            // The route search can reject a place before any walker is sent. If the crew
            // has to try beside the pile, say who occupies its original positions while
            // that is still true. This reports the obstruction without delaying a detour.
            let held_up = led.or(stood).map(|mut why| {
                let by = child.filter(|_| out);
                let by = by.and_then(|crew| self.step_held_by(crew, now));
                if let Some(by) = by.filter(|by| self.visible_beside(&tree, activity, *by)) {
                    why.detail += &format!("; {} is in the way of its next step", show(by));
                }
                why
            });
            let occupied = child.filter(|_| out).and_then(|a| {
                let tries = self.lay_tries.get(&a)?;
                if tries.tried == 0 && held_up.is_none() {
                    return None;
                }
                let positions = tries.pile?;
                let carry = self.carries.get(&a)?;
                let hands = self.activities.members(a)?;
                let who = c
                    .ids()
                    .filter_map(|id| {
                        let body = c.body(id)?;
                        if hands.iter().any(|h| h.body == id) {
                            return None;
                        }
                        let (g, [x, z]) = feet_of(&tree, &self.entries, &body.pose, now);
                        if g != carry.ground {
                            return None;
                        }
                        let p = Vec3::new(x, 0, z);
                        let h = hands
                            .iter()
                            .zip(positions)
                            .find(|(h, at)| {
                                apart(*at, p)
                                    < body_class(c, h.body).apart_mm(body_class(c, id)) * 1000
                            })?
                            .0;
                        (shown_as(&tree, Some(&self.closed), id) == id
                            && !members
                                .iter()
                                .any(|m| replica::who_may::private_to(&tree, id, m.soul).is_some()))
                        .then_some((id, h.body))
                    })
                    .min()?;
                Some((who.0, who.1, carry.board))
            });
            let stopped = match (held_up, occupied) {
                (why, Some((who, hand, part))) => {
                    let mut r = why
                        .unwrap_or_else(|| refusal("member.lay-beside", "trying beside the pile"));
                    r.detail += &format!(
                        "; {} stands where {} needs to stand to lay {} at its pile",
                        show(who),
                        show(hand),
                        show(part)
                    );
                    Some(BuildWait::Refused(
                        r,
                        Some(sim::activity::Tested::Body(who)),
                    ))
                }
                (why, None) => why.map(|r| BuildWait::Refused(r, None)),
            };
            // Several sent at once: one whose place would shut another's way lets it pass first ([`lets_pass`]), for
            // [`LETS_PASS`] in all, whatever becomes of the other. One place alone is in nobody's way.
            let sent: Vec<(Id, Sent)> = free
                .iter()
                .zip(&places)
                .filter(|_| places.len() > 1)
                .filter_map(|(m, (node, to, _))| {
                    let under_way = walking.contains(&(activity, m.body));
                    let feet = c.body(m.body)?.pose.position;
                    let way = b.town.corners_left(m.body).filter(|(on, _)| on == node);
                    let way = way.map(|(_, line)| {
                        let line = line.into_iter().map(|[x, z]| Vec3::new(x, to.y, z));
                        line.collect::<Vec<_>>()
                    });
                    // A line kept from another walk leads elsewhere.
                    let way = way
                        .filter(|w| {
                            w.last()
                                .is_some_and(|e| apart(*e, *to) <= skills::route::AT_SPOT)
                        })
                        .or_else(|| {
                            let straight = b.town.walks_straight(c.body(m.body)?, *to);
                            straight.then(|| vec![*to])
                        });
                    Some((
                        m.body,
                        Sent {
                            feet,
                            to: *to,
                            under_way,
                            climbs: c.carried(m.body),
                            way,
                        },
                    ))
                })
                .collect();
            let (bodies, sent): (Vec<Id>, Vec<Sent>) = sent.into_iter().unzip();
            let (mut waits, mut passing) = (BTreeSet::new(), None);
            for i in 0..sent.len() {
                let size = |o: usize| body_class(c, bodies[o]);
                let room = |o: usize, n: usize| size(n).apart_mm(size(o)) * 1000;
                let ground = |o: usize, at: Vec3| {
                    c.body(bodies[o]).is_none_or(|m| b.town.may_walk_to(m, at))
                };
                let (who, to) = (bodies[i], sent[i].to);
                let before = lets_pass(&sent, i, &waits, room, ground);
                let was = self.let_pass.remove(&who).filter(|w| w.to == to);
                if apart(sent[i].feet, to) <= crate::bodies::ON_PLACE
                    || was.is_none() && before.is_none()
                {
                    continue;
                }
                let mut pass = was.unwrap_or(LetPass::new(to));
                if pass.stands(before.is_some(), now) {
                    waits.insert(i);
                    b.stand_by.insert((activity, who));
                    if pass.spent >= SETTLING_SAID && passing.is_none() {
                        passing = before.map(|o| lets_by(who, bodies[o]));
                    }
                }
                self.let_pass.insert(who, pass);
            }
            let waits: BTreeSet<Id> = waits.into_iter().map(|i| bodies[i]).collect();
            let parts_out = || {
                let words = "nothing is left that it may take out";
                BuildWait::Refused(refusal("member.parts-out", words), None)
            };
            let short = child
                .and_then(|a| self.asm.as_ref()?.short(a))
                .map(|s| BuildWait::Refused(s.refusal.clone(), s.tested))
                .or(stopped)
                .or_else(|| self.kept_lift(&tree, (activity, child?)).flatten())
                .or_else(|| self.still_beneath(&tree, b, activity, now))
                .or_else(|| {
                    self.room_checks
                        .get(&activity)?
                        .waiting(now)
                        .then_some(BuildWait::CheckingRoom)
                })
                .or(passing.map(|r| BuildWait::Refused(r, None)))
                .or_else(|| over.then(parts_out))
                .or_else(|| self.quiet_said(activity));
            self.build_wait(&mut tree, activity, short, now);
            for (m, (node, point, facing)) in free.iter().zip(places) {
                let key = (activity, m.body);
                if waits.contains(&m.body) {
                    continue;
                }
                let beside = c.body(m.body).filter(|b| {
                    b.pose.frame.node == node
                        && apart(b.pose.position, point) <= crate::bodies::ON_PLACE
                });
                if let Some(b) = beside.filter(|_| !walking.contains(&key)) {
                    let turn = self.turns.get(&m.body);
                    if !steps_on(&self.hand_ups, turn, m.body, (b.pose.position, point)) {
                        continue;
                    }
                    if let Some(planned) = self.hand_ups.get_mut(&activity) {
                        planned.sent(m.body);
                    } else {
                        self.turns.entry(m.body).or_default().onto = taken;
                    }
                }
                todo.push((activity, m.body, m.soul, node, point, facing));
                joins.insert(key, m.intent);
            }
        }
        // A leave or another step can bypass the usual update above. Withdraw only this
        // provisional notice, never a reason the new step has supplied in its place.
        let ended: Vec<_> = self
            .room_checks
            .iter()
            .filter_map(|(&a, check)| (check.last != now).then_some(a))
            .collect();
        for a in ended {
            self.room_checks.remove(&a);
            if matches!(self.build_waits.get(&a), Some(BuildWait::CheckingRoom)) {
                self.build_wait(&mut tree, a, None, now);
            }
        }
        self.quiet_builds(&mut tree, b, &busy, walking, now);
    }

    /// The same final cut as Put, for each idle worker's own size. Only a destination
    /// is proposed here. The ordinary place walker still owns the route and every step.
    fn member_landing_clearance(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        child: Id,
        free: &mut [&Member],
        now: Micros,
    ) -> R<Stations> {
        use sim::ground::scene::{cut_at, xform_to};
        let c = &b.runner.controller;
        let Some((load, hands, (plan, slot))) = self.working_part(tree, c, child, now) else {
            return Ok(vec![]);
        };
        if free.is_empty()
            || hands
                .iter()
                .any(|m| c.body(m.body).is_none_or(|b| b.linear != Vec3::ZERO))
        {
            return Ok(vec![]);
        }
        let (part, ground) = (load.board, load.ground);
        let invalid = || refusal("member.clearance-unread", show(part));
        let handle = |a| tree.handle(a).ok_or_else(invalid);
        let site = handle(plan)?;
        let target = xform_to(tree, site, handle(ground)?).map_err(|_| invalid())?;
        let material = tree.node(handle(part)?).ok_or_else(invalid)?;
        let held = material.place().ok_or_else(invalid)?;
        let current = load
            .track
            .last()
            .ok_or_else(invalid)?
            .2
            .then(held.orientation)
            .map_err(|_| invalid())?;
        let turn = self.asm.as_ref().ok_or_else(invalid)?.seating_turn(
            material.kind().as_str(),
            tree.node(site).ok_or_else(invalid)?.kind().as_str(),
            Some(slot),
            current,
            target.rot,
        )?;
        let frame = replica::pose::Frame {
            node: plan,
            slot: Some(slot),
        };
        for i in 0..free.len() {
            let id = free[i].body;
            let Some(body) = c.body(id).filter(|b| b.pose.frame.node == ground) else {
                continue;
            };
            let at = body.pose.position;
            let room = body_room(c, id);
            let inside = |p| {
                cut_at(tree, ground, part, frame, Vec3::ZERO, turn, room, p).map_err(|_| invalid())
            };
            if !inside(at)? {
                continue;
            }
            if let Some(place) = clear_place(b, ground, id, inside)? {
                free.swap(i, 0);
                return Ok(vec![place]);
            }
            return Err(refusal("member.clearance-waiting", show(id)));
        }
        Ok(vec![])
    }

    /// Whether the build itself sends its member `m` out of the way of `part`: it stands with nothing in hand, and its
    /// Soul may know of the part. It joined once and was told to decide nothing, so nothing else sends it anywhere.
    fn may_send(&self, tree: &Tree, c: &Controller, (plan, part): (Id, Id), m: &Member) -> bool {
        // One who sits or sleeps there is not got up.
        c.input(m.body)
            .is_some_and(|v| v.stance == sim::controller::Stance::Stand)
            && c.claims(m.body)
                .is_some_and(|held| clearance_hands_free(tree, &self.rules, m.body, held))
            && !private(tree, plan, part, m.soul)
    }

    /// The first of `free` who is `there`, in the way of `part`, whom the build sends off itself ([`Engine::may_send`])
    /// and who has a place to walk to that `cut` does not take: brought to the front of `free`, with the nearest such
    /// place. Where none of them has one, the first of them alone. The one step for a part about to be lifted (#9257, #8774: a floor among them) and one set down (#9197).
    fn send_off(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (ground, plan, part): (Id, Id, Id),
        free: &mut [&Member],
        there: impl Fn(Id) -> bool,
        cut: impl Fn(Id, Vec3) -> R<bool>,
    ) -> R<Option<(Id, Option<Spot>)>> {
        let c = &b.runner.controller;
        let mut stuck = None;
        for i in 0..free.len() {
            let m = free[i];
            if !there(m.body) || !self.may_send(tree, c, (plan, part), m) {
                continue;
            }
            if let Some(place) = clear_place(b, ground, m.body, |p| cut(m.body, p))? {
                free.swap(i, 0);
                return Ok(Some((m.body, Some(place))));
            }
            stuck.get_or_insert((m.body, None));
        }
        Ok(stuck)
    }

    /// A part a crew of this build is about to take, with an idle member of the build on it (#8774) or where it would
    /// rise (#9257): the member is sent off ([`Engine::send_off`]) and the part taken once it is clear. A part with a
    /// floor is taken from under nobody (`part.stood-on`): anybody else on it, a member at other work or asleep among
    /// them, is given [`CROSSING`] to go by, and so is an idle one with nowhere to walk to. A walk off that never gets
    /// there ends too. Then the place is passed over,
    /// naming who is there, and its crew let go, so the build works on its other places until a stranger has moved, or
    /// for a minute where it is a member. Anybody else where a part without a floor would rise is named by the lift.
    fn member_stock_clearance(
        &mut self,
        tree: &mut Tree,
        b: &crate::bodies::Bodies,
        (parent, plan, crew): (Id, Id, Id),
        free: &mut [&Member],
        walking: &BTreeSet<(Id, Id)>,
        now: Micros,
    ) -> R<Stations> {
        use crate::assembly::{STALLED_CLEARABLE, Stall};
        use sim::activity::{Tested, carry};
        use sim::ground::scene::{floors_held, on_floor_of, stood_on};
        let c = &b.runner.controller;
        let (Some(stock), Some((_, slot))) = (named_load(tree, crew), goal_of(tree, crew)) else {
            return Ok(vec![]);
        };
        let lies = tree.handle(stock).and_then(|h| tree.node(h));
        let Some(ground) = lies
            .filter(|n| n.slot().is_none())
            .and_then(|n| n.parent())
            // (its crew has it: in a carry, or in a raise, one stopped on its way among them)
            .filter(|_| !self.carries.contains_key(&crew) && !self.raising.contains_key(&crew))
        else {
            return Ok(vec![]);
        };
        let floors = floors_held(tree, stock, ground);
        let passed = |a: &crate::assembly::Assembly| a.skipped_with(plan, slot, stock).is_some();
        if self.asm.as_ref().is_none_or(passed) {
            return Ok(vec![]);
        }
        let up = lies_above(tree, stock, (plan, ground)) || on_build(tree, plan, ground);
        // Where the part passes as it is lifted: none where that is not known, as on another floor than its crew's.
        let front = self.activities.members(crew).and_then(|m| m.first());
        let rise = || {
            let n = tree.node(tree.handle(stock)?)?;
            let at = n.place()?;
            let (on, feet) = stands(c, front?.body).ok()?;
            let load = self.loads.get(plain(n.kind().as_str()))?;
            let way = lift_room::rise(load, (at.position, at.orientation), feet.y)?;
            let way = carry_room::Sweep::new(load, load.held().ok()?, way)?;
            (on == ground && !up).then_some(way)
        };
        let rise = rise();
        // (nobody free is in a place)
        let places_at = carry_room::PlacesAt::new();
        let met = |id, at| {
            rise.as_ref()
                .is_some_and(|way| !lift_room::clear_at(tree, c, ground, way, &places_at, id, at))
        };
        let there = |id: Id| {
            let Some(m) = c.body(id).filter(|m| m.pose.frame.node == ground) else {
                return false;
            };
            // One already on its way off goes on until its whole body is clear; any other who walks goes by.
            let sent = walking.contains(&(parent, id));
            let room = if sent { class_radius(c, id) * 1000 } else { 0 };
            stood_on(&floors, m.pose.position, room)
                || (sent || m.linear == Vec3::ZERO) && met(id, None)
        };
        let cut = |id, p| Ok(stood_on(&floors, p, class_radius(c, id) * 1000) || met(id, Some(p)));
        let sent = self.send_off(tree, b, (ground, plan, stock), free, there, cut)?;
        let bodies = |ms: Option<&[Member]>| {
            let members = ms.unwrap_or_default();
            members.iter().map(|m| m.body).collect::<Vec<_>>()
        };
        // The crew's hands, and every member of the build (#5434: those apart from a crew too).
        let (hands, members) = (
            bodies(self.activities.members(crew)),
            bodies(self.activities.everyone(parent)),
        );
        let others = c.ids().filter(|id| !hands.contains(id));
        let foot = |id| stands(c, id).ok().map(|(node, at)| (id, node, at));
        let on = sent
            .map(|(id, _)| id)
            .or_else(|| on_floor_of(tree, stock, others.filter_map(foot)));
        let clear = sent.and_then(|(_, place)| place);
        let kept_off = self.fetches.gives_up(crew, now);
        let asm = self.asm.as_mut().ok_or_else(invalid_station)?;
        if on.is_none()
            && let Some(refusal) = kept_off
        {
            let empty = Value::Array(vec![]);
            let clear = vec![(carry::F_GOAL, empty.clone()), (carry::F_LOAD, empty)];
            self.set_goal(tree, now, crew, clear)?;
            self.collect(None);
            let reason = crate::assembly::Stated {
                refusal,
                tested: None,
            };
            let joins = self.build_joins(parent);
            let asm = self.asm.as_mut().ok_or_else(invalid_station)?;
            return Err(asm.skip(tree, (plan, slot), reason, joins, None, now));
        }
        let Some(on) = on else {
            // Its hands are empty until the take, so nothing else is counted of this crew yet.
            asm.unstalled(crew);
            return Ok(vec![]);
        };
        // Counted from when it was first found there: a walk off that never gets there ends too. The part is not in
        // hand, so it has no distance from its place.
        let cause = match clear {
            Some(_) => (Stall::Unstated, STALLED_CLEARABLE),
            None => (Stall::Body, CROSSING),
        };
        let up = asm.stalls(crew, now, cause, i64::MAX, 0);
        if let Some(place) = clear.filter(|_| !up) {
            return Ok(vec![place]);
        }
        let on_stock = on_floor_of(tree, stock, foot(on).into_iter());
        let refusal = match on_stock {
            Some(_) => sim::structure::on_part(tree, stock, on, false),
            None => part_blocked(tree, &self.closed, on, stock, "lifted"),
        };
        if !up {
            return Err(refusal);
        }
        // One not everyone may see is not named: its place is tried again a minute on.
        let seen = tree
            .handle(on)
            .and_then(|h| tree.node(h))
            .is_some_and(|n| n.audience() == replica::world_model::Audience::Everyone);
        let reason = crate::assembly::Stated {
            refusal,
            tested: seen.then_some(Tested::Body(on)),
        };
        let joins = self.build_joins(parent);
        // Nothing sends a member off it, so its move is not waited for.
        let stood = c
            .body(on)
            .filter(|_| !members.contains(&on))
            .map(|m| m.pose.position);
        let empty = Value::Array(vec![]);
        let clear = vec![(carry::F_GOAL, empty.clone()), (carry::F_LOAD, empty)];
        self.set_goal(tree, now, crew, clear)?;
        self.collect(None);
        let asm = self.asm.as_mut().ok_or_else(invalid_station)?;
        asm.unstalled(crew);
        let refusal = asm.skip(tree, (plan, slot), reason, joins, stood, now);
        if on_stock.is_some() && seen && stood.is_some() {
            asm.keep_floor(tree, (plan, slot), parent, stock);
        }
        Err(refusal)
    }

    /// #9197: crew `crew`'s set-down was refused `why`. Where that is for a body the part would come down on, and the body
    /// is a member of the build who stands there idle, it is sent off ([`Engine::send_off`]), and the set-down is asked
    /// again on the next pass. For anybody else there, a member at other work, asleep or holding something among them, or
    /// with no clear place, `why` stands.
    fn member_under_clearance(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (crew, now): (Id, Micros),
        why: Refusal,
        free: &mut [&Member],
    ) -> R<Stations> {
        let c = &b.runner.controller;
        let hands = self.activities.members(crew).unwrap_or_default();
        let (true, Some(k), [f, h, ..], Some((plan, _))) = (
            why.name == replica::edit::BURIES,
            self.carries.get(&crew),
            hands,
            goal_of(tree, crew),
        ) else {
            return Err(why);
        };
        let f = stands_on(tree, c, k.ground, f.body)?;
        let h = stands_on(tree, c, k.ground, h.body)?;
        let outline = k.landing(f, h)?;
        let holders: Vec<Id> = hands.iter().map(|m| m.body).collect();
        let points = self.slot_points();
        let places = carry_room::PlacesNow {
            points: &*points,
            now,
        };
        let on = (k.ground, (f.y + h.y) / 2);
        let there = under(c, tree, on, &outline, &holders, places);
        match self.send_from_under(tree, b, (k, plan), (&outline, &there), free)? {
            Some(place) => Ok(vec![place]),
            None => Err(why),
        }
    }

    /// Where the first of `free` who is `there`, inside the `outline` part `k` would come down on, walks to be clear of
    /// it ([`Engine::send_off`]).
    fn send_from_under(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (k, plan): (&Carry, Id),
        (outline, there): (&sim::activity::carry::Quad, &BTreeSet<Id>),
        free: &mut [&Member],
    ) -> R<Option<Spot>> {
        let cut = |id, p: Vec3| {
            let r = class_radius(&b.runner.controller, id) * 1000;
            Ok(stands_in(outline, [p.x, p.z], r))
        };
        let there = |id| there.contains(&id);
        let sent = self.send_off(tree, b, (k.ground, plan, k.board), free, there, cut)?;
        Ok(sent.and_then(|s| s.1))
    }

    /// #9242: a member of the build who stands idle where crew `crew`'s part, its carry broken off and kept held, would
    /// come down is sent off as from under any set-down (#9197): the world then sets the part down by itself.
    fn member_under_kept(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        crew: Id,
        free: &mut [&Member],
    ) -> R<Stations> {
        let there = self.kept_from(crew).unwrap_or_default();
        let (false, Some(k), Some((plan, _))) = (
            there.is_empty(),
            self.carries.get(&crew),
            goal_of(tree, crew),
        ) else {
            return Ok(vec![]);
        };
        let outline = match k.release_landing(None)? {
            Some(outline) => outline,
            // One whose lift was ended goes back along it.
            None => match k.back_landing()? {
                Some(outline) => outline,
                None => return Ok(vec![]),
            },
        };
        let place = self.send_from_under(tree, b, (k, plan), (&outline, &there), free)?;
        Ok(place.into_iter().collect())
    }

    /// Recheck the authority behind the request, even when only retaining
    /// a walk already underway. No step or station wait may disclose a hidden job.
    fn crossing_current(
        &self,
        tree: &Tree,
        c: &Controller,
        (parent, plan): (Id, Id),
        free: &[&Member],
        need: &Crossing,
        now: Micros,
    ) -> Option<()> {
        let child = need.child;
        let (other_plan, others) = self.scope(tree, need.other)?;
        let members = self.activities.everyone(parent)?;
        let hands = self.activities.members(child)?;
        let m = free.iter().find(|m| m.intent == need.join)?;
        let stock = tree.node(tree.handle(need.stock)?)?;
        let at = stock.place()?;
        let public = |id| {
            tree.handle(id).and_then(|h| tree.node(h)).is_some_and(|n| {
                n.audience() == replica::world_model::Audience::Everyone
                    && shown_as(tree, Some(&self.closed), id) == id
                    && !matches!(replica::who_may::ownership(tree, id), Some((_, true, _)))
            })
        };
        let visible = [
            parent, need.other, child, plan, other_plan, need.stock, need.load,
        ]
        .into_iter()
        .chain(members.iter().chain(others).map(|m| m.body))
        .all(public);
        let asm = self.asm.as_ref()?;
        (visible
            && now < need.until
            && plan == need.plan
            && other_plan == need.goal.0
            && member_parent(tree, child) == Some(need.other)
            && !self.scope_leaving(tree, need.other)
            && goal_of(tree, child) == Some(need.goal)
            && crate::assembly::in_slot(tree, child, sim::activity::carry::SLOT) == Some(need.load)
            && self.activities.holder(need.walk.body) == Some(child)
            && members
                .iter()
                .map(|m| m.intent)
                .eq(need.members.iter().copied())
            && hands
                .iter()
                .map(|m| m.intent)
                .eq(need.joins.iter().copied())
            && hands.iter().all(|h| others.iter().any(|m| same_join(h, m)))
            && stock.parent() == Some(need.ground)
            && stock.slot().is_none()
            && (at.position, at.orientation) == need.pose
            && self.may_send(tree, c, (plan, need.stock), m)
            && c.body(m.body)
                .is_some_and(|p| p.pose.frame.node == need.ground)
            && asm
                .goal_admits(tree, &self.rules, plan, need.slot, Some(need.stock))
                .is_ok()
            && asm
                .goal_admits(tree, &self.rules, other_plan, need.goal.1, Some(need.load))
                .is_ok()
            && !self
                .activities
                .ids()
                .into_iter()
                .any(|a| named_load(tree, a) == Some(need.stock)))
        .then_some(())
    }

    /// A worker cannot lift a floor while a carrier stands on it, and that
    /// carrier needs to walk past this worker. Only the worker's own build
    /// considers moving them, after exhausting its ordinary assignments.
    fn crossed_passage(
        &self,
        tree: &Tree,
        c: &Controller,
        (parent, plan): (Id, Id),
        free: &[&Member],
        now: Micros,
    ) -> Option<(usize, Id, Crossing)> {
        use sim::{activity::Tested, ground::scene::on_floor_of};
        if free.is_empty() {
            return None;
        }
        let asm = self.asm.as_ref()?;
        let members = self.activities.everyone(parent)?;
        asm.occupied_floors(tree, parent, plan, members)
            .find_map(|(slot, stock, foot, until)| {
                let child = self.activities.holder(foot)?;
                let other = member_parent(tree, child)?;
                if other == parent {
                    return None;
                }
                let (carry, _, goal) = self.working_part(tree, c, child, now)?;
                let hint = asm.approaches.get(&child)?;
                let crate::assembly::Approach::Passage(walk) = hint.approach else {
                    return None;
                };
                let BuildWait::Refused(r, Some(Tested::Body(id))) = self.build_waits.get(&other)?
                else {
                    return None;
                };
                let index = free.iter().position(|m| m.body == *id)?;
                let m = free[index];
                let ground = carry.ground;
                let current = stands(c, foot).ok()?;
                if walk.body != foot
                    || current != (ground, walk.from)
                    || hint.part != carry.board
                    || hint.goal != goal
                    || asm.tested(child, r) != Some(Tested::Body(m.body))
                    || on_floor_of(tree, stock, [(foot, ground, walk.from)].into_iter())
                        != Some(foot)
                {
                    return None;
                }
                let at = tree.node(tree.handle(stock)?)?.place()?;
                let need = Crossing {
                    plan,
                    other,
                    child,
                    pose: (at.position, at.orientation),
                    members: members.iter().map(|m| m.intent).collect(),
                    walk,
                    until,
                    slot,
                    ground,
                    stock,
                    join: m.intent,
                    load: carry.board,
                    goal,
                    joins: hint.joins.clone(),
                };
                self.crossing_current(tree, c, (parent, plan), free, &need, now)?;
                Some((index, child, need))
            })
    }

    /// The first 100 mm of an admitted carrier walk can already trigger
    /// the ordinary stock retry. Try it, but do not send the worker back
    /// onto the rest of that passage. Other stations remain candidates.
    fn crossing_station(
        &self,
        c: &Controller,
        parent: Id,
        free: &[&Member],
        work: &Work,
    ) -> Option<crate::assembly::Stated> {
        let record = self.joined_clearances.get(&parent)?;
        let need = record.crossing.as_ref()?;
        record.walk.as_ref()?;
        let carrier = need.walk.body;
        if work.0 != Some((need.stock, need.slot))
            || !self
                .asm
                .as_ref()?
                .passing(record.child, need.load, need.ground, need.walk)
        {
            return None;
        }
        let (m, (ground, point, _)) = free
            .iter()
            .zip(&work.1)
            .find(|(m, _)| m.intent == need.join)?;
        let (on, at) = stands(c, carrier).ok()?;
        let room = crate::assembly::passing_room(class_radius(c, carrier), class_radius(c, m.body));
        if *ground != need.ground
            || on != *ground
            || at == need.walk.to
            || crate::assembly::pass_clear(at, need.walk.to, *point, room)
        {
            return None;
        }
        Some(crate::assembly::way_blocked(
            Some(sim::activity::Tested::Body(carrier)),
            format!("{} is passing the pickup place", show(carrier)),
        ))
    }

    fn clear_crossing(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        scope: (Id, Id),
        free: &[&Member],
        walks: &BTreeSet<(Id, Id)>,
        now: Micros,
    ) -> Option<(usize, Spot)> {
        let parent = scope.0;
        let c = &b.runner.controller;
        let old = self.joined_clearances.remove(&parent);
        // Reaching the edge of the passage can already let the carrier
        // through. Keep only a walk still in progress under this same join.
        // A displaced grant or a second attempt needs new evidence below.
        if let Some(record) = old.as_ref()
            && let (Some(need), Some(walk)) = (&record.crossing, &record.walk)
            && walks.contains(&(parent, walk.body))
            && b.moving(walk.body) == Some(walk.join)
            && let Some(index) = free
                .iter()
                .position(|m| (m.body, m.intent) == (walk.body, walk.join))
            && c.body(walk.body)
                .is_some_and(|p| p.pose.frame.node == walk.ground)
            && self.may_send(tree, c, (scope.1, need.stock), free[index])
        {
            let spot = (walk.ground, walk.point, walk.face);
            self.joined_clearances.insert(parent, old?);
            return Some((index, spot));
        }
        if let Some(r) = old.as_ref()
            && let Some(need) = &r.crossing
            && now < need.until
            && free.iter().any(|m| m.intent == need.join)
            && self
                .asm
                .as_ref()?
                .passing(r.child, need.load, need.ground, need.walk)
        {
            self.joined_clearances.insert(parent, old?);
            return None;
        }
        let (index, child, need) =
            self.crossed_passage(tree, &b.runner.controller, scope, free, now)?;
        let path = ClearancePath::Passage(need.walk);
        let mut record = old
            .filter(|p| p.child == child && p.crossing.as_deref() == Some(&need))
            .unwrap_or_else(|| JoinedClearance {
                child,
                crossing: Some(Box::new(need)),
                walk: None,
                boxed: None,
                rejected: BTreeMap::new(),
            });
        let place = self.joined_clearance_place(
            tree,
            b,
            parent,
            path,
            &mut [free[index]],
            walks,
            now,
            &mut record,
        );
        self.joined_clearances.insert(parent, record);
        place.ok().flatten().map(|p| (index, p))
    }

    /// Let a joined idle member clear a suspended part's translation before it walks.
    /// The actual walk and the resumed carry still go through ordinary admission.
    #[allow(clippy::too_many_arguments)]
    fn joined_approach_clearance(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (parent, child): (Id, Id),
        path: ClearancePath,
        free: &mut [&Member],
        walks: &BTreeSet<(Id, Id)>,
        now: Micros,
    ) -> R<Option<(Id, Vec3, Quat)>> {
        let mut clearance = self
            .joined_clearances
            .remove(&parent)
            .filter(|p| p.child == child && p.crossing.is_none())
            .unwrap_or_else(|| JoinedClearance {
                crossing: None,
                child,
                walk: None,
                boxed: None,
                rejected: BTreeMap::new(),
            });
        let next =
            self.joined_clearance_place(tree, b, parent, path, free, walks, now, &mut clearance);
        if clearance.walk.is_some() || !clearance.rejected.is_empty() || clearance.boxed.is_some() {
            self.joined_clearances.insert(parent, clearance);
        }
        next
    }

    #[allow(clippy::too_many_arguments)]
    fn joined_clearance_place(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        parent: Id,
        path: ClearancePath,
        free: &mut [&Member],
        walks: &BTreeSet<(Id, Id)>,
        now: Micros,
        clearance: &mut JoinedClearance,
    ) -> R<Option<(Id, Vec3, Quat)>> {
        let c = &b.runner.controller;
        let Some((carry, hands, (plan, _))) = self.working_part(tree, c, clearance.child, now)
        else {
            clearance.walk = None;
            return Ok(None);
        };
        let (ground, passage) = match path {
            ClearancePath::Continue => (carry.ground, None),
            ClearancePath::Travel(_, g, _) | ClearancePath::Leg(_, g, ..) => (g, None),
            ClearancePath::Passage(w) => (carry.ground, Some(w)),
        };
        let eligible = |m: &Member| {
            !private(tree, plan, carry.board, m.soul)
                && c.claims(m.body)
                    .is_some_and(|claims| clearance_hands_free(tree, &self.rules, m.body, claims))
        };
        let ground_version = b.town.versions.of(ground);
        let body_blocks = |m, at, point| {
            let Some(build) = c.build(m) else { return true };
            c.bodies().any(|other| {
                let frame = other.pose.frame;
                other.id != m
                    && frame.node == ground
                    && frame.slot.is_none()
                    && c.build(other.id).is_none_or(|other_build| {
                        let room = build.size.apart_mm(other_build.size) * 1000;
                        bars(at, point, other.pose.position, room)
                    })
            })
        };
        let members = self.activities.everyone(parent).unwrap_or_default();
        let present = |join| members.iter().any(|m| m.intent == join);
        clearance.retain(ground, present);
        if let Some(old) = clearance.walk.take()
            && old.ground == ground
            && present(old.join)
        {
            if matches!(self.build_waits.get(&parent), Some(BuildWait::Off { join, body, node, at, .. })
                if (*join, *body, *node, *at) == (old.join, old.body, old.ground, old.point))
            {
                let key = (old.join, old.ground, old.point);
                clearance
                    .rejected
                    .entry(key)
                    .or_insert_with(|| ClearanceRejection {
                        ground_version,
                        body_blocked: c.body(old.body).is_some_and(|body| {
                            body_blocks(old.body, body.pose.position, old.point)
                        }),
                        tried_again: false,
                    });
            } else if (walks.contains(&(parent, old.body))
                || b.retrying_place(parent, old.body, old.point))
                && let Some(i) = free
                    .iter()
                    .position(|m| (m.body, m.intent) == (old.body, old.join) && eligible(m))
            {
                let place = (ground, old.point, old.face);
                free.swap(0, i);
                clearance.walk = Some(old);
                return Ok(Some(place));
            }
        }
        if free.is_empty() {
            return Ok(None);
        }
        // A routed turn or changing support has no single translating approach to predict.
        if !carry.way.is_empty()
            || carry.ground != ground
            || hands.len() < 2
            || matches!(path, ClearancePath::Travel(leader, ..) | ClearancePath::Leg(leader, ..) if hands[0].body != leader)
        {
            return Ok(None);
        }
        let position = |id| {
            let q = c.body(id)?;
            (q.pose.frame.node == ground && q.pose.frame.slot.is_none()).then_some(q.pose.position)
        };
        let Some(crew) = hands
            .iter()
            .map(|m| Some((m.body, position(m.body)?)))
            .collect::<Option<Vec<_>>>()
        else {
            return Ok(None);
        };
        let front = crew[0].1;
        let back = crew[1].1;
        let boxed = Boxed {
            ground_version,
            walk: match path {
                ClearancePath::Travel(_, _, at) | ClearancePath::Leg(_, _, at, _) => [at; 2],
                ClearancePath::Passage(w) => [w.from, w.to],
                ClearancePath::Continue => [front; 2],
            },
            face: match path {
                ClearancePath::Leg(.., q) => Some(q),
                _ => None,
            },
            stood: (crew.iter().map(|&(id, at)| (id, Some(at))))
                .chain(free.iter().map(|m| (m.body, position(m.body))))
                .collect(),
        };
        if let Some((body, was, at)) = &clearance.boxed
            && *was == boxed
            && now - at < BOXED_AGAIN
        {
            return Err(refusal("member.clearance-waiting", show(*body)));
        }
        clearance.boxed = None;
        // The crew's walk in straight pieces, one where its heading stays.
        let pieces = match path {
            ClearancePath::Travel(_, _, goal) => {
                let delta = goal.minus(front).map_err(|_| invalid_station())?;
                if delta.y != 0 || delta == Vec3::ZERO {
                    return Ok(None);
                }
                let (centre, face) = carry.node_at(front, back)?;
                let goal_centre = centre.plus(delta).map_err(|_| invalid_station())?;
                let samples = carry.step_samples(now, (goal_centre, face))?;
                let moved = |&(id, at): &(Id, Vec3)| Some((id, [at, at.plus(delta).ok()?]));
                let crew = crew.iter().map(moved).collect::<Option<Vec<_>>>();
                vec![(crew.ok_or_else(invalid_station)?, samples)]
            }
            ClearancePath::Leg(_, _, goal, face) => {
                super::route::pieces(carry, &crew, goal, face).ok_or_else(invalid_station)?
            }
            ClearancePath::Passage(w) if crew.contains(&(w.body, w.from)) => {
                let samples = carry.step_samples(now, carry.node_at(front, back)?)?;
                vec![(
                    crew.iter().map(|&(id, at)| (id, [at; 2])).collect(),
                    samples,
                )]
            }
            ClearancePath::Passage(_) | ClearancePath::Continue => return Ok(None),
        };
        let (Some(first), Some(last)) = (pieces.first(), pieces.last()) else {
            return Ok(None);
        };
        let still: carry_room::Piece = (
            crew.iter().map(|&(id, at)| (id, [at; 2])).collect(),
            [first.1[0]; 2],
        );
        let still = carry_room::swept(tree, carry, still);
        let ends = last.0.clone();
        let pieces: Vec<_> = (pieces.into_iter())
            .map(|p| carry_room::swept(tree, carry, p))
            .collect();
        // Whether every piece leaves the worker room, read up to the first that does not or that is not known.
        let passed = |id, feet| {
            (pieces.iter())
                .map(|piece| carry_room::walk_clearance(c, carry, piece, (id, feet)))
                .find(|clear| *clear != Some(true))
                .unwrap_or(Some(true))
        };
        let current = |id, feet| carry_room::walk_clearance(c, carry, &still, (id, feet));
        let mut waiting = None;
        for i in 0..free.len() {
            let m = free[i];
            if !eligible(m) {
                continue;
            }
            let Some(body) = c.body(m.body).filter(|q| {
                q.linear == Vec3::ZERO
                    && b.moving(m.body).is_none()
                    && c.input(m.body).is_some_and(|input| {
                        input.velocity == Vec3::ZERO
                            && input.stance == sim::controller::Stance::Stand
                    })
            }) else {
                continue;
            };
            let Some(at) = position(m.body) else { continue };
            let Some(build) = c.build(m.body) else {
                continue;
            };
            // A worker waiting through the ensuing Put also leaves room for the
            // crew to approach its holds and retreat after release.
            let room_to_fit = |point| {
                ends.iter().all(|&(id, [_, end])| {
                    c.build(id).is_some_and(|carrier| {
                        apart(end, point)
                            >= crate::assembly::PUT_REACH + build.size.apart_mm(carrier.size) * 1000
                    })
                })
            };
            let rejected = clearance
                .rejected
                .keys()
                .any(|(join, node, _)| (*join, *node) == (m.intent, ground));
            // After a displaced grant, clearing the translation alone may still
            // leave the worker in the way of the final fit.
            let clears_passage = |point| {
                passage.is_none_or(|w| {
                    let apart = crate::assembly::passing_room(
                        class_radius(c, w.body),
                        class_radius(c, m.body),
                    );
                    crate::assembly::pass_clear(w.from, w.to, point, apart)
                })
            };
            if passage.is_some() {
                if clears_passage(at) {
                    continue;
                }
            } else if passed(m.body, [at; 2]) != Some(false) && (!rejected || room_to_fit(at)) {
                continue;
            }
            // The very first search can already be boxed in.
            waiting.get_or_insert(m.body);
            let Some(surface) = b.town.surfaces_for(build.size).and_then(|m| m.get(&ground)) else {
                continue;
            };
            let retry_points: Vec<_> = clearance
                .retry_points(m.intent, ground, ground_version)
                .collect();
            let search = (1..=sim::spots::RINGS).flat_map(|ring| {
                let d = ring * sim::spots::PITCH;
                [(d, 0), (-d, 0), (0, d), (0, -d)]
            });
            let candidates = search.filter_map(|(dx, dz)| at.plus(Vec3::new(dx, 0, dz)).ok());
            for point in candidates.chain(retry_points) {
                check_delta(at, point)?;
                let at_capacity = clearance.full(m.intent, ground);
                let rejection = clearance.rejected.get_mut(&(m.intent, ground, point));
                if at_capacity && rejection.is_none() {
                    continue;
                }
                if rejection
                    .as_ref()
                    .is_some_and(|r| !r.can_retry(ground_version))
                {
                    continue;
                }
                if !clears_passage(point)
                    || !room_to_fit(point)
                    || surface.check_level_chord(body, point).is_err()
                    || body_blocks(m.body, at, point)
                    || current(m.body, [at, point]) != Some(true)
                    || passed(m.body, [point; 2]) != Some(true)
                {
                    continue;
                }
                if let Some(rejection) = rejection {
                    rejection.tried_again = true;
                }
                let face = sim::controller::facing_toward(at, point).unwrap_or(Quat::IDENTITY);
                clearance.walk = Some(ClearanceWalk {
                    body: m.body,
                    join: m.intent,
                    ground,
                    point,
                    face,
                });
                free.swap(i, 0);
                return Ok(Some((ground, point, face)));
            }
        }
        if let Some(body) = waiting {
            clearance.boxed = Some((body, boxed, now));
            return Err(refusal("member.clearance-waiting", show(body)));
        }
        Ok(None)
    }

    /// Prepare on a disposable tree. Until start succeeds there are no claims, and on
    /// refusal neither a partial crew nor its proposal can be seen by the next build.
    fn start_work(
        &mut self,
        tree: &mut Tree,
        (c, town): (&mut Controller, &sim::walk::town::Town),
        kind: &Name,
        (parent, ground, plan, slot, part): (Id, Id, Id, Option<u64>, Id),
        (hands, above): (&[&Member], &[&Member]),
        now: Micros,
    ) -> R<()> {
        use sim::activity::carry::{F_GOAL, F_LOAD};
        let entry = self
            .kinds
            .iter()
            .find(|k| &k.name == kind)
            .ok_or_else(|| refusal("activity-kind-unknown", kind.as_str()))?;
        let revision = entry.revision;
        // #9142: those who take the part over on a floor above are in the crew, apart from those who carry it (#5434).
        let apart = entry
            .roles
            .iter()
            .find(|r| self.activities.is_apart(&r.name));
        let apart = apart.map(|r| r.name.clone());
        if apart.is_none() && !above.is_empty() {
            return Err(refusal("activity-role-unknown", kind.as_str()));
        }
        let ask = |m: &Member| Ask {
            soul: m.soul,
            intent: m.intent,
            at: now,
        };
        for a in self.activities.ids() {
            if member_parent(tree, a).is_some()
                && (named_load(tree, a) == Some(part)
                    || slot.is_some_and(|slot| goal_of(tree, a) == Some((plan, slot))))
            {
                return Err(refusal("member.part-assigned", show(part)));
            }
        }
        let first = ask(hands[0]);
        let mut tr = tree.frozen();
        let start = self.activities.stream.len();
        self.activities.next = tr.next();
        let child = self
            .activities
            .propose(&mut tr, &mut self.mint, first, kind, ground)?;
        let result = (|| {
            let mark = self.activities.stream.len();
            // #7793: a crew that takes a part out names its part and no place: a goal is a place to fill. A crew formed
            // on the part itself holds it and names nothing.
            let mut fields = vec![(F_MEMBER_ACTIVITY, parent.to_value())];
            if ground != part {
                fields.push((F_LOAD, Value::Array(vec![part.to_value()])));
            }
            if let Some(slot) = slot {
                let goal = Value::Array(vec![plan.to_value(), Value::Uint(slot)]);
                fields.insert(1, (F_GOAL, goal));
            }
            self.set_goal(&mut tr, now, child, fields)?;
            for e in &mut self.activities.stream[mark..] {
                e.envelope.cause = Cause::Intent(first.intent);
                e.envelope.actor = Actor::Soul(first.soul);
            }
            let any = Name::new(replica::activity::ANY).expect("any role");
            let e = &mut self.activities;
            let mint = &mut self.mint;
            for m in hands {
                e.join(&mut tr, mint, c, ask(m), m.body, child, &any, revision)?;
            }
            for (m, role) in above.iter().zip(apart.iter().cycle()) {
                e.join(&mut tr, mint, c, ask(m), m.body, child, role, revision)?;
            }
            self.activities.start(&mut tr, c, first, child)?;
            if ground == part {
                let by = (now, Actor::Soul(first.soul), Cause::Intent(first.intent));
                self.hold_on_part(&mut tr, (&*c, town), child, &[], true, by)?;
            }
            Ok(())
        })();
        if let Err(r) = result {
            self.activities.forgotten(child);
            self.activities.stream.truncate(start);
            self.activities.next = tree.next();
            return Err(r);
        }
        *tree = tr;
        if let Some(slot) = slot {
            self.goals.insert(child, false);
            // #11574: a part begun for a place that is not ready is only taken aside.
            let waits = self.asm.as_ref();
            let waits = waits.and_then(|a| a.structure().waits(tree, plan));
            if waits.is_some_and(|w| w.get(&slot).is_some_and(|w| !w.is_empty())) {
                self.own_way.takes(child);
            }
        }
        self.collect(None);
        Ok(())
    }

    /// The ordinary placement pass advances roles. A build only learns that a walk ended off its place.
    pub(crate) fn build_places_taken(
        &mut self,
        live: &Tree,
        b: &crate::bodies::Bodies,
        places: &[Place],
        joins: &BTreeMap<(Id, Id), Id>,
        taken: &mut crate::bodies::Taken,
        now: Micros,
    ) {
        if places.is_empty() {
            return;
        }
        // #9201: a step clear ends with its walk, on its point or off it; it is no place of the build's work.
        let mut stepped = BTreeSet::new();
        for key in taken.placed.iter().chain(&taken.off) {
            if self
                .step_clears
                .get(&key.1)
                .is_some_and(|s| s.build == key.0)
            {
                let step = self.step_clears.remove(&key.1);
                let at =
                    (b.runner.controller.body(key.1)).map(|m| (m.pose.frame.node, m.pose.position));
                let rest = (step.zip(at))
                    .filter(|(step, (on, _))| taken.off.contains(key) && *on == step.ground)
                    .and_then(|(step, (_, at))| step.short_of_it(at));
                self.step_clears.extend(rest.map(|step| (key.1, step)));
                stepped.insert(*key);
            }
        }
        let stepping = |key: &(Id, Id)| {
            stepped.contains(key)
                || places.iter().any(|p| (p.0, p.1) == *key)
                    && !self
                        .activities
                        .members(key.0)
                        .is_some_and(|ms| ms.iter().any(|m| m.body == key.1))
        };
        taken.placed.retain(|key| !stepping(key));
        taken.off.retain(|key| !stepping(key));
        let owns = |&(a, b): &(Id, Id)| places.iter().find(|p| p.0 == a && p.1 == b);
        taken.placed.retain(|key| owns(key).is_none());
        taken.off.retain(|key| {
            let Some(&(_, _, _, node, at, _)) = owns(key) else {
                return true;
            };
            if let Ok(mut tree) = self.member_tree(live) {
                let parent = member_parent(&tree, key.0);
                let build = parent.unwrap_or(key.0);
                let mut kept =
                    self.kept_off(&tree, b, (build, key.1), (node, at), now, parent.is_none());
                // #9185: a build does what needs another place meanwhile. A crew with its part has no other.
                if parent.is_none() {
                    let members = self.activities.members(build).unwrap_or_default();
                    let joins = members.iter().map(|m| m.intent).collect();
                    let was = (self.stations_off.get(&key.0))
                        .and_then(|off| off.iter().find(|s| (s.node, s.at) == (node, at)));
                    if let (Some(was), Some(who)) = (was, kept.by)
                        && self.asked_aside.keeps_there(build, who.body, now)
                    {
                        kept.again(&was.kept, now);
                    }
                    // #11082: one of the build itself who has nothing to do there stands back for it once nobody went in
                    // the other's stead ([`StationOff::lets_another`]): the same one is there again. Of the two neither
                    // would move.
                    let again = |w: &InTheWay| {
                        was.and_then(|s| s.kept.by)
                            .is_some_and(|b| b.body == w.body)
                    };
                    let idle = kept.by.filter(|w| {
                        w.member
                            && again(w)
                            && self.activities.holder(w.body).is_none()
                            && b.moving(w.body).is_none()
                            && !self.step_clears.contains_key(&w.body)
                    });
                    let c = &b.runner.controller;
                    let steps = (idle.zip(self.build_parent(&tree, build)))
                        .and_then(|(w, plan)| {
                            let who = members.iter().find(|m| m.body == w.body)?;
                            // One who sits or has its hands full is not sent.
                            (self.may_send(&tree, c, (plan, plan), who))
                                .then(|| self.stand_back(&tree, b, (build, plan), &[who], now))
                        })
                        .unwrap_or_default();
                    kept.back = !steps.is_empty();
                    self.step_clears.extend(steps);
                    let off = self.stations_off.entry(key.0).or_default();
                    off.retain(|s| (s.node, s.at) != (node, at) || !s.shuts(Some(key.1)));
                    off.push(StationOff {
                        body: key.1,
                        node,
                        at,
                        joins,
                        said: off_place(key.1, node, at, &kept),
                        kept: kept.clone(),
                    });
                }
                self.build_wait(
                    &mut tree,
                    key.0,
                    Some(BuildWait::Off {
                        join: joins[key],
                        body: key.1,
                        node,
                        at,
                        kept,
                    }),
                    now,
                );
            }
            false
        });
    }

    /// The crew of build `parent` that has a place to fill or a part of its own.
    fn crew_at_work(&self, tree: &Tree, parent: Id) -> Option<Id> {
        self.activities.ids().into_iter().find(|&child| {
            member_parent(tree, child) == Some(parent)
                && (goal_of(tree, child).is_some()
                    || self.carries.contains_key(&child)
                    || named_load(tree, child).is_some())
        })
    }

    /// Those of `members` with nothing to do: in no crew, on their feet or among those who climb for the build
    /// (`climbs`), asked for nothing by their own Souls, and not `taken` for anything this pass.
    fn idle<'m>(
        &self,
        b: &crate::bodies::Bodies,
        members: &'m [Member],
        taken: impl Fn(Id) -> bool,
        climbs: impl Fn(Id) -> bool,
    ) -> Vec<&'m Member> {
        let c = &b.runner.controller;
        let idle = |m: &&Member| {
            self.activities.holder(m.body).is_none()
                && (!c.carried(m.body) || climbs(m.body))
                && (c.body(m.body)).is_some_and(|b| b.pose.frame.slot.is_none())
                && !b.asking(m.body)
                && b.moving(m.body).is_none_or(|id| id == m.intent)
                && !taken(m.body)
        };
        members.iter().filter(idle).collect()
    }

    /// #9142: crew `crew`'s part held on its way back, or out of its place, by a body it would come down on or meet, or
    /// that stands where a carrier steps: the part, its ground, that body, and what it is to be clear of: the part
    /// where it hangs, over the length of its middle by half its width, and each carrier's walk.
    fn held_up_ways(
        &self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
    ) -> Option<(Id, Id, Id, Vec<Way>)> {
        let held = self.asm.as_ref()?.held_up(crew)?;
        let part = tree.node(tree.handle(held.part)?)?;
        let load = self.loads.get(plain(part.kind().as_str()))?;
        let (at, turn) = held.node;
        let node = sim::ground::scene::Xform { pos: at, rot: turn };
        let place = part.place()?;
        let hangs = sim::ground::scene::Xform {
            pos: node.point(place.position).ok()?,
            rot: turn.then(place.orientation).ok()?,
        };
        let under = match own_outline(load, &hangs) {
            Some(lay) => middle_of_lay(&lay),
            // It leans: as far as it reaches from its middle.
            None => {
                let middle = hangs.point(load.middle).ok()?;
                ([middle, middle], load.half_length)
            }
        };
        let walk = |w: &crate::assembly::Walk| ([w.from, w.to], class_radius(c, w.body) * 1000);
        let ways = [under].into_iter().chain(held.walks.iter().map(walk));
        Some((held.part, held.ground, held.by, ways.collect()))
    }

    /// #9142: take-apart crew `crew` has its part in hand and its leader has stood still for [`LED_SAID`]: the part, its
    /// ground, and what it needs clear to go on: the part where it would come down now and where it is to lie, each over
    /// the length of its middle by half its width, and each carrier's walk between.
    fn laying_ways(
        &self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        now: Micros,
    ) -> Option<(Id, Id, Vec<Way>)> {
        let tries = self.lay_tries.get(&crew)?;
        let (stood, _) = tries.stood.filter(|(_, since)| now - since >= LED_SAID)?;
        let k = self.carries.get(&crew)?;
        let [f, h, ..] = self.activities.members(crew)? else {
            return None;
        };
        // It has gone on since that was read.
        if apart(c.body(f.body)?.pose.position, stood) >= LED_NEARER {
            return None;
        }
        let feet = |m: &Member| stands_on(tree, c, k.ground, m.body).ok();
        let here = [feet(f)?, feet(h)?];
        let there = tries.pile.unwrap_or(here);
        let lies = |[a, z]: [Vec3; 2]| Some(middle_of_lay(&k.landing(a, z).ok()?));
        let mut ways = vec![lies(here)?, lies(there)?];
        for (m, i) in [(f, 0), (h, 1)] {
            ways.push(([here[i], there[i]], class_radius(c, m.body) * 1000));
        }
        Some((k.board, k.ground, ways))
    }

    /// #9242: a body has held crew `crew`'s lift for [`SETTLING_SAID`]: the part, its ground, that body, and what the lift
    /// needs clear: the part where it lies, over the length of its middle by half its width, and each lifter's place.
    fn held_lift_ways(
        &self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        now: Micros,
    ) -> Option<(Id, Id, Id, Vec<Way>)> {
        let by = self.lift_held_by(crew)?;
        (self.lift_held_for(crew, now)?.ge(&SETTLING_SAID)).then_some(())?;
        let k = self.carries.get(&crew)?;
        let [f, h, ..] = self.activities.members(crew)? else {
            return None;
        };
        let feet = |m: &Member| stands_on(tree, c, k.ground, m.body).ok();
        let [a, z] = [feet(f)?, feet(h)?];
        let mut ways = vec![middle_of_lay(&k.landing(a, z).ok()?)];
        ways.extend([(f, a), (h, z)].map(|(m, p)| ([p, p], class_radius(c, m.body) * 1000)));
        Some((k.board, k.ground, by, ways))
    }

    /// Where crew `crew` gets no further with its part for want of room: the part, its ground, who stands in the way when
    /// a step was refused for somebody, and what is to be clear of them. Its part's way out or back with the two walks beside
    /// it, where a standing part comes down ([`Engine::lowering_held_by`]), a part let down level
    /// ([`Engine::held_up_ways`]), or where one is to be laid ([`Engine::laying_ways`]).
    fn waits_for_room(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        crew: Id,
        now: Micros,
    ) -> Option<(Id, Id, Option<Id>, Vec<Way>)> {
        let c = &b.runner.controller;
        let paused = self.asm.as_ref().and_then(|asm| asm.paused_pass(crew));
        let walks = |p: crate::assembly::PausedPass| {
            let way = |w: &crate::assembly::Walk| {
                let from = c.body(w.body)?.pose.position;
                Some(([from, w.to], class_radius(c, w.body) * 1000))
            };
            let ways: Vec<Way> = p.walks.iter().filter_map(way).collect();
            (p.part, p.ground, p.by, ways)
        };
        let lowered = |(part, ground, by, way)| (part, ground, by, vec![way]);
        (paused.map(walks))
            .or_else(|| self.lowering_held_by(c, crew).map(lowered))
            .or_else(|| self.held_up_ways(tree, c, crew))
            .or_else(|| self.held_lift_ways(tree, c, crew, now))
            .map(|(part, ground, by, ways)| (part, ground, Some(by), ways))
            .or_else(|| {
                let (part, ground, ways) = self.laying_ways(tree, c, crew, now)?;
                Some((part, ground, None, ways))
            })
    }

    /// #7794: crew `crew` of build `parent` takes its part out, or back, walking beside it, or lets it down from standing,
    /// and one of the build's own stands in the way with nothing to do: it steps clear of their ways, or of where the
    /// part comes down ([`StepClear`]), and the crew goes on once it is past. Nothing else sends it anywhere. Nobody but
    /// a member of the same build is sent. #9142: so it is under a part that is let down level ([`Engine::held_up_ways`]),
    /// and so is each who stands where a crew that gets no further is to lay its part ([`Engine::laying_ways`]).
    fn clear_pass(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (parent, plan, crew): (Id, Id, Id),
        free: &[&Member],
        now: Micros,
    ) {
        let c = &b.runner.controller;
        let Some((part, ground, by, ways)) = self.waits_for_room(tree, b, crew, now) else {
            return;
        };
        // Whoever the step was refused for, or else each who stands no further off than one steps clear.
        let there = |id: Id| match by {
            Some(by) => id == by,
            None => c.body(id).is_some_and(|m| {
                let more = class_radius(c, id) * 1000 + STEP_CLEAR_MORE;
                let near = |(way, by): &Way| off_way(m.pose.position, *way) < by + more;
                ways.iter().any(near)
            }),
        };
        let idle = |m: &&&Member| {
            there(m.body)
                && !self.step_clears.contains_key(&m.body)
                && self.may_send(tree, c, (plan, part), m)
        };
        // Clear of where they work beside the part as well, where there is such ground.
        let sent = free.iter().filter(idle).find_map(|m| {
            let to = [STEP_CLEAR_WORK, 0].into_iter().find_map(|least| {
                let wide = |(way, by): &Way| (*way, least.max(*by));
                let ways: Vec<Way> = ways.iter().map(wide).collect();
                step_clear_to(c, &b.town, m.body, ground, &ways)
            });
            Some((*m, to?.0))
        });
        let Some((m, to)) = sent else { return };
        let middle = (tree.handle(plan))
            .and_then(|h| tree.node(h)?.place())
            .map_or(to, |p| p.position);
        let step = StepClear::back(parent, m, (ground, to), middle, now);
        self.step_clears.insert(m.body, step);
    }

    /// Crew `crew` of build `parent` lifts its part, or its part goes down. A lift a body holds is said on the build past
    /// [`SETTLING_SAID`], naming the body (#9201), and is counted as a put refused for one is, in the same count (#9219,
    /// [`crate::assembly::Assembly::stalls`]): held for that long, the world ends it, the part goes down where it was
    /// taken up and its place is passed over until that body has moved. A lift that goes on ends the count, so one held
    /// by whoever only goes by costs nothing. An ordinary carry is never ended here: it is no build's.
    pub(super) fn lift_waits(
        &mut self,
        tree: &mut Tree,
        c: &Controller,
        (parent, crew): (Id, Id),
        now: Micros,
    ) {
        use crate::assembly::{STALLED_CLEARABLE, Stall};
        // A lift ended already whose part cannot go down yet: its carry is still on the lift's track.
        if let Some(kept) = self.kept_lift(tree, (parent, crew)) {
            if kept.is_some() {
                self.build_wait(tree, parent, kept, now);
            }
            return;
        }
        let Some(held) = self.lift_held_for(crew, now) else {
            if self.carries.get(&crew).is_some_and(Carry::lifting)
                && let Some(asm) = self.asm.as_mut()
            {
                asm.unstalled(crew);
            }
            return;
        };
        let part = self.carries.get(&crew).map_or(crew, |k| k.board);
        let by = self.lift_held_by(crew);
        let members = self.activities.members(parent).unwrap_or_default();
        let member = members.iter().any(|m| Some(m.body) == by);
        let joins = members.iter().map(|m| m.intent).collect();
        let why = |words: &dyn Fn(String) -> String| {
            let name = "member.lift-held";
            match by {
                Some(by) => crate::assembly::in_the_way(name, tree, &self.closed, by, words),
                None => refusal(name, words("something".to_owned())).into(),
            }
        };
        let (crew_id, part) = (show(crew), show(part));
        let ended = why(&|who| {
            let s = held / 1_000_000;
            format!(
                "{crew_id}'s lift of {part} was held by {who} for {s} s and waits for a safe return"
            )
        });
        let waits = why(&|who| {
            let next = match by {
                Some(by) if !member => {
                    let told = self.asked_aside.told(parent, by, &who);
                    format!("{told} Next, {who} moves away.")
                }
                _ => String::new(),
            };
            format!("{crew_id}'s lift of {part} waits for {who} to stand clear of it.{next}")
        });
        let cause = match by {
            Some(_) => Stall::Body,
            None => Stall::Unstated,
        };
        let goal = goal_of(tree, crew);
        let lay = (self.lay_tries.get(&crew)).is_some_and(|t| t.taken_on > 0);
        let stays = by.filter(|_| !member);
        let bound = match stays.is_some_and(|id| self.asked_aside.does_without(parent, id, now)) {
            true => SETTLING_SAID,
            false => STALLED_CLEARABLE,
        };
        let Some(asm) = self.asm.as_mut() else { return };
        // The part has not left where it lay, so it has no distance from its place.
        let up = asm.stalls(crew, now, (cause, bound), i64::MAX, 0);
        if up && let Some(place) = goal {
            // As for a put (#8717 part 2): one of the build's own members is not waited for.
            let stood = by
                .filter(|_| !member)
                .and_then(|id| c.body(id))
                .map(|m| m.pose.position);
            let tested = ended.tested;
            asm.unstalled(crew);
            let said = asm.skip(tree, place, ended, joins, stood, now);
            self.end_lift(c, tree, crew, now);
            self.build_wait(tree, parent, Some(BuildWait::Refused(said, tested)), now);
        } else if up && lay {
            // #9142: out of its place already, it lay on the ground and was on its way to where it came from. It goes
            // down again and stays there.
            asm.unstalled(crew);
            self.lay_tries.entry(crew).or_default().taken_on = TAKEN_ON;
            self.end_lift(c, tree, crew, now);
            let said = BuildWait::Refused(ended.refusal, ended.tested);
            self.build_wait(tree, parent, Some(said), now);
        } else if held >= SETTLING_SAID {
            let wait = BuildWait::Refused(waits.refusal, waits.tested);
            self.build_wait(tree, parent, Some(wait), now);
        }
    }

    /// What build `parent` says while its crew `crew`, its carry broken off, still holds its part (#9219): who stands
    /// where the part would come down. None when the crew is not kept so; nothing to say while its landing is judged.
    fn kept_lift(&self, tree: &Tree, (parent, crew): (Id, Id)) -> Option<Option<BuildWait>> {
        let on = self.kept_from(crew)?.first().copied();
        if self.waiting_said.get(&crew).is_some_and(BTreeSet::is_empty)
            && self.kept.get(&crew).is_some_and(|r| r.0 == LIFT_RETURN)
        {
            return Some(Some(BuildWait::Refused(
                refusal(
                    "member.lift-held",
                    "the crew needs its original support and a checked return. Keep the landing clear",
                ),
                None,
            )));
        }
        let part = self.carries.get(&crew).map_or(crew, |k| k.board);
        let members = self.activities.members(parent).unwrap_or_default();
        Some(on.map(|on| {
            let name = replica::edit::BURIES;
            let said = crate::assembly::in_the_way(name, tree, &self.closed, on, |who| {
                let next = match members.iter().any(|m| m.body == on) {
                    true => String::new(),
                    false => {
                        let told = self.asked_aside.told(parent, on, &who);
                        format!("{told} Next, {who} moves away.")
                    }
                };
                format!(
                    "{} still holds {}: set down here, it would come to rest on {who} or shut {who} in.{next}",
                    show(crew),
                    show(part)
                )
            });
            BuildWait::Refused(said.refusal, said.tested)
        }))
    }

    /// A refused step of build `activity` as its wait (#8717): with what it was tested against, when one of the
    /// build's crews was given exactly this refusal with that fact ([`crate::assembly::Assembly::tested`]).
    fn refused_wait(&self, tree: &Tree, activity: Id, r: Refusal) -> BuildWait {
        let tested = self.asm.as_ref().and_then(|asm| {
            self.activities
                .ids()
                .into_iter()
                .filter(|&a| a == activity || member_parent(tree, a) == Some(activity))
                .find_map(|a| asm.tested(a, &r))
                .or_else(|| asm.skipped_fact(self.build_parent(tree, activity)?, &r))
        });
        let tested = tested.or_else(|| {
            let off = self.stations_off.get(&activity)?;
            off.iter().find(|s| s.said == r)?.kept.tested()
        });
        BuildWait::Refused(self.with_asked(activity, r, tested), tested)
    }

    /// Who stands still beside the way of `crew`, whose leader has come no nearer its place for some seconds.
    pub(super) fn held_up_beside(&self, crew: Id, now: Micros) -> Option<Id> {
        let (_, _, since) = *self.led_stalls.get(&crew)?;
        let near = self.led_near.get(&crew)?.named?;
        (now - since >= SETTLING_SAID).then_some(near.0)
    }

    /// Who stands where the part of the crew at work in build `activity` would come down, when that is why it is refused.
    fn under_crew(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        activity: Id,
        r: &Refusal,
        now: Micros,
    ) -> Option<sim::activity::Tested> {
        let crew =
            (r.name == replica::edit::BURIES).then(|| self.crew_at_work(tree, activity))??;
        let there = self.beneath(tree, &b.runner.controller, crew, now);
        let seen = |id: &Id| self.visible_beside(tree, activity, *id);
        let who = there.into_iter().find(seen);
        who.map(sim::activity::Tested::Body)
    }

    /// #11082: what build `activity` says of somebody who stands where its crew's part would come down, for as long as that
    /// is so: not taken back between one asking to set it down and the next.
    fn still_beneath(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        activity: Id,
        now: Micros,
    ) -> Option<BuildWait> {
        let BuildWait::Refused(r, who @ Some(_)) = self.build_waits.get(&activity)? else {
            return None;
        };
        (self.under_crew(tree, b, activity, r, now) == *who)
            .then(|| BuildWait::Refused(r.clone(), *who))
    }

    /// #11082: `r`, which build `activity` waits for, with whom it is for and that they were asked aside, where they were.
    fn with_asked(
        &self,
        activity: Id,
        mut r: Refusal,
        tested: Option<sim::activity::Tested>,
    ) -> Refusal {
        let Some(sim::activity::Tested::Body(who)) = tested else {
            return r;
        };
        let shown = show(who);
        let told = self.asked_aside.told(activity, who, &shown);
        if !told.is_empty() && !r.detail.contains(&told) {
            if !r.detail.contains(&shown) {
                r.detail.push_str(&format!("; {shown} stands there."));
            } else if !r.detail.ends_with('.') {
                r.detail.push('.');
            }
            r.detail.push_str(&told);
        }
        r
    }

    /// Whether what build `activity` says it waits for is a body in the arc of its part on its way (#8500). A place
    /// passed over for such a body has the same reason, and that one stands: only its own pass takes it back.
    fn waits_for_arc(&self, activity: Id, plan: Id) -> bool {
        matches!(self.build_waits.get(&activity),
            Some(BuildWait::Refused(r, _)) if r.name == super::raise::ARC_BLOCKED_REFUSAL
                && self.asm.as_ref().is_none_or(|asm| !asm.skipped_says(plan, r)))
    }

    /// Find a delivery on this plan, including a child awaiting its landing verdict.
    /// A refusal of the same name on another build or an ordinary station has no say.
    fn delivery_summary(
        &self,
        tree: &Tree,
        activity: Id,
        reason: &Refusal,
    ) -> Option<(u64, Refusal)> {
        let cause = match reason.name {
            "souls:carry-blocked" => "the load was blocked on the way",
            "souls:carriers-apart" => "the carriers moved too far apart",
            "member.place-unreachable" => "a carrier could not reach its working place",
            _ => return None,
        };
        let plan = self.build_parent(tree, activity)?;
        let asm = self.asm.as_ref()?;
        if let Some((slot, _)) = asm.skipped_for(plan, reason) {
            return Some((
                slot,
                refusal(
                    reason.name,
                    format!(
                        "place {slot} is passed over: {cause}. The wait lasts at most a minute and can end earlier when the way changes or a member joins."
                    ),
                ),
            ));
        }
        self.activities.everyone(activity)?.iter().find_map(|m| {
            let crew = self.activities.holder(m.body)?;
            let (site, slot) = goal_of(tree, crew)?;
            (plan == site
                && member_parent(tree, crew) == Some(activity)
                && asm.stated_by(crew, reason))
            .then(|| (slot, refusal(reason.name, cause)))
        })
    }

    /// #9202. A passed-over place may be reported again after other work.
    /// Recheck access even when the obstacle has not moved. The durable
    /// account must still be safe after a later edit or a cold restart.
    fn write_build_wait(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        now: Micros,
        reason: &Refusal,
        tested: Option<sim::activity::Tested>,
        keep: bool,
    ) -> R<()> {
        use sim::activity::Tested;
        // Its members are told it, and others read its node (#9545): nothing in it that one of them may not see.
        let (told, none) = (
            self.wait_told(tree, activity, reason, tested),
            BTreeSet::new(),
        );
        let Some((slot, summary)) = self.delivery_summary(tree, activity, reason) else {
            return self.say_wait(tree, activity, now, &told, &none, (keep, None));
        };
        let visible = match tested {
            Some(Tested::AtRest {
                thing: Some(id), ..
            }) => self.open_obstacle(tree, id),
            Some(Tested::Body(id)) => {
                self.open_obstacle(tree, id) && self.visible_beside(tree, activity, id)
            }
            _ => false,
        };
        let event = if visible {
            told
        } else {
            wait_told::Told::plain(summary.clone())
        };
        let kept = (keep, Some((slot, summary.detail.as_str())));
        self.say_wait(tree, activity, now, &event, &none, kept)
    }

    /// #10180: build `activity` on `plan` has too few members to begin at all: how many more it needs is said to those
    /// who are in already, and taken back once nothing waits for more. Looked at as somebody joins or leaves, and else
    /// once in [`COUNTED_AGAIN`]: such a build may stay open for days.
    fn count_missing(
        &mut self,
        tree: &mut Tree,
        b: &crate::bodies::Bodies,
        (activity, kind, members): (Id, &Name, &[Member]),
        plan: Id,
        now: Micros,
    ) {
        let who: Vec<Id> = members.iter().map(|m| m.body).collect();
        let last = self.counted.get(&activity);
        if last.is_some_and(|(at, was)| *was == who && now - at < COUNTED_AGAIN) {
            return;
        }
        self.counted.insert(activity, (now, who));
        let free: Vec<_> = members.iter().collect();
        let all = (&BTreeSet::new(), None);
        let next = self.build_stations(
            tree,
            (b, now),
            (activity, plan),
            kind,
            (members, &free),
            all,
        );
        // With a plan for one of its places still to be made, the next pass looks again (#9142).
        if self.hand_up_plans.put_off() {
            self.counted.remove(&activity);
            return;
        }
        let wait = next
            .err()
            .filter(|s| matches!(s.tested, Some(sim::activity::Tested::Members { .. })))
            .map(|s| BuildWait::Refused(s.refusal, s.tested));
        // Its words name the part nearest the first member, who may walk about: another part alone is no news.
        let fact = |w: &BuildWait| {
            let (reason, tested) = w.said();
            (reason.name, tested)
        };
        if wait.is_none() || self.build_waits.get(&activity).map(fact) != wait.as_ref().map(fact) {
            self.build_wait(tree, activity, wait, now);
        }
    }

    fn build_wait(&mut self, tree: &mut Tree, activity: Id, next: Option<BuildWait>, now: Micros) {
        let next = next.map(|wait| self.no_way_out(activity, wait));
        // A wait written before a restart is on the node and not in memory (#8717): work that goes on empties it.
        let kept = || {
            let node = tree.handle(activity).and_then(|h| tree.node(h));
            node.and_then(|n| n.fields().get(&sim::activity::F_MEMBER_WAIT))
                .is_some_and(|v| !matches!(v, Value::Map(m) if m.is_empty()))
        };
        if self.build_waits.get(&activity) == next.as_ref() && (next.is_some() || !kept()) {
            return;
        }
        let said = next.as_ref().map(BuildWait::said);
        // The same words over the same fact are not said twice, whatever holds them.
        if said.is_some() && self.build_waits.get(&activity).map(BuildWait::said) == said {
            self.build_waits.extend(next.map(|wait| (activity, wait)));
            return;
        }
        let (reason, tested) = said.unwrap_or_else(|| (refusal("", ""), None));
        if self
            .write_build_wait(tree, activity, now, &reason, tested, true)
            .is_ok()
        {
            if let Some(wait) = next {
                self.build_waits.insert(activity, wait);
            } else {
                self.build_waits.remove(&activity);
            }
            self.collect(None);
        }
    }

    /// A self-ended carry has no pending order to answer. Record its second failure on
    /// the original build before it takes other work. Do not replace a different wait.
    pub(super) fn count_set_down(
        &mut self,
        tree: &mut Tree,
        parent: Id,
        place: (Id, u64),
        why: (&'static str, Option<Id>),
        now: Micros,
    ) {
        if self
            .scope(tree, parent)
            .is_none_or(|(plan, _)| plan != place.0)
            || self.scope_leaving(tree, parent)
            || crate::assembly::in_slot(tree, place.0, place.1).is_some()
        {
            return;
        }
        let joins = self.build_joins(parent);
        let Some(said) = self
            .asm
            .as_mut()
            .and_then(|a| a.fell_short(tree, place, why, joins, now))
        else {
            return;
        };
        // The enclosing break-off collects these events alongside the set-down.
        let keep = !self.build_waits.contains_key(&parent);
        if self
            .write_build_wait(tree, parent, now, &said.refusal, said.tested, keep)
            .is_ok()
            && keep
        {
            self.build_waits
                .insert(parent, BuildWait::Refused(said.refusal, said.tested));
        }
    }

    /// A joined worker has already received the join receipt. Publish late
    /// physical refusals on the worker's current construction scope.
    pub(crate) fn member_refused(
        &mut self,
        live: &Tree,
        id: Id,
        r: &Refusal,
        now: Micros,
        c: Option<&Controller>,
    ) {
        let Ok(mut tree) = self.member_tree(live) else {
            return;
        };
        let work = self.activities.memberships().find_map(|(a, _, ms)| {
            let m = ms.first()?;
            if m.intent != id || self.follower_join(&tree, m.body, m.soul) != Some((a, id)) {
                return None;
            }
            Some((a, member_parent(&tree, a)?))
        });
        if let Some((crew, parent)) = work {
            // #8717: a crew that still holds its part (its carry is not kept while the part is on its way in) had its
            // put turned back.
            if let Some(asm) = self.asm.as_mut()
                && asm.held.contains_key(&crew)
            {
                let at = |body| stands_at(&tree, &self.entries, c?, body, now);
                asm.turned_back(crew, now, r.clone(), &at);
            }
            // A checked ground put was refused after its track ended. Its old place
            // is occupied. Try the next one once the same crew has its load back.
            if r.name == sim::edit::safety::OVERLAPS
                && let Some(tries) = self.lay_tries.get(&crew)
                && tries.tried < lay_places(tries).len()
            {
                self.next_lay_place(crew, tries.tried, Some(r.clone()));
            }
            let apart = tree.handle(parent).and_then(|h| tree.node(h));
            if let Some(plan) = self.build_parent(&tree, parent)
                && apart.is_some_and(|n| self.member_takes_apart(n.kind()))
            {
                // #11082: a part that cannot be written out of its place is one they do not take.
                let cut_off = || self.up_there(&tree, c?, (parent, plan));
                let up = (r.name == replica::edit::CUTS_OFF).then(cut_off).flatten();
                self.tried_where_it_is((&tree, c, plan), crew, (Some(r), up), now);
            }
            let wait = self.refused_wait(&tree, parent, r.clone());
            self.build_wait(&mut tree, parent, Some(wait), now);
        }
    }

    /// The parts that lie loose on ground `gh` or on a floor of the build, no crew has claimed and all `members` of the build at `plan` may see:
    /// each with its kind and how many carry it.
    fn loose_stock<'a>(
        &'a self,
        tree: &Tree,
        gh: replica::tree::Handle,
        (plan, members): (Id, &[Member]),
        claims: &BTreeSet<Id>,
    ) -> Vec<(Id, &'a str, u64)> {
        let lying = tree.children(gh).unwrap_or(&[]).iter().copied();
        lying
            .chain(lies_above::on_floors(tree, plan))
            .filter_map(|h| {
                let n = tree.node(h)?;
                let (k, load) = self.loads.get_key_value(plain(n.kind().as_str()))?;
                let free = n.slot().is_none() && !claims.contains(&n.id());
                let mut all = members.iter();
                let free = free && !all.any(|m| private(tree, plan, n.id(), m.soul));
                free.then_some((n.id(), k.as_str(), load.crew))
            })
            .collect()
    }

    /// How many carry a part that lies ready for `place` of a plan of kind `plan`, of the `loose` ones but `not`.
    fn lies_for(
        &self,
        loose: &[(Id, &str, u64)],
        plan: &Name,
        place: u64,
        not: Option<Id>,
    ) -> Option<u64> {
        let kinds = self.rules.kinds.get(plan.as_str())?.slots.get(&place)?;
        let fits = loose.iter();
        let fits = fits.filter(|(id, k, _)| Some(*id) != not && kinds.contains(*k));
        fits.map(|(.., crew)| *crew).min()
    }

    /// Pick stock for the first ready place that can be served. Within that place prefer the nearest
    /// loose admitted part on the members' ground that nobody else stands over (#8143): one a body stands
    /// over cannot be lifted now, so the next is taken, and with no other the place waits, naming the body. One
    /// somebody stands on, on a floor it holds, is taken when there is no other: they are walked off it, or named
    /// ([`Engine::member_stock_clearance`]).
    /// One that lies on a floor of the build is taken when there is no other: it is fetched down ([`lies_above`]).
    /// Re-read the plan and the stock on every pass.
    ///
    /// With too few members for the activity itself, how many more it needs is said (#10180): as many as the next step
    /// does, where that is more. A finished build waits for nobody, whoever has left it.
    fn build_stations(
        &self,
        tree: &Tree,
        now: (&crate::bodies::Bodies, Micros),
        (build, plan): (Id, Id),
        kind: &Name,
        (members, free): (&[Member], &[&Member]),
        among: (&BTreeSet<(u64, Id)>, Option<&BTreeSet<u64>>),
    ) -> Result<Work, crate::assembly::Stated> {
        use sim::activity::Tested;
        let next = self.next_stations(tree, now, (build, plan), (members, free), among);
        let kind = self.kinds.iter().find(|k| &k.name == kind);
        let roles = kind.map_or(&[][..], |k| k.roles.as_slice());
        // By how many they are, a standing holder with them (#9142): one who is gone may have joined in any place, and the
        // others go on in theirs. Only the unoccupied may join the fresh child, whose roles are checked at start_work.
        let least: usize = roles.iter().map(|r| r.least).sum();
        let short = least.saturating_sub(members.len()) as u64;
        match next {
            next if short == 0 => next,
            Ok((None, places)) if places.is_empty() => Ok((None, places)),
            Err(s) if matches!(s.tested, Some(Tested::Members { more }) if more > short) => Err(s),
            _ => Err(crate::assembly::Stated {
                refusal: refusal(CREW_MISSING, "waiting for the required members"),
                tested: Some(Tested::Members { more: short }),
            }),
        }
    }

    /// How many of `members` hold up a standing part in a place of `plan` that nothing braces yet.
    fn hold_up(&self, tree: &Tree, plan: Id, members: &[Member]) -> usize {
        let braced = self
            .asm
            .as_ref()
            .and_then(|a| a.structure().braced(tree, plan));
        let braced = braced.unwrap_or_default();
        let holds_up = |m: &&Member| {
            let holds = self
                .activities
                .holder(m.body)
                .and_then(|a| holds_on(tree, a));
            let holds = holds.filter(|h| h.phase == grips::HELD && h.of(m.body).is_some());
            let part = holds.and_then(|h| tree.node(tree.handle(h.load)?));
            part.is_some_and(|n| {
                n.parent() == Some(plan) && n.slot().is_some_and(|s| !braced.contains(&s))
            })
        };
        members.iter().filter(holds_up).count()
    }

    fn next_stations(
        &self,
        tree: &Tree,
        (b, now): (&crate::bodies::Bodies, Micros),
        (build, plan): (Id, Id),
        (members, free): (&[Member], &[&Member]),
        (avoid, only): (&BTreeSet<(u64, Id)>, Option<&BTreeSet<u64>>),
    ) -> Result<Work, crate::assembly::Stated> {
        let c = &b.runner.controller;
        let missing = || refusal(CREW_MISSING, "waiting for the required members");
        // With every place filled the build is finished: it waits for nobody, whoever has left it.
        let asm = self.asm.as_ref();
        let ready = asm.map(|asm| asm.structure().waits(tree, plan));
        if matches!(&ready, Some(Some(left)) if left.is_empty()) {
            return Ok((None, vec![]));
        }
        // With nobody free, whoever is at work comes free by itself; but not when all hold up what nothing braces yet.
        let all_hold = || self.hold_up(tree, plan, members) == members.len();
        let held = || members.first().filter(|_| all_hold());
        let first = free.first().copied().or_else(held);
        let first = first.ok_or_else(missing)?.body;
        let (mut ground, mut origin) = stands(c, first)?;
        let Some(parent) = tree.handle(plan).and_then(|h| tree.node(h)) else {
            return Err(missing().into());
        };
        // #9142: with everybody who is free up on the build, by where on its ground the first of them would stand.
        if on_build(tree, plan, ground)
            && let Some(site) = parent.parent()
        {
            let at = stands_on(tree, c, site, first)?;
            let level = parent.place().map_or(at.y, |p| p.position.y);
            (ground, origin) = (site, Vec3::new(at.x, level, at.z));
        }
        let Some(gh) = tree.handle(ground) else {
            return Err(missing().into());
        };
        if parent.parent() != Some(ground) {
            let why = "members and plan need the same ground";
            return Err(refusal("member.ground", why).into());
        }
        let asm = asm.ok_or_else(|| refusal("seating-off", "no part rule"))?;
        let mut ready = ready
            .flatten()
            .ok_or_else(|| refusal("member.plan-unread", show(plan)))?;
        // #9983: while a holder's leave waits, nothing is begun but what lets it go.
        if let Some(only) = only {
            ready.retain(|slot, _| only.contains(slot));
            if ready.is_empty() {
                return Err(missing().into());
            }
        }
        let claims: BTreeSet<_> = self
            .activities
            .ids()
            .into_iter()
            .filter(|&a| member_parent(tree, a).is_some())
            .filter_map(|a| named_load(tree, a))
            .collect();
        // Who stands where each loose part would rise from where it lies, asked once a pass for the parts that come to
        // be chosen: the check its lift is held by, over the bodies near it. Those that are to lift it leave, and one
        // walking goes by. Whom the build itself sends off ([`Self::may_send`], #9257), and anybody on a floor the part
        // itself holds (#8774), is seen to once a crew has the part (true).
        let in_way = |part: Id, pose: (Vec3, Quat), load: &Load| -> Option<(Id, bool)> {
            let way = lift_room::rise(load, pose, origin.y)?;
            let lifters = free.get(..load.crew as usize).unwrap_or(free);
            let near: Vec<Id> = lift_room::near_rise(tree, c, ground, load, way[0].0)
                .into_iter()
                .filter(|id| {
                    !lifters.iter().any(|m| m.body == *id)
                        && c.body(*id).is_some_and(|b| b.linear == Vec3::ZERO)
                })
                .collect();
            if near.is_empty() {
                return None;
            }
            let on_it = |id: &Id| {
                let feet = stands(c, *id).ok().map(|(node, at)| (*id, node, at));
                sim::ground::scene::on_floor_of(tree, part, feet.into_iter()).is_some()
            };
            let (on, near): (Vec<Id>, Vec<Id>) = near.into_iter().partition(on_it);
            let points = self.slot_points();
            let places_at =
                carry_room::places_of(tree, c, near.iter().copied(), Some(&*points), now);
            let (idle, near): (Vec<Id>, Vec<Id>) = near.into_iter().partition(|id| {
                let mut idle = free.iter().skip(lifters.len());
                idle.any(|m| m.body == *id && self.may_send(tree, c, (plan, part), m))
            });
            let met = |ids: Vec<Id>| {
                lift_room::body_in_rise(tree, c, ground, load, way, &places_at, ids.into_iter())
            };
            let (other, idle) = (met(near).ok()?, met(idle).ok()?);
            let sent = idle.or_else(|| on.first().copied()).map(|who| (who, true));
            other.map(|who| (who, false)).or(sent)
        };
        let mut over: BTreeMap<Id, Option<(Id, bool)>> = BTreeMap::new();
        let loose = self.loose_stock(tree, gh, (plan, members), &claims);
        use crate::assembly::Stated;
        let sizes: Vec<_> = free.iter().map(|m| hand_up::frame_of(c, m.body)).collect();
        // `left`: with no other place open.
        let mut pick = |left: bool, slot, yields: &mut bool| -> Result<Work, Stated> {
            // #8717 part 1b: a place passed over is not served; its reason is the build's when no other place is.
            // #9142: one that nobody but its own crew has moved for since is, when no other place is open.
            let shut = !(left && asm.stepped(plan, slot));
            // #9142: nor is one that others had no way to, for those who are narrower. They go before those others.
            let passed_over = asm.skipped(plan, slot).is_some();
            let shut = match self.failed.whose((plan, slot), &sizes, shut && passed_over) {
                Whose::Anybodys => shut,
                Whose::Theirs => false,
                Whose::Others(said) => {
                    self.hand_up_plans.asks_for_others();
                    return Err(said);
                }
            };
            // #9142: the inner places of a row go first. The other one's reason is the build's meanwhile.
            if let Some(n) = self.inner_first(tree, plan, &ready, slot) {
                *yields = true;
                let first = format!("place {slot} waits for {:?}", [n]);
                return Err(refusal(WAITS_FOR, first).into());
            }
            // #9142: where one crew had no way there with its part, one other like it is tried, the nearest to the place:
            // it may lie on the side the place is still open to. For a place that others wait for, each is tried once.
            let awaited = || self.awaited(tree, plan, &ready, slot);
            let no_way = (asm.no_way(plan, slot)).filter(|n| shut && (n.len() == 1 || awaited()));
            let passed = asm.skipped(plan, slot).filter(|_| shut);
            if let Some(said) = passed.filter(|_| no_way.is_none()) {
                return Err(said.refusal.clone().into());
            }
            let allowed = self
                .rules
                .kinds
                .get(parent.kind().as_str())
                .and_then(|k| k.slots.get(&slot))
                .ok_or_else(|| refusal("slot.unknown", slot.to_string()))?;
            let mut hidden = false;
            // #8145: what hangs in this place takes from those whose heads it is too low for the room to lift what
            // lies beside the build: they take what lies nearest the place, while they can.
            let spot = || {
                let ph = tree.handle(plan)?;
                let at = sim::ground::scene::slot_point(tree, ph, slot)?;
                sim::ground::scene::xform_to(tree, ph, gh)
                    .ok()?
                    .point(at)
                    .ok()
            };
            let spot = spot();
            let hangs =
                spot.filter(|at| at.y.saturating_sub(origin.y) >= sim::ground::BODY_HIGH * 1000);
            let under = |m: &&Member| {
                hangs.is_some_and(|at| {
                    at.y.saturating_sub(origin.y) < body_room(c, m.body).high * 1000
                })
            };
            let above = lies_above::on_floors(tree, plan);
            let mut stock: Vec<_> = tree
                .children(gh)
                .unwrap_or(&[])
                .iter()
                .chain(&above)
                .filter_map(|h| {
                    let n = tree.node(*h)?;
                    let k = plain(n.kind().as_str());
                    if n.slot().is_some() || !allowed.contains(k) || claims.contains(&n.id()) {
                        return None;
                    }
                    // #9185: no part whose crew's place for it is kept off, while another part will do.
                    if avoid.contains(&(slot, n.id())) {
                        return None;
                    }
                    if no_way.is_some_and(|tried| tried.contains(&n.id())) {
                        return None;
                    }
                    let load = self.loads.get(k)?;
                    // A part already laid at this place needs its raising crew. Check
                    // privacy for everyone we would send, before naming any stock.
                    let up = lies_above(tree, n.id(), (plan, ground));
                    let raise = match up {
                        true => Ok(None),
                        false => self.raise_here(tree, ground, (plan, slot), n.id(), origin),
                    };
                    let geo = raise.as_ref().ok().and_then(Option::as_ref);
                    let takes = step_crew(load, geo);
                    if free
                        .iter()
                        .take(takes as usize)
                        .any(|h| private(tree, plan, n.id(), h.soul))
                    {
                        hidden = true;
                        return None;
                    }
                    let lies = n.place()?.position;
                    let pos = match up {
                        true => sim::ground::scene::xform_to(tree, *h, gh).ok()?.pos,
                        false => lies,
                    };
                    let low = free.iter().take(takes as usize).any(under);
                    let near = if no_way.is_some() {
                        spot
                    } else {
                        hangs.filter(|_| low)
                    };
                    let from = near.unwrap_or(origin);
                    let distance = (i128::from(from.x) - i128::from(pos.x))
                        .unsigned_abs()
                        .pow(2)
                        .saturating_add(
                            (i128::from(from.z) - i128::from(pos.z))
                                .unsigned_abs()
                                .pow(2),
                        );
                    // #9142: the part the crew walks to already stays its choice: nearest is by where the first of
                    // them is, and on its way to one end of a long part another may come to lie nearer.
                    let kept = self.choices.keeps(build, (slot, n.id()), lies, now)
                        || (self.hand_ups.get(&build)).is_some_and(|p| p.is((n.id(), slot)));
                    // #11082: one that the build set down on its way lies where the next would be carried, so of those
                    // that are alike it goes first.
                    let short =
                        spot.is_some_and(|to| self.choices.on_its_way(build, n.id(), pos, to));
                    // After a lay the carry's ordinary goal is over. Prefer stock already
                    // admitted for this raise over a second pickup.
                    // What lies on a floor of the build is fetched down when nothing else will do.
                    let order = (geo.is_none(), up, !kept, !short, distance);
                    Some((order, n.id(), *h, load, takes, raise))
                })
                .collect();
            stock.sort_unstable_by_key(|(d, id, ..)| (*d, *id));
            let (mut picked, mut stood_on, mut blocked) = (None, None, None);
            for one in stock {
                let ((carried, up, ..), part, h, load, ..) = one;
                let who = tree
                    .node(h)
                    .and_then(|n| n.place())
                    .filter(|_| carried && !up)
                    .and_then(|p| {
                        *over
                            .entry(part)
                            .or_insert_with(|| in_way(part, (p.position, p.orientation), load))
                    });
                match who {
                    None => {
                        picked = Some(one);
                        break;
                    }
                    Some((_, true)) => {
                        stood_on.get_or_insert(one);
                    }
                    Some((who, false)) => {
                        blocked.get_or_insert_with(|| crate::assembly::Stated {
                            refusal: part_blocked(tree, &self.closed, who, part, "lifted"),
                            tested: (self.visible_beside(tree, build, who))
                                .then_some(sim::activity::Tested::Body(who)),
                        });
                    }
                }
            }
            let picked = picked.or(stood_on);
            let (_, part, h, load, takes, raise) = picked.ok_or_else(|| {
                blocked.unwrap_or_else(|| {
                    none_loose(slot, passed.map(|said| &said.refusal), hidden).into()
                })
            })?;
            // #6499: a part that stands only while held is not begun by too few to go on from there: everybody would end
            // up holding, with nobody free to build on and no holder able to leave.
            let lies = |place: u64| self.lies_for(&loose, parent.kind(), place, Some(part));
            let ours = |b: Id| members.iter().any(|m| m.body == b);
            let needs = asm.structure().hands_to_brace(tree, plan, slot, lies, ours);
            if let Some(needs) = needs.filter(|n| *n > members.len() as u64) {
                if members.iter().any(|m| private(tree, plan, part, m.soul)) {
                    return Err(refusal("object.private", "").into());
                }
                *yields = true;
                return Err(brace_short(part, needs, members.len()));
            }
            // #11082: nor while all that would brace it waits for somebody who stays: its holders would hold it for good.
            let shut = |place: &u64| {
                let who = asm.passed_over_for(plan, *place);
                who.is_some_and(|who| self.asked_aside.remains_there(build, who))
            };
            let open = |place: u64| lies(place).filter(|_| !shut(&place));
            if needs.is_some()
                && let Some(left) = ready.keys().find(|k| shut(k))
                && let Some(said) = asm.skipped(plan, *left)
                && (asm.structure().hands_to_brace(tree, plan, slot, open, ours)).is_none()
            {
                *yields = true;
                return Err(said.refusal.clone().into());
            }
            // #9142: a part whose place nobody reaches from the ground is taken over by as many on a floor of the
            // build. All of them stand at their places before it is lifted.
            let carry = takes as usize;
            // With too few to do it, as if one of them were as many as it takes: how many that is gets said.
            // The least of them, for whoever is still to come may be no larger, nor less tall than most.
            let first = members.iter().map(|m| m.body);
            let first = first.min_by_key(|m| (hand_up::is_short(b, *m), hand_up::frame_of(c, *m)));
            let most = carry + hand_up::MOST_ABOVE;
            let like_first: Vec<Id> = std::iter::repeat_n(first, most).flatten().collect();
            let who = free.iter().map(|m| m.body);
            let who: Vec<Id> = who.chain(like_first.iter().copied()).take(most).collect();
            let goes = matches!(raise, Ok(None))
                .then(|| self.handed_up(tree, b, (plan, slot), part, (carry, &who)))
                .flatten();
            if goes.is_some()
                && let Some(p) = self.hand_ups.get(&build)
                && let Some(hands) = free.get(..p.count())
                && !hands.iter().any(|m| private(tree, plan, part, m.soul))
            {
                let who: Vec<Id> = hands.iter().map(|m| m.body).collect();
                if let Some(places) = p.places((part, slot), (tree, ground), &who) {
                    return Ok((Some((part, slot)), places));
                }
            }
            // Where nobody takes it over, all who carry it reach it in its place. One that lies on a floor of the build is
            // fetched down first.
            let fetched = lies_above(tree, part, (plan, ground));
            if goes.is_none() && !fetched && matches!(raise, Ok(None)) {
                self.reached(tree, b, (plan, slot, part), carry, (members, free))?;
            }
            let up = match &goes {
                None => Vec::new(),
                Some(g) => {
                    let crew = crew_of(self.entries.get(plain(g.kind())))?;
                    let [[back, _], [front, _]] = carry_places(load, crew.as_ref())?;
                    let ends = (carry, [front, back]);
                    let by = |who: &[Id], n, g: &hand_up::Goes| {
                        self.hand_up((tree, b), (plan, n), g, ends, (who, members), now)
                    };
                    let above = |n, g: &hand_up::Goes| by(&who, n, g);
                    // The outer ones of a row go first, while there is a way into them: past the others there is none.
                    let outer = self.outer_of(tree, plan, &ready, slot).into_iter();
                    let mut outer = outer.filter(|n| {
                        let there = self.handed_up(tree, b, (plan, *n), part, (carry, &who));
                        there.is_some_and(|g| above(*n, &g).is_ok())
                    });
                    if let Some(n) = outer.next() {
                        *yields = true;
                        let first = format!("place {slot} waits for {:?}", [n]);
                        return Err(refusal(WAITS_FOR, first).into());
                    }
                    let got = above(slot, g);
                    // Where they find no place, or one that takes more than they are, as many like the least of them may do
                    // with fewer: with too few for that as well, that is how many it takes, whoever they are.
                    let too_few = |up: usize| carry + up > members.len();
                    let got = match got {
                        Err(None) => by(&like_first, slot, g)
                            .ok()
                            .filter(|up| too_few(up.len()))
                            .ok_or(None),
                        Ok(up) if too_few(up.len()) => Ok(by(&like_first, slot, g)
                            .ok()
                            .filter(|l| l.len() < up.len() && too_few(l.len()))
                            .unwrap_or(up)),
                        got => got,
                    };
                    got.map_err(|in_way| match in_way {
                        Some(who) => part_blocked(tree, &self.closed, who, part, "taken over"),
                        None => {
                            let mut said = format!(
                                "nobody on the ground reaches {} into its place, and no place on the floors here \
                                 serves to take it over from there",
                                show(part)
                            );
                            // Whoever of them does what, for each order of them is asked for: it takes somebody else.
                            let large = |m: &Id| hand_up::is_large(hand_up::frame_of(c, *m));
                            let short = |m: &Id| hand_up::is_short(b, *m);
                            let all = free.iter().map(|m| m.body);
                            let odd: Vec<Id> = all.filter(|m| large(m) || short(m)).take(2).collect();
                            let than = match (odd.iter().any(large), odd.iter().any(short)) {
                                (true, true) => "wider, taller or shorter",
                                (_, true) => "shorter",
                                _ => "wider or taller",
                            };
                            if !odd.is_empty() {
                                let odd = odd.iter().map(|m| seen_as(tree, &self.closed, *m));
                                let odd: Vec<String> = odd.collect();
                                said += &format!(
                                    "; next: one no {than} than most joins, or takes the place of {}",
                                    odd.join(" or ")
                                );
                            }
                            refusal(NOBODY_REACHES, said)
                        }
                    })?
                }
            };
            let takes = takes + up.len() as u64;
            let Some(hands) = free.get(..takes as usize) else {
                // Those who hold up what nothing braces yet get free by this work alone, once nobody else is at any.
                let held = self.hold_up(tree, plan, members);
                let held = if free.len() + held == members.len() {
                    held
                } else {
                    0
                };
                // Keep the same wait as when nobody was free. A changing count of
                // busy workers does not mean the build needs another member.
                if takes + held as u64 <= members.len() as u64 {
                    return Err(missing().into());
                }
                if members.iter().any(|m| private(tree, plan, part, m.soul)) {
                    return Err(refusal("object.private", "").into());
                }
                if !up.is_empty() {
                    self.hand_up_plans.takes_more();
                }
                return Err(crew_short(part, takes, (members.len(), held)));
            };
            if hands.iter().any(|m| private(tree, plan, part, m.soul)) {
                return Err(refusal("object.private", "").into());
            }
            let (hands, _) = hands.split_at(carry);
            asm.goal_admits(tree, &self.rules, plan, slot, Some(part))?;
            if fetched {
                let places =
                    self.fetch_places(tree, (b, now), (build, plan, ground), part, hands)?;
                return Ok((Some((part, slot)), places.ok_or_else(missing)?));
            }
            let n = tree
                .node(h)
                .ok_or_else(|| refusal("part-nowhere", show(part)))?;
            let pose = n
                .place()
                .ok_or_else(|| refusal("part-nowhere", show(part)))?;
            let k = plain(n.kind().as_str());
            let grips = self.grips.get(k).map_or(&[][..], Vec::as_slice);
            let bodies: Vec<_> = hands
                .iter()
                .map(|m| (m.body, body_class(c, m.body)))
                .collect();
            let center = pose
                .orientation
                .rotate(load.middle)
                .and_then(|v| pose.position.plus(v))
                .map_err(|_| invalid_station())?;
            let carry_stations = || {
                stations(
                    load,
                    grips,
                    (pose.position, pose.orientation),
                    &self.entries,
                    n.kind(),
                    &bodies,
                    |across, ends, own| {
                        // #9142: a part handed up is raised beside its place. Both stand on its line: off it, on either
                        // side, one of them would have to stand under the build.
                        if goes.is_some() {
                            return Some([[ends[1], 0], [ends[0], 0]]);
                        }
                        let ph = tree.handle(plan)?;
                        let turn = asm
                            .seating_turn(
                                n.kind().as_str(),
                                parent.kind().as_str(),
                                Some(slot),
                                pose.orientation,
                                parent.place()?.orientation,
                            )
                            .ok()?;
                        let at = sim::ground::scene::slot_point(tree, ph, slot)?;
                        let center = at.plus(turn.rotate(load.middle).ok()?).ok()?;
                        let axis = load.lies_along(turn).ok()??;
                        // Over every carrier's head, or under every foot: no side is preferred (#8145: each head
                        // where it is).
                        let rooms = [0, 1].map(|i: usize| body_room(c, bodies[i].0));
                        let span = [
                            center.y.checked_sub(load.half.y)?,
                            center.y.checked_add(load.half.y)?,
                        ];
                        if !rooms.iter().any(|r| r.at_height(0, span)) {
                            return None;
                        }
                        let solids = sim::ground::scene::solids_under(tree, ph, ph).ok()?;
                        // The one `along` the part each stands at, and its head.
                        let heads = [(ends[1], rooms[0].high), (ends[0], rooms[1].high)];
                        let preferred =
                            open_side(center, axis, load.half_length, across, heads, &solids);
                        let classes = [bodies[0].1, bodies[1].1];
                        let kept = preferred.map(|s| [[ends[1], s], [ends[0], s]]);
                        if classes.iter().all(|s| s.reach_more_mm() == 0) {
                            return kept;
                        }
                        let Some(contacts) = end_contacts(load) else {
                            return kept;
                        };
                        let Ok(world) = sim::ground::scene::xform_to(tree, ph, gh) else {
                            return kept;
                        };
                        let to = replica::pose::Frame {
                            node: plan,
                            slot: Some(slot),
                        };
                        let Ok(boxes) =
                            sim::ground::scene::site_boxes(tree, ph, part, to, Vec3::ZERO, turn)
                        else {
                            return kept;
                        };
                        let clear = |i: usize, place: [i64; 2]| {
                            let [dx, dz] = Load::stand_at([0, 0], axis, place);
                            let Ok(p) = Vec3::new(center.x, 0, center.z).plus(Vec3::new(dx, 0, dz))
                            else {
                                return false;
                            };
                            if check_delta(center, p).is_err() {
                                return false;
                            }
                            let room = rooms[i];
                            if boxes.iter().chain(&solids).any(|s| {
                                room.at_height(0, [s.y0, s.y1])
                                    && sim::ground::cut_round(&s.ring, [p.x, p.z], room.radius)
                            }) {
                                return false;
                            }
                            let Ok(at) = world.point(p) else {
                                return false;
                            };
                            members
                                .iter()
                                .filter(|m| self.activities.holder(m.body).is_some())
                                .all(|m| {
                                    stands(c, m.body).is_ok_and(|(g, feet)| {
                                        g != ground
                                            || (check_delta(feet, at).is_ok()
                                                && apart(feet, at)
                                                    >= classes[i].apart_mm(body_class(c, m.body))
                                                        * 1000)
                                    })
                                })
                        };
                        let pair = (contacts, ends, classes);
                        working_side(pair, (across, own), preferred, clear)
                    },
                )
            };
            let stations = match raise? {
                Some(geo) => {
                    raise::check_sides(&bodies)?;
                    raise::crew_places(&geo, grips, part, &bodies)?
                }
                None => carry_stations()?,
            };
            let mut places = hands
                .iter()
                .zip(stations)
                .map(|(m, point)| {
                    match stands(c, m.body) {
                        Ok((floor, feet)) if floor == ground => check_delta(feet, point)?,
                        // #9142: up on the build, or on the ladder there: its walk leads it down.
                        Ok((floor, _)) if on_build(tree, plan, floor) => {}
                        _ if c.carried(m.body) => {}
                        Ok(_) => return Err(missing()),
                        Err(r) => return Err(r),
                    }
                    check_delta(center, point)?;
                    let face =
                        sim::activity::carry::yaw_toward([center.x - point.x, center.z - point.z])?;
                    Ok((ground, point, face))
                })
                .collect::<R<Stations>>()?;
            places.extend(up);
            Ok((Some((part, slot)), places))
        };
        // #9142: what some go up for is gone on with: another place open again does not call them down.
        if let Some(slot) = self.hand_ups.get(&build).map(hand_up::Planned::slot)
            && ready.get(&slot).is_some_and(Vec::is_empty)
            && let Ok(work) = pick(false, slot, &mut false)
        {
            return Ok(work);
        }
        let mut next = Self::select_candidate(&ready, |slot, yields| pick(false, slot, yields));
        if next.is_err() && ready.keys().any(|&slot| asm.stepped(plan, slot)) {
            next = Self::select_candidate(&ready, |slot, yields| pick(true, slot, yields));
        }
        // #11574: with nothing else to begin, the build's own part that lies in the way of one of them is taken aside.
        next.or_else(|why| {
            let own = self.own_in_the_way(tree, (plan, &ready), &loose, now);
            let work = own.and_then(|own| {
                self.takes_aside(tree, c, ground, own, free)
                    .filter(|(lies, ..)| in_way(own.1, lies.0, lies.1).is_none_or(|w| w.1))
            });
            work.map(|(_, work)| work).ok_or(why)
        })
    }

    /// #9142: whether each of the first `carry` of `free` reaches `part` in place `slot` of `plan`, from the ground. Nobody is
    /// sent to one over their reach: others who are free are asked for then, else the build waits for them, and with too
    /// few among its `members` it says so before anything is lifted.
    fn reached(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (plan, slot, part): (Id, u64, Id),
        carry: usize,
        (members, free): (&[Member], &[&Member]),
    ) -> Result<(), crate::assembly::Stated> {
        let Some(high) = self.held_at(tree, (plan, slot), part) else {
            return Ok(());
        };
        let reaches = |m: &Member| b.slots.reach_of(m.body) >= high;
        // With too few of them at all, that is what the build says.
        if free.iter().take(carry).all(|m| reaches(m)) || members.len() < carry {
            return Ok(());
        }
        let those: Vec<Member> = members.iter().filter(|m| reaches(m)).cloned().collect();
        let ready = free.iter().filter(|m| reaches(m)).count();
        if ready >= carry {
            self.hand_up_plans.asks_for_taller();
        }
        // Those who hold up what nothing braces yet are waited for as long as somebody else is at work ([`crew_short`]).
        let held = self.hold_up(tree, plan, &those);
        let held = if ready + held == those.len() { held } else { 0 };
        if ready >= carry || carry + held <= those.len() {
            return Err(refusal(CREW_MISSING, "waiting for the required members").into());
        }
        Err(over_reach(part, (high, carry), (those.len(), held)))
    }

    /// #9142: the orders to ask `free` in for a part that those who come first find no way to hand up or down, or that
    /// takes more than they are, each as places in it; and how each of them comes in line. Who fits where it is raised,
    /// and who above, is not alike for a wide, a tall or a short one. None where no such part was asked for, or where no
    /// order was better a moment ago.
    fn other_orders(
        &self,
        b: &crate::bodies::Bodies,
        plan: Id,
        free: &[&Member],
        now: Micros,
    ) -> Option<(Vec<hand_up::Asks>, Vec<Vec<usize>>)> {
        // Of those who may go up, the narrowest and then the lowest first, but who reaches less than most after all others.
        let of = |m: &&Member| {
            let short = hand_up::is_short(b, m.body);
            (short, hand_up::frame_of(&b.runner.controller, m.body))
        };
        let all: Vec<hand_up::Asks> = free.iter().map(of).collect();
        let asks =
            self.hand_up_plans.found_none() && self.hand_up_plans.asks_others(plan, &all, now);
        if !asks {
            return None;
        }
        let mut orders = hand_up::orders(&all);
        // Those who reach the highest first, for a place that is over the reach of some.
        if self.hand_up_plans.for_taller() {
            let mut order: Vec<usize> = (0..free.len()).collect();
            order.sort_by_key(|k| std::cmp::Reverse(b.slots.reach_of(free[*k].body)));
            orders.insert(0, order);
        }
        // Others for a place that some had no way to: the least first, and who is shorter than most last.
        if self.hand_up_plans.for_others() {
            orders.sort_by_key(|order| {
                let mut two: Vec<_> = order.iter().take(2).map(|k| all[*k]).collect();
                two.sort_unstable();
                two.reverse();
                two
            });
        }
        Some((all, orders))
    }

    /// #7793, a take-apart's next part and where its crew stands to take it: the last filled place that keeps no
    /// other filled ([`sim::structure::Structure::keeps`]), whose part lies along a line, is carried by two, is no
    /// other crew's and has an origin on this ground. Its two stand at its ends on its own line, as a crew that asks
    /// the unseat itself does. A place passed over does not hide an earlier one; the first reason is kept. #9142: a part
    /// the two do not reach is handed down to them by others on a floor of the build ([`Engine::hand_down`]), who come
    /// after them in the places.
    fn take_stations(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (activity, plan): (Id, Id),
        kind: &Name,
        (members, free): (&[Member], &[&Member]),
        now: Micros,
    ) -> R<Work> {
        // What a crew's part must be clear of in its hands is read anew every few seconds, not on every pass.
        self.take_round
            .retain(|_, (_, _, at)| now - *at <= TAKE_ROUND_KEPT);
        let read = std::cell::Cell::new(None);
        let work = self.take_work(
            tree,
            (b, now),
            (activity, plan),
            kind,
            (members, free),
            &read,
        );
        if let Some((part, fixed)) = read.take() {
            self.take_round.insert(activity, (part, fixed, now));
        }
        work
    }

    /// How far across its own line a crew stands to take `part`, both its carriers alike so it leaves its place
    /// parallel to itself: none at all where it is clear of everything installed in their hands there
    /// ([`sim::activity::carry::turn::stands_clear`]), else the least that is, away from the rest of the build first.
    /// `ends` is where the two stand for one such distance, when both keep clear of the others there and reach.
    /// #11082: where the ground there has no spot for one of them (`stood`), the nearest distance to it where it has one
    /// for both.
    fn take_side(
        &self,
        tree: &Tree,
        (activity, plan): (Id, Id),
        (ground, part, floor): (Id, Id, i64),
        load: &Load,
        (ends, stood): (
            impl Fn(i64) -> Option<(Vec3, Vec3)>,
            impl Fn(Vec3, Vec3) -> bool,
        ),
        read: &std::cell::Cell<Option<(Id, Arc<Fixed>)>>,
    ) -> Option<i64> {
        let kept = self.take_round.get(&activity).filter(|k| k.0 == part);
        let fixed = match kept {
            Some((_, fixed, _)) => fixed.clone(),
            None => {
                let (fixed, _) = installed(tree, &self.loads, ground, part)?;
                let fixed = Arc::new(fixed.seen_from(floor).into_owned());
                read.set(Some((part, fixed.clone())));
                fixed
            }
        };
        let gh = tree.handle(ground)?;
        let middle = sim::ground::scene::xform_to(tree, tree.handle(plan)?, gh)
            .ok()?
            .pos;
        let off =
            |across: i64| ends(across).map_or(0, |(f, k)| apart(f, middle) + apart(k, middle));
        let clear = |across: i64| {
            ends(across).filter(|(f, k)| {
                let at = ([f.x, f.z], [k.x, k.z]);
                sim::activity::carry::turn::stands_clear(load, &fixed, at)
            })
        };
        let least = (0..=5)
            .flat_map(|k: i64| {
                let (a, b) = (k * 100_000, -k * 100_000);
                if off(a) >= off(b) { [a, b] } else { [b, a] }
            })
            .find(|across| clear(*across).is_some())?;
        let mut near = (0..=8).flat_map(|k: i64| [least + k * 50_000, least - k * 50_000]);
        let there = |across: &i64| clear(*across).is_some_and(|(f, k)| stood(f, k));
        Some(near.find(there).unwrap_or(least))
    }

    fn take_work(
        &self,
        tree: &Tree,
        (b, now): (&crate::bodies::Bodies, Micros),
        (activity, plan): (Id, Id),
        kind: &Name,
        (members, free): (&[Member], &[&Member]),
        read: &std::cell::Cell<Option<(Id, Arc<Fixed>)>>,
    ) -> R<Work> {
        let c = &b.runner.controller;
        let missing = || refusal("member.crew-missing", "waiting for the required members");
        let roles = &self
            .kinds
            .iter()
            .find(|k| &k.name == kind)
            .ok_or_else(missing)?
            .roles;
        // By how many they are: one who left may have joined in any place, and the others go on in theirs. Whether they
        // are enough for a part, each part says.
        let least: usize = roles.iter().map(|r| r.least).sum();
        if members.len() < least {
            let more = least - members.len();
            return Err(refusal(
                CREW_MISSING,
                format!(
                    "{least} take it apart together, {} here; next: {more} more join",
                    members.len()
                ),
            ));
        }
        // #9142: the plan's own ground while one of them stands there or on the build, all of them maybe: from there
        // they are asked down.
        let site = tree.handle(plan).and_then(|h| tree.node(h)?.parent());
        let on = |m: &Member| stands(c, m.body).map(|(on, _)| on);
        let all = || free.iter().copied().chain(members);
        let there = |site: Id, on: Id| on == site || on_build(tree, plan, on);
        let below = site.filter(|site| all().any(|m| on(m).is_ok_and(|on| there(*site, on))));
        let one = free.first().copied().or(members.first());
        let ground = match below {
            Some(site) => site,
            None => on(one.ok_or_else(missing)?)?,
        };
        // The wait is read on the parent. Check everyone who could read it before naming
        // the plan or a part, including the case where a standing part needs holders.
        let visible = |part| {
            if members
                .iter()
                .any(|m| replica::who_may::private_to(tree, part, m.soul).is_some())
            {
                Err(refusal("object.private", ""))
            } else {
                Ok(())
            }
        };
        visible(plan)?;
        let unread = || refusal("member.plan-unread", show(plan));
        let gh = tree.handle(ground).ok_or_else(missing)?;
        let asm = self
            .asm
            .as_ref()
            .ok_or_else(|| refusal("seating-off", "no part rule"))?;
        let keeps = asm.structure().keeps(tree, plan).ok_or_else(unread)?;
        let claims: BTreeSet<_> = self
            .activities
            .ids()
            .into_iter()
            .filter(|&a| member_parent(tree, a).is_some())
            .filter_map(|a| named_load(tree, a))
            .collect();
        let strangers: Vec<(Vec3, replica::kinds::sizes::Size)> = (c.bodies())
            .filter(|m| m.pose.frame.node == ground && m.linear == Vec3::ZERO)
            .filter(|m| !members.iter().any(|o| o.body == m.id))
            .map(|m| (m.pose.position, body_class(c, m.id)))
            .collect();
        let filled = || keeps.keys().copied();
        let of = (activity, plan, ground);
        let mut stays = self.stays_for(tree, c, of, filled(), &BTreeMap::new());
        // #11082: what somebody who keeps their place is in the way of, each with who that is; and what stays because of
        // them besides.
        let blocks = std::cell::RefCell::new(BTreeMap::new());
        let waits_too = std::cell::RefCell::new(BTreeSet::new());
        // Which parts are looked at, whether somebody from outside is waited for, and whether what is low may be in the way
        // of what is above it.
        let pass = std::cell::Cell::new(TakePass::Untried);
        let (waits_for_one, in_their_way) =
            (std::cell::Cell::new(false), std::cell::Cell::new(false));
        // #11640: whether a crew of this take-apart was refused the part in a place, and all is still as it was then.
        let tried = |stays: &BTreeMap<u64, Refusal>, slot: &u64| {
            let at = |id| c.body(id).map(|m| m.pose.position);
            let was = self.takes_tried.get(&(plan, *slot));
            let part = crate::assembly::in_slot(tree, plan, *slot);
            let waits = stays.contains_key(slot) || part.is_some_and(|p| claims.contains(&p));
            was.is_some_and(|t| t.same((activity, waits), keeps.keys().copied(), at))
        };
        let consider = |stays: &BTreeMap<u64, Refusal>, slot: u64| -> R<Work> {
            let part = crate::assembly::in_slot(tree, plan, slot).ok_or_else(unread)?;
            visible(part)?;
            let ph = tree.handle(part).ok_or_else(unread)?;
            let n = tree.node(ph).ok_or_else(unread)?;
            if claims.contains(&part) {
                return Err(refusal("member.part-assigned", show(part)));
            }
            let load = self
                .loads
                .get(plain(n.kind().as_str()))
                .ok_or_else(|| refusal("member.part-not-carried", show(part)))?;
            if !sim::activity::carry::origin(tree, part)
                .is_some_and(|o| o.frame.node == ground && o.frame.slot.is_none())
            {
                return Err(refusal(
                    "member.origin-missing",
                    format!("{} has no place on this ground it lay at", show(part)),
                ));
            }
            // #11082: taken from under nobody who is up there. Said before a crew goes there: it takes another meanwhile.
            if let Some(why) = stays.get(&slot) {
                return Err(why.clone());
            }
            if asm.structure().stands(n.kind().as_str()) {
                return self.stand_down_stations(
                    tree,
                    c,
                    (activity, plan),
                    (ground, part, slot),
                    free,
                );
            }
            let above = self.needs_floor_of(tree, (plan, ground), slot, (&keeps, stays));
            if let Some(above) = above {
                if stays.contains_key(&above) {
                    waits_too.borrow_mut().insert(slot);
                }
                return Err(refusal(
                    FLOOR_NEEDED,
                    format!(
                        "place {slot} holds the floor that place {above} above it is taken out from"
                    ),
                ));
            }
            // #11082: nor before one higher up that would have to hold the build up without it. #11640: unless that one, or
            // what it holds up, was tried, and so was all else that could come out: this one may be in their way.
            let above = (self.held_by_one_above(tree, (plan, ground), slot, &keeps)).filter(|k| {
                let held = || {
                    keeps
                        .get(k)
                        .is_some_and(|on| on.iter().any(|o| tried(stays, o)))
                };
                let was = !stays.contains_key(k) && (tried(stays, k) || held());
                in_their_way.set(in_their_way.get() || was);
                !(was && pass.get() == TakePass::Low)
            });
            if let Some(above) = above {
                if stays.contains_key(&above) {
                    waits_too.borrow_mut().insert(slot);
                }
                return Err(refusal(
                    BRACE_NEEDED,
                    format!("without place {slot}, place {above} above it could not come out"),
                ));
            }
            // #9142: one that nobody reaches from the ground is handed down to them from a floor of the build. With too
            // few to do it, as if one of them were as many as it takes: how many that is gets said, as a build says it.
            let least = members.iter().map(|m| m.body);
            let least = least.min_by_key(|m| (hand_up::is_short(b, *m), hand_up::frame_of(c, *m)));
            let most = 2 + hand_up::MOST_ABOVE;
            let who = free.iter().map(|m| m.body);
            let who: Vec<Id> = who
                .chain(std::iter::repeat_n(least, most).flatten())
                .take(most.max(free.len()))
                .collect();
            if load.crew == 2
                && let Some(goes) = self.handed_down(tree, b, (plan, slot), part, (2, &who))
            {
                // #11082: whoever comes down goes first: at the ladder's head the builders would shut each other's way.
                if let Some(who) = self.comes_down(tree, b, of) {
                    let said = |shown: String| {
                        let part = show(part);
                        format!(
                            "{shown} comes down first, then those who hand {part} down go up. The builders have nothing to do for this."
                        )
                    };
                    let name = "member.lets-pass";
                    let why = crate::assembly::in_the_way(name, tree, &self.closed, who, said);
                    return Err(why.refusal);
                }
                let count = self.hand_ups.get(&activity).map(hand_up::Planned::count);
                if let Some(planned) = self.hand_ups.get(&activity)
                    && let Some(who) = count.and_then(|n| who.get(..n))
                    && let Some(places) = planned.places((part, slot), (tree, ground), who)
                {
                    return Ok((Some((part, slot)), places));
                }
                // Where its crew stands with it in hand, as one that hands it up does: nearer than for one that lies.
                let crew = crew_of(self.entries.get(plain(goes.kind())))?;
                let [[back, _], [front, _]] = carry_places(load, crew.as_ref())?;
                let ends = (2, [front, back]);
                let got =
                    self.hand_down((tree, b), (plan, slot), &goes, ends, (&who, members), now);
                let places = got.map_err(|in_way| match in_way {
                    Some(who) => {
                        if self.asked_aside.keeps_there(activity, who, now) {
                            blocks.borrow_mut().insert(slot, who);
                        }
                        let said = |shown: String| {
                            let part = show(part);
                            let told = self.asked_aside.told(activity, who, &shown);
                            format!(
                                "{shown} stands where {part} would be handed down from.{told} Next, {shown} makes room."
                            )
                        };
                        let name = "member.part-blocked";
                        crate::assembly::in_the_way(name, tree, &self.closed, who, said).refusal
                    }
                    None => refusal(
                        NOBODY_REACHES,
                        format!(
                            "nobody on the ground reaches {} in its place, and no place on the floors here serves to \
                             hand it down from",
                            show(part)
                        ),
                    ),
                })?;
                if places.len() > free.len() {
                    self.hand_up_plans.takes_more();
                    return Err(too_few_free(part, places.len() as u64, free.len()));
                }
                return Ok((Some((part, slot)), places));
            }
            let hands = free
                .get(..load.crew as usize)
                .ok_or_else(|| too_few_free(part, load.crew, free.len()))?;
            if hands.len() != 2 {
                return Err(refusal(
                    "member.part-by-more",
                    format!(
                        "{} is carried by {}: not taken down yet",
                        show(part),
                        hands.len()
                    ),
                ));
            }
            self.reached(tree, b, (plan, slot, part), hands.len(), (members, free))
                .map_err(|said| said.refusal)?;
            let world = sim::ground::scene::xform_to(tree, ph, gh).map_err(|_| unread())?;
            // #11082: it comes straight down, over nobody. In its crew's hands it would hang there; in its place it is held.
            if let Some(who) = self.stands_beneath(c, (activity, ground), load, &world) {
                if self.asked_aside.keeps_there(activity, who, now) {
                    waits_too.borrow_mut().insert(slot);
                }
                let said = |shown: String| {
                    let (part, told) = (show(part), self.asked_aside.told(activity, who, &shown));
                    format!(
                        "{part} stays while {shown} stands where it comes down.{told} Next, {shown} steps aside."
                    )
                };
                let why = crate::assembly::in_the_way(STOOD_UNDER, tree, &self.closed, who, said);
                return Err(why.refusal);
            }
            let center = world.point(load.middle).map_err(|_| invalid_station())?;
            let Some(axis) = load.lies_along(world.rot)? else {
                return Err(invalid_station());
            };
            let [back, front] = load.places();
            // Where a member that holds a part stands too near a place, nobody else stands there.
            let clear = |m: &Member, p: Vec3| {
                let size = body_class(c, m.body);
                members
                    .iter()
                    .filter(|o| self.activities.holder(o.body).is_some())
                    .all(|o| {
                        stands(c, o.body).is_ok_and(|(g, at)| {
                            g != ground
                                || apart(at, p) >= size.apart_mm(body_class(c, o.body)) * 1000
                        })
                    })
            };
            let at = |along: i64, across: i64, y: i64| {
                let [x, z] = Load::stand_at([center.x, center.z], axis, [along, across]);
                Vec3::new(x, y, z)
            };
            // Never beyond a grip's reach of its own grip on the plan, as a take asks.
            let reaches =
                |grip: i64, p: Vec3| apart(at(grip, 0, p.y), p) <= sim::activity::carry::GRIP_REACH;
            // #11082: nor where anybody outside the build does, as long as there is a place where they still reach their grips
            // wherever by it their walks end. With none they go to the one that is taken, and say who is there.
            let surely = |grip: i64, p: Vec3| {
                let ends = apart(at(grip, 0, p.y), p) + skills::route::AT_SPOT;
                ends <= sim::activity::carry::GRIP_REACH
            };
            let free = |m: &Member, grip: i64, p: Vec3, all: bool| {
                let size = body_class(c, m.body);
                let room = |o: &(Vec3, replica::kinds::sizes::Size)| size.apart_mm(o.1) * 1000;
                let beside = || strangers.iter().all(|o| apart(o.0, p) >= room(o));
                clear(m, p)
                    && match all {
                        true => beside() && surely(grip, p),
                        false => reaches(grip, p),
                    }
            };
            let ends = [(front, load.grips[1]), (back, load.grips[0])];
            // #9142: one who is up on the build still, or on its ladder, is led down to its place.
            let feet_of = |m: &Member| -> R<Vec3> {
                match stands(c, m.body) {
                    Ok((floor, feet)) if floor == ground => Ok(feet),
                    Ok((floor, _)) if !on_build(tree, plan, floor) => Err(missing()),
                    Err(r) if !c.carried(m.body) => Err(r),
                    _ => {
                        let at = tree.handle(plan).and_then(|h| tree.node(h)?.place());
                        let level = at.ok_or_else(unread)?.position.y;
                        Ok(Vec3::new(center.x, level, center.z))
                    }
                }
            };
            let level = feet_of(hands[0])?.y;
            let both = |across: i64, all: bool| {
                let [f, k] = [0, 1].map(|i| {
                    let (along, grip) = ends[i];
                    let p = at(along, across, level);
                    free(hands[i], grip, p, all).then_some(p)
                });
                f.zip(k)
            };
            // #11082: whether one can stand there: a walk to any other place ends beside it, out of reach.
            let spot = |k: usize, p: Vec3| {
                let spot = |o| b.town.walk_spot(o, ground, p);
                surely(ends[k].1, p)
                    && c.body(hands[k].body).is_none_or(|o| {
                        spot(o).is_some_and(|q| apart(p, q) <= skills::route::AT_SPOT)
                    })
            };
            // Whether a walk there ends within reach of its grip, wherever by it that is.
            let arrives = |k: usize, p: Vec3| {
                let spot = |o| b.town.walk_spot(o, ground, p);
                let grip = at(ends[k].1, 0, p.y);
                let near = |q: Vec3| apart(grip, q) <= sim::activity::carry::GRIP_REACH;
                (c.body(hands[k].body)).is_none_or(|o| spot(o).is_some_and(near))
            };
            let side = |all: bool| {
                self.take_side(
                    tree,
                    (activity, plan),
                    (ground, part, level),
                    load,
                    (
                        |across| {
                            both(across, all).filter(|(f, k)| arrives(0, *f) && arrives(1, *k))
                        },
                        |f, k| spot(0, f) && spot(1, k),
                    ),
                    read,
                )
            };
            // Beside whoever stands there only where both can: a walk to any other place there ends out of reach.
            let both_stand = |across: &i64| {
                let ends = both(*across, true);
                ends.is_some_and(|(f, k)| spot(0, f) && spot(1, k))
            };
            let side = side(true).filter(both_stand).or_else(|| side(false));
            let places = (0..)
                .zip(hands)
                .zip(ends)
                .map(|((i, m), (along, grip))| {
                    let feet = feet_of(m)?;
                    // At its end on the part's own line, or both as far beside it; where neither will do, each at the
                    // nearest place across the line that is clear of who holds a part, within a step.
                    let across = |across: i64| at(along, across, feet.y);
                    let own = across(0);
                    let beside = |all: bool| {
                        let steps = (1..=5).flat_map(|k| [k * 100_000, -k * 100_000]);
                        let shut = !free(m, grip, own, all);
                        let ends = |p: &Vec3| if all { spot(i, *p) } else { arrives(i, *p) };
                        let stands = |p: &Vec3| free(m, grip, *p, all) && ends(p);
                        (steps.map(across)).find(|p| shut && stands(p))
                    };
                    // #11082: where one who holds a part stands on it, or the ground has no place there, nobody goes while
                    // there is another part to take, or somebody from outside to wait for.
                    let may =
                        |p: &Vec3| pass.get() == TakePass::Anyhow || clear(m, *p) && arrives(i, *p);
                    let there = || Some(own).filter(may);
                    let point = match side {
                        Some(side) => Some(across(side)),
                        None => (beside(true).or_else(|| beside(false))).or_else(there),
                    };
                    let point = point.ok_or_else(|| {
                        let (who, part) = (show(m.body), show(part));
                        refusal(
                            NO_PLACE_BESIDE,
                            format!(
                                "{who} has no place on the ground within reach of its end of {part}"
                            ),
                        )
                    })?;
                    check_delta(feet, point)?;
                    let face =
                        sim::activity::carry::yaw_toward([center.x - point.x, center.z - point.z])?;
                    Ok((ground, point, face))
                })
                .collect::<R<_>>()?;
            Ok((Some((part, slot)), places))
        };
        // #11082: a part whose working place somebody keeps a member off is left for another one while they stand there.
        let kept_from = |work: &Work| {
            let off = self.stations_off.get(&activity)?;
            (free.iter().zip(&work.1)).find_map(|(m, (node, at, _))| {
                let here = |s: &&StationOff| {
                    (s.node, s.at) == (*node, *at)
                        && s.kept.by.is_some_and(|w| !w.member)
                        && s.shuts(Some(m.body))
                        && !s.kept.due(now)
                };
                Some(off.iter().find(here)?.said.clone())
            })
        };
        let consider = |stays: &BTreeMap<u64, Refusal>, slot: u64| -> R<Work> {
            // #11640: one that was tried comes after those that were not, and after what may be in its way.
            if tried(stays, &slot) && matches!(pass.get(), TakePass::Untried | TakePass::Low) {
                let part = crate::assembly::in_slot(tree, plan, slot).ok_or_else(unread)?;
                visible(part)?;
                return Err(refusal(
                    PART_TRIED,
                    format!("{} was tried, and nothing has come out since", show(part)),
                ));
            }
            // #11082: and one that a crew was refused for a minute.
            if let Some(left) = self
                .takes_left
                .get(&(plan, slot))
                .filter(|l| l.up.is_none())
            {
                return Err(left.why.clone());
            }
            let work = consider(stays, slot)?;
            match kept_from(&work) {
                Some(said) => {
                    waits_for_one.set(true);
                    Err(said)
                }
                None => Ok(work),
            }
        };
        // While somebody who holds a part waits to leave, only that part comes out, and first what hangs in it.
        let only = self.goes_on_with(activity);
        // #11082: once more where somebody keeps a place that a part is handed down from: it stays like what they stand
        // on, with all that bears it, and the rest goes on without it.
        let mut again = false;
        let mut seen = TakesSeen::default();
        let waiting = loop {
            let mut waiting = None;
            waits_too.take();
            for (&slot, kept) in keeps.iter().rev() {
                if kept.is_empty() && only.is_none_or(|o| o.contains(&slot)) {
                    match consider(&stays, slot) {
                        Ok(job) => return Ok(job),
                        Err(r) => {
                            seen.refused(r.name);
                            waiting.get_or_insert(r);
                        }
                    }
                }
            }
            let kept = blocks.take();
            if again || kept.is_empty() {
                seen.tried = keeps.keys().any(|k| tried(&stays, k));
                seen.in_their_way |= in_their_way.get();
                seen.outsider |= waits_for_one.get();
                let Some(next) = pass.get().after(&seen) else {
                    break waiting;
                };
                pass.set(next);
                continue;
            }
            again = true;
            seen = TakesSeen::default();
            in_their_way.set(false);
            stays = self.stays_for(tree, c, of, filled(), &kept);
        };
        let waits_too = waits_too.take();
        // #11082: where all that could come out stays for somebody up there, a standing part that holds none of it up is
        // held all the same, so that what braces it comes out, and then it does.
        let all_stay = waiting.is_some()
            && only.is_none()
            && (keeps.iter()).all(|(slot, kept)| {
                !kept.is_empty() || stays.contains_key(slot) || waits_too.contains(slot)
            });
        let (slot, kept) = match (&waiting, keeps.iter().next_back()) {
            (Some(r), _) if !all_stay => return Err(r.clone()),
            (_, None) => return Ok((None, vec![])),
            (_, Some(last)) => last,
        };
        // Every filled place keeps another up: a part that stands and is held by fewer than hold it gets its holders,
        // two of the free members beside it, one at each end of it. Held, it no longer needs the parts that brace it.
        let kept_up = || {
            refusal(
                "member.part-kept",
                format!("place {slot} keeps {kept:?} up"),
            )
        };
        for (&slot, holds_up) in keeps.iter().rev() {
            if stays.contains_key(&slot) || holds_up.iter().any(|k| stays.contains_key(k)) {
                continue;
            }
            let Some(part) = crate::assembly::in_slot(tree, plan, slot) else {
                continue;
            };
            let Some(n) = tree.handle(part).and_then(|h| tree.node(h)) else {
                continue;
            };
            let k = n.kind().as_str();
            if !asm.structure().stands(k) {
                continue;
            }
            visible(part)?;
            let (held, formed) = self.member_holders(tree, activity, part);
            if held >= self.hold_count(k) {
                continue;
            }
            if formed {
                return Err(refusal(
                    "member.holder-missing",
                    format!("{} is held by {held}", show(part)),
                ));
            }
            let hands = free.get(..2).ok_or_else(missing)?;
            let places = self.holder_places(tree, c, (ground, plan), (part, slot), hands, None)?;
            return Ok((Some((part, slot)), places));
        }
        Err(waiting.unwrap_or_else(kept_up))
    }

    /// #11082: the first place of `keeps` higher up than `slot` whose part would have to hold the build up for good once
    /// the part in `slot` is out: it comes out first, with all that it holds.
    fn held_by_one_above(
        &self,
        tree: &Tree,
        (plan, ground): (Id, Id),
        slot: u64,
        keeps: &BTreeMap<u64, Vec<u64>>,
    ) -> Option<u64> {
        let gh = tree.handle(ground)?;
        let height = |k: u64| {
            let h = tree.handle(crate::assembly::in_slot(tree, plan, k)?)?;
            Some(sim::ground::scene::xform_to(tree, h, gh).ok()?.pos.y)
        };
        let from = height(slot)? + sim::ground::STEP * 1000;
        let mut above: Vec<(i64, u64)> = (keeps.keys())
            .filter_map(|k| Some((height(*k)?, *k)))
            .filter(|(y, _)| *y > from)
            .collect();
        above.sort_unstable_by(|a, b| b.cmp(a));
        let above: Vec<u64> = above.into_iter().map(|(_, k)| k).collect();
        let structure = self.asm.as_ref()?.structure();
        structure.leaves_to(tree, plan, slot, &above)
    }

    /// #9142: a filled place of `keeps` above the floors that the part in place `slot` holds: while there is one, that
    /// part stays, for what is above is taken out from there. By the underside: what goes past a floor from below it is
    /// not above it. #11082: nor does it wait for one that `stays` for somebody, and lies over another floor and not over
    /// this one: it comes out from that one once they have gone.
    fn needs_floor_of(
        &self,
        tree: &Tree,
        (plan, ground): (Id, Id),
        slot: u64,
        (keeps, stays): (&BTreeMap<u64, Vec<u64>>, &BTreeMap<u64, Refusal>),
    ) -> Option<u64> {
        let part = crate::assembly::in_slot(tree, plan, slot)?;
        let floors = sim::ground::scene::floors_held(tree, part, ground);
        let low = floors.iter().map(|f| f.y).min()?;
        let gh = tree.handle(ground)?;
        let elsewhere = |k: u64| {
            let h = tree.handle(crate::assembly::in_slot(tree, plan, k)?)?;
            let load = self.loads.get(plain(tree.node(h)?.kind().as_str()))?;
            let x = sim::ground::scene::xform_to(tree, h, gh).ok()?;
            let ([a, z], _) = middle_of_lay(&own_outline(load, &x)?);
            let along = |n: i64| [a.x + (z.x - a.x) / 10 * n, a.z + (z.z - a.z) / 10 * n];
            let over = |floors: &[sim::ground::scene::Surface]| {
                (floors.iter().filter(|f| f.y < x.pos.y)).any(|f| {
                    let on = |[px, pz]: [i64; 2]| Vec3::new(px, f.y, pz);
                    let mut points = (0..=10).map(|n| on(along(n)));
                    points.any(|p| sim::ground::scene::stood_on(std::slice::from_ref(f), p, 0))
                })
            };
            let others = keeps.keys().filter(|o| **o != slot && **o != k);
            let mut others = others.filter_map(|o| crate::assembly::in_slot(tree, plan, *o));
            let floors_of = |id: Id| sim::ground::scene::floors_held(tree, id, ground);
            Some(!over(&floors) && others.any(|id| over(&floors_of(id))))
        };
        keeps.keys().copied().filter(|k| *k != slot).find(|k| {
            let under = || {
                let h = tree.handle(crate::assembly::in_slot(tree, plan, *k)?)?;
                let load = self.loads.get(plain(tree.node(h)?.kind().as_str()))?;
                let x = sim::ground::scene::xform_to(tree, h, gh).ok()?;
                let half = load.half;
                let sides = [
                    Vec3::new(half.x, 0, 0),
                    Vec3::new(0, half.y, 0),
                    Vec3::new(0, 0, half.z),
                ];
                let mut low = x.point(load.middle).ok()?.y;
                for side in sides {
                    low -= x.rot.rotate(side).ok()?.y.abs();
                }
                Some(low)
            };
            under().is_some_and(|y| y > low + sim::ground::STEP * 1000)
                && !(stays.contains_key(k) && elsewhere(*k).unwrap_or(false))
        })
    }

    /// Where `hands` stand on `ground` to hold `part`, standing in place `slot` of `plan`: one at each end of it, or
    /// with one end held already (`held`, the sign of that end along the part's own x) at the other alone.
    fn holder_places(
        &self,
        tree: &Tree,
        c: &Controller,
        (ground, plan): (Id, Id),
        (part, slot): (Id, u64),
        hands: &[&Member],
        held: Option<i64>,
    ) -> R<Vec<(Id, Vec3, Quat)>> {
        let missing = || refusal("member.crew-missing", "waiting for the required members");
        let unread = || refusal("member.plan-unread", show(plan));
        let asm = self
            .asm
            .as_ref()
            .ok_or_else(|| refusal("seating-off", "no part rule"))?;
        let gh = tree.handle(ground).ok_or_else(missing)?;
        let ph = tree.handle(part).ok_or_else(unread)?;
        let node = tree.node(ph).ok_or_else(unread)?;
        let k = node.kind().as_str();
        let half = self.loads.get(plain(k)).ok_or_else(unread)?.half;
        let world = sim::ground::scene::xform_to(tree, ph, gh).map_err(|_| unread())?;
        let plan_h = tree.handle(plan).ok_or_else(unread)?;
        let plan_node = tree.node(plan_h).ok_or_else(unread)?;
        let pk = plan_node.kind().as_str();
        let interchangeable = self.hold_count(k) == 1
            && asm.symmetric.contains(plain(k))
            && self
                .entries
                .get(plain(k))
                .is_some_and(|e| e.get("crew").and_then(|c| c.get("hold_mm")).is_none())
            && self
                .entries
                .get(plain(pk))
                .and_then(|e| e.get("slots"))
                .and_then(Json::obj)
                .and_then(|s| s.get(usize::try_from(slot.checked_sub(1)?).ok()?))
                .is_some_and(|(_, entry)| entry.get("approach_mdeg").is_none());
        let ends = match held {
            Some(side) => vec![-side],
            None if interchangeable => {
                let turn = crate::assembly::slot_turn(&asm.slot_turns, pk, slot)?;
                let part = sim::ground::scene::xform_to(tree, ph, plan_h).map_err(|_| unread())?;
                holder_ends(interchangeable, turn, part.rot).to_vec()
            }
            None => vec![-1, 1],
        };
        hands
            .iter()
            .zip(ends)
            .map(|(m, side)| {
                let (floor, feet) = stands(c, m.body)?;
                if floor != ground {
                    return Err(missing());
                }
                let hands = grips::HOLD_HANDS.map(|y| Vec3::new(side * half.x, y, 0));
                let hold = grips::Hold {
                    body: m.body,
                    grip: String::new(),
                    at: hands[0],
                    hands,
                };
                let p = grips::stance_for(&hold, body_class(c, m.body))
                    .and_then(|(at, _)| world.point(at).ok())
                    .ok_or_else(invalid_station)?;
                let point = Vec3::new(p.x, feet.y, p.z);
                check_delta(feet, point)?;
                let face = sim::activity::carry::yaw_toward([
                    world.pos.x - point.x,
                    world.pos.z - point.z,
                ])?;
                Ok((ground, point, face))
            })
            .collect()
    }

    /// How many take `part`, which stands, out of its place: as many as its entry says turn it, else carry it.
    fn standing_crew(&self, tree: &Tree, part: Id) -> Option<usize> {
        let node = tree.node(tree.handle(part)?)?;
        let kind = plain(node.kind().as_str());
        Some(match self.raise_specs.get(kind) {
            Some(spec) => (spec.crew as usize).max(2),
            None => self.loads.get(kind)?.crew as usize,
        })
    }

    /// #7794: the crew of take-apart `activity` formed on `part`, and the hands it has on it.
    fn holding_crew(&self, tree: &Tree, activity: Id, part: Id) -> Option<(Id, Vec<grips::Hold>)> {
        self.activities.ids().into_iter().find_map(|a| {
            let on = tree.node(tree.handle(a)?)?.parent();
            if member_parent(tree, a) != Some(activity) || on != Some(part) {
                return None;
            }
            let held = holds_on(tree, a).filter(|h| h.load == part && h.phase == grips::HELD);
            Some((a, held.map_or(vec![], |h| h.holds)))
        })
    }

    /// #7794: `part` stands in place `slot` and keeps no other up any more: those who hold it take it out. Two take
    /// hold of one nobody holds; one held by too few to turn it (or to carry it, where nothing turns it) is given
    /// another at its other end, and then as many more as turn it (#9142); held by enough, no place is asked and it is
    /// their work.
    fn stand_down_stations(
        &self,
        tree: &Tree,
        c: &Controller,
        (activity, plan): (Id, Id),
        (ground, part, slot): (Id, Id, u64),
        free: &[&Member],
    ) -> R<Work> {
        let needs = self.standing_crew(tree, part).ok_or_else(invalid_station)?;
        let node = tree.handle(part).and_then(|h| tree.node(h));
        let turned = |k: &str| self.raise_specs.contains_key(plain(k));
        if needs > 2 && !node.is_some_and(|n| turned(n.kind().as_str())) {
            let part = show(part);
            return Err(refusal(
                "member.part-by-more",
                format!(
                    "{part} is carried out standing by {needs}, and nothing says where each holds it"
                ),
            ));
        }
        let formed = self.holding_crew(tree, activity, part);
        let joined = (formed.as_ref())
            .and_then(|(crew, _)| self.activities.members(*crew))
            .map_or(0, <[Member]>::len);
        if let Some((_, holds)) = &formed {
            // #9142: of a larger crew, two hold it up. One more who stopped short of its hold is of the crew all the
            // same: the lowering walks it to its very place ([`Engine::member_lays_down`]).
            if holds.is_empty() || holds.len() < joined.min(2) {
                return Err(refusal(
                    "member.holder-missing",
                    format!("{} is held by {} of {joined}", show(part), holds.len()),
                ));
            }
            if joined >= needs {
                return Ok((Some((part, slot)), vec![]));
            }
        }
        // #9142: nobody takes hold before there are enough to take it down, so nobody is left holding for want of others.
        let least = match &formed {
            None => needs.max(2),
            Some(_) => needs - joined,
        };
        let Some(hands) = free.get(..least) else {
            if formed.is_none() {
                return Err(too_few_free(part, least as u64, free.len()));
            }
            let (part, with, more) = (show(part), free.len(), least - free.len());
            return Err(refusal(
                CREW_MISSING,
                format!(
                    "{part} is taken down by {needs} together, {joined} have hold of it and {with} more have free hands; next: {more} more join, or who holds it leaves"
                ),
            ));
        };
        let at = (ground, plan);
        let places = match &formed {
            None => self.holder_places(tree, c, at, (part, slot), &hands[..2], None)?,
            Some((_, holds)) if joined == 1 => {
                let side = Some(holds[0].hands[0].x.signum());
                self.holder_places(tree, c, at, (part, slot), &hands[..1], side)?
            }
            Some((crew, holds)) => {
                self.beside_holders(tree, c, at, (part, slot), (*crew, holds), hands)?
            }
        };
        Ok((Some((part, slot)), places))
    }

    /// #11082: whether `part` stays in its place in `plan` for now ([`Engine::tried_where_it_is`]).
    fn left_there(&self, tree: &Tree, plan: Id, part: Id) -> bool {
        let mut left = self.takes_left.range((plan, 0)..=(plan, u64::MAX));
        left.any(|(&(_, slot), _)| crate::assembly::in_slot(tree, plan, slot) == Some(part))
    }

    /// #9142: whether crew `crew` of a take-apart is at work on a part that still stands in its place in `plan`, with
    /// fewer than take it down: one of them has gone from the world. A leave takes the work off the crew by itself.
    fn too_few_left(&self, tree: &Tree, plan: Id, crew: Id, part: Id) -> bool {
        let node = tree.handle(part).and_then(|h| tree.node(h));
        let stands = node.is_some_and(|n| n.parent() == Some(plan) && n.slot().is_some());
        let left = self.activities.members(crew).map_or(0, <[Member]>::len);
        stands
            && self.part_stands(tree, part)
            && !self.raising.contains_key(&crew)
            && holds_on(tree, crew).is_some_and(|h| h.load == part && h.phase == grips::HELD)
            && self.standing_crew(tree, part).is_some_and(|n| left < n)
    }

    /// #9142: which way standing `part`, in place `slot` of `plan`, is laid down first: toward where it lay when it was
    /// stood up there, on the plan, with how it is turned.
    fn down_way(
        &self,
        tree: &Tree,
        ground: Id,
        (plan, slot): (Id, u64),
        part: Id,
    ) -> R<(Spec, [i64; 2])> {
        let node = tree.handle(part).and_then(|h| tree.node(h));
        let node = node.ok_or_else(invalid_station)?;
        let kind = plain(node.kind().as_str());
        let spec = *self.raise_specs.get(kind).ok_or_else(invalid_station)?;
        let load = self.loads.get(kind).ok_or_else(invalid_station)?;
        let ((_, lie), ..) = self.member_raise_lay(tree, ground, (plan, slot), kind, spec, load)?;
        let top = lie
            .rotate(Vec3::new(0, 1_000_000, 0))
            .map_err(|_| invalid_station())?;
        Ok((spec, [top.x, top.z]))
    }

    /// #9142: where the members `hands` stand who come to a crew that has hold of standing `part` with `holds` and is
    /// fewer than turn it: at the places nobody of it has yet of those it is laid down from ([`raise::down_stations`]),
    /// as near its ends as its holders stand. Where two of those places are too near each other for two who walk there
    /// at once, only the first comes now, to the one nearest the end, and the next once that one has hold of the part.
    fn beside_holders(
        &self,
        tree: &Tree,
        c: &Controller,
        (ground, plan): (Id, Id),
        (part, slot): (Id, u64),
        (crew, holds): (Id, &[grips::Hold]),
        hands: &[&Member],
    ) -> R<Vec<(Id, Vec3, Quat)>> {
        let (gh, ph) = (tree.handle(ground))
            .zip(tree.handle(part))
            .ok_or_else(invalid_station)?;
        let world = sim::ground::scene::xform_to(tree, ph, gh).map_err(|_| invalid_station())?;
        let (spec, [x, z]) = self.down_way(tree, ground, (plan, slot), part)?;
        let toward = match self.lay_tries.get(&crew).is_some_and(|t| t.other_way) {
            true => [-x, -z],
            false => [x, z],
        };
        let takers = who_takes(holds, self.activities.members(crew).unwrap_or(&[]), hands);
        let mut who = Vec::new();
        for (body, holds) in takers {
            let (floor, feet) = stands(c, body)?;
            if floor != ground {
                return Err(refusal(
                    "member.crew-missing",
                    "waiting for the required members",
                ));
            }
            check_delta(feet, world.pos)?;
            who.push((body_class(c, body), feet, holds));
        }
        let node = tree.node(ph).ok_or_else(invalid_station)?;
        let grips = self.grips.get(plain(node.kind().as_str()));
        let stations = raise::down_stations(
            (spec, grips.map_or(&[][..], Vec::as_slice)),
            (part, world.pos, world.rot),
            toward,
            &who,
        )?;
        // Each of `hands`, in their order: its place, how far that is from the part's own line, and its size.
        let mut to = Vec::new();
        let held = held_from(world, &spec, &stations, |k| who[k].0).ok_or_else(invalid_station)?;
        for (k, &(size, feet, _)) in who.iter().enumerate().skip(who.len() - hands.len()) {
            let station = held.iter().find(|s| s.0 == k);
            let &(_, own, p) = station.ok_or_else(invalid_station)?;
            let point = Vec3::new(p.x, feet.y, p.z);
            check_delta(feet, point)?;
            let face =
                sim::activity::carry::yaw_toward([world.pos.x - point.x, world.pos.z - point.z])?;
            to.push((own.z.abs(), size, (ground, point, face)));
        }
        let near = |i: usize, j: usize| {
            let ((_, a, (_, p, _)), (_, b, (_, q, _))) = (&to[i], &to[j]);
            apart(*p, *q) < sim::spots::still_room(*a, *b, false)
        };
        if (0..to.len()).any(|i| (0..i).any(|j| near(i, j))) {
            let first = to.iter().min_by_key(|t| t.0);
            return Ok(first.map(|t| t.2).into_iter().collect());
        }
        Ok(to.into_iter().map(|t| t.2).collect())
    }

    /// #7794: the free members `hands`, at their places beside standing `part`, join crew `crew` that holds it, as
    /// they would ask it themselves; none left to join, the part is named as that crew's work.
    fn fill_crew(
        &mut self,
        tree: &mut Tree,
        b: &mut crate::bodies::Bodies,
        (crew, part): (Id, Id),
        hands: &[Member],
        now: Micros,
    ) -> R<()> {
        if hands.is_empty() {
            let part = Value::Array(vec![part.to_value()]);
            self.set_goal(tree, now, crew, vec![(sim::activity::carry::F_LOAD, part)])?;
            self.collect(None);
            return Ok(());
        }
        let revision = tree
            .handle(crew)
            .and_then(|h| tree.node(h))
            .and_then(|n| {
                self.kinds
                    .iter()
                    .find(|k| k.name.as_str() == n.kind().as_str())
            })
            .ok_or_else(|| refusal("activity-kind-unknown", show(crew)))?
            .revision;
        let any = Name::new(replica::activity::ANY).expect("any role");
        let ask = |m: &Member| Ask {
            soul: m.soul,
            intent: m.intent,
            at: now,
        };
        let mut tr = tree.frozen();
        let start = self.activities.stream.len();
        self.activities.next = tr.next();
        let (c, town) = (&mut b.runner.controller, &b.town);
        for m in hands {
            // As its first members joined it ([`Engine::start_work`]): by their joins of the build, never by an act of
            // their own on it.
            let joined = self.activities.join(
                &mut tr,
                &mut self.mint,
                c,
                ask(m),
                m.body,
                crew,
                &any,
                revision,
            );
            if let Err(r) = joined {
                self.activities.stream.truncate(start);
                self.activities.next = tree.next();
                return Err(r);
            }
        }
        let first = ask(&hands[0]);
        let by = (now, Actor::Soul(first.soul), Cause::Intent(first.intent));
        let held = self.hold_on_part(&mut tr, (&*c, town), crew, &[], true, by);
        // They are of the crew from here on, whether or not their hands are on the part yet.
        *tree = tr;
        self.collect(None);
        held
    }

    /// A rejected candidate does not hide a later supported placement. Keep the first refusal if none work, but one that
    /// `consider` says yields only while no later place has a reason other than its hands (#9983): more who join would
    /// not help that one. #9142: one that nobody reaches, or that waits for another place, gives way to any other: that is
    /// what those here can see to.
    fn select_candidate(
        ready: &BTreeMap<u64, Vec<u64>>,
        mut consider: impl FnMut(u64, &mut bool) -> Result<Work, crate::assembly::Stated>,
    ) -> Result<Work, crate::assembly::Stated> {
        let mut waiting: Option<(crate::assembly::Stated, bool)> = None;
        for (&slot, needs) in ready {
            if needs.is_empty() {
                let mut yields = false;
                match consider(slot, &mut yields) {
                    Ok(job) => return Ok(job),
                    Err(r) => {
                        let first = match &waiting {
                            None => true,
                            Some((said, _))
                                if [NOBODY_REACHES, WAITS_FOR].contains(&said.refusal.name) =>
                            {
                                true
                            }
                            Some((_, gives)) => *gives && !yields && r.refusal.name != CREW_MISSING,
                        };
                        // #10180: of two places that wait for more members, the one that needs fewer begins first.
                        // One that waits only for members at other work needs none.
                        let more = |s: &crate::assembly::Stated| match s.tested {
                            Some(sim::activity::Tested::Members { more }) => Some(more),
                            _ => (s.refusal.name == CREW_MISSING).then_some(0),
                        };
                        if first {
                            waiting = Some((r, yields));
                        } else if let Some((said, _)) = &mut waiting
                            && (more(said).zip(more(&r))).is_some_and(|(was, now)| now < was)
                        {
                            *said = r;
                        }
                    }
                }
            }
        }
        match waiting {
            Some((r, _)) => Err(r),
            None => match ready.first_key_value() {
                Some((slot, needs)) => Err(refusal(
                    "member.support-missing",
                    format!("place {slot} waits for {needs:?}"),
                )
                .into()),
                None => Ok((None, vec![])),
            },
        }
    }
}

/// #6499: two pairs take turns, each in the order it joined, and all go as they joined after a restart. With one of the
/// four busy there is no second pair, so nobody takes turns.
#[test]
fn i6499_the_crew_that_has_gone_longest_without_work_goes_next() {
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).unwrap();
    let all: Vec<Member> = (1..=4)
        .map(|n| Member {
            role: Name::new(replica::activity::ANY).unwrap(),
            body: id(n),
            soul: id(10 + n),
            link: id(20 + n),
            intent: id(30 + n),
        })
        .collect();
    let next = |busy: Option<u64>, stepping, turns: &BTreeMap<Id, Turn>| {
        let free = all.iter().filter(|m| busy.is_none_or(|n| m.body != id(n)));
        let mut free: Vec<&Member> = free.collect();
        by_turn(&mut free, 2, stepping, turns);
        [free[0].body, free[1].body]
    };
    let ended = |at: Micros| Turn {
        ended: Some(at),
        ..Turn::default()
    };
    let mut turns = BTreeMap::new();
    let (first, second) = ([id(1), id(2)], [id(3), id(4)]);
    for (k, pair) in [first, second, first, second, first]
        .into_iter()
        .enumerate()
    {
        assert_eq!(next(None, 0, &turns), pair);
        // The second of the pair lets go first.
        let at = (k as Micros + 1) * 1_000_000;
        turns.insert(pair[0], ended(at));
        turns.insert(pair[1], ended(at - 1));
    }
    assert_eq!(next(Some(1), 0, &turns), [id(2), id(3)]);
    assert_eq!(next(Some(3), 0, &turns), first);
    // One of the first pair still steps back from its last part: it is the second pair's turn all the same.
    assert_eq!(next(Some(1), 1, &turns), second);
    assert_eq!(next(None, 0, &BTreeMap::new()), first);
}

/// #7793: a refused feed-out is worked out once while its crew stands where it stood, and again a second on, when one of
/// it stands elsewhere, or for another part.
#[test]
fn a_refused_feed_out_is_worked_out_once_while_its_crew_stands_still() {
    let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
    let at = |x| Vec3::new(x, 0, 0);
    let (mut kept, asked) = (BTreeMap::new(), std::cell::Cell::new(0));
    let mut ask = |part, x, now| {
        let r = kept_feed(
            &mut kept,
            id(1),
            (part, [(id(2), at(x)), (id(3), at(5))], now),
            || {
                asked.set(asked.get() + 1);
                Err((None, format!("no {}", asked.get()), 0))
            },
        );
        (asked.get(), r.err().map(|e| e.1))
    };
    let said = |n: usize| (n, Some(format!("no {n}")));
    assert_eq!(ask(id(9), 0, 0), said(1));
    assert_eq!(ask(id(9), 0, FEED_KEPT - 1), said(1), "kept");
    assert_eq!(ask(id(9), 0, FEED_KEPT), said(2), "a second on");
    assert_eq!(ask(id(9), 1, FEED_KEPT), said(3), "one stands elsewhere");
    assert_eq!(ask(id(8), 1, FEED_KEPT), said(4), "another part");
}

#[test]
fn placement_selection_rechecks_prerequisites_and_preserves_the_first_refusal() {
    let mut ready = BTreeMap::from([(1, vec![2]), (2, vec![]), (3, vec![])]);
    let none = |n: u64, _: &mut bool| {
        let r = refusal("member.part-missing", n.to_string());
        Err(crate::assembly::Stated::from(r))
    };
    let said = |r: Result<Work, crate::assembly::Stated>| r.unwrap_err().refusal.detail;
    let first = |ready: &_| said(Engine::select_candidate(ready, none));
    assert_eq!(first(&ready), "2");
    let mut visits = Vec::new();
    let value = Engine::select_candidate(&ready, |n, yields| {
        visits.push(n);
        if n == 3 {
            Ok((None, vec![]))
        } else {
            none(n, yields)
        }
    });
    assert!(value.is_ok());
    assert_eq!(visits, [2, 3]);
    ready.get_mut(&1).unwrap().clear();
    assert_eq!(first(&ready), "1");
    // #10180: of the places that wait for more members, the one that needs fewest says how many, in either order.
    let fewest = |of: [u64; 2]| {
        let place = Engine::select_candidate(&ready, |n, yields| {
            *yields = n == 1;
            Err(too_few(n.to_string(), of[usize::from(n != 1)], (0, 0)))
        });
        place.unwrap_err().tested
    };
    let more = |more| Some(sim::activity::Tested::Members { more });
    assert_eq!((fewest([2, 1]), fewest([1, 2])), (more(1), more(1)));
    // One whose crew is in the build and at other work needs nobody more, whichever comes first.
    let busy_at = |busy: u64| {
        let place = Engine::select_candidate(&ready, |n, yields| {
            *yields = n == 1;
            Err(match n == busy {
                true => refusal(CREW_MISSING, n.to_string()).into(),
                false => too_few(n.to_string(), 1, (0, 0)),
            })
        });
        place.unwrap_err()
    };
    for busy in [1, 2] {
        let said = busy_at(busy);
        assert_eq!((said.refusal.detail, said.tested), (busy.to_string(), None));
    }
    // Of three, two hold what is not braced yet: whatever takes two needs one more.
    let short = crew_short(Id::new(replica::ids::Scope([7; 16]), 1).unwrap(), 2, (3, 2));
    assert_eq!(short.tested, more(1));
    let words = "together; this build has 3, 2 of them holding what is not braced yet; next: 1 more join this build";
    assert!(
        short.refusal.detail.ends_with(words),
        "{}",
        short.refusal.detail
    );
    // A place nobody reaches, or that waits for another, gives way to one that waits for hands (#9142).
    for why in [NOBODY_REACHES, WAITS_FOR] {
        let reached = Engine::select_candidate(&ready, |n, _| {
            Err(match n {
                1 => refusal(why, n.to_string()).into(),
                _ => too_few(n.to_string(), 1, (0, 0)),
            })
        });
        assert!(said(reached).starts_with("2 "), "{why}");
    }
    // One passed over since its part was out of reach keeps its reason before one with no part.
    let over = Engine::select_candidate(&ready, |n, yields| match n {
        1 => Err(refusal("part.out-of-reach", "place 1 is passed over".to_owned()).into()),
        _ => none(n, yields),
    });
    assert_eq!(said(over), "place 1 is passed over");
    // Too few to go on from place 1: said while the others wait for hands too, not over what else keeps one waiting.
    let short = |others: &'static str| {
        said(Engine::select_candidate(&ready, |n, yields| {
            *yields = n == 1;
            let name = if n == 1 {
                "member.crew-missing"
            } else {
                others
            };
            Err(refusal(name, n.to_string()).into())
        }))
    };
    assert_eq!(short("member.crew-missing"), "1");
    assert_eq!(short("member.part-blocked"), "2");
    assert_eq!(
        Engine::select_candidate(&BTreeMap::new(), none).unwrap(),
        (None, vec![])
    );
}

/// A construction walk ends on the native supported point, excluding the raw passage fallback.
pub fn arrived_at(
    c: &Controller,
    town: &mut sim::walk::town::Town,
    leader: Id,
    ground: Id,
    target: Vec3,
    goal: Option<Vec3>,
) -> bool {
    let Some(body) = c.body(leader) else {
        return false;
    };
    body.pose.frame.node == ground
        && body.pose.frame.slot.is_none()
        && !c.carried(leader)
        && body.linear == Vec3::ZERO
        && c.input(leader).is_some_and(|i| i.velocity == Vec3::ZERO)
        && town.passage_at(town.ground, target).is_none()
        && town
            .view_for(leader)
            .ok()
            .and_then(|v| v.level_under(body, target))
            .is_some_and(|(node, at)| {
                node == ground
                    && super::feet(body) == Some(at)
                    && (goal == Some(at) || goal == Some(target))
            })
}

pub(super) fn own_leave_row(e: &Effect) -> bool {
    use replica::effects::{Body, Change};
    let Body::Changes(c) = &e.body else {
        return false;
    };
    matches!(e.envelope.cause, Cause::Intent(_))
        && c.len() == 1
        && matches!(
            c[0].change,
            Change::Set {
                field: F_PARKED_LEAVES,
                ..
            }
        )
}

fn clearance_hands_free(
    tree: &Tree,
    rules: &Rules,
    body: Id,
    claims: &replica::bodies::Body,
) -> bool {
    use sim::slots::hands::{free_hands, hands};
    let slots = hands(claims.family());
    slots
        .iter()
        .all(|hand| claims.holder(&hand.resource).is_none())
        && free_hands(tree, rules, body, &slots).len() == slots.len()
}

fn private(tree: &Tree, plan: Id, part: Id, soul: Id) -> bool {
    [plan, part]
        .into_iter()
        .any(|id| replica::who_may::private_to(tree, id, soul).is_some())
}

fn same_join(p: &Member, m: &Member) -> bool {
    (p.soul, p.body, p.intent) == (m.soul, m.body, m.intent)
}

pub(crate) fn member_parent(tree: &Tree, child: Id) -> Option<Id> {
    read_id(
        tree.node(tree.handle(child)?)?
            .fields()
            .get(&F_MEMBER_ACTIVITY)?,
    )
    .ok()
}

/// A part at its foot needs its raising crew. While carried, it keeps its
/// carrying crew until the lay is complete and a new crew can form (#9142).
fn step_crew(load: &Load, raise: Option<&Raise>) -> u64 {
    raise.map_or(load.crew, |geo| geo.spec.crew.max(2))
}

/// The name of a refusal for want of free members.
const CREW_MISSING: &str = "member.crew-missing";
/// Somebody stands on what is to be taken: the name that the part rule gives it.
const STOOD_ON: &str = "part.stood-on";

/// #11082: a part that its crew was refused stays in its place for now.
pub(crate) struct TakeLeft {
    until: Micros,
    why: Refusal,
    /// Who was up on the build then, and where, when the world did not take it because they come down by it: it stays
    /// while they stand there.
    up: Option<(Id, Vec3)>,
}

/// #11640: a part that a crew of take-apart `by` was refused while these places of the build were filled, and who else
/// stood by it then, and where. While all that is the same, trying it again comes last.
pub(crate) struct TakeTried {
    by: Id,
    filled: Vec<u64>,
    beside: Vec<(Id, Vec3)>,
}

impl TakeTried {
    /// Whether take-apart `by` finds all as it was then: `filled` are the filled places now, `at` where a body is. One that
    /// `waits` now, for somebody who is up on it or for another crew that has it, was not tried as that is.
    fn same(
        &self,
        (by, waits): (Id, bool),
        filled: impl Iterator<Item = u64>,
        at: impl Fn(Id) -> Option<Vec3>,
    ) -> bool {
        !waits
            && self.by == by
            && filled.eq(self.filled.iter().copied())
            && (self.beside.iter()).all(|(id, was)| !crate::assembly::moved_off(*was, at(*id)))
    }
}

/// Why a take-apart leaves a part for now: it was tried ([`TakeTried`]), or what is above it comes first.
const PART_TRIED: &str = "member.part-tried";
const FLOOR_NEEDED: &str = "member.floor-needed";
const BRACE_NEEDED: &str = "member.brace-needed";

/// What a take-apart looks at when it chooses its next part, one after the other until there is one to take.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum TakePass {
    /// What it was not refused yet, as the build stands.
    Untried,
    /// #11640: also what is low and braces something that it was refused: that may be in the way.
    Low,
    /// Also what it was refused, once more.
    Tried,
    /// #11082: also a part beside which one of the two has no place, or somebody holds another.
    Anyhow,
}

/// What the passes of one choice came upon.
#[derive(Clone, Copy, Debug, Default)]
struct TakesSeen {
    /// A part was tried ([`TakeTried`]).
    tried: bool,
    /// A low one was left in for one that was tried, or for one that bears such a one.
    in_their_way: bool,
    /// One could come out that nobody was refused, and waits: too few are free for it, or somebody is in its way.
    waits: bool,
    /// One has no place beside it for one of the two.
    no_place: bool,
    /// One waits for somebody from outside.
    outsider: bool,
}

impl TakesSeen {
    /// A part was left for the reason `name`.
    fn refused(&mut self, name: &str) {
        self.no_place |= name == NO_PLACE_BESIDE;
        self.waits |= ![PART_TRIED, FLOOR_NEEDED, BRACE_NEEDED].contains(&name);
    }
}

impl TakePass {
    /// The next pass where this one found no part to take. Each has its own way in, and lets through nothing that another
    /// does. What is low comes out only where all else was tried.
    fn after(self, seen: &TakesSeen) -> Option<Self> {
        [
            (Self::Low, seen.in_their_way && !seen.waits),
            (Self::Tried, seen.tried),
            (Self::Anyhow, seen.no_place && !seen.outsider),
        ]
        .into_iter()
        .find_map(|(next, may)| (may && next > self).then_some(next))
    }
}

/// Somebody stands where what is to be taken comes down.
const STOOD_UNDER: &str = "part.stood-under";
/// Nobody of a build reaches a part into its place, nor takes it over on the way (#9142).
const NOBODY_REACHES: &str = "member.nobody-reaches";
/// Whether somebody at `other` bars the way from `at` to `to` for one who keeps `room` from it, µm. One who stands
/// nearer than that already may go straight away from it, to where there is room: any other way comes nearer still.
fn bars(at: Vec3, to: Vec3, other: Vec3, room: i64) -> bool {
    if !turning::near_chord(at, at, other, room) {
        return turning::near_chord(at, to, other, room);
    }
    let d = |a: i64, b: i64| i128::from(a) - i128::from(b);
    let along = [(to.x, other.x, at.x), (to.z, other.z, at.z)].map(|(t, o, a)| d(t, a) * d(o, a));
    along[0] + along[1] > 0 || turning::near_chord(to, to, other, room)
}

/// Who is to take a part out has no place on the ground by its own end of it (#11082).
const NO_PLACE_BESIDE: &str = "member.no-place-beside";
/// A place waits until another is filled.
const WAITS_FOR: &str = "member.support-missing";

/// `part` waits for `takes` who have their hands free together, and only `free` have.
fn too_few_free(part: Id, takes: u64, free: usize) -> Refusal {
    let part = show(part);
    let more = takes.saturating_sub(free as u64);
    refusal(
        CREW_MISSING,
        format!(
            "{part} is taken out by {takes} together, {free} with free hands; next: {more} more join"
        ),
    )
}

/// `part` takes `takes` at once. Of the `members`, `held` hold up what the work has to brace first (#10180).
fn crew_short(part: Id, takes: u64, (members, held): (usize, usize)) -> crate::assembly::Stated {
    too_few(
        format!("{} takes {takes}", show(part)),
        takes,
        (members, held),
    )
}

/// #9142: `part` is held `high` over the ground in its place, by `carry` together, and only `reach` of the build reach it
/// there, of whom `held` hold up what the work has to brace first.
fn over_reach(
    part: Id,
    (high, carry): (i64, usize),
    (reach, held): (usize, usize),
) -> crate::assembly::Stated {
    let most = replica::kinds::sizes::Build::STANDARD;
    // How tall one is who reaches it.
    let tall = i128::from(high) * i128::from(most.height_mm);
    let by = i128::from(sim::slots::standing_reach(most)).max(1);
    let tall = tall.div_euclid(by) + i128::from(tall.rem_euclid(by) > 0);
    let more = (carry + held).saturating_sub(reach) as u64;
    let has = match held {
        0 => format!("{reach} of this build do"),
        _ => format!("{reach} of this build do, {held} of them holding what is not braced yet"),
    };
    let words = format!(
        "{} takes {carry} together who reach it in its place, {} mm over the ground; {has}; next: {more} more join, \
         at least {tall} mm tall",
        show(part),
        high / 1000
    );
    crate::assembly::Stated {
        refusal: refusal(NOBODY_REACHES, words),
        tested: Some(sim::activity::Tested::Members { more }),
    }
}

/// #6499: `part` would stand held by some of the members, with too few left to bring what braces it.
fn brace_short(part: Id, needs: u64, members: usize) -> crate::assembly::Stated {
    let what = format!(
        "{} is held until it is braced, which takes {needs}",
        show(part)
    );
    too_few(what, needs, (members, 0))
}

/// How many more have to join is stated as a fact (#10180), beside the words.
fn too_few(what: String, needs: u64, (members, held): (usize, usize)) -> crate::assembly::Stated {
    let more = needs - (members - held) as u64;
    let has = match held {
        0 => members.to_string(),
        _ => format!("{members}, {held} of them holding what is not braced yet"),
    };
    let words = format!("{what} together; this build has {has}; next: {more} more join this build");
    crate::assembly::Stated {
        refusal: refusal(CREW_MISSING, words),
        tested: Some(sim::activity::Tested::Members { more }),
    }
}

fn invalid_station() -> Refusal {
    refusal(
        "member.stance-invalid",
        "a working place or its displacement is not representable",
    )
}

/// Body `who` as a reason names it: as it may be shown ([`super::shown_as`]), and only when everyone may see it.
pub(super) fn seen_as(tree: &Tree, closed: &BTreeSet<String>, who: Id) -> String {
    let who = shown_as(tree, Some(closed), who);
    let seen = tree
        .handle(who)
        .and_then(|h| tree.node(h))
        .is_some_and(|n| n.audience() == replica::world_model::Audience::Everyone);
    if seen { show(who) } else { "a body".into() }
}

/// `who` stands where `part` would be lifted from, or taken over from those who raise it (`what`): named as it may be
/// shown ([`super::shown_as`], never a body in a closed container), and only when everyone may see it.
fn part_blocked(tree: &Tree, closed: &BTreeSet<String>, who: Id, part: Id, what: &str) -> Refusal {
    let who = seen_as(tree, closed, who);
    let part = show(part);
    refusal(
        "member.part-blocked",
        format!(
            "{who} stands where {part} would be {what} from. Next, {who} moves away, or another such part is brought."
        ),
    )
}

fn check_delta(from: Vec3, to: Vec3) -> R<()> {
    // Map cells are signed 32-bit indices. Leave room for the entire spot search and mm rounding.
    let limit = i64::from(i32::MAX) * sim::ground::SQUARE * 1000
        - sim::spots::PITCH * sim::spots::RINGS
        - 500;
    if [to.x, to.z].iter().any(|v| v.unsigned_abs() > limit as u64) {
        return Err(invalid_station());
    }
    let x = from.x.checked_sub(to.x).ok_or_else(invalid_station)?;
    let z = from.z.checked_sub(to.z).ok_or_else(invalid_station)?;
    i128::from(x)
        .pow(2)
        .checked_add(i128::from(z).pow(2))
        .ok_or_else(invalid_station)?;
    Ok(())
}

fn station_distance(entry: Option<&Json>, field: &str) -> R<Option<i64>> {
    let Some(f) = entry
        .and_then(|e| e.get("state"))
        .and_then(|s| s.get(field))
    else {
        return Ok(None);
    };
    let bad = || {
        refusal(
            "member.stance-invalid",
            format!("{field} needs a representable integer default in mm"),
        )
    };
    if f.get("type").and_then(Json::str) != Some("int")
        || f.get("unit").and_then(Json::str) != Some("mm")
    {
        return Err(bad());
    }
    let Some(Json::Int(n)) = f.get("default") else {
        return Err(bad());
    };
    let d = i64::try_from(*n)
        .ok()
        .and_then(|n| n.checked_mul(1000))
        .ok_or_else(bad)?;
    Ok(Some(d))
}

/// Prefer the open side of a low slot when the opposite working strip ends at
/// solids in both directions and has less than a body's width to step away.
/// `heads`: how far along the part each carrier stands, and how high its head is, mm. What a usual body walks out under
/// closes the strip to a taller one (#8145), and a strip closed to either is not theirs; at its own place each is judged
/// by its own head. A preference only. The ordinary walks, grip checks and landing guard still decide.
fn open_side(
    center: Vec3,
    axis: [i64; 2],
    half: i64,
    across: i64,
    heads: [(i64, i64); 2],
    solids: &[sim::ground::scene::Solid],
) -> Option<i64> {
    use sim::ground::{BODY_LOW, HUMAN_RADIUS, cut_round};
    let blocked = |along, side, high: i64| {
        let a = Load::stand_at([0, 0], axis, [along, 0]);
        let b = Load::stand_at([0, 0], axis, [0, side]);
        let Ok(point) = center
            .plus(Vec3::new(a[0], 0, a[1]))
            .and_then(|v| v.plus(Vec3::new(b[0], 0, b[1])))
        else {
            return true;
        };
        if check_delta(center, point).is_err() {
            return true;
        }
        solids.iter().any(|s| {
            s.y1 > BODY_LOW * 1000
                && s.y0 < high * 1000
                && cut_round(&s.ring, [point.x, point.z], HUMAN_RADIUS)
        })
    };
    for side in [across, -across] {
        let beyond = side.checked_add(side.signum() * 2 * HUMAN_RADIUS * 1000)?;
        // The ways off the strip are both of theirs.
        let shut = |(_, high)| {
            blocked(-half, side, high) && blocked(half, side, high) && blocked(0, beyond, high)
        };
        let open = |(along, high)| {
            !blocked(-half, -side, high)
                && !blocked(half, -side, high)
                && !blocked(0, -beyond, high)
                && !blocked(along, -side, high)
        };
        if heads.into_iter().any(shut) && heads.into_iter().all(open) {
            return Some(-side);
        }
    }
    None
}

/// The auxiliary reach estimate must not evaluate a hand beyond representable
/// bounds. Within half the integer range both offsets and their sum fit.
pub(super) fn end_contacts(load: &Load) -> Option<[i64; 2]> {
    if !(0..=i64::MAX / 2).contains(&load.half_length)
        || load
            .grips
            .iter()
            .any(|g| g.unsigned_abs() > load.half_length as u64)
    {
        return None;
    }
    Some(load.grips.map(|g| load.hold_along(g)))
}

/// Where a carrier of class `size` may stand beside a lying part, along it and off its line, µm, the first choice
/// first (#8145). The usual body where the entry says (`said`). A wider one as far off as it needs to be clear of the
/// part where that goes in ([`CUT_ROOM`] beside its class's radius), and a walk's end more ([`ARRIVED`]) or half of
/// what its hands' reach leaves it when that is less: at `said` along the part, or nearer to its `hold` by as many
/// steps as leave it that much both ways. One who walks beside the part is some centimetres ahead of it on the way.
/// Empty where no such place reaches the hold.
///
/// [`CUT_ROOM`]: sim::ground::CUT_ROOM
/// [`ARRIVED`]: sim::orders::ARRIVED
fn stand_offs(
    load: &Load,
    size: replica::kinds::sizes::Size,
    said: [i64; 2],
    hold: i64,
) -> Vec<[i64; 2]> {
    let (reach, step) = (sim::activity::carry::GRIP_REACH, sim::orders::ARRIVED);
    if size.reach_more_mm() == 0 {
        return vec![said];
    }
    if said[0].abs_diff(hold) >= reach as u64 {
        return Vec::new();
    }
    let (way, side) = (hold - said[0], sim::ground::CUT_ROOM + size.radius_mm());
    let clear = (side * 1000).saturating_add(load.half_width);
    let mut places: Vec<_> = (0..=way.abs() / step)
        .filter_map(|k| {
            let along = said[0] + way.signum() * k * step;
            let far = (reach.pow(2) - (hold - along).pow(2)).isqrt();
            let spare = far - clear;
            let off = said[1].max(clear.saturating_add(step.min(spare / 2)));
            (spare >= 0 && off <= far).then_some((spare, [along, off]))
        })
        .collect();
    // Those with room enough both ways as they come, then the roomiest.
    places.sort_by_key(|&(spare, _)| (spare < 2 * step).then_some(-spare));
    places.into_iter().map(|(_, place)| place).collect()
}

/// Where the front and the back of a pair stand, along the part and across its line (+ is its left), by whether each
/// is `clear` beside the seated part there: as the entry says, at their `ends`, `across` on opposite sides, or both on
/// the `preferred` one. Where a wider body would be in the part's way so, each at a clear place of its `own`
/// ([`stand_offs`], #8145), the first two with room for both between them: on opposite sides, else together on a free
/// one. None leaves the entry's. The pair is given by its grips, its ends and its classes. This only chooses the
/// pickup. Every carry and fit still checks the actual poses.
fn working_side(
    (grips, ends, classes): ([i64; 2], [i64; 2], [replica::kinds::sizes::Size; 2]),
    (across, own): (i64, [Vec<[i64; 2]>; 2]),
    preferred: Option<i64>,
    clear: impl Fn(usize, [i64; 2]) -> bool,
) -> Option<[[i64; 2]; 2]> {
    let entry = |front: i64, back: i64| [[ends[1], front], [ends[0], back]];
    let kept = preferred.map(|s| entry(s, s));
    let along = ends[0].abs_diff(grips[0]).max(ends[1].abs_diff(grips[1]));
    let reach = sim::activity::carry::GRIP_REACH as u64;
    let room = classes[0].room_mm(classes[1]) as u64 * 1000;
    if classes.iter().all(|s| s.reach_more_mm() == 0)
        || along >= reach
        || across.unsigned_abs() > reach
        || ends[1].abs_diff(ends[0]) < room
    {
        return kept;
    }
    let said = kept.unwrap_or(entry(across, -across));
    if clear(0, said[0]) && clear(1, said[1]) {
        return Some(said);
    }
    let places = |i: usize, side: i64| -> Vec<[i64; 2]> {
        let own = own[i].iter().map(|&[along, off]| [along, side * off]);
        own.filter(|&p| clear(i, p)).collect()
    };
    // Nearer to their holds can be nearer to each other.
    let roomy = |a: [i64; 2], b: [i64; 2]| {
        let square = |k: usize| u128::from(a[k].abs_diff(b[k])).pow(2);
        square(0) + square(1) >= u128::from(room).pow(2)
    };
    let pair = |front: i64, back: i64| {
        let (fronts, backs) = (places(0, front), places(1, back));
        let with = |f: [i64; 2]| backs.iter().find(|&&b| roomy(f, b)).map(|&b| [f, b]);
        fronts.into_iter().find_map(with)
    };
    let first = preferred.unwrap_or(across).signum();
    let other = if preferred.is_some() { first } else { -first };
    pair(first, other)
        .or_else(|| pair(first, first))
        .or_else(|| pair(-first, -first))
        .or(kept)
}

/// What a load's entry says of where its crew stands (its `crew` section, #9006): none when it says nothing, refused
/// `member.stance-invalid` when it does not read. The world's build reads it as a Soul's client does (#9070): its
/// carriers as far along the part; across its line they differ by design (see [`stations`]).
fn crew_of(entry: Option<&Json>) -> R<Option<replica::kinds::crew::Crew>> {
    entry
        .map(replica::kinds::crew::Crew::read)
        .transpose()
        .map(Option::flatten)
        .map_err(|e| refusal("member.stance-invalid", e))
}

/// Where the back and the front carrier of `load` stand by its entry's `crew.carry_mm`, else by [`Load::places`]: along
/// it from its middle and across it, µm. A place in the load's own frame as the carry has it (#9070): along its own long
/// axis, its + end ahead (the client's `p[axis] - middle`), and across it on the plan as the load is turned to be
/// carried (`Load::turn`: its length along +x, across +z; a load held the other way round turned back by a half turn).
fn carry_places(load: &Load, crew: Option<&replica::kinds::crew::Crew>) -> R<[[i64; 2]; 2]> {
    let um = |mm: i64| mm.checked_mul(1000).ok_or_else(invalid_station);
    let round = load.turn.rotate(load.long).is_ok_and(|v| v.x < 0);
    let carried = |p: [i64; 3]| -> R<[i64; 2]> {
        let v = Vec3::new(um(p[0])?, um(p[1])?, um(p[2])?)
            .minus(load.middle)
            .and_then(|v| load.turn.rotate(v))
            .map_err(|_| invalid_station())?;
        Ok(if round { [-v.x, -v.z] } else { [v.x, v.z] })
    };
    Ok(match crew.and_then(|c| c.carry_mm) {
        Some([b, f]) => [carried(b)?, carried(f)?],
        None => load.places().map(|along| [along, 0]),
    })
}

/// How far from its hold ([`end_contacts`]) the farther of the two stands who carry `load` where its `entry` says
/// (`crew.carry_mm`, `crew.put_off_mm`), µm on the plan, when that is beyond a grip's reach: such a part is refused at
/// every take. None for a part that stands them within reach, says nothing, or does not read (which its own check refuses).
pub(super) fn carries_out_of_reach(load: &Load, entry: &Json) -> Option<i64> {
    let crew = crew_of(Some(entry)).ok()??;
    let places = carry_places(load, Some(&crew)).ok()?;
    let far = places
        .iter()
        .zip(end_contacts(load)?)
        .map(|(&[along, across], hold)| {
            let off = crew
                .put_off_mm
                .map_or(across.abs(), |mm| mm.saturating_mul(1000));
            let (a, b) = (i128::from(along) - i128::from(hold), i128::from(off));
            i64::try_from((a * a + b * b).isqrt()).unwrap_or(i64::MAX)
        });
    far.max().filter(|&d| d > sim::activity::carry::GRIP_REACH)
}

/// Where on the plan (µm) the two stand who take `load` up by its ends, its middle at `middle` and its long axis along
/// `axis`: on its line, or where its `entry` stands them off it, on either side of it; one `handed` on is taken on its
/// line alone (#9142, [`stations`]). Each a whole answer.
pub(crate) fn takers(
    load: &Load,
    entry: Option<&Json>,
    (middle, axis): ([i64; 2], [i64; 2]),
    handed: bool,
) -> R<Vec<[[i64; 2]; 2]>> {
    let crew = crew_of(entry)?;
    let [back, front] = carry_places(load, crew.as_ref())?;
    let off = crew.and_then(|c| c.put_off_mm);
    let two = match off {
        _ if handed => vec![[[back[0], 0], [front[0], 0]]],
        None => vec![[back, front]],
        Some(mm) => {
            let off = mm.checked_mul(1000).ok_or_else(invalid_station)?;
            let on = |s: i64| [[back[0], -s], [front[0], s]];
            vec![on(off), on(-off)]
        }
    };
    let at = |p: [i64; 2]| Load::stand_at(middle, axis, p);
    Ok(two.into_iter().map(|ends| ends.map(at)).collect())
}

/// End stations follow the lying load's own axis: its back and front carriers as far along it as its entry's
/// `crew.carry_mm` says (along its own long axis from its middle, as a Soul's client reads it), each `crew.put_off_mm`
/// off its line on opposite sides, the front on its left (else across as `carry_mm` says), unless one side of the place
/// it goes into is open ([`open_side`]); with no `carry_mm`, [`Load::places`] on its line. Across the line this differs
/// from a client by design: a client stands them on it while the part is not seated. The build keeps a carry's places
/// from its take to its seating, so its carriers stand off the line as they will at the place (#9070). Standing
/// carriers approach the existing grips: a holder where `crew.hold_mm` says, else [`grips::stance_for`].
fn stations(
    load: &Load,
    grips: &[Grip],
    (origin, turn): (Vec3, Quat),
    entries: &Json,
    kind: &Name,
    bodies: &[(Id, replica::kinds::sizes::Size)],
    beside: impl FnOnce(i64, [i64; 2], [Vec<[i64; 2]>; 2]) -> Option<[[i64; 2]; 2]>,
) -> R<Vec<Vec3>> {
    if bodies.len() < 2 || bodies.len() > load.most() {
        return Err(refusal("crew.size", "the load needs a grip per carrier"));
    }
    let entry = entries.get(plain(kind.as_str()));
    station_distance(entry, "member_raise_foot_mm")?;
    let crew = crew_of(entry)?;
    let um = |mm: i64| mm.checked_mul(1000).ok_or_else(invalid_station);
    let world = |p| {
        turn.rotate(p)
            .and_then(|v| origin.plus(v))
            .map_err(|_| invalid_station())
    };
    let sides: Vec<_> = bodies[2..]
        .iter()
        .map(|&(id, _)| id)
        .zip(load.side_places())
        .collect();
    if let Some(axis) = load.lies_along(turn)? {
        let center = world(load.middle)?;
        let off = crew
            .as_ref()
            .and_then(|c| c.put_off_mm)
            .map(um)
            .transpose()?;
        let [[back, back_x], [front, front_x]] = carry_places(load, crew.as_ref())?;
        let (front_x, back_x) = match off {
            Some(off) => (off, -off),
            None => (front_x, back_x),
        };
        let across = front_x;
        let holds = end_contacts(load);
        // Its hold: the front's is the one ahead.
        let own = |i: usize, along: i64| {
            holds.map_or(vec![], |h| {
                stand_offs(load, bodies[i].1, [along, across.abs()], h[1 - i])
            })
        };
        let chosen = if bodies.len() == 2
            && across != 0
            && back_x == -across
            && across.unsigned_abs() <= load.half_length as u64
        {
            beside(across, [back, front], [own(0, front), own(1, back)])
        } else {
            None
        };
        return chosen
            .unwrap_or([[front, front_x], [back, back_x]])
            .into_iter()
            .chain(sides.iter().map(|(_, p)| *p))
            .map(|[along, cross]| {
                let a = Load::stand_at([0, 0], axis, [along, 0]);
                let b = Load::stand_at([0, 0], axis, [0, cross]);
                Vec3::new(a[0], 0, a[1])
                    .plus(Vec3::new(b[0], 0, b[1]))
                    .and_then(|d| d.plus(Vec3::new(center.x, 0, center.z)))
                    .map_err(|_| invalid_station())
            })
            .collect();
    }
    let holds = grips::assign(
        grips,
        load,
        (Vec3::ZERO, Quat::IDENTITY),
        bodies[0].0,
        bodies[1].0,
        &sides,
    )?;
    let missing = || refusal("member.grip-missing", "the part has no hold for a carrier");
    let ends = grips::standing(holds.get(..2).ok_or_else(missing)?, load.half);
    bodies
        .iter()
        .enumerate()
        .map(|(i, &(body, size))| {
            if i < 2 {
                let beyond = || {
                    refusal(
                        "part.grip-out-of-reach",
                        format!(
                            "{} cannot stand clear and reach this end. Next, take another place.",
                            show(body)
                        ),
                    )
                };
                // #9070: where the entry stands its holders, the one at its - end at `hold_mm`'s left, the other at its
                // right ([`grips::stance_said`], the rule the holding stance reads too, #9091). A part taken from the
                // ground is seated in nothing, so its holders stand on the side of its plane `hold_mm`'s z says.
                if let Some([left, right]) = crew.as_ref().and_then(|c| c.hold_mm) {
                    let p = if ends[i].hands[0].x < 0 { left } else { right };
                    let said = Vec3::new(um(p[0])?, 0, um(p[2])?);
                    let (point, _) =
                        grips::stance_said(&ends[i], size, said, said.z).ok_or_else(beyond)?;
                    return world(point);
                }
                let (point, _) = grips::stance_for(&ends[i], size).ok_or_else(beyond)?;
                return world(point);
            }
            let p = holds
                .iter()
                .find(|h| h.body == body)
                .ok_or_else(missing)?
                .middle();
            let off = sides[i - 2].1[1].signum() * sim::activity::carry::SIDE_REACH;
            world(Vec3::new(p.x, 0, p.z + off))
        })
        .collect()
}

#[cfg(test)]
mod station_tests {
    use super::*;
    use replica::rules::json::parse;

    /// #11640: the passes a take-apart goes through that finds no part to take in any, by why each part was left.
    #[test]
    fn i11640_what_is_low_comes_out_only_where_all_above_it_was_tried() {
        let passes = |left: &[&str]| {
            let mut seen = TakesSeen {
                tried: left.contains(&PART_TRIED),
                in_their_way: left.contains(&PART_TRIED) && left.contains(&BRACE_NEEDED),
                ..TakesSeen::default()
            };
            left.iter().for_each(|name| seen.refused(name));
            let next = |p: &TakePass| p.after(&seen);
            std::iter::successors(Some(TakePass::Untried), next)
                .skip(1)
                .collect::<Vec<_>>()
        };
        use TakePass::{Anyhow, Low, Tried};
        assert_eq!(passes(&[BRACE_NEEDED]), []);
        assert_eq!(passes(&[PART_TRIED, BRACE_NEEDED]), [Low, Tried]);
        assert_eq!(
            passes(&[PART_TRIED, FLOOR_NEEDED, BRACE_NEEDED]),
            [Low, Tried]
        );
        // One above waits for more hands, for somebody to come down or to step aside, or has another crew: what is low
        // stays in, and who could take that one is asked for.
        for waits in [
            CREW_MISSING,
            NOBODY_REACHES,
            STOOD_ON,
            STOOD_UNDER,
            "member.lets-pass",
            "member.part-assigned",
        ] {
            assert_eq!(passes(&[PART_TRIED, waits, BRACE_NEEDED]), [Tried]);
        }
        // Nor does it come out as one goes where it has no place, which comes last.
        assert_eq!(
            passes(&[PART_TRIED, NO_PLACE_BESIDE, BRACE_NEEDED]),
            [Tried, Anyhow]
        );
        assert_eq!(passes(&[NO_PLACE_BESIDE]), [Anyhow]);
    }

    /// #11640: a part that was tried counts as tried while the build, and who stood by from outside, are as they were.
    #[test]
    fn i11640_a_part_counts_as_tried_while_all_is_as_it_was() {
        let id = |n| Id::new(replica::ids::Scope([1; 16]), n).unwrap();
        let (by, one, stood) = (id(1), id(2), Vec3::new(1_000_000, 0, 2_000_000));
        let tried = TakeTried {
            by,
            filled: vec![1, 2, 5],
            beside: vec![(one, stood)],
        };
        let same = |by, filled: &[u64], at: Option<Vec3>| {
            let filled = filled.iter().copied();
            tried.same((by, false), filled, |b| at.filter(|_| b == one))
        };
        assert!(same(by, &[1, 2, 5], Some(stood)));
        assert!(!same(id(3), &[1, 2, 5], Some(stood)), "another take-apart");
        assert!(!same(by, &[1, 2], Some(stood)), "one came out");
        assert!(!same(by, &[1, 2, 4], Some(stood)), "one out, another in");
        let off = Vec3::new(stood.x + 2_000_000, 0, stood.z);
        assert!(!same(by, &[1, 2, 5], Some(off)), "they moved off");
        assert!(!same(by, &[1, 2, 5], None), "they left the world");
        let filled = [1, 2, 5].into_iter();
        let waits = tried.same((by, true), filled, |_| Some(stood));
        assert!(!waits, "somebody is up on it now, or a crew has it");
    }

    /// #9242: a part 3.6 m by 1.2 m on the ground is kept clear of along its middle, by a hold's reach and half a metre off
    /// its long sides, whichever corner its outline starts from.
    #[test]
    fn i9242_a_lying_part_is_kept_clear_of_off_its_long_sides() {
        let lay = [[-600, 0], [600, 0], [600, -3_600], [-600, -3_600]].map(|p| p.map(|v| v * 1000));
        let turned = [lay[1], lay[2], lay[3], lay[0]];
        for q in [lay, turned] {
            let (mut way, by) = clear_of_lay(&q);
            way.sort_by_key(|p| p.z);
            assert_eq!(way, [-3_600_000, 0].map(|z| Vec3::new(0, 0, z)));
            assert_eq!(by, 600_000 + STEP_CLEAR_WORK);
        }
    }

    /// #8776: a carrier who waits counts as one who has not come to their place; one whose follow was replaced or goes on,
    /// or whose earlier one ended so, does not.
    #[test]
    fn i8776_a_carrier_who_waits_has_not_come_to_their_place() {
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        for why in [
            "souls:no-way",
            "souls:follow-lost-place",
            "souls:order-target-gone",
        ] {
            assert!(short_of_its_place(Some((id(3), why)), id(3)), "{why}");
            assert!(!short_of_its_place(Some((id(2), why)), id(3)), "{why}");
        }
        assert!(!short_of_its_place(
            Some((id(3), sim::orders::REPLACED)),
            id(3)
        ));
        assert!(!short_of_its_place(None, id(3)));
    }

    /// #9202: a crew's walk given up for a body names it in its words and as its fact, one and the same; a member, whom
    /// nobody is asked to move, and the ground are in the words alone. When it is tried again is not said here.
    #[test]
    fn a_walk_given_up_names_one_body_in_its_words_and_its_fact() {
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let stood = Vec3::new(67_100_000, 0, -26_081_000);
        let there = |member| {
            Some(InTheWay {
                body: id(9),
                stood,
                member,
            })
        };
        let place = "a carrier could not reach its working place";
        for (by, until, said, named) in [
            (
                there(false),
                Until::Ground,
                ": 07:9 is in the way",
                Some((id(9), stood)),
            ),
            (
                there(false),
                Until::At(0),
                ": 07:9 is in the way",
                Some((id(9), stood)),
            ),
            (there(true), Until::At(0), ": a member is in the way", None),
            (None, Until::Ground, ": no ground leads there for it", None),
            (None, Until::At(0), ", though the ground leads there", None),
            (
                None,
                Until::Low(0, true),
                ": something hangs too low there for its head",
                None,
            ),
            (
                None,
                Until::Low(0, false),
                ": it has little room beside something too low for its head",
                None,
            ),
        ] {
            let kept = KeptOff {
                by,
                until,
                rounds: 0,
                back: false,
            };
            if by.is_some() {
                let (hidden, fact) = off_given_up(&kept, |_| false);
                assert_eq!(fact, None);
                assert!(!hidden.detail.contains("07:9"));
                assert!(
                    kept.changed(|| false, |_| None),
                    "internal movement still observed"
                );
            }
            let (r, fact) = off_given_up(&kept, |_| true);
            assert_eq!(
                (r.name, r.detail, fact),
                ("member.place-unreachable", format!("{place}{said}"), named)
            );
        }
    }

    #[test]
    fn joined_clearance_does_not_take_a_claimed_empty_hand() {
        use replica::bodies::{Body, Class, Family, Resource, SkillShape, Want};
        let name = |n: &str| Name::new(n).unwrap();
        let body = Id::new(Scope([7; 16]), 1).unwrap();
        let tree = Tree::start(body, name("test:body"));
        let rules = Rules::default();
        let hand = name("test:hand");
        let legs = name("test:legs");
        let mut claims = Body::new(Family {
            name: name("test:body"),
            resources: vec![
                Resource {
                    name: hand.clone(),
                    class: Class::Manipulator,
                    slot: Some(1),
                },
                Resource {
                    name: legs.clone(),
                    class: Class::Locomotion,
                    slot: None,
                },
            ],
        });
        let skill = |r| SkillShape {
            name: name("test:skill"),
            claims: vec![Want::Named(r)],
            blocks: vec![],
            cancelled_by: vec![],
        };
        assert!(clearance_hands_free(&tree, &rules, body, &claims));
        claims.start(1, &skill(legs)).unwrap();
        assert!(clearance_hands_free(&tree, &rules, body, &claims));
        claims.start(2, &skill(hand)).unwrap();
        assert!(sim::slots::hands::in_slot(&tree, body, 1).is_none());
        assert!(!clearance_hands_free(&tree, &rules, body, &claims));
        claims.end(2);
        assert!(clearance_hands_free(&tree, &rules, body, &claims));
    }

    #[test]
    fn joined_clearance_does_not_charge_a_replacement_for_failed_places() {
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let (join, ground, next) = (id(1), id(2), id(3));
        let mut c = JoinedClearance {
            crossing: None,
            child: id(4),
            walk: None,
            boxed: None,
            rejected: BTreeMap::new(),
        };
        for i in 0..sim::spots::RINGS {
            c.rejected.insert(
                (join, ground, Vec3::new(i, 0, 0)),
                ClearanceRejection {
                    ground_version: 4,
                    body_blocked: false,
                    tried_again: false,
                },
            );
        }
        assert!(c.full(join, ground));
        assert!(!c.full(next, ground));
        assert!(!c.full(join, id(5)));
        c.retain(ground, |j| j == next);
        assert!(c.rejected.is_empty());
        assert!(!c.full(next, ground));
    }

    #[test]
    fn joined_clearance_reopens_the_exact_rejected_point_once_under_the_same_join() {
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let join = id(2);
        let ground = id(1);
        let original = Vec3::new(66_020_000, 0, -26_950_000);
        let key = (join, ground, original);
        let mut clearance = JoinedClearance {
            crossing: None,
            child: id(4),
            walk: None,
            boxed: None,
            rejected: BTreeMap::from([(
                key,
                ClearanceRejection {
                    ground_version: 4,
                    body_blocked: false,
                    tried_again: false,
                },
            )]),
        };
        assert!(clearance.retry_points(join, ground, 4).next().is_none());
        assert!(clearance.retry_points(id(3), ground, 5).next().is_none());
        assert_eq!(
            clearance.retry_points(join, ground, 5).collect::<Vec<_>>(),
            [original]
        );
        clearance.rejected.get_mut(&key).unwrap().body_blocked = true;
        // The proposed recovery chord still has to pass the live body and terrain checks.
        assert_eq!(
            clearance.retry_points(join, ground, 4).collect::<Vec<_>>(),
            [original]
        );
        clearance.rejected.get_mut(&key).unwrap().tried_again = true;
        assert!(clearance.retry_points(join, ground, 6).next().is_none());
    }

    #[test]
    fn blocked_place_names_the_worker_and_that_the_ground_must_change() {
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let at = Vec3::new(67_000_000, 0, -26_081_000);
        let kept = KeptOff {
            by: None,
            until: Until::Ground,
            rounds: 0,
            back: false,
        };
        let r = off_place(id(6), id(1), at, &kept);
        assert_eq!(r.name, "member.place-unreachable");
        assert_eq!(
            r.detail,
            "07:6 could not reach the working place at (67000, -26081) mm on 07:1: no ground leads there for it. The builders have nothing to do for this: the place is tried again once the ground there has changed or a member joins or leaves. Next, clear the place, or let another worker join."
        );
    }

    /// #9185: a place a body stands in the way of says who, that the builders have nothing to do, and asks nobody to
    /// join again.
    #[test]
    fn a_place_a_body_stands_in_the_way_of_names_that_body_and_asks_no_builder_for_anything() {
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let at = Vec3::new(67_000_000, 0, -26_081_000);
        let kept = |by, until| KeptOff {
            by,
            until,
            rounds: 0,
            back: false,
        };
        let back = |by| KeptOff {
            back: true,
            ..kept(by, Until::At(0))
        };
        let there = |member| {
            Some(InTheWay {
                body: id(9),
                stood: at,
                member,
            })
        };
        let place = "07:6 could not reach the working place at (67000, -26081) mm on 07:1";
        let wait = "The builders have nothing to do for this: the place is tried again";
        for (kept, said) in [
            (
                kept(there(false), Until::At(0)),
                format!(
                    "{place}: 07:9 is in the way. {wait} once 07:9 has moved, or a minute on. Next, 07:9 moves away."
                ),
            ),
            (
                kept(there(true), Until::At(0)),
                format!(
                    "{place}: 07:9 is in the way. {wait} once 07:9 has moved, or a minute on. Next, both wait."
                ),
            ),
            (
                back(there(true)),
                format!(
                    "{place}: 07:9 is in the way. {wait} once 07:9 has moved, or a minute on. Next, 07:9 stands back."
                ),
            ),
            (
                kept(there(false), Until::Ground),
                format!(
                    "{place}: 07:9 is in the way. {wait} once 07:9 has moved, or the ground there has changed. Next, 07:9 moves away."
                ),
            ),
            (
                kept(None, Until::At(0)),
                format!("{place}, though the ground leads there. {wait} a minute on."),
            ),
            (
                kept(None, Until::Low(0, true)),
                format!(
                    "{place}: something hangs too low there for its head. {wait} by another member, or a minute on. Next, one of no more than 1800 mm joins."
                ),
            ),
            (
                kept(None, Until::Low(0, false)),
                format!(
                    "{place}: it has little room beside something too low for its head. {wait} by another member, or a minute on."
                ),
            ),
        ] {
            let r = off_place(id(6), id(1), at, &kept);
            assert_eq!((r.name, r.detail), ("member.place-unreachable", said));
        }
    }

    /// #11082: with the same one in its way who keeps its place, each wait is longer than the last, half an hour at the
    /// most, and says so. Another one there, or the same elsewhere, is waited for as at first.
    #[test]
    fn i11082_a_place_that_one_stays_in_the_way_of_is_tried_ever_less_often() {
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let at = Vec3::new(67_000_000, 0, -26_081_000);
        let kept = |who, stood| KeptOff {
            by: Some(InTheWay {
                body: id(who),
                stood,
                member: false,
            }),
            until: Until::At(STATION_AGAIN),
            rounds: 0,
            back: false,
        };
        let mut was = kept(9, at);
        for minutes in [2, 4, 8, 16, 30, 30] {
            let mut again = kept(9, at);
            again.again(&was, 0);
            let up = minutes * STATION_AGAIN;
            assert!(!again.due(up - 1) && again.due(up), "{minutes}");
            let said = off_place(id(6), id(1), at, &again).detail;
            let or = format!("once 07:9 has moved, or {minutes} minutes have passed. Next, 07:9");
            assert!(said.contains(&or), "{said}");
            was = again;
        }
        for mut other in [kept(8, at), kept(9, Vec3::ZERO)] {
            other.again(&was, 0);
            assert!(other.due(STATION_AGAIN));
        }
    }

    #[test]
    fn i9380_a_hidden_occupant_can_move_without_being_named() {
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let who = id(9);
        let at = Vec3::new(67_000_000, 0, -26_081_000);
        let old = InTheWay {
            body: who,
            stood: at,
            member: false,
        };
        let kept = KeptOff {
            by: None,
            until: Until::Near(STATION_AGAIN, Some(old)),
            rounds: 0,
            back: false,
        };
        let said = off_place(id(6), id(1), at, &kept);
        assert!(!said.detail.contains(&show(who)));
        assert!(!said.detail.contains("no ground"));
        assert!(kept.tested().is_none());
        let untouched = || panic!("a near wait must not rescan ground");
        // One direct body lookup at each clock sample. A second
        // enumeration, even for a hidden occupant, would panic here.
        for now in (0..STATION_AGAIN).step_by(50_000) {
            let reads = std::cell::Cell::new(0);
            assert!(!kept.due(now));
            assert!(!kept.changed(untouched, |id| {
                reads.set(reads.get() + 1);
                assert_eq!(id, who);
                Some(at)
            }));
            assert_eq!(reads.get(), 1);
        }
        assert!(kept.changed(untouched, |_| None));
        assert!(kept.changed(untouched, |_| Some(Vec3::ZERO)));
        assert!(!kept.due(STATION_AGAIN - 1));
        assert!(kept.due(STATION_AGAIN));
    }

    #[test]
    fn i9380_a_person_must_keep_every_available_fine_place() {
        use replica::kinds::sizes::Size::{Giant, Standard};
        let points =
            sim::spots::fine_places(Vec3::ZERO, crate::bodies::ON_PLACE).collect::<Vec<_>>();
        assert_eq!(points.len(), 24);
        let kept = |x, y, size| {
            points
                .iter()
                .all(|&p| sim::spots::kept_by_standing(Standard, p, true, size, Vec3::new(x, y, 0)))
        };
        assert!(kept(499_999, 0, Standard));
        assert!(!kept(500_000, 0, Standard));
        assert!(kept(500_000, 0, Giant));
        assert!(!kept(0, 5_000_000, Giant));
    }

    /// #9185: a place nothing leads to is tried again once the ground leads there, never by the clock; one a body is in
    /// the way of once that body is [`crate::assembly::moved_off`] or gone, and at its time.
    #[test]
    fn a_kept_off_station_is_tried_again_once_the_ground_or_the_body_has_changed() {
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let at = Vec3::new(1_000_000, 0, 0);
        let wall = KeptOff {
            by: None,
            until: Until::Ground,
            rounds: 0,
            back: false,
        };
        assert!(!wall.changed(|| false, |_| None) && !wall.due(Micros::MAX));
        assert!(wall.changed(|| true, |_| None));
        let by = Some(InTheWay {
            body: id(9),
            stood: at,
            member: false,
        });
        for until in [Until::Ground, Until::At(60)] {
            let sat = KeptOff {
                by,
                until,
                rounds: 0,
                back: false,
            };
            assert!(!sat.changed(|| false, |_| Some(at)));
            assert!(sat.changed(|| false, |_| Some(Vec3::new(1_200_000, 0, 0))));
            assert!(sat.changed(|| false, |_| None));
        }
        let stands = KeptOff {
            by,
            until: Until::At(60),
            rounds: 0,
            back: false,
        };
        assert!(!stands.changed(|| true, |_| Some(at)));
        assert!(!stands.due(59) && stands.due(60));
        // #8145: what hangs too low there for its head, once it is gone, and at its time; what hangs on its way there, at
        // its time, for the ground leads there all along.
        for there in [true, false] {
            let low = KeptOff {
                by: None,
                until: Until::Low(60, there),
                rounds: 0,
                back: false,
            };
            assert!(!low.changed(|| false, |_| None));
            assert_eq!(low.changed(|| true, |_| None), there);
            assert!(!low.due(59) && low.due(60));
        }
    }

    /// #8145: who is asked instead of those kept off for their head alone. Two tall ones who joined first, a place too
    /// low for either: no one change puts both the others in front, so they are asked together at last.
    #[test]
    fn i8145_others_stand_in_for_one_or_for_all_who_are_kept_off() {
        let orders = |kept: &[bool]| stand_ins(kept);
        assert!(orders(&[false; 4]).is_empty() && orders(&[true; 4]).is_empty());
        let one = orders(&[true, false, false]);
        assert_eq!(
            one,
            [(Some((0, 1)), vec![1, 0, 2]), (Some((0, 2)), vec![2, 1, 0])]
        );
        let two = orders(&[true, true, false, false]);
        assert_eq!(two.len(), 5);
        let both = |o: &[usize]| o[..2].iter().all(|k| *k > 1);
        assert!(two[..4].iter().all(|(pair, o)| pair.is_some() && !both(o)));
        assert_eq!(two[4], (None, vec![2, 3, 0, 1]));
    }

    /// Who is sent, of `all` by index, for a crew of two at `t` s, each of `shut` a member and a place too low for them till
    /// then: the choice as [`Engine::member_builds`] makes it, with nothing else in the way (#8145).
    fn sent(
        all: &[Member],
        tall: &[bool],
        shut: &BTreeMap<(usize, usize), i64>,
        turns: &BTreeMap<Id, Turn>,
        t: i64,
    ) -> Option<Vec<usize>> {
        let open = |order: &[usize], fresh: bool| {
            (order[..2].iter().enumerate())
                .all(|(p, &m)| shut.get(&(m, p)).is_none_or(|due| !fresh && t >= *due))
        };
        let kept = |m: usize, still: bool| {
            (shut.iter()).any(|(&(who, _), due)| who == m && !(still && t >= *due))
        };
        let who = |still| -> Vec<bool> { (0..all.len()).map(|m| kept(m, still)).collect() };
        let joined: Vec<usize> = (0..all.len()).collect();
        let order = if open(&joined, false) {
            joined
        } else {
            let late = shut.values().any(|due| t >= *due);
            instead((&who(false), &who(true)), late, |(swap, order), fresh| {
                let best = swap.map_or((i64::MAX, 0), |(_, j)| {
                    (if j < 2 { 1 } else { -1 }, i64::from(tall[j]))
                });
                open(order, fresh).then(|| (best, order.clone()))
            })?
        };
        let free: Vec<&Member> = order.iter().map(|&k| &all[k]).collect();
        let turn = in_turn(&free, 2, 0, turns, |turn, fresh| {
            let at = |m: &&Member| all.iter().position(|a| a.body == m.body).unwrap();
            let turn: Vec<usize> = turn.iter().map(at).collect();
            open(&turn, fresh).then_some(turn)
        });
        Some(turn.map_or(order, |(_, turn)| turn))
    }

    /// `n` members, in the order they joined.
    fn joined(n: u64) -> Vec<Member> {
        let id = |n| Id::new(Scope([1; 16]), n).unwrap();
        (1..=n)
            .map(|n| Member {
                role: Name::new(replica::activity::ANY).unwrap(),
                body: id(n),
                soul: id(10 + n),
                link: id(20 + n),
                intent: id(30 + n),
            })
            .collect()
    }

    /// #9142: the second at a side of a standing part is sent to where it has room beside the first and reaches the part.
    /// From as far out as a lifter walks it would not.
    #[test]
    fn i9142_the_second_at_a_side_of_a_standing_part_has_room_and_reaches_it() {
        use sim::activity::carry::{GRIP_REACH, raise};
        let size = replica::kinds::sizes::Size::Standard;
        let spec = Spec {
            height: 6_096_000,
            half_width: 609_500,
            half_thick: 38_000,
            crew: 4,
            symmetric: true,
        };
        let lifts = spec.half_width + raise::Raise::side_for(size);
        for way in [-1, 1] {
            let at = |side: i64, along: i64| Vec3::new(side * lifts, 0, way * along);
            let far = raise::FILE;
            let places = [
                (2, at(1, far)),
                (0, at(-1, 0)),
                (3, at(-1, far)),
                (1, at(1, 0)),
            ];
            let world = sim::ground::scene::Xform::IDENTITY;
            let held = held_from(world, &spec, &places, |_| size).unwrap();
            assert_eq!(held.iter().map(|h| h.0).collect::<Vec<_>>(), [2, 0, 3, 1]);
            let room = size.apart_mm(size) * 1000 + sim::spots::WAY_SLACK;
            for (second, first) in [(0, 3), (2, 1)] {
                let (_, own, on) = held[second];
                assert_eq!((own, on.z), (on, way * room));
                assert_eq!((held[first].1.z, held[first].1.x), (0, on.x));
                let post = Vec3::new(on.x.signum() * spec.half_width, 0, 0);
                assert!(apart(on, post) <= GRIP_REACH, "{}", apart(on, post));
                let out = Vec3::new(on.x.signum() * lifts, 0, on.z);
                assert!(apart(out, post) > GRIP_REACH, "{}", apart(out, post));
            }
        }
    }

    /// #9142: one of those at a standing part who stopped short of its hold keeps its place among them: who comes next
    /// is counted after it, not in its stead, and is the only one sent.
    #[test]
    fn i9142_one_whose_hands_are_not_on_a_standing_part_yet_is_still_one_of_its_crew() {
        let all = joined(4);
        let hold = |m: &Member| grips::Hold {
            body: m.body,
            grip: String::new(),
            at: Vec3::ZERO,
            hands: [Vec3::ZERO; 2],
        };
        let holds = [hold(&all[1]), hold(&all[0])];
        let got = who_takes(&holds, &all[..3], &[&all[3]]);
        let want = [(1, true), (0, true), (2, false), (3, false)];
        assert_eq!(got, want.map(|(k, on)| (all[k].body, on)));
        // All with their hands on it: only who comes is new.
        let got = who_takes(&holds, &all[..2], &[&all[2], &all[3]]);
        let want = [(1, true), (0, true), (2, false), (3, false)];
        assert_eq!(got, want.map(|(k, on)| (all[k].body, on)));
    }

    /// #8145: nor do turns send those too tall back for good ([`in_turn`]). Who goes is chosen again whenever somebody's
    /// minute is up, so one of them can take the place of a crew that is on its way. A crew that fits begins after 15 s.
    #[test]
    fn i8145_turns_never_send_those_too_tall_back_for_good() {
        let all = joined(5);
        let begins = |tall: &[bool], low: &[usize], each: i64, turns: &BTreeMap<Id, Turn>| {
            let mut shut = BTreeMap::<(usize, usize), i64>::new();
            let (mut t, mut on_way) = (0, None);
            while t < 900 {
                let due = shut.values().copied().filter(|due| *due > t).min();
                let Some(order) = sent(&all[..tall.len()], tall, &shut, turns, t) else {
                    (t, on_way) = (due?, None);
                    continue;
                };
                let crew = [order[0], order[1]];
                let since = match on_way {
                    Some((was, since)) if was == crew => since,
                    _ => t,
                };
                on_way = Some((crew, since));
                let failed: Vec<_> = (low.iter().filter(|p| tall[crew[**p]]))
                    .map(|&p| (crew[p], p))
                    .collect();
                let end = since + if failed.is_empty() { 15 } else { each };
                if let Some(due) = due.filter(|due| *due < end) {
                    t = due;
                    continue;
                }
                if failed.is_empty() {
                    return Some(end);
                }
                (t, on_way) = (end, None);
                shut.extend(failed.into_iter().map(|f| (f, end + 60)));
            }
            None
        };
        for n in [4, 5] {
            // When each one's last turn ended: every order of them, and with four also two or more at once.
            for code in 0..usize::pow(n, u32::try_from(n).unwrap()) {
                let ended: Vec<usize> = (0..n)
                    .map(|k| code / usize::pow(n, u32::try_from(k).unwrap()) % n)
                    .collect();
                if n == 5 && ended.iter().collect::<BTreeSet<_>>().len() < n {
                    continue;
                }
                let turns = (all.iter().zip(&ended))
                    .map(|(m, at)| {
                        let ended = Some(Micros::try_from(*at).unwrap());
                        (
                            m.body,
                            Turn {
                                ended,
                                ..Turn::default()
                            },
                        )
                    })
                    .collect();
                for who in 0..(1_u32 << n) {
                    let who: Vec<bool> = (0..n).map(|k| (who >> k) & 1 == 1).collect();
                    for low in [&[0][..], &[1], &[0, 1]] {
                        if who.iter().filter(|t| !**t).count() < low.len() {
                            continue;
                        }
                        for each in [20, 45] {
                            assert!(
                                begins(&who, low, each, &turns).is_some(),
                                "{who:?} {low:?} {each} {ended:?}"
                            );
                        }
                    }
                }
            }
        }
    }

    /// #8145: nobody who could go is left out for good, by the choice stepped through time. A crew of two; each try of one
    /// who is too tall for its place takes `each` seconds, and that place is shut to it for a minute after it. When a crew
    /// that fits goes, and None if none ever does.
    #[test]
    fn i8145_those_too_tall_never_relieve_each_other_for_good() {
        let all = joined(5);
        let begins = |tall: &[bool], low: &[usize], each: i64| {
            let (mut t, mut shut) = (0, BTreeMap::<(usize, usize), i64>::new());
            while t < 3_000 {
                let order = sent(&all[..tall.len()], tall, &shut, &BTreeMap::new(), t);
                let Some(order) = order else {
                    t += 1;
                    continue;
                };
                let fails = |p: &&usize| tall[order[**p]];
                let failed: Vec<(usize, usize)> =
                    low.iter().filter(fails).map(|&p| (order[p], p)).collect();
                if failed.is_empty() {
                    return Some(t);
                }
                t += each;
                shut.extend(failed.into_iter().map(|f| (f, t + 60)));
            }
            None
        };
        let (tall, usual) = (true, false);
        for each in [10, 21, 30, 45, 61] {
            // Three tall ones and two usual ones: the first fails once, then the other usual one goes in its stead.
            let five = [tall, usual, tall, tall, usual];
            assert_eq!(begins(&five, &[0], each), Some(each));
            assert_eq!(
                begins(&[tall, tall, usual, usual], &[0, 1], each),
                Some(each)
            );
        }
        for n in 2..=5 {
            for who in 0..(1_u32 << n) {
                let who: Vec<bool> = (0..n).map(|k| (who >> k) & 1 == 1).collect();
                for low in [&[0][..], &[1], &[0, 1]] {
                    let enough = who.iter().filter(|t| !**t).count() >= low.len();
                    for each in (5..100).step_by(5) {
                        assert_eq!(
                            begins(&who, low, each).is_some(),
                            enough,
                            "{who:?} {low:?} {each}"
                        );
                    }
                }
            }
        }
    }

    /// #9185: work that needs a kept-off place gives way to the next part, then to the next place; with nothing else to
    /// do its reason is the build's, and once its time is up it is tried again. A place whose time is up never comes
    /// before other work.
    #[test]
    fn a_kept_off_station_gives_way_to_other_work_and_is_tried_again_when_its_time_is_up() {
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let ground = id(1);
        let v = |x: i64| Vec3::new(x, 0, 0);
        let off = |x: i64, again: Micros| StationOff {
            body: id(3),
            node: ground,
            at: v(x),
            kept: KeptOff {
                by: None,
                until: Until::At(again),
                rounds: 0,
                back: false,
            },
            joins: BTreeSet::new(),
            said: refusal("member.place-unreachable", x.to_string()),
        };
        // Parts 11 and 12, for places 1 and 2, in that order; a part's station is at its own number.
        let choose = |avoid: &BTreeSet<(u64, Id)>| {
            [(1, 11), (1, 12), (2, 11), (2, 12)]
                .into_iter()
                .find(|&(slot, part)| !avoid.contains(&(slot, id(part))))
                .map(|(slot, part)| {
                    let at = i64::try_from(part).unwrap();
                    (
                        Some((id(part), slot)),
                        vec![(ground, v(at), Quat::IDENTITY)],
                    )
                })
                .ok_or_else(|| refusal("member.part-missing", ""))
        };
        let job = |off: &[StationOff], now| {
            around_stations(
                off,
                &[id(3)],
                now,
                choose,
                |_| None,
                |s, _| assert!(!s.low()),
            )
            .map(|w| w.0)
        };
        assert_eq!(job(&[], 0).unwrap(), Some((id(11), 1)));
        assert_eq!(job(&[off(11, 60)], 0).unwrap(), Some((id(12), 1)));
        assert_eq!(job(&[off(11, 60)], 60).unwrap(), Some((id(12), 1)));
        let both = [off(11, 60), off(12, 90)];
        let said = job(&both, 59).unwrap_err().refusal;
        assert_eq!(
            (said.name, said.detail.as_str()),
            ("member.place-unreachable", "11")
        );
        assert_eq!(job(&both, 60).unwrap(), Some((id(11), 1)));
        // #8145: too low for the head of the one who was sent there, the place is still another's to go to.
        let low = StationOff {
            kept: KeptOff {
                by: None,
                until: Until::Low(60, true),
                rounds: 0,
                back: false,
            },
            ..off(11, 0)
        };
        for (who, part) in [(3, 12), (4, 11)] {
            let low = std::slice::from_ref(&low);
            let passed = std::cell::Cell::new(0);
            let count = |s: &StationOff, _| passed.set(passed.get() + usize::from(s.low()));
            let work = around_stations(low, &[id(who)], 0, choose, |_| None, count);
            assert_eq!(work.unwrap().0, Some((id(part), 1)), "{who}");
            assert_eq!(passed.get(), usize::from(who == 3), "{who}");
        }
        // #9142: in a take-apart another goes in its stead where its head or others of its build kept it off, and nobody
        // where the ground or a stranger does.
        let by = |member| {
            Some(InTheWay {
                body: id(9),
                stood: v(0),
                member,
            })
        };
        for (by, until, goes) in [
            (None, Until::At(60), true),
            (by(true), Until::At(60), true),
            (None, Until::Low(60, false), true),
            (by(false), Until::At(60), false),
            (None, Until::Ground, false),
            (None, Until::Near(60, None), false),
        ] {
            let kept = StationOff {
                kept: KeptOff {
                    by,
                    until,
                    rounds: 0,
                    back: false,
                },
                ..off(11, 0)
            };
            assert_eq!(kept.lets_another(id(3), ground, v(11)), goes);
            assert!(!kept.lets_another(id(4), ground, v(11)));
            assert!(!kept.lets_another(id(3), ground, v(12)));
        }
        // #9363: do not reclaim a crossing station even when its ordinary
        // timer has expired. Another piece or another place can be used now.
        let across = |w: &Work| {
            (w.0 == Some((id(11), 1))).then(|| {
                crate::assembly::way_blocked(Some(sim::activity::Tested::Body(id(8))), "crossing")
            })
        };
        assert_eq!(
            around_stations(&[], &[], 0, |_| choose(&BTreeSet::new()), across, |_, _| ())
                .unwrap_err()
                .tested,
            Some(sim::activity::Tested::Body(id(8)))
        );
        assert_eq!(
            around_stations(&[], &[], 0, choose, across, |_, _| ())
                .unwrap()
                .0,
            Some((id(12), 1))
        );
        assert_eq!(
            around_stations(&both, &[], 60, choose, across, |_, _| ())
                .unwrap()
                .0,
            Some((id(11), 2))
        );
        assert_eq!(job(&[], 0).unwrap(), Some((id(11), 1)));
    }

    /// #7794: a part's own outline is its two level sides, however it is turned: standing it is only as deep as it is;
    /// one that leans has none.
    #[test]
    fn i7794_a_parts_own_outline_is_its_level_sides() {
        for file in [
            "construction/rack_upright_12ft.json",
            "carpentry/timber_bent.json",
        ] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../content/kinds")
                .join(file);
            let load = Load::of(&parse(&std::fs::read_to_string(path).unwrap()).unwrap()).unwrap();
            let half = load.half;
            assert!(half.z < half.x && half.x < half.y, "{file}: {half:?}");
            let spans = |rot: Quat| {
                let x = sim::ground::scene::Xform {
                    pos: Vec3::ZERO,
                    rot,
                };
                let q = own_outline(&load, &x)?;
                let span = |i: usize| {
                    let of = q.map(|p| p[i]);
                    (of.iter().max().unwrap() - of.iter().min().unwrap()) / 2_000
                };
                Some([span(0), span(1)])
            };
            let (wide, thin) = (half.x / 1_000, half.z / 1_000);
            assert_eq!(spans(Quat::IDENTITY), Some([wide, thin]), "{file} stands");
            let turned = spans(Quat::from_yaw_mdeg(90_000).unwrap()).unwrap();
            assert!(
                (turned[0] - thin).abs() <= 1 && (turned[1] - wide).abs() <= 1,
                "{file} turned: {turned:?}"
            );
            // 15 degrees off upright.
            let leans = Quat::new(1_064_555_814, 140_151_432, 0, 0).unwrap();
            assert_eq!(spans(leans), None, "{file} leans");
        }
    }

    /// #9070 (R88): for each shipped part with `crew.carry_mm`, laid as it is carried, the world's build stands its
    /// back and front carriers as far along it as a Soul's client does. The client's formula (soul
    /// `src/carry/carry.mjs`, `loadOf` and `gripSpot`), restated: along = `p[axis] - middle` for the entry's back and
    /// front places `p` (mm, its own frame; `axis` its long axis, `middle` half its height when that is y, else 0),
    /// from the load's middle on the plan along its + end. Across, the two differ by design: the world stands them
    /// `put_off_mm` off the line on opposite sides (the front on its left), the client on the line while unseated.
    #[test]
    fn i9070_each_parts_carriers_stand_as_far_along_it_as_the_client_says() {
        for (file, off) in [
            ("construction/deck_beam.json", 450_000),
            ("construction/rack_beam.json", 450_000),
            ("carpentry/timber_rail.json", 450_000),
            ("construction/plywood_sheet.json", 0),
            ("construction/two_by_four.json", 0),
            ("construction/stair_flight.json", 0),
            ("construction/rack_upright_12ft.json", 0),
        ] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../content/kinds")
                .join(file);
            let bytes = std::fs::read_to_string(path).unwrap();
            let entry = parse(&bytes).unwrap();
            let k = entry.get("kind").and_then(Json::str).unwrap().to_owned();
            let text = replica::kinds::entry::entry_to_kind(&bytes).unwrap();
            let mut kinds = replica::kinds::Kinds::default();
            let full = kinds.load(&[(&k, &text)])[0].clone();
            let carry = replica::kinds::crew::Crew::read(&entry)
                .unwrap()
                .and_then(|c| c.carry_mm)
                .unwrap();
            let bounds: Vec<i64> = entry
                .get("geometry")
                .and_then(|g| g.get("bounds_mm"))
                .and_then(Json::arr)
                .unwrap()
                .iter()
                .map(|v| match v {
                    Json::Int(n) => i64::try_from(*n).unwrap(),
                    _ => panic!("a bound"),
                })
                .collect();
            let entries = Json::Obj(vec![(k.clone(), entry)]);
            let stated = Stated::read(&entries);
            let load = &stated.loads[&k];
            // Laid as it is carried, at the origin.
            let pose = load.turn;
            let bodies = [1, 2].map(|n| Id::new(Scope([7; 16]), n).unwrap());
            let got = stations(
                load,
                &stated.grips[&k],
                (Vec3::ZERO, pose),
                &entries,
                &full,
                &bodies.map(|id| (id, replica::kinds::sizes::Size::Standard)),
                |_, _, _| None,
            )
            .unwrap();
            // The client's: its long axis and middle, and its line on the plan, its + end ahead.
            let axis = [load.long.x, load.long.y, load.long.z]
                .iter()
                .position(|&c| c != 0)
                .unwrap();
            let middle = if axis == 1 { bounds[1] / 2 } else { 0 };
            let along = carry.map(|p| (p[axis] - middle) * 1_000);
            let mid = pose.rotate(load.middle).unwrap();
            let line = pose.rotate(load.long).unwrap();
            let l = (line.x as f64).hypot(line.z as f64);
            let (ux, uz) = (line.x as f64 / l, line.z as f64 / l);
            // The front first, then the back.
            for (p, (a, across)) in got.iter().zip([(along[1], -off), (along[0], off)]) {
                let (dx, dz) = ((p.x - mid.x) as f64, (p.z - mid.z) as f64);
                let (said_along, said_across) = (dx * ux + dz * uz, uz * dx - ux * dz);
                assert!(
                    (said_along - a as f64).abs() <= 1.0,
                    "{file}: along {said_along} vs the client's {a}"
                );
                assert!(
                    (said_across - across as f64).abs() <= 1.0,
                    "{file}: across {said_across} vs {across}"
                );
            }
        }
    }

    #[test]
    fn lying_end_stations_use_the_part_fields_from_the_served_catalogue() {
        let bytes = include_str!("../../../../content/kinds/construction/deck_beam.json");
        let entry = parse(bytes).unwrap();
        let k = entry.get("kind").and_then(Json::str).unwrap().to_owned();
        let text = replica::kinds::entry::entry_to_kind(bytes).unwrap();
        let mut kinds = replica::kinds::Kinds::default();
        let names = kinds.load(&[(&k, &text)]);
        let full = &names[0];
        let entries = Json::Obj(vec![(k.clone(), entry)]);
        let stated = Stated::read(&entries);
        let bodies = [1, 2].map(|n| Id::new(Scope([7; 16]), n).unwrap());
        let positions = |origin| {
            stations(
                &stated.loads[&k],
                &stated.grips[&k],
                (origin, Quat::IDENTITY),
                &entries,
                full,
                &bodies.map(|id| (id, replica::kinds::sizes::Size::Standard)),
                |_, _, _| None,
            )
        };
        // #9070: as far along it as its entry's `crew.carry_mm` says, `crew.put_off_mm` off its line, the front on
        // its left (-x, its length along +z).
        let crew = replica::kinds::crew::Crew::read(&entries.get(&k).unwrap().clone())
            .unwrap()
            .unwrap();
        let [back, front] = crew.carry_mm.unwrap();
        let off = crew.put_off_mm.unwrap() * 1_000;
        let points = positions(Vec3::ZERO).unwrap();
        assert_eq!(
            points,
            [
                Vec3::new(-off, 0, front[2] * 1_000),
                Vec3::new(off, 0, back[2] * 1_000)
            ]
        );
        assert_eq!(
            points,
            [
                Vec3::new(-450_000, 0, 760_000),
                Vec3::new(450_000, 0, -760_000)
            ]
        );
        assert_eq!(
            positions(Vec3::new(0, 0, i64::MAX)).unwrap_err().name,
            "member.stance-invalid"
        );
    }

    /// #9070: the build stands a crew where the part's entry says (`crew`), the source a Soul's client reads too: a
    /// standing frame's holders at `hold_mm`, refused when that is beyond a grip's reach of their hands; a
    /// lying part's carriers at `carry_mm`, `put_off_mm` off its line; with no section, its own places on its line; a
    /// section that does not read refused `member.stance-invalid`.
    #[test]
    fn i9070_stations_stand_a_crew_where_the_entry_says() {
        let at = |file: &str, edit: &dyn Fn(&mut Json)| {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../content/kinds")
                .join(file);
            let bytes = std::fs::read_to_string(path).unwrap();
            let mut entry = parse(&bytes).unwrap();
            edit(&mut entry);
            let k = entry.get("kind").and_then(Json::str).unwrap().to_owned();
            let text = replica::kinds::entry::entry_to_kind(&bytes).unwrap();
            let mut kinds = replica::kinds::Kinds::default();
            let full = kinds.load(&[(&k, &text)])[0].clone();
            let entries = Json::Obj(vec![(k.clone(), entry)]);
            let stated = Stated::read(&entries);
            let bodies = [1, 2].map(|n| Id::new(Scope([7; 16]), n).unwrap());
            // A frame stands as its entry has it (unturned: its plane its x and y); a lying part lies along +z.
            stations(
                &stated.loads[&k],
                &stated.grips[&k],
                (Vec3::ZERO, Quat::IDENTITY),
                &entries,
                &full,
                &bodies.map(|id| (id, replica::kinds::sizes::Size::Standard)),
                |_, _, _| None,
            )
        };
        let crew = |e: &mut Json, v: &str| {
            if let Json::Obj(o) = e {
                o.retain(|(k, _)| k != "crew");
                o.push(("crew".into(), parse(v).unwrap()));
            }
        };
        let frame = "construction/rack_upright.json";
        let mut sides: Vec<_> = at(frame, &|_| {})
            .unwrap()
            .into_iter()
            .map(|p| (p.x, p.z))
            .collect();
        sides.sort();
        assert_eq!(
            sides,
            [(-960_000, 0), (960_000, 0)],
            "the frame's holders at hold_mm"
        );
        let held = at(frame, &|e| {
            crew(e, r#"{"hold_mm": [[-1200, 0, 300], [1200, 0, 300]]}"#)
        })
        .unwrap();
        assert!(
            held.iter()
                .all(|p| p.x.abs() == 1_200_000 && p.z == 300_000),
            "{held:?}"
        );
        // The rack-bay playtest's old holders' places, 1.6 m out and 0.5 m off the frame: 1.1 m from the hands at its edge.
        let beyond = at(frame, &|e| {
            crew(e, r#"{"hold_mm": [[-1600, 0, 500], [1600, 0, 500]]}"#)
        });
        assert_eq!(beyond.unwrap_err().name, "part.grip-out-of-reach");
        let rail = "carpentry/timber_rail.json";
        assert_eq!(
            at(rail, &|_| {}).unwrap(),
            [
                Vec3::new(-450_000, 0, 963_000),
                Vec3::new(450_000, 0, -963_000)
            ],
            "the rail's carriers at carry_mm, put_off_mm off its line"
        );
        let own = at(rail, &|e| {
            if let Json::Obj(o) = e {
                o.retain(|(k, _)| k != "crew");
            }
        })
        .unwrap();
        let entry = parse(
            &std::fs::read_to_string(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../../content/kinds")
                    .join(rail),
            )
            .unwrap(),
        )
        .unwrap();
        let [back, front] = Load::of(&entry).unwrap().places();
        assert_eq!(
            own,
            [Vec3::new(0, 0, front), Vec3::new(0, 0, back)],
            "no crew: its own places"
        );
        let bad = at(rail, &|e| crew(e, r#"{"put_off_mm": 0}"#));
        assert_eq!(bad.unwrap_err().name, "member.stance-invalid");
    }

    #[test]
    fn extreme_stations_do_not_reach_clearance_geometry() {
        use replica::kinds::sizes::Size::Medium;
        let far = i64::MAX / 1000 * 1000;
        for (ends, off) in [([-far, far], 450_000), ([-850_000, 850_000], far)] {
            assert_eq!(
                working_side(
                    ([-1_197_000, 1_197_000], ends, [Medium; 2]),
                    (off, [vec![[ends[1], off]], vec![[ends[0], off]]]),
                    None,
                    |_, _| panic!("unbounded clearance probe")
                ),
                None
            );
        }
        let mut load = Load::board();
        assert!(end_contacts(&load).is_some());
        load.grips = [-far, far];
        assert_eq!(end_contacts(&load), None);
        load.half_length = i64::MAX;
        assert_eq!(end_contacts(&load), None);
    }

    /// #8145: a wider body stands as far off a long part as it needs to be clear of it, and near enough to its hold to
    /// have as much to spare in its reach; the usual body stands where the entry says.
    #[test]
    fn a_wider_body_stands_as_far_off_a_part_as_its_own_body_needs() {
        use replica::kinds::sizes::Size::{Large, Medium, Small, Standard};
        let load = Load {
            half_width: 51_000,
            ..Load::board()
        };
        let (reach, hold) = (sim::activity::carry::GRIP_REACH, 1_197_000);
        let clear = |size: replica::kinds::sizes::Size| {
            (size.radius_mm() + sim::ground::CUT_ROOM) * 1000 + load.half_width
        };
        let at = |size, along| stand_offs(&load, size, [along, 450_000], hold);
        for along in [hold, 850_000, 760_000] {
            assert_eq!(at(Standard, along), [[along, 450_000]]);
            assert_eq!(at(Small, along), [[along, 450_000]]);
            // Five centimetres each way, and the end of its reach further than that.
            let [there, off] = at(Medium, along)[0];
            assert_eq!(off, clear(Medium) + 50_000);
            assert!((off + 50_000).pow(2) + (hold - there).pow(2) <= reach.pow(2));
        }
        // Beside its hold it stays; where the entry has it too little to spare, it goes nearer; from the back too.
        assert_eq!(at(Medium, hold)[0][0], hold);
        assert_eq!(at(Medium, 760_000)[0][0], 860_000);
        let back = stand_offs(&load, Medium, [-760_000, 450_000], -hold);
        assert_eq!(back[0], [-860_000, clear(Medium) + 50_000]);
        // Whichever place it is, its hold is in reach from there and the part is clear of it.
        for size in [Medium, Large] {
            let places = at(size, 760_000);
            assert!(!places.is_empty());
            for [along, off] in places {
                assert!(off >= clear(size) && off.pow(2) + (hold - along).pow(2) <= reach.pow(2));
            }
        }
        assert!(at(Medium, hold - reach).is_empty());
        assert!(stand_offs(&load, Medium, [hold, 800_000], hold).is_empty());
        let wide = Load {
            half_width: i64::MAX,
            ..load
        };
        assert!(stand_offs(&wide, Medium, [hold, 450_000], hold).is_empty());
    }

    #[test]
    fn side_by_side_places_need_room_for_both_workers() {
        use replica::kinds::sizes::Size::{self, Large, Medium, Standard};
        let grips = [-1_197_000, 1_197_000];
        let ends = [-850_000, 850_000];
        let load = Load {
            half_width: 25_500,
            ..Load::board()
        };
        let said = 450_000;
        let own = |size, i: usize| stand_offs(&load, size, [ends[1 - i], said], grips[1 - i]);
        let choose = |classes: [Size; 2], preferred, clear: fn(usize, [i64; 2]) -> bool| {
            let own = [own(classes[0], 0), own(classes[1], 1)];
            working_side((grips, ends, classes), (said, own), preferred, clear)
        };
        let entry = |front: i64, back: i64| Some([[850_000, front], [-850_000, back]]);
        // A wide pair fits together inside the end posts but not beside
        // the holders on the opposite side. Keep both end grips in reach.
        let inner = |_: usize, p: [i64; 2]| p[1] <= -478_000;
        let [along, wide] = own(Medium, 0)[0];
        assert_eq!(along, 850_000);
        assert_eq!(choose([Medium; 2], None, inner), entry(-wide, -wide));
        assert_eq!(choose([Medium; 2], Some(said), inner), entry(-wide, -wide));
        let outer = |_: usize, p: [i64; 2]| p[1] >= 478_000;
        assert_eq!(choose([Medium; 2], None, outer), entry(wide, wide));
        // #8145: where the entry says when nobody is in the way there, else each as far off as it needs itself, on
        // opposite sides when both are free.
        let all = |_: usize, _: [i64; 2]| true;
        assert_eq!(choose([Medium; 2], None, all), entry(said, -said));
        assert_eq!(choose([Medium; 2], Some(said), all), entry(said, said));
        let beside = |_: usize, p: [i64; 2]| p[1].abs() >= 478_000;
        assert_eq!(choose([Medium; 2], None, beside), entry(wide, -wide));
        assert_eq!(choose([Medium; 2], Some(said), beside), entry(wide, wide));
        // The next of its own places where the first is not clear.
        let past = |_: usize, p: [i64; 2]| p[1].abs() >= 478_000 && p[0].abs() > 850_000;
        let next = own(Medium, 0)[1];
        assert_eq!(
            choose([Medium; 2], None, past),
            Some([next, next.map(|v| -v)])
        );
        assert_eq!(choose([Medium; 2], None, |_, _| false), None);
        // A space clear at just one end is not a working side.
        assert_eq!(choose([Medium; 2], None, |i, _| i == 0), None);
        let none = |_: usize, _: [i64; 2]| false;
        assert_eq!(choose([Medium; 2], Some(-said), none), entry(-said, -said));
        assert_eq!(choose([Standard; 2], None, inner), None);
        assert_eq!(choose([Standard; 2], Some(said), inner), entry(said, said));
        // Each stands as far off as it needs itself.
        let each = |i: usize, p: [i64; 2]| p[1] > [478_000, 588_000][i];
        let two = [own(Medium, 0)[0], own(Large, 1)[0]];
        assert_eq!(choose([Medium, Large], None, each), Some(two));
        let near = ([-550_000, 550_000], [-350_000, 350_000], [Medium; 2]);
        let here = [vec![[350_000, said]], vec![[-350_000, said]]];
        assert_eq!(working_side(near, (said, here), None, inner), None);
        // Holds inside the ends: nearer to them is nearer to each other, and the two keep their room.
        let (grips, ends) = ([-300_000, 300_000], [-600_000, 600_000]);
        let own = |i: usize| stand_offs(&load, Large, [ends[1 - i], said], grips[1 - i]);
        let choose = |clear: fn(usize, [i64; 2]) -> bool| {
            let pair = (grips, ends, [Large; 2]);
            working_side(pair, (said, [own(0), own(1)]), None, clear).expect("a place each")
        };
        let first = own(0)[0];
        assert_eq!(first[0], 400_000);
        assert_eq!(choose(beside), [first, first.map(|v| -v)]);
        let [front, back] = choose(outer);
        assert!(own(0).contains(&front) && own(1).contains(&back));
        assert!(
            front[0] - back[0] >= Large.room_mm(Large) * 1000,
            "{front:?} {back:?}"
        );
    }

    // Three sides of a low planter. Reversing its last board reverses the
    // sign of the working offset, but the outside stays on the same side.
    #[test]
    fn working_side_follows_the_solid_faces_of_an_assembly() {
        use sim::ground::scene::Solid;
        let wall = |x0, x1, z0, z1| Solid {
            ring: [[x0, z0], [x1, z0], [x1, z1], [x0, z1]],
            y0: 0,
            y1: 600_000,
            loose: false,
            lying: false,
        };
        let mut pieces = vec![
            wall(-1_600_000, -1_500_000, 0, 1_100_000),
            wall(1_500_000, 1_600_000, 0, 1_100_000),
        ];
        let side = |axis, pieces: &[Solid]| {
            open_side(
                Vec3::ZERO,
                [axis, 0],
                1_500_000,
                500_000,
                [-800_000, 800_000].map(|along| (along, sim::ground::BODY_HIGH)),
                pieces,
            )
        };
        assert_eq!(side(1_500_000, &pieces), None);
        pieces.push(wall(-1_500_000, 1_500_000, 1_100_000, 1_200_000));
        assert_eq!(side(1_500_000, &pieces), Some(-500_000));
        assert_eq!(side(-1_500_000, &pieces), Some(500_000));
        pieces.push(wall(770_000, 830_000, -550_000, -450_000));
        assert_eq!(side(1_500_000, &pieces), None);
        pieces[3].y0 = sim::ground::BODY_HIGH * 1000;
        pieces[3].y1 = pieces[3].y0 + 100_000;
        assert_eq!(side(1_500_000, &pieces), Some(-500_000));
        pieces[0].y1 = sim::ground::BODY_LOW * 1000;
        assert_eq!(side(1_500_000, &pieces), None);
    }

    // #8145: two walls and a tie from one to the other, 1.80 m up. A usual body walks out under the tie, so either side
    // of a part between the walls will do. One whose head is over it would be shut in: both stand outside.
    #[test]
    fn working_side_of_a_taller_body_is_the_one_it_can_leave() {
        use sim::ground::scene::Solid;
        let wall = |x0, x1, z0, z1, y0, y1| Solid {
            ring: [[x0, z0], [x1, z0], [x1, z1], [x0, z1]],
            y0,
            y1,
            loose: false,
            lying: false,
        };
        let pieces = [
            wall(-1_600_000, -1_500_000, 0, 1_100_000, 0, 2_500_000),
            wall(1_500_000, 1_600_000, 0, 1_100_000, 0, 2_500_000),
            wall(
                -1_500_000, 1_500_000, 1_100_000, 1_200_000, 1_800_000, 1_900_000,
            ),
        ];
        let side = |highs: [i64; 2]| {
            let heads = [(-800_000, highs[0]), (800_000, highs[1])];
            open_side(
                Vec3::ZERO,
                [1_500_000, 0],
                1_500_000,
                500_000,
                heads,
                &pieces,
            )
        };
        let usual = sim::ground::BODY_HIGH;
        assert_eq!(side([usual; 2]), None);
        // Either of them tall: both stand on one side of it.
        for highs in [[2_000, 2_000], [2_000, usual], [usual, 2_000]] {
            assert_eq!(side(highs), Some(-500_000), "{highs:?}");
        }
    }

    #[test]
    fn absent_defaults_and_invalid_stations_are_distinct() {
        // #9070: where a crew stands is the entry's `crew` ([`crew_of`]); the raise's foot is the one such field left.
        for key in ["member_raise_foot_mm"] {
            assert_eq!(station_distance(None, key), Ok(None));
            let distance = |field: &str| {
                let entry = Json::object([("state", Json::object([(key, parse(field).unwrap())]))]);
                station_distance(Some(&entry), key)
            };
            for bad in [
                r#"{"type":"int","unit":"mm"}"#,
                r#"{"type":"int","unit":"cm","default":5}"#,
                r#"{"type":"bool","unit":"mm","default":5}"#,
                r#"{"type":"int","unit":"mm","default":"5"}"#,
                r#"{"type":"int","unit":"mm","default":9223372036854776}"#,
            ] {
                let r = distance(bad).unwrap_err();
                assert_eq!(r.name, "member.stance-invalid");
                assert!(r.detail.contains(key));
            }
            let negative = distance(r#"{"type":"int","unit":"mm","default":-5}"#);
            assert_eq!(negative, Ok(Some(-5000)));
        }
        assert!(check_delta(Vec3::new(i64::MIN, 0, i64::MIN), Vec3::ZERO).is_err());
        assert!(check_delta(Vec3::ZERO, Vec3::new(i64::MIN, 0, 0)).is_err());
    }

    #[test]
    fn station_grid_rejects_wrapping_cells_and_extreme_search_rings() {
        for mm in [34_359_738_368_000_i64, 9_223_372_036_854_775] {
            for sign in [1, -1] {
                let n = sign * 1000 * mm;
                for target in [Vec3::new(n, 0, 0), Vec3::new(0, 0, n)] {
                    assert_eq!(
                        check_delta(Vec3::new(sign * 1_000_000, 0, sign * 1_000_000), target)
                            .unwrap_err()
                            .name,
                        "member.stance-invalid"
                    );
                }
            }
        }
    }
}

/// The leaves kept waiting for a safe moment (the fifth order: a leave is always accepted, and while what its member
/// holds still needs it, it waits for the next safe checkpoint), on the activity's node: `[1, [[[intent, Soul, body,
/// activity], answer], ...]]`, ordered by intent, each answer the accepted request's identity ([`PendingLeaveAnswer`]).
/// The engine writes a new one with an empty answer; its commit fills it ([`append_member_leave_answers`]). So the
/// leave outlives a restart, and its request is answered once.
pub const F_PARKED_LEAVES: u64 = 157;

/// What answers an accepted leave across a restart: its intent, its body, its actor's key and its request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingLeaveAnswer {
    pub intent: Id,
    pub body: Id,
    pub key: Vec<u8>,
    pub request: replica::intents::Intent,
}

fn leave_answer_refusal() -> Refusal {
    refusal(
        "member.leave-answer-context",
        "a pending leave lacks its matching accepted answer context",
    )
}

/// Whether `answer` is the accepted request of the leave `ids` names: the same intent, body and activity, a leave, and
/// asked by the actor its act was made for (a Soul's own; a creator driving the body, whose act names the body as its
/// Soul).
fn leave_answer_matches(answer: &PendingLeaveAnswer, ids: &[Value]) -> bool {
    let [intent, soul, body, target] = ids else {
        return false;
    };
    let id = |v: &Value| read_id(v).ok();
    let actor = match answer.request.actor {
        Actor::Soul(s) => id(soul) == Some(s),
        _ => id(soul).is_some() && id(soul) == id(body),
    };
    id(intent) == Some(answer.intent)
        && id(body) == Some(answer.body)
        && actor
        && id(target)
            .is_some_and(|t| answer.request.target == Some(replica::intents::Target::Node(t)))
        && answer.request.verb.as_str() == "activity:leave"
        && !answer.key.is_empty()
}

impl PendingLeaveAnswer {
    fn value(&self) -> Value {
        Value::Array(vec![
            self.intent.to_value(),
            self.body.to_value(),
            Value::Bytes(self.key.clone()),
            self.request.to_value(),
        ])
    }

    fn read(value: &Value) -> R<Self> {
        let Value::Array(values) = value else {
            return Err(leave_answer_refusal());
        };
        let [intent, body, Value::Bytes(key), request] = values.as_slice() else {
            return Err(leave_answer_refusal());
        };
        let bytes = replica::encode::encode(request).map_err(|_| leave_answer_refusal())?;
        Ok(Self {
            intent: read_id(intent)?,
            body: read_id(body)?,
            key: key.clone(),
            request: replica::intents::Intent::read(&bytes)?,
        })
    }
}

fn leave_ids(act: &Act) -> Vec<Value> {
    vec![
        act.id.to_value(),
        act.soul.to_value(),
        act.body.to_value(),
        act.target.unwrap_or(act.body).to_value(),
    ]
}

fn leave_from_ids(ids: &[Value]) -> R<Act> {
    let [intent, soul, body, target] = ids else {
        return Err(leave_answer_refusal());
    };
    Ok(Act {
        id: read_id(intent)?,
        soul: read_id(soul)?,
        body: read_id(body)?,
        target: Some(read_id(target)?),
        verb: Verb::Leave,
        params: BTreeMap::new(),
    })
}

fn parked_value(records: &[(Act, Value)]) -> Value {
    let rows = records
        .iter()
        .map(|(act, answer)| Value::Array(vec![Value::Array(leave_ids(act)), answer.clone()]))
        .collect();
    Value::Array(vec![Value::Uint(1), Value::Array(rows)])
}

/// The rows of [`F_PARKED_LEAVES`], their answers unchecked: only the commit fills an empty one.
fn read_parked_shape(value: &Value) -> R<Vec<(Act, Value)>> {
    let Value::Array(top) = value else {
        return Err(leave_answer_refusal());
    };
    let [Value::Uint(1), Value::Array(records)] = top.as_slice() else {
        return Err(leave_answer_refusal());
    };
    let mut out: Vec<(Act, Value)> = Vec::new();
    for record in records {
        let Value::Array(pair) = record else {
            return Err(leave_answer_refusal());
        };
        let [Value::Array(ids), answer] = pair.as_slice() else {
            return Err(leave_answer_refusal());
        };
        let act = leave_from_ids(ids)?;
        if out.last().is_some_and(|(last, _)| last.id >= act.id) {
            return Err(leave_answer_refusal());
        }
        out.push((act, answer.clone()));
    }
    Ok(out)
}

/// The rows of [`F_PARKED_LEAVES`], each answer checked against its leave: a restart trusts nothing else.
fn read_parked(value: &Value) -> R<Vec<(Act, PendingLeaveAnswer)>> {
    read_parked_shape(value)?
        .into_iter()
        .map(|(act, context)| {
            let answer = PendingLeaveAnswer::read(&context)?;
            if !leave_answer_matches(&answer, &leave_ids(&act)) {
                return Err(leave_answer_refusal());
            }
            Ok((act, answer))
        })
        .collect()
}

/// The leaves kept waiting on `activity`'s node, in intent order.
pub(super) fn parked_leaves(tree: &Tree, activity: Id) -> R<Vec<Act>> {
    let Some(value) = tree
        .handle(activity)
        .and_then(|h| tree.node(h))
        .and_then(|n| n.fields().get(&F_PARKED_LEAVES))
    else {
        return Ok(Vec::new());
    };
    Ok(read_parked(value)?
        .into_iter()
        .map(|(act, _)| act)
        .collect())
}

/// The leaves kept on `activity`'s node, read by their shape alone: a row just written has no answer yet.
pub(super) fn leaves_kept_on(tree: &Tree, activity: Id) -> Vec<Act> {
    tree.handle(activity)
        .and_then(|h| tree.node(h))
        .and_then(|n| n.fields().get(&F_PARKED_LEAVES))
        .and_then(|v| read_parked_shape(v).ok())
        .map(|rows| rows.into_iter().map(|(a, _)| a).collect())
        .unwrap_or_default()
}

/// Fills each new leave's answer in `effects` from `lookup` (the open request of that intent), as part of the same
/// commit that keeps it: a whole batch is checked before any of it changes.
pub fn append_member_leave_answers(
    effects: &mut [Effect],
    mut lookup: impl FnMut(Id) -> Option<PendingLeaveAnswer>,
) -> R<()> {
    let mut filled = Vec::new();
    for (index, effect) in effects.iter().enumerate() {
        let replica::effects::Body::Changes(changes) = &effect.body else {
            continue;
        };
        for (at, change) in changes.iter().enumerate() {
            let replica::effects::Change::Set {
                field: F_PARKED_LEAVES,
                to,
                ..
            } = &change.change
            else {
                continue;
            };
            let mut records = read_parked_shape(to)?;
            for (act, context) in &mut records {
                let answer = if *context == Value::Array(Vec::new()) {
                    lookup(act.id).ok_or_else(leave_answer_refusal)?
                } else {
                    PendingLeaveAnswer::read(context)?
                };
                if !leave_answer_matches(&answer, &leave_ids(act)) {
                    return Err(leave_answer_refusal());
                }
                *context = answer.value();
            }
            filled.push((index, at, parked_value(&records)));
        }
    }
    for (index, at, value) in filled {
        if let replica::effects::Body::Changes(changes) = &mut effects[index].body
            && let replica::effects::Change::Set { to, .. } = &mut changes[at].change
        {
            *to = value;
        }
    }
    Ok(())
}

/// The answers of every leave kept waiting in `tree` (a restart's), each checked against its leave. A row that does
/// not read is named and set aside: its activity keeps what it holds, and the world starts.
pub fn pending_member_leave_answers(tree: &Tree) -> Vec<PendingLeaveAnswer> {
    let mut answers = Vec::new();
    let mut todo = vec![tree.root()];
    while let Some(handle) = todo.pop() {
        if let Some(children) = tree.children(handle) {
            todo.extend_from_slice(children);
        }
        let Some(value) = tree
            .node(handle)
            .and_then(|n| n.fields().get(&F_PARKED_LEAVES))
        else {
            continue;
        };
        match read_parked(value) {
            Ok(found) => answers.extend(found.into_iter().map(|(_, answer)| answer)),
            Err(error) => eprintln!("worldd: {}: {}", error.name, error.detail),
        }
    }
    answers
}

/// Why the leave waits of one who holds a standing part that is not braced, while its build brings what braces it.
const LEAVE_BRACING: &str = "member.leave-bracing";
/// How long a refused way out of its place is kept while the crew stands where it stood, µs.
const UNSEAT_AGAIN: Micros = 1_000_000;
/// The same as [`LEAVE_BRACING`] in an activity that takes its plan apart: it goes once nothing hangs any more in what it
/// holds and somebody else has hold of that, or it lies (#7793).
const LEAVE_UNLOADING: &str = "member.leave-unloading";

/// How long a build in which a holder's leave waits goes on with nothing in a crew's hands, between one part brought
/// into its place and the next, µs of world time ([`Engine::decide_bracing`]).
const BRACING_MOST: Micros = 60_000_000;

/// How long after that a leave is met as if nothing could brace the part, before the build tries again: time to begin
/// to lay the part down where there is room.
const BRACING_RESTS: Micros = 10_000_000;

/// A build in which what a leaving member holds could not be laid down ([`Engine::braced_instead`]). In memory only: after
/// a restart laying it down is asked again first.
pub(super) struct Bracing {
    /// The leaves for which that was refused.
    refused: BTreeSet<Id>,
    /// How long, since a part was last brought into its place, it could have gone on and had nothing in hand.
    idle: Micros,
    /// When it was last read.
    read: Micros,
    /// How many of the plan's places are filled.
    filled: usize,
    /// Whether a crew had a part in hand.
    in_hand: bool,
    /// The places it goes on to fill; none while it stands still.
    places: BTreeSet<u64>,
}

impl Bracing {
    fn new(now: Micros) -> Bracing {
        Bracing {
            refused: BTreeSet::new(),
            idle: 0,
            read: now,
            filled: 0,
            in_hand: false,
            places: BTreeSet::new(),
        }
    }

    /// The build as it is at `now`: the `places` it can fill to let the leaves go, if it can; whether a crew has a part
    /// `in_hand`; how many places are `filled`. Its minute stands still on a part's way in, however long that is, and
    /// starts again only with a part in its place: one taken up and set down short again and again keeps nobody. Once it
    /// is over the time runs on with a part in hand too, for the build stands still with it.
    fn read(&mut self, places: Option<BTreeSet<u64>>, in_hand: bool, filled: usize, now: Micros) {
        if filled != self.filled || self.idle > BRACING_MOST + BRACING_RESTS {
            self.idle = 0;
        } else if places.is_some() && (!in_hand || self.idle > BRACING_MOST) {
            self.idle += now - self.read;
        }
        (self.read, self.filled, self.in_hand) = (now, filled, in_hand);
        let goes_on = self.idle <= BRACING_MOST;
        self.places = places.filter(|_| goes_on).unwrap_or_default();
    }
}

/// Whether each place gets a part of its own out of `loose`, by the kinds it takes. They are dealt out in turn: where
/// places take different kinds it may say no though there is a way, and the leave is then met as if nothing could brace.
fn each_has_its_own<'a>(
    mut places: impl Iterator<Item = &'a BTreeSet<String>>,
    loose: &[(Id, &str, u64)],
) -> bool {
    let mut left: Vec<&str> = loose.iter().map(|(_, k, _)| *k).collect();
    places.all(|kinds| {
        let one = left.iter().position(|k| kinds.contains(*k));
        one.map(|i| left.swap_remove(i)).is_some()
    })
}

/// #9983: one part that lies ready serves one place, not each that takes its kind.
#[cfg(test)]
#[test]
fn i9983_each_place_needs_a_part_of_its_own() {
    let kinds = |k: &[&str]| -> BTreeSet<String> { k.iter().map(|k| k.to_string()).collect() };
    let (a, ab) = (kinds(&["a"]), kinds(&["a", "b"]));
    let id = Id::new(replica::ids::Scope([1; 16]), 1).unwrap();
    let lie = |k: &[&'static str]| -> Vec<_> { k.iter().map(|k| (id, *k, 2)).collect() };
    assert!(!each_has_its_own([&a, &a].into_iter(), &lie(&["a"])));
    assert!(each_has_its_own([&a, &a].into_iter(), &lie(&["a", "a"])));
    assert!(!each_has_its_own([&a, &a].into_iter(), &lie(&["a", "b"])));
    assert!(each_has_its_own([&a, &ab].into_iter(), &lie(&["a", "b"])));
    assert!(each_has_its_own([].into_iter(), &lie(&[])));
}

/// #9983: a build goes on for a holder's leave as long as it gets on: for a minute with nothing in anybody's hands
/// between two parts brought in, not counting a part's time on its way.
#[cfg(test)]
#[test]
fn i9983_the_minute_stands_still_on_a_parts_way_and_starts_again_with_one_in_its_place() {
    let goes_on = |steps: &[(i64, bool, bool, usize)]| -> Vec<bool> {
        let mut b = Bracing::new(0);
        b.filled = 2;
        // From one step to the next it is as the later one says.
        let pass = |&(at, can, in_hand, filled): &(i64, bool, bool, usize)| {
            for t in b.read / 1_000_000 + 1..=at {
                let places = can.then(|| BTreeSet::from([3]));
                b.read(places, in_hand, filled, t * 1_000_000);
            }
            !b.places.is_empty()
        };
        steps.iter().map(pass).collect()
    };
    let nothing_done = [(60, true, false, 2), (61, true, false, 2)];
    assert_eq!(goes_on(&nothing_done), [true, false]);
    let long_way = [
        (50, true, false, 2),
        (300, true, true, 2),
        (310, true, false, 2),
        (311, true, false, 2),
    ];
    assert_eq!(goes_on(&long_way), [true, true, true, false]);
    let one_in_its_place = [
        (50, true, true, 2),
        (51, true, false, 3),
        (111, true, false, 3),
        (112, true, false, 3),
    ];
    assert_eq!(goes_on(&one_in_its_place), [true, true, true, false]);
    // Taken up and set down short, passed over for most of a minute, and the same again.
    let again_and_again = [
        (30, true, true, 2),
        (85, true, false, 2),
        (115, true, true, 2),
        (120, true, false, 2),
        (121, true, false, 2),
    ];
    assert_eq!(goes_on(&again_and_again), [true, true, true, true, false]);
    let too_few = [(500, false, false, 2), (501, true, false, 2)];
    assert_eq!(goes_on(&too_few), [false, true], "enough joined");
    // The part did not come down in the time for it: there was no room, and the build tries again.
    let rests = [
        (61, true, false, 2),
        (71, true, false, 2),
        (72, true, false, 2),
    ];
    assert_eq!(goes_on(&rests), [false, false, true]);
    let taken_up_too_late = [
        (61, true, false, 2),
        (71, true, true, 2),
        (72, true, true, 2),
    ];
    assert_eq!(goes_on(&taken_up_too_late), [false, false, true]);
}

impl Engine {
    /// A current construction scope, distinct from the ordinary crew that owns the grips.
    fn scope(&self, tree: &Tree, parent: Id) -> Option<(Id, &[Member])> {
        let (_, kind, members) = self.activities.memberships().find(|x| x.0 == parent)?;
        let n = tree.node(tree.handle(parent)?)?;
        if self.activities.started(parent)
            && self.member_mode(kind) == Some("assembly")
            && n.fields().get(&sim::activity::F_MEMBER_SCOPE) == Some(&Value::Uint(1))
        {
            Some((self.build_parent(tree, parent)?, members))
        } else {
            None
        }
    }

    /// Whether build `parent` stands still for a member's leave: one waits, and the build does not go on to bring what
    /// lets it go ([`Engine::decide_bracing`]).
    fn scope_leaving(&self, tree: &Tree, parent: Id) -> bool {
        self.goes_on_with(parent).is_none() && self.leave_pending(tree, parent)
    }

    fn leave_pending(&self, tree: &Tree, parent: Id) -> bool {
        let pending = |a| {
            self.held
                .get(&a)
                .is_some_and(|acts| acts.iter().any(|act| act.verb == Verb::Leave))
                || !parked_leaves(tree, a).is_ok_and(|v| v.is_empty())
        };
        pending(parent)
            || self
                .activities
                .ids()
                .into_iter()
                .any(|a| member_parent(tree, a) == Some(parent) && pending(a))
    }

    /// The places build `parent` goes on to fill while a leave waits, if it does.
    fn goes_on_with(&self, parent: Id) -> Option<&BTreeSet<u64>> {
        let b = self.bracing.get(&parent)?;
        (!b.places.is_empty()).then_some(&b.places)
    }

    /// #9983: whether build `parent` goes on although a leave waits, and with which places: decided once a pass, and as
    /// laying down what a leaving member holds is refused, which alone begins it ([`Engine::braced_instead`]), so that
    /// every reader has one answer. It does when each leave that waits is that of somebody who holds a standing part not
    /// braced yet that could not be laid down, the members, the leaving ones among them, are enough to brace it, what
    /// braces it lies ready or is in a crew's hands, and no crew brings a standing part back or down. For
    /// [`BRACING_MOST`] at most in which nothing goes on: then a leave is met as if nothing could, and only when it still
    /// waits after [`BRACING_RESTS`] does the build go on again.
    fn decide_bracing(&mut self, tree: &Tree, parent: Id, now: Micros) {
        if !self.bracing.contains_key(&parent) {
            return;
        }
        if !self.leave_pending(tree, parent) {
            self.bracing.remove(&parent);
            return;
        }
        let crews: Vec<Id> = (self.activities.ids().into_iter())
            .filter(|&a| member_parent(tree, a) == Some(parent))
            .collect();
        let in_hand = crews.iter().any(|a| {
            self.carries.contains_key(a)
                || self.taking.contains_key(a)
                || self.raising.contains_key(a)
                || self.asm.as_ref().is_some_and(|s| s.busy(*a))
        });
        let filled = self.scope(tree, parent).map_or(0, |(plan, _)| {
            let parts = tree.handle(plan).and_then(|h| tree.children(h));
            let parts = parts.unwrap_or(&[]).iter();
            parts
                .filter(|h| tree.node(**h).is_some_and(|n| n.slot().is_some()))
                .count()
        });
        let out = (self.activities.memberships())
            .any(|(a, kind, _)| a == parent && self.member_takes_apart(kind));
        let places = match out {
            true => self.takes_what_hangs(tree, parent, &crews),
            false => self.brings_what_braces(tree, parent, &crews),
        };
        if let Some(b) = self.bracing.get_mut(&parent) {
            b.read(places, in_hand, filled, now);
        }
    }

    /// The places whose parts brace what those hold who are leaving build `parent`, when it can bring them
    /// ([`Engine::decide_bracing`]). `crews`: its crews.
    fn brings_what_braces(&self, tree: &Tree, parent: Id, crews: &[Id]) -> Option<BTreeSet<u64>> {
        let (plan, members) = self.scope(tree, parent)?;
        let asm = self.asm.as_ref()?;
        // One that stands only while held and comes down cannot be braced any more. Another part set down short of its
        // place, as each in hand is after a restart, is taken up again.
        let stands = |a: &Id| {
            // What it holds: the stock name it was given is cleared as it takes the part up.
            let part = holds_on(tree, *a).map(|h| h.load);
            let part = part.or_else(|| named_load(tree, *a));
            let part = part.and_then(|p| tree.node(tree.handle(p)?));
            part.is_none_or(|n| asm.structure().stands(plain(n.kind().as_str())))
        };
        let down = |a: &Id| {
            self.raise_down(*a)
                || asm.returning(*a)
                || self.carry_landings.contains_key(a)
                || self.carries.get(a).is_some_and(Carry::lowering)
        };
        if crews.iter().filter(|a| stands(a)).any(down) {
            return None;
        }
        let leaving = self.refused_leavers(tree, parent, crews)?;
        let site = tree.node(tree.handle(plan)?)?;
        let ground = tree.handle(site.parent()?)?;
        let claims = crews.iter().filter_map(|a| named_load(tree, *a)).collect();
        let loose = self.loose_stock(tree, ground, (plan, members), &claims);
        // A part a crew has taken on for its place is as good as lying ready: the last of its kind lies nowhere else.
        let ready = |place: u64| {
            let has = crews
                .iter()
                .find(|a| goal_of(tree, **a) == Some((plan, place)));
            match has.and_then(|a| self.activities.members(*a)) {
                Some(crew) => Some(crew.len() as u64),
                None => self.lies_for(&loose, site.kind(), place, None),
            }
        };
        let mut places = BTreeSet::new();
        for body in leaving {
            let place = self.place_held_by(tree, plan, crews, body)?;
            let left = asm.structure().to_brace(tree, plan, place);
            if left.is_empty() {
                continue;
            }
            let ours = |b: Id| members.iter().any(|m| m.body == b);
            let hands = asm
                .structure()
                .hands_to_brace(tree, plan, place, ready, ours)?;
            if hands > members.len() as u64 {
                return None;
            }
            places.extend(left);
        }
        // All of it, or none: with only some of it in, the part could neither stand by itself nor be laid down any more.
        let kinds = &self.rules.kinds.get(site.kind().as_str())?.slots;
        let has = |place: &u64| {
            let of = |a: &Id| goal_of(tree, *a) == Some((plan, *place));
            crews.iter().any(of)
        };
        let to_bring = places.iter().filter(|p| !has(p)).map(|p| kinds.get(p));
        let to_bring: Vec<_> = to_bring.collect::<Option<_>>()?;
        if !each_has_its_own(to_bring.into_iter(), &loose) {
            return None;
        }
        (!places.is_empty()).then_some(places)
    }

    /// Who is leaving build `parent`, once each of their leaves was refused the laying down of what they hold: none while
    /// that is still judged of one.
    fn refused_leavers(&self, tree: &Tree, parent: Id, crews: &[Id]) -> Option<BTreeSet<Id>> {
        let mut leaves: Vec<(Id, Id)> = Vec::new();
        for a in crews.iter().chain([&parent]) {
            let held = self.held.get(a).into_iter().flatten();
            leaves.extend(
                held.filter(|x| x.verb == Verb::Leave)
                    .map(|x| (x.id, x.body)),
            );
            leaves.extend(parked_leaves(tree, *a).ok()?.iter().map(|x| (x.id, x.body)));
        }
        // While it is still judged whether one's part can be laid down, nothing is begun.
        let refused = &self.bracing.get(&parent)?.refused;
        let all = leaves.iter().all(|(leave, _)| refused.contains(leave));
        all.then(|| leaves.into_iter().map(|(_, body)| body).collect())
    }

    /// The place of `plan` whose part `body` stands holding in one of `crews`, with nothing on its way there.
    fn place_held_by(&self, tree: &Tree, plan: Id, crews: &[Id], body: Id) -> Option<u64> {
        let crew = self.activities.holder(body).filter(|a| crews.contains(a))?;
        let holds = holds_on(tree, crew).filter(|h| h.phase == grips::HELD)?;
        if self.crew_busy(crew) || self.carries.contains_key(&crew) || holds.of(body).is_none() {
            return None;
        }
        let part = tree.node(tree.handle(holds.load)?)?;
        part.slot().filter(|_| part.parent() == Some(plan))
    }

    /// [`Engine::brings_what_braces`] for an activity that takes its plan apart (#7793): the places whose parts would
    /// fall with what those hold who are leaving, and the places of what they hold, while enough of the others have
    /// their hands free. Those parts come out in the usual order; with nothing left there one of the others takes hold
    /// of the standing part too, for it is their next work, and the leaver goes.
    fn takes_what_hangs(&self, tree: &Tree, parent: Id, crews: &[Id]) -> Option<BTreeSet<u64>> {
        let (plan, members) = self.scope(tree, parent)?;
        let leaving = self.refused_leavers(tree, parent, crews)?;
        let keeps = self.asm.as_ref()?.structure().keeps(tree, plan)?;
        let mut places = BTreeSet::new();
        let mut hangs = false;
        for body in &leaving {
            let place = self.place_held_by(tree, plan, crews, *body)?;
            let kept = keeps.get(&place)?;
            hangs |= !kept.is_empty();
            places.extend(kept);
            places.insert(place);
        }
        let holds = |a: Id| holds_on(tree, a).is_some_and(|h| h.phase == grips::HELD);
        let works = |m: &&Member| {
            !leaving.contains(&m.body) && !self.activities.holder(m.body).is_some_and(holds)
        };
        let needs = if hangs { 2 } else { 1 };
        (members.iter().filter(works).count() >= needs).then_some(places)
    }

    /// #9983: laying down the part that crew `activity` holds was refused as its member's leave `leave` asked it: that
    /// leave waits until the part is braced instead, when its build can go on to do so. Why it waits, then.
    fn braced_instead(
        &mut self,
        live: &Tree,
        activity: Id,
        leave: Id,
        now: Micros,
    ) -> Option<Refusal> {
        let parent = member_parent(live, activity)?;
        let begun = self
            .bracing
            .entry(parent)
            .or_insert_with(|| Bracing::new(now));
        begun.refused.insert(leave);
        self.decide_bracing(live, parent, now);
        self.until_braced(live, activity, leave)
    }

    /// Why leave `leave` of crew `activity` waits while its build goes on to brace the part it holds
    /// ([`Engine::braced_instead`]). None when it does not.
    fn until_braced(&self, live: &Tree, activity: Id, leave: Id) -> Option<Refusal> {
        let parent = member_parent(live, activity)?;
        self.goes_on_with(parent)?;
        let part = show(holds_on(live, activity)?.load);
        let begun = self.bracing.get(&parent)?;
        let out = (self.activities.memberships())
            .any(|(a, kind, _)| a == parent && self.member_takes_apart(kind));
        let (name, words) = match out {
            true => (
                LEAVE_UNLOADING,
                format!(
                    "you hold {part}. The others take out what still hangs in it, and then one of them takes hold of it too, or it is laid down: you go then"
                ),
            ),
            false => (
                LEAVE_BRACING,
                format!(
                    "you hold {part}, which falls until it is braced. The others are bringing what braces it: you go as soon as it is in"
                ),
            ),
        };
        begun.refused.contains(&leave).then(|| refusal(name, words))
    }

    /// #9983: whether member `a`'s leave of crew `activity` waits on until its part is braced: then it is kept, the
    /// member holding on. Not before laying the part down was refused: where it can be, it is laid down as ever.
    pub(super) fn leaves_once_braced(
        &mut self,
        live: &Tree,
        activity: Id,
        a: &Act,
        now: Micros,
    ) -> R<bool> {
        let Some(why) = self.until_braced(live, activity, a.id) else {
            return Ok(false);
        };
        let mut tree = live.frozen();
        let request = a.target.unwrap_or(activity);
        self.keep_parked_leave(&mut tree, request, a, now)?;
        self.leave_waits.insert(a.id, request);
        // Told so before, it is told again only once a part is in hand: a build that tries again and again and gets no
        // further does not say its two reasons in turn.
        let told = self.leave_said.get(&a.id);
        let told = told.is_some_and(|s| s.was_told(why.name));
        let parent = member_parent(live, activity);
        let moves = parent
            .and_then(|p| self.bracing.get(&p))
            .is_some_and(|b| b.in_hand);
        if !told || moves {
            self.say_leave_wait(&mut tree, activity, a.id, Some(&why), now);
        }
        self.collect(None);
        Ok(true)
    }

    /// The follower moves under their own join even when the front asked for the walk.
    /// A pending departure prevents new work, but a Follow already in flight
    /// still belongs to the same member while both memberships stand.
    pub fn follower_join(&self, tree: &Tree, body: Id, soul: Id) -> Option<(Id, Id)> {
        let crew = self.activities.holder(body)?;
        let parent = member_parent(tree, crew)?;
        let (_, parents) = self.scope(tree, parent)?;
        let m = self
            .activities
            .everyone(crew)?
            .iter()
            .find(|m| m.body == body && m.soul == soul)?;
        (self.activities.started(crew) && parents.iter().any(|p| same_join(p, m)))
            .then_some((crew, m.intent))
    }

    /// A joined place walk has no open receipt. Cancel the matching live walk only,
    /// never a subsequent move that now owns that body's legs.
    pub fn stop_member_walk(
        &mut self,
        live: &Tree,
        b: &mut crate::bodies::Bodies,
        crew: Id,
        walk: Id,
        why: Refusal,
        now: Micros,
    ) {
        let Some((a, body)) = b.place_walks().into_iter().find(|&(a, body)| {
            crew == a && b.moving(body) == Some(walk) && self.join_current(a, body, walk)
        }) else {
            return;
        };
        let Ok(mut tree) = self.member_tree(live) else {
            return;
        };
        if member_parent(&tree, a).is_none() {
            return;
        };
        b.retain_place_walks(|id, worker, joined| (id, worker, joined) != (a, body, Some(walk)));
        if b.moving(body) == Some(walk) {
            return;
        }
        let mut reason = BuildWait::Refused(why.clone(), None);
        if self
            .led
            .get(&a)
            .is_some_and(|led| led.walk == walk && led.front == body)
            && let Some(goal) = self.led.remove(&a).and_then(|l| l.goal)
        {
            reason = BuildWait::Held(walk, goal, why);
        }
        self.build_wait(&mut tree, a, Some(reason), now);
    }

    /// Working authority follows the current grips and the part in the carry slot.
    /// The optional stock name is cleared at pickup.
    fn working_part(
        &self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        now: Micros,
    ) -> Option<Carried<'_>> {
        self.carried_part(tree, c, crew, self.working(c, crew, now))
    }

    /// [`Self::working_part`], with `busy` saying whether the crew is at other work now.
    fn carried_part(
        &self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        busy: bool,
    ) -> Option<Carried<'_>> {
        let parent = member_parent(tree, crew)?;
        let (plan, parents) = self.scope(tree, parent)?;
        let members = self.activities.members(crew)?;
        let carry = self.carries.get(&crew)?;
        let goal = goal_of(tree, crew)?;
        let holds = holds_on(tree, crew)?;
        if goal.0 != plan
            || busy
            || !self.activities.started(crew)
            || self.kept.contains_key(&crew)
            || self.scope_leaving(tree, parent)
            || holds.phase != grips::CARRY
            || holds.load != carry.board
            || crate::assembly::in_slot(tree, crew, sim::activity::carry::SLOT) != Some(carry.board)
            || named_load(tree, crew).is_some_and(|p| p != carry.board)
            || holds.holds.len() != members.len()
            || members.iter().any(|m| {
                private(tree, plan, carry.board, m.soul)
                    || c.carried(m.body)
                    || self.activities.holder(m.body) != Some(crew)
                    || !parents.iter().any(|p| same_join(p, m))
                    || !holds.holds.iter().any(|h| h.body == m.body)
                    || c.body(m.body).is_none_or(|b| {
                        b.pose.frame.node != carry.ground || b.pose.frame.slot.is_some()
                    })
            })
        {
            return None;
        }
        self.asm
            .as_ref()?
            .goal_admits(tree, &self.rules, plan, goal.1, Some(carry.board))
            .ok()?;
        Some((carry, members, goal))
    }

    pub fn member_follow_arrival(
        &self,
        tree: &Tree,
        c: &Controller,
        town: &mut sim::walk::town::Town,
        k: &Keeps,
        _now: Micros,
    ) -> bool {
        let Some(admit) = self
            .asm
            .as_ref()
            .and_then(|a| a.approaches.get(&k.activity))
        else {
            return false;
        };
        // #8717 part 1b: a landing being judged moves nothing, so it does not change where a carrier is to stand. The
        // verdict is kept for the very pose that was judged ([`Engine::judge_landing`]). Were the carrier's order
        // changed while the judging lasts and changed back after it, the carrier would step to its place anew, the
        // load would turn with it by a little, and the verdict would never be for the pose the set-down is asked at.
        let busy = self.moving_work(c, k.activity);
        let Some((carry, members, goal)) = self.carried_part(tree, c, k.activity, busy) else {
            return false;
        };
        self.led.get(&k.activity) == Some(&k.led)
            && admit.goal == goal
            && admit.part == carry.board
            && members
                .first()
                .is_some_and(|m| m.body == k.front && m.intent == k.led.walk)
            && members
                .iter()
                .any(|m| m.body == k.walker && m.soul == k.soul)
            && members
                .iter()
                .map(|m| m.intent)
                .eq(admit.joins.iter().copied())
            // A feed hint guides only the walk. Settling Follow on this supported goal
            // never admits the subsequent load sweep or placement.
            && match admit.approach {
                crate::assembly::Approach::Passage(_)=>false,
                crate::assembly::Approach::Straight(p) => arrived_at(c,town,k.front,carry.ground,p,k.led.goal),
                crate::assembly::Approach::Feed(p,q) => guide(carry,p,q).is_ok_and(|(at,_)|arrived_at(c,town,k.front,carry.ground,at,k.led.goal)),
            }
    }

    pub(super) fn leave_child(&self, tree: &Tree, a: &Act) -> Option<Id> {
        let parent = a.target?;
        let child = self.activities.holder(a.body)?;
        if member_parent(tree, child)? != parent {
            return None;
        }
        let (_, parents) = self.scope(tree, parent)?;
        self.activities
            .everyone(child)?
            .iter()
            .any(|m| {
                m.body == a.body && m.soul == a.soul && parents.iter().any(|p| same_join(p, m))
            })
            .then_some(child)
    }

    pub(super) fn working(&self, c: &Controller, child: Id, now: Micros) -> bool {
        self.judging(child, now) || self.moving_work(c, child)
    }

    /// [`Self::working`] but for a landing being judged, which is work that moves neither the crew nor its load.
    fn moving_work(&self, c: &Controller, child: Id) -> bool {
        self.crew_busy(child)
            || self.finishing_holds.contains_key(&child)
            || self.carry_commits.contains_key(&child)
            || self.carry_landings.contains_key(&child)
            || self.riding.iter().any(|(a, _)| *a == child)
            || self
                .carries
                .get(&child)
                .is_some_and(|k| k.lifting() || k.lowering() || self.turning_crew(c, child))
    }

    pub(super) fn turning_crew(&self, c: &Controller, crew: Id) -> bool {
        self.activities
            .members(crew)
            .is_some_and(|ms| ms.iter().any(|m| c.on_activity_track(m.body, crew)))
    }

    /// Read before the last member's leave removes the scope. A different target (including
    /// the working crew) cannot satisfy a departure, even for the same body.
    fn departures(&self, tree: &Tree, target: Id, body: Id, soul: Id) -> Vec<Act> {
        if member_parent(tree, target).is_none() && self.scope(tree, target).is_none() {
            return vec![];
        }
        if !self
            .activities
            .everyone(target)
            .is_some_and(|ms| ms.iter().any(|m| (m.body, m.soul) == (body, soul)))
        {
            return vec![];
        }
        tree.handle(target)
            .and_then(|h| tree.node(h))
            .and_then(|n| n.fields().get(&F_PARKED_LEAVES))
            .and_then(|v| read_parked_shape(v).ok())
            .unwrap_or_default()
            .into_iter()
            .map(|(a, _)| a)
            .filter(|a| a.target == Some(target) && (a.body, a.soul) == (body, soul))
            .collect()
    }

    /// Clear each request under its own cause before the last leave can remove the
    /// scope. A restart at a checkpoint may have no earlier entries for its receipt.
    pub(super) fn leave_member(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        ask: Ask,
        body: Id,
        parent: Id,
    ) -> R<Micros> {
        let requests = self.departures(tree, parent, body, ask.soul);
        let saved = (!requests.is_empty()).then(|| (tree.frozen(), self.activities.stream.len()));
        for a in &requests {
            let start = self.activities.stream.len();
            self.clear_parked_leave(tree, parent, a, ask.at);
            for e in &mut self.activities.stream[start..] {
                e.envelope.cause = Cause::Intent(a.id);
                e.envelope.actor = Actor::Soul(a.soul);
            }
        }
        self.activities.next = tree.next();
        let (moves, due, mint) = (&mut self.moves, &mut self.due, &mut self.mint);
        let left = self
            .activities
            .leave(tree, c, moves, due, mint, ask, body, parent);
        if left.is_err() {
            if let Some((old, start)) = saved {
                *tree = old;
                self.activities.next = tree.next();
                self.activities.stream.truncate(start);
            }
            return left;
        }
        for a in requests {
            self.leave_waits.remove(&a.id);
            if let Some(acts) = self.held.get_mut(&parent) {
                acts.retain(|x| x.id != a.id);
            }
            self.rerun.retain(|x| x.id != a.id);
            self.answered.push(a.id);
        }
        left
    }

    /// Keeps member `a`'s leave of `activity` waiting for its safe moment: written on the activity's node under the
    /// leave's own cause (once), and held until what it waits for ends ([`Engine::hold`]). Only the row's own entries
    /// go out with it; refused, nothing of it is kept.
    pub(super) fn keep_parked_leave(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        a: &Act,
        now: Micros,
    ) -> R<()> {
        let mut records = match tree
            .handle(activity)
            .and_then(|h| tree.node(h))
            .and_then(|n| n.fields().get(&F_PARKED_LEAVES))
        {
            Some(value) => read_parked_shape(value)?,
            None => Vec::new(),
        };
        // Written once: the rows already there keep their answers; the new row's is filled at its commit.
        if !records.iter().any(|(old, _)| old.id == a.id) {
            records.push((a.clone(), Value::Array(Vec::new())));
            records.sort_by_key(|(act, _)| act.id);
            let start = self.activities.stream.len();
            if let Err(r) = self.set_goal(
                tree,
                now,
                activity,
                vec![(F_PARKED_LEAVES, parked_value(&records))],
            ) {
                self.activities.stream.truncate(start);
                return Err(r);
            }
            let row: Vec<Effect> = self.activities.stream.drain(start..).collect();
            self.push(row, Some((a.id, a.soul)));
        }
        if !self
            .held
            .get(&activity)
            .is_some_and(|acts| acts.iter().any(|h| h.id == a.id))
        {
            self.hold(activity, a);
        }
        self.kept_leaves.insert(a.id);
        self.note_required(tree, a, Some(now));
        Ok(())
    }

    /// Member `a`'s leave of `activity` has gone through: its waiting row, if any, is cleared from the node. A row that
    /// cannot be cleared here is named and left: the leave's answer clears it ([`Engine::kept_leave_ended`]).
    pub(super) fn clear_parked_leave(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        a: &Act,
        now: Micros,
    ) {
        let start = self.activities.stream.len();
        let cleared = (|| -> R<()> {
            let Some(value) = tree
                .handle(activity)
                .and_then(|h| tree.node(h))
                .and_then(|n| n.fields().get(&F_PARKED_LEAVES))
            else {
                return Ok(());
            };
            let mut records = read_parked_shape(value)?;
            let count = records.len();
            records.retain(|(act, _)| act.id != a.id);
            if records.len() != count {
                self.set_goal(
                    tree,
                    now,
                    activity,
                    vec![(F_PARKED_LEAVES, parked_value(&records))],
                )?;
            }
            Ok(())
        })();
        if let Err(r) = cleared {
            self.activities.stream.truncate(start);
            eprintln!(
                "worldd: a kept leave's row on {} was not cleared: {r}",
                show(activity)
            );
        }
    }

    /// Whether crew `activity`'s part is on its way (taken, set in, turning) or a step of it waits for its commit.
    pub(super) fn crew_busy(&self, activity: Id) -> bool {
        self.taking.contains_key(&activity)
            || (self.raising.contains_key(&activity) && !self.raise_parked(activity))
            || self
                .asm
                .as_ref()
                .is_some_and(|s| s.busy(activity) || s.ready.iter().any(|r| r.activity == activity))
    }

    /// The fifth order for a holder: member `a`'s leave of crew `activity`, whose part would stand held by too few
    /// (B18) or is turning, is accepted and kept ([`Engine::keep_parked_leave`]), the member holding on meanwhile
    /// (no holder is invented), and asked again each tick. Its safe step, if any, is taken under the leave: `step` on
    /// the crew's part, as its holder would ask it (an unseat: a lone holder lays the part down beside its place, a crew
    /// takes it out; a lower: a part stopped held standing turns down). Its commit is not the leave's answer: the
    /// leave goes through once the part rests, and is answered then. A step refused is said once by the world on the
    /// crew (`souls:member-waiting`) and tried again at the next ask, so a leave stalled by what is in the way goes
    /// through once it clears; its Soul may cancel it, and then it stays a member, holding.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn holder_leave_step(
        &mut self,
        live: &Tree,
        c: &mut Controller,
        slots: &mut Slots,
        town: &sim::walk::town::Town,
        activity: Id,
        a: &Act,
        step: Option<Verb>,
        now: Micros,
    ) -> R<()> {
        let mut tree = live.frozen();
        let request = a.target.unwrap_or(activity);
        self.keep_parked_leave(&mut tree, request, a, now)?;
        self.leave_waits.insert(a.id, request);
        let Some(verb) = step else {
            return Ok(());
        };
        // The part it holds: what its crew's grips name (a turning part), else the part its node is under.
        let part = holds_on(live, activity).map(|h| h.load).or_else(|| {
            live.handle(activity)
                .and_then(|h| live.node(h))
                .and_then(|n| n.parent())
        });
        let Some(part) = part else {
            let why = Refusal {
                name: "part.missing",
                detail: format!("no part found that {} holds", show(activity)),
            };
            self.say_leave_wait(&mut tree, activity, a.id, Some(&why), now);
            self.collect(None);
            return Ok(());
        };
        let act = Act {
            id: a.id,
            soul: a.soul,
            body: a.body,
            verb,
            target: Some(activity),
            params: BTreeMap::from([(1, part.to_value())]),
        };
        // Prepared, its step is not yet done: what was said stands until its commit ([`Engine::kept_step_done`]).
        // #9983: a part that cannot be laid down is held on to while the others brace it, and nothing is begun while
        // that is still judged.
        // #7794: one lay-down of a crew at a time: the last is still to be written or refused.
        if verb == Verb::Unseat && self.laying.contains(&activity) {
            return Ok(());
        }
        let close = self.nobody_takes_over(live, activity);
        let mut done = self.act(live, c, slots, town, &act, now);
        let mut braced = None;
        if verb == Verb::Unseat && done.is_err() {
            braced = self.braced_instead(live, activity, a.id, now);
            // #7794: with nobody to take it over it is asked once more, by what really lies in the way, unless it was so
            // already.
            if braced.is_none() && !close && self.nobody_takes_over(live, activity) {
                done = self.act(live, c, slots, town, &act, now);
            }
        }
        if let Err(why) = done {
            let mut why = braced.unwrap_or(why);
            if why.name == "support.none" && self.nobody_takes_over(live, activity) {
                why.detail += "; next: somebody joins, for two with free hands take that out first";
            }
            self.say_leave_wait(&mut tree, activity, a.id, Some(&why), now);
            self.collect(None);
        } else if let Some(parent) = member_parent(live, activity)
            && let Some(b) = self.bracing.get_mut(&parent)
        {
            b.refused.remove(&a.id);
        }
        Ok(())
    }

    /// Says on crew `activity` why kept leave `intent`'s step waits (`souls:member-waiting`), once per reason and what
    /// is in the way, into the activities' stream ([`Engine::leaves_to_tell`]: whose leaves it is said of, and when
    /// again); `why` None, after a reason was said, says that this leave waits no more (an empty reason). Its members
    /// are told it, as every one of them may read it ([`Engine::wait_told`]).
    pub(super) fn say_leave_wait(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        intent: Id,
        why: Option<&Refusal>,
        now: Micros,
    ) {
        let (told, leaving) = match why {
            Some(r) => {
                let tested = self.leave_tested(tree, activity, r);
                let of = (activity, intent);
                let Some(leaving) = self.leaves_to_tell(tree, of, (r.name, tested), now) else {
                    return;
                };
                (self.wait_told(tree, activity, r, tested), leaving)
            }
            None => {
                let Some(leaving) = self.leave_goes_on(tree, activity, intent) else {
                    return;
                };
                (wait_told::Told::over(), leaving)
            }
        };
        if let Err(r) = self.say_wait(tree, activity, now, &told, &leaving, (false, None)) {
            eprintln!("worldd: why a leave waits was not said: {r}");
        }
        // #9201: a joined build stands still while one of its members' leaves waits: the build says that reason too,
        // and takes it back with it. #9983: not while it goes on to brace what the member holds; then only what it said
        // of this leave before is taken back.
        if let Some(parent) =
            member_parent(tree, activity).filter(|p| self.build_parent(tree, *p).is_some())
        {
            if why.is_some_and(|r| [LEAVE_BRACING, LEAVE_UNLOADING].contains(&r.name)) {
                let said = self.leave_said.get(&intent);
                let of_it = matches!(self.build_waits.get(&parent), Some(BuildWait::Refused(r, _))
                    if said.is_some_and(|s| s.was_told(r.name)));
                if of_it {
                    self.build_wait(tree, parent, None, now);
                }
                return;
            }
            let wait = why.map(|r| BuildWait::Refused(r.clone(), None));
            self.build_wait(tree, parent, wait, now);
        }
    }

    /// The commit of kept leave `intent`'s own safe step: written (`why` None) or refused for `why`, at its commit or
    /// its track's end. It is not the leave's answer: a refusal is said on its crew once, as a refused preparation is
    /// ([`Engine::holder_leave_step`]), and its step is tried again at the next ask; once written, a reason said is
    /// taken back. None when `intent` is no kept leave waiting (the caller answers it as usual); else the entries to
    /// write.
    pub fn kept_step_done(
        &mut self,
        live: &Tree,
        intent: Id,
        why: Option<&Refusal>,
        now: Micros,
    ) -> Option<Vec<Effect>> {
        // Kept on its crew still (its commit may already have let it run again).
        let activity = *self.leave_waits.get(&intent)?;
        if !parked_leaves(live, activity).is_ok_and(|ls| ls.iter().any(|l| l.id == intent)) {
            return None;
        }
        let start = self.activities.stream.len();
        let mut tree = live.frozen();
        self.say_leave_wait(&mut tree, activity, intent, why, now);
        Some(self.activities.stream.drain(start..).collect())
    }

    /// Whether leave `intent` was kept on an activity's node: however its request ends, its row goes with its answer.
    pub fn leave_kept(&self, intent: Id) -> bool {
        self.kept_leaves.contains(&intent)
    }

    /// Kept leave `intent`'s request has ended (answered, refused, cancelled, or its Soul withdrawn): it is held no
    /// more, and its row, where a node in `live` still has it, is cleared under its own cause. The entries to write in
    /// the same part as its answer.
    pub fn kept_leave_ended(&mut self, live: &Tree, intent: Id, now: Micros) -> Vec<Effect> {
        self.departures.forget(intent);
        self.kept_leaves.remove(&intent);
        for acts in self.held.values_mut() {
            acts.retain(|a| a.id != intent);
        }
        self.held.retain(|_, acts| !acts.is_empty());
        self.rerun.retain(|a| a.id != intent);
        self.leave_waits.remove(&intent);
        let mut tree = live.frozen();
        let mut out = Vec::new();
        let mut body = None;
        for activity in self.activities.ids() {
            // Read by shape only: a row whose answer does not read is cleared too.
            let row = tree
                .handle(activity)
                .and_then(|h| tree.node(h))
                .and_then(|n| n.fields().get(&F_PARKED_LEAVES))
                .and_then(|v| read_parked_shape(v).ok());
            let Some(a) =
                row.and_then(|rows| rows.into_iter().map(|(a, _)| a).find(|l| l.id == intent))
            else {
                continue;
            };
            let start = self.activities.stream.len();
            self.clear_parked_leave(&mut tree, activity, &a, now);
            out.extend(self.activities.stream.drain(start..).map(|mut e| {
                e.envelope.cause = Cause::Intent(a.id);
                e.envelope.actor = Actor::Soul(a.soul);
                e
            }));
            body = Some(a.body);
        }
        let start = self.activities.stream.len();
        self.leave_wait_ended(&mut tree, intent, body, now);
        out.extend(self.activities.stream.drain(start..));
        out
    }

    /// Whether leave `intent` is kept waiting on some activity: its request stays open past the act's deadline. So does
    /// one whose wait ended in the tick before, which runs again in this one (#9559).
    pub fn member_leave_pending(&self, tree: &Tree, intent: Id) -> bool {
        self.held.iter().any(|(activity, acts)| {
            acts.iter().any(|a| a.id == intent && a.verb == Verb::Leave)
                && parked_leaves(tree, *activity).is_ok_and(|ls| ls.iter().any(|l| l.id == intent))
        }) || self.kept_leaves.contains(&intent) && self.rerun.iter().any(|a| a.id == intent)
    }

    /// After a restart, each leave kept waiting is held again and asked again each tick ([`Engine::reruns`]) against
    /// the world as it is now, once any load its crew still carried has been set down by the restart. Each row is
    /// known as kept, a member's or not, so its request's end clears it.
    pub(super) fn restore_member_leaves(&mut self, tree: &Tree) {
        for activity in self.activities.ids() {
            let leaves = match parked_leaves(tree, activity) {
                Ok(leaves) => leaves,
                Err(error) => {
                    eprintln!("worldd: {}: {}", error.name, error.detail);
                    continue;
                }
            };
            for a in leaves {
                self.kept_leaves.insert(a.id);
                let member = self
                    .activities
                    .everyone(activity)
                    .is_some_and(|m| m.iter().any(|m| m.body == a.body && m.soul == a.soul));
                if member && a.target == Some(activity) {
                    self.hold(activity, &a);
                    self.leave_waits.insert(a.id, activity);
                    self.note_required(tree, &a, None);
                }
            }
        }
    }
}

/// #7725, #8910: every field an activity's node carries, the node's own, those the runners in `sim` add and the
/// world's own here ([`F_PARKED_LEAVES`], [`F_MEMBER_ACTIVITY`]), takes its own number: a field on a number its node's
/// reader takes for another reads as a malformed node, and the activity is lost at a restart.
#[cfg(test)]
#[test]
fn an_activity_nodes_fields_each_take_their_own_number_with_the_worlds_own() {
    use sim::activity::carry;
    let mut all: Vec<u64> = replica::activity::NODE_FIELDS.to_vec();
    all.extend([
        carry::grips::F_GRIPS,
        carry::F_GOAL,
        carry::F_LOAD,
        carry::F_SET_DOWN,
        carry::F_HELD,
        carry::F_FLOOR,
        sim::activity::F_MEMBER_SCOPE,
        sim::activity::F_MEMBER_WAIT,
        F_PARKED_LEAVES,
        F_MEMBER_ACTIVITY,
    ]);
    let mut seen = std::collections::BTreeSet::new();
    let twice: Vec<u64> = all.iter().copied().filter(|f| !seen.insert(*f)).collect();
    assert_eq!(twice, Vec::<u64>::new(), "{all:?}");
}

/// #9142: the inner places of a row that parts are handed up to wait for its outer ones, so an outer one that was passed
/// over is one that others wait for, and is tried again in time. Where nothing is handed up, nobody waits for it.
#[test]
fn i9142_an_outer_place_of_an_upper_row_is_waited_for() {
    use super::turning::support_tests::{fixture, part};
    use replica::effects::{Body, Change, ChangeRec, Envelope, Rest};
    let (mut e, mut tree, c, _) = fixture(None, 400_000);
    let first = c.ids().next().and_then(|b| c.body(b));
    let ground = first.unwrap().pose.frame.node;
    let kind = tree.handle(ground).and_then(|h| tree.node(h));
    let kind = plain(kind.unwrap().kind().as_str()).to_owned();
    // Five in a row that rest on the same part, and one beyond them that rests on another.
    let place = |n: u64, z: i64, to: &str| {
        format!(r#""p{n}":{{"admits":"a:part","at_mm":[0,2000,{z}],"joins":[{{"to":"{to}"}}]}}"#)
    };
    let row = (1..).zip([-800, -400, 0, 400, 800]);
    let mut places: Vec<String> = row.map(|(n, z)| place(n, z, "side")).collect();
    places.push(place(6, 1_600, "other"));
    let entries = format!(r#"{{"{kind}":{{"slots":{{{}}}}}}}"#, places.join(","));
    let entries = replica::rules::json::parse(&entries).unwrap();
    let rows = replica::kinds::defined::slots_of(entries.get(&kind).unwrap()).unwrap();
    e.entries = std::sync::Arc::new(entries);
    let slots = (1..=6).map(|n| (n, BTreeSet::from(["a:part".to_owned()])));
    let rule = e.rules.kinds.iter_mut().find(|(k, _)| plain(k) == kind);
    rule.unwrap().1.slots = slots.collect();
    let set = Effect {
        envelope: Envelope {
            sequence: tree.next(),
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience: replica::world_model::Audience::Everyone,
            node: ground,
        },
        body: Body::Changes(vec![ChangeRec {
            change: Change::Set {
                node: ground,
                field: sim::ground::scene::F_SLOTS,
                to: rows,
                by: None,
            },
            rest: Rest::new(),
        }]),
        events: None,
        rest: Rest::new(),
    };
    let set = part(&e.header, &[set]);
    tree.commit(&e.header, &set, &e.rules).unwrap();
    let mut ready: BTreeMap<u64, Vec<u64>> = (1..=6).map(|n| (n, Vec::new())).collect();
    let outer = |e: &Engine, n| e.outer_of(&tree, ground, &ready, n);
    assert_eq!(outer(&e, 3), [1, 5, 2, 4], "the outermost first");
    assert_eq!(outer(&e, 2), [1, 5]);
    assert_eq!(outer(&e, 6), [0; 0], "no other rests on that part");
    let awaited = |e: &Engine, ready: &_| -> Vec<u64> {
        let all = 1..=6;
        all.filter(|n| e.awaited(&tree, ground, ready, *n))
            .collect()
    };
    assert_eq!(awaited(&e, &ready), [0; 0], "nothing is handed up");
    for n in 1..=6 {
        e.hand_up_plans.next_pass();
        assert!(e.hand_up_plans.made((ground, n), (&[1], 0)));
    }
    assert_eq!(awaited(&e, &ready), [1, 2, 4, 5]);
    ready.remove(&3);
    assert_eq!(awaited(&e, &ready), [1, 5], "the middle one is in");
}

#[cfg(test)]
mod kept_lift_tests {
    use super::*;
    use replica::ids::Scope;

    /// #9219: a crew whose held lift was ended and whose part cannot go down says on its build who stands where the part
    /// would rest, not whose body held the lift; nothing while that landing is being judged; a crew not kept says
    /// neither.
    #[test]
    fn a_crew_that_cannot_put_its_part_down_says_who_stands_where_it_would_rest() {
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let (parent, crew, under, holder) = (id(2), id(3), id(4), id(5));
        let tree = Tree::start(id(1), Name::new("souls:place").unwrap());
        let fixture = replica::effects::fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap();
        let rules = replica::tree::Rules {
            sizes: Default::default(),
            kinds: BTreeMap::new(),
            souls: BTreeSet::new(),
            audiences: BTreeMap::new(),
            plain: Default::default(),
            lends: Default::default(),
        };
        let header = replica::effects::Header::read(&fixture).unwrap();
        let mut e = Engine::new(header, rules, Vec::new(), Scope([8; 16]));
        e.lift_holds.insert(crew, (0, 1, Some(holder)));
        assert!(
            e.kept_lift(&tree, (parent, crew)).is_none(),
            "its lift waits"
        );
        e.kept.insert(crew, ("souls:lift-held", None));
        assert!(
            matches!(e.kept_lift(&tree, (parent, crew)), Some(None)),
            "its landing is judged"
        );
        e.waiting_said.insert(crew, BTreeSet::new());
        assert!(
            matches!(e.kept_lift(&tree,(parent,crew)),Some(Some(BuildWait::Refused(r,None))) if r.name=="member.lift-held")
        );
        e.waiting_said.insert(crew, BTreeSet::from([under]));
        let Some(Some(BuildWait::Refused(r, tested))) = e.kept_lift(&tree, (parent, crew)) else {
            panic!("it says so")
        };
        assert_eq!(tested, Some(sim::activity::Tested::Body(under)));
        assert_eq!(
            r.detail,
            "07:3 still holds 07:3: set down here, it would come to rest on 07:4 or shut 07:4 in. Next, 07:4 moves away."
        );
    }
}

#[cfg(test)]
mod kept_leave_tests {
    use super::*;
    use replica::effects::{Body, Change, ChangeRec, Envelope, Rest};
    use replica::ids::{Scope, Version};
    use replica::intents::{Intent, Target};

    fn id(n: u64) -> Id {
        Id::new(Scope([7; 16]), n).unwrap()
    }

    fn leave_request(actor: Actor, body: Option<Id>, crew: Id) -> Intent {
        let scope = Scope([7; 16]);
        Intent {
            actor,
            verb: Name::new("activity:leave").unwrap(),
            target: Some(Target::Node(crew)),
            parameters: BTreeMap::new(),
            sequence: 4,
            basis: Version {
                lineage: scope,
                zone: Id::new(scope, 0).unwrap(),
                epoch: 1,
                sequence: 0,
            }
            .to_value(),
            expiry: 1_000_000,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body,
            reflex: false,
        }
    }

    /// A hold site's new row for `act` on `crew`, its answer empty, as the engine writes it.
    fn kept_row(act: &Act, crew: Id) -> Vec<Effect> {
        vec![Effect {
            envelope: Envelope {
                sequence: 1,
                at: 0,
                cause: Cause::Intent(act.id),
                actor: Actor::Soul(act.soul),
                audience: replica::world_model::Audience::Everyone,
                node: crew,
            },
            body: Body::Changes(vec![ChangeRec {
                change: Change::Set {
                    node: crew,
                    field: F_PARKED_LEAVES,
                    to: parked_value(&[(act.clone(), Value::Array(Vec::new()))]),
                    by: None,
                },
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        }]
    }

    fn filled(effects: &[Effect]) -> Value {
        let Body::Changes(cs) = &effects[0].body else {
            panic!("changes")
        };
        let Change::Set { to, .. } = &cs[0].change else {
            panic!("a set")
        };
        to.clone()
    }

    /// A creator driving a body asks its leave (`answers` makes its act's Soul the body). At a hold site its row's
    /// answer is filled at the commit and read back as a Soul's own is: the leave is kept, never refused for its
    /// answer. One whose answer names another body is still refused.
    #[test]
    fn a_creator_driven_bodys_kept_leave_is_answered_as_a_souls_is() {
        let (intent, body, crew, creator) = (id(1), id(2), id(3), id(9));
        let act = Act {
            id: intent,
            soul: body,
            body,
            verb: Verb::Leave,
            target: Some(crew),
            params: BTreeMap::new(),
        };
        let answer = PendingLeaveAnswer {
            intent,
            body,
            key: vec![1],
            request: leave_request(Actor::Creator(creator), Some(body), crew),
        };
        let mut effects = kept_row(&act, crew);
        append_member_leave_answers(&mut effects, |i| (i == intent).then(|| answer.clone()))
            .expect("a creator-driven leave is kept with its answer");
        let rows =
            read_parked(&filled(&effects)).expect("the row reads back as a restart reads it");
        assert_eq!(rows.len(), 1);
        assert_eq!(leave_ids(&rows[0].0), leave_ids(&act));
        assert_eq!(rows[0].1, answer);
        // A Soul's own leave, as before.
        let soul = id(5);
        let own = Act {
            soul,
            ..act.clone()
        };
        let mut effects = kept_row(&own, crew);
        let answer_own = PendingLeaveAnswer {
            request: leave_request(Actor::Soul(soul), None, crew),
            ..answer.clone()
        };
        append_member_leave_answers(&mut effects, |_| Some(answer_own.clone())).unwrap();
        // Another body's request never answers this leave.
        let mut effects = kept_row(&act, crew);
        let other = PendingLeaveAnswer {
            body: id(6),
            ..answer
        };
        assert!(append_member_leave_answers(&mut effects, |_| Some(other.clone())).is_err());
    }
}

use super::route::{Errand, Next};
use sim::activity::carry::raise::{Raise, Spec};

enum ApproachWalk {
    Lead(Member, Id, Vec3, Quat),
    /// One walk of a crew's way with room for its part ([`super::route`]): it turns the crew, or goes round something.
    Leg(Member, Id, Vec3, Quat),
    Passage(crate::assembly::Walk, Refusal),
}

/// #9142: where each of a crew holds the standing part at `world` from, for its place among `places` as the part is laid
/// down, by its number and its class (`size`): in the part's own frame, and on the ground. No farther out than a holder
/// stands, and the second at a side as far along from the first as both their bodies need: nearer it would never come, and
/// from farther out it would not reach the part past the other.
fn held_from(
    world: sim::ground::scene::Xform,
    spec: &Spec,
    places: &[(usize, Vec3)],
    size: impl Fn(usize) -> replica::kinds::sizes::Size,
) -> Option<Vec<(usize, Vec3, Vec3)>> {
    let own = |(k, p): &(usize, Vec3)| Some((*k, super::holding_stance::inverse(world, *p)?));
    let own: Vec<(usize, Vec3)> = places.iter().map(own).collect::<Option<_>>()?;
    let held = |&(k, p): &(usize, Vec3)| {
        let first = own
            .iter()
            .filter(|(o, q)| *o != k && q.x.signum() == p.x.signum() && q.z.abs() < p.z.abs());
        let past = first
            .map(|(o, q)| q.z.abs() + size(k).apart_mm(size(*o)) * 1000 + sim::spots::WAY_SLACK);
        let along = past.fold(p.z.abs(), i64::max);
        let out = spec.half_width + grips::HOLD_STAND + size(k).reach_more_mm() * 1000;
        let at = Vec3::new(p.x.signum() * out, 0, p.z.signum() * along);
        Some((k, at, world.point(at).ok()?))
    };
    own.iter().map(held).collect()
}

/// #9142: who takes a standing part down together, each with whether its hands are on it: those who hold it, then the
/// others of its crew, then `hands`, who come to it now.
fn who_takes(holds: &[grips::Hold], crew: &[Member], hands: &[&Member]) -> Vec<(Id, bool)> {
    let held = |b: Id| holds.iter().any(|h| h.body == b);
    (holds.iter().map(|h| (h.body, true)))
        .chain((crew.iter().filter(|m| !held(m.body))).map(|m| (m.body, false)))
        .chain(hands.iter().map(|m| (m.body, false)))
        .collect()
}

/// How much further from its plan than a crew a thing may lie and still shut its way round, µm.
const ABOUT_WAY: i64 = 5_000_000;

enum ClearancePath {
    Continue,
    Travel(Id, Id, Vec3),
    /// One walk of a crew's way ([`ApproachWalk::Leg`]): its leader to the point, the carry headed so there.
    Leg(Id, Id, Vec3, Quat),
    Passage(crate::assembly::Walk),
}

fn up(spec: Spec, (at, q): (Vec3, Quat), feet: Vec3) -> R<Raise> {
    check_delta(feet, at)?;
    at.y.checked_sub(spec.half_thick)
        .ok_or_else(invalid_station)?;
    Raise::up(spec, at, q, feet)
}

/// A joiner issues no carry commands. Its build retries the same spot while holding, just as when a body is in the way
/// (#9306): what it says of a load that would tip.
fn would_tip(r: Refusal) -> Refusal {
    if r.name != sim::activity::carry::UNBALANCED {
        return r;
    }
    let says = "the load would tip here. The crew is holding it and will try again when the ground below is clear.";
    refusal(r.name, says)
}

/// A part that is raised at its place, carried lying: how it is raised, how it lies now, and where its leader stands.
struct Laid {
    spec: Spec,
    actual: (Vec3, Quat),
    front: Vec3,
}

fn at_member(m: &Member, crew: Id, verb: Verb, params: BTreeMap<u64, Value>) -> Act {
    Act {
        id: m.intent,
        soul: m.soul,
        body: m.body,
        target: Some(crew),
        verb,
        params,
    }
}

/// Where a crew's front and its back stand with the crew's node at `center`, turned `turn`.
fn ends_at(carry: &Carry, center: Vec3, turn: Quat) -> R<(Vec3, Vec3)> {
    let end = |d| {
        turn.rotate(carry.place_from_node([d, 0])?)
            .map_err(|_| invalid_station())
    };
    let on = |d| {
        Vec3::new(center.x, 0, center.z)
            .plus(end(d)?)
            .map_err(|_| invalid_station())
    };
    Ok((on(carry.span / 2)?, on(-carry.span / 2)?))
}

fn guide(carry: &Carry, center: Vec3, turn: Quat) -> R<(Vec3, Quat)> {
    let (front, back) = ends_at(carry, center, turn)?;
    let axis = front.minus(back).map_err(|_| invalid_station())?;
    Ok((front, sim::activity::carry::yaw_toward([axis.x, axis.z])?))
}

impl Engine {
    pub(super) fn member_recovery_word(
        &self,
        tree: &Tree,
        crew: Id,
        body: Id,
        now: Micros,
    ) -> (Micros, Actor, Cause) {
        let current = || {
            let parent = member_parent(tree, crew)?;
            let ms = self.activities.everyone(crew)?;
            let soul = ms.iter().find(|m| m.body == body)?.soul;
            let (_, join) = self
                .follower_join(tree, body, soul)
                .filter(|x| x.0 == crew)?;
            let leave = [parent, crew]
                .into_iter()
                .find_map(|a| self.departures(tree, a, body, soul).first().map(|x| x.id));
            Some((soul, leave.unwrap_or(join)))
        };
        current().map_or((now, Actor::World, Cause::World), |(soul, id)| {
            (now, Actor::Soul(soul), Cause::Intent(id))
        })
    }

    /// Who holds a part for crew `a` of `parent` (`holds`) keeps the place they were sent to it at no longer than they
    /// stand there.
    fn leave_pickups(
        &self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        (parent, a): (Id, Id),
        holds: &[grips::Hold],
    ) {
        for hand in holds {
            let of = self.activities.everyone(a);
            let worker = of.and_then(|ms| ms.iter().find(|w| w.body == hand.body));
            if let Some(w) = worker
                && self.follower_join(tree, w.body, w.soul) == Some((a, w.intent))
            {
                b.release_vacated_pickup(parent, w.body, w.intent);
            }
        }
    }

    /// The membership rule itself decides how many grips are still needed.
    /// Try a single departure on a disposable tree. A needed holder stays, with no unseat request.
    fn release_workers(
        &mut self,
        tree: &mut Tree,
        b: &mut crate::bodies::Bodies,
        parent: Id,
        now: Micros,
        queued: &[Act],
    ) -> bool {
        for a in self.activities.ids() {
            // Leave a completed child in place for a direct request addressed to it this tick.
            if member_parent(tree, a) != Some(parent)
                || queued.iter().any(|act| act.target == Some(a))
                || goal_of(tree, a).is_some()
                || named_load(tree, a).is_some()
                || self.working(&b.runner.controller, a, now)
                || self.carries.contains_key(&a)
                || self.raising.contains_key(&a)
            {
                continue;
            }
            // Those apart from the crew joined it last and go first (#9142).
            let Some(m) = self
                .activities
                .everyone(a)
                .and_then(|ms| ms.last())
                .cloned()
            else {
                continue;
            };
            let holds = holds_on(tree, a);
            // #7793: a take-apart keeps as many on a part that stands as hold it: its braces are about to leave.
            let node = |id: Id| tree.handle(id).and_then(|h| tree.node(h));
            if let Some(h) = holds.as_ref().filter(|h| h.phase == grips::HELD)
                && node(a).and_then(|n| n.parent()) == Some(h.load)
                && node(parent).is_some_and(|n| self.member_takes_apart(n.kind()))
                && let Some(part) = node(h.load)
                && (h.holds.len() <= self.hold_count(part.kind().as_str())
                    // #7794: nor does one leave a part that keeps no other up any more: it is their next work.
                    || part.parent().zip(part.slot()).is_some_and(|(plan, slot)| {
                        (self.asm.as_ref())
                            .and_then(|asm| asm.structure().keeps(tree, plan))
                            .is_some_and(|k| k.get(&slot).is_some_and(Vec::is_empty))
                    }))
            {
                // #9142: they stay, but not where they came to it: another may be sent to the place they stepped from.
                self.leave_pickups(tree, b, (parent, a), &h.holds);
                continue;
            }
            if self.follower_join(tree, m.body, m.soul) != Some((a, m.intent))
                || self.kept.contains_key(&a)
                || holds
                    .as_ref()
                    .is_some_and(|h| !matches!(h.phase.as_str(), grips::HELD | grips::RELEASED))
            {
                continue;
            }
            if let Some(h) = holds.filter(|h| h.phase == grips::HELD)
                && let Some(load) = tree.handle(h.load).and_then(|n| tree.node(n))
                && load.slot().is_some()
                && load.parent() == self.build_parent(tree, parent)
            {
                // A seated part may still need its holder. Leave the hold and
                // its physical footprint alone, even if departure below fails.
                self.leave_pickups(tree, b, (parent, a), &h.holds);
            }
            let mut tr = tree.frozen();
            let from = self.activities.stream.len();
            let ask = Ask {
                soul: m.soul,
                intent: m.intent,
                at: now,
            };
            if self
                .leave_member(&mut tr, &mut b.runner.controller, ask, m.body, a)
                .is_ok()
            {
                let by = (now, Actor::Soul(m.soul), Cause::Intent(m.intent));
                self.drop_grip(&mut tr, a, m.body, now, by);
                self.collect(None);
                *tree = tr;
                return true;
            }
            self.activities.stream.truncate(from);
            self.activities.next = tree.next();
        }
        false
    }

    /// Use the very same foot and orientation admission as the actual raise.
    fn raise_here(
        &self,
        tree: &Tree,
        ground: Id,
        (plan, slot): (Id, u64),
        part: Id,
        feet: Vec3,
    ) -> R<Option<Raise>> {
        let node = tree
            .handle(part)
            .and_then(|h| tree.node(h))
            .ok_or_else(|| refusal("part-missing", show(part)))?;
        let kind = plain(node.kind().as_str());
        let Some(&spec) = self.raise_specs.get(kind) else {
            return Ok(None);
        };
        let pose = node.place().ok_or_else(invalid_station)?;
        if self
            .loads
            .get(kind)
            .ok_or_else(invalid_station)?
            .lies_along(pose.orientation)?
            .is_none()
        {
            return Ok(None);
        }
        let geo = up(spec, (pose.position, pose.orientation), feet)?;
        match self.raise_slot(tree, ground, plan, slot, &geo, part) {
            Ok(_) => Ok(Some(geo)),
            Err(r) if r.name == "raise.not-at-slot" => Ok(None),
            Err(r) => Err(r),
        }
    }

    /// What `plan`'s entry says of its place `slot`.
    fn place_entry(&self, plan: &str, slot: u64) -> Option<&Json> {
        let places = self.entries.get(plain(plan))?.get("slots")?.obj()?;
        Some(&places.get(usize::try_from(slot.checked_sub(1)?).ok()?)?.1)
    }

    /// #9142: the open place of `ready` that place `slot` of `plan` waits for, if any: the inner places of a row go
    /// first. A place whose entry names the side its part is raised from (`approach_mdeg`) waits for one behind it that
    /// names none and is nearer than the part raised there is long.
    fn inner_first(
        &self,
        tree: &Tree,
        plan: Id,
        ready: &BTreeMap<u64, Vec<u64>>,
        slot: u64,
    ) -> Option<u64> {
        let ph = tree.handle(plan)?;
        let row = tree.node(ph)?;
        let kind = row.kind().as_str();
        let side = |n| self.place_entry(kind, n)?.get("approach_mdeg");
        let Some(&Json::Int(yaw)) = side(slot) else {
            return None;
        };
        let turn = crate::assembly::slot_turn(&self.asm.as_ref()?.slot_turns, kind, slot).ok()?;
        let raised = laid(turn, i64::try_from(yaw).ok()?).ok()?;
        let toward = raised.rotate(Vec3::new(0, 1 << 20, 0)).ok()?;
        let point = |n| sim::ground::scene::slot_point(tree, ph, n);
        let at = point(slot)?;
        let admits = &self.rules.kinds.get(kind)?.slots;
        ready
            .iter()
            .filter(|(n, needs)| **n != slot && needs.is_empty() && side(**n).is_none())
            .find_map(|(&n, _)| {
                let raises = admits.get(&n)?.iter();
                let raises = raises.filter_map(|k| self.raise_specs.get(plain(k.as_str())));
                let long = raises.map(|s| s.height).max()?;
                behind((at, toward), point(n)?, long).then_some(n)
            })
    }

    /// #9142: the open places of `ready` that lie farther out than place `slot` of `plan` in its row, the outermost first:
    /// of those that take the same kinds and join the same parts, by how far each lies from the middle of them all.
    fn outer_of(
        &self,
        tree: &Tree,
        plan: Id,
        ready: &BTreeMap<u64, Vec<u64>>,
        slot: u64,
    ) -> Vec<u64> {
        let row = || {
            let ph = tree.handle(plan)?;
            let site = tree.node(ph)?;
            let kind = site.kind().as_str();
            let admits = &self.rules.kinds.get(kind)?.slots;
            let joins = |n| -> Option<BTreeSet<&str>> {
                let to = self.place_entry(kind, n)?.get("joins")?.arr()?.iter();
                Some(to.filter_map(|j| j.get("to")?.str()).collect())
            };
            let (own, takes) = (joins(slot)?, admits.get(&slot)?);
            let like = admits
                .iter()
                .filter(|(n, k)| *k == takes && joins(**n).as_ref() == Some(&own));
            let at = |n| sim::ground::scene::slot_point(tree, ph, n);
            let all: Vec<(u64, Vec3)> = like.filter_map(|(n, _)| Some((*n, at(*n)?))).collect();
            let of = i64::try_from(all.len()).ok().filter(|n| *n > 1)?;
            let mean = |v: fn(&Vec3) -> i64| all.iter().map(|(_, p)| v(p)).sum::<i64>() / of;
            let middle = Vec3::new(mean(|p| p.x), 0, mean(|p| p.z));
            let out = |p: Vec3| apart(p, middle) / 1_000;
            let own = out(at(slot)?);
            let mut outer: Vec<(i64, u64)> = (all.iter())
                .filter(|(n, _)| ready.get(n).is_some_and(Vec::is_empty))
                .map(|(n, p)| (-out(*p), *n))
                .filter(|(far, _)| -far > own)
                .collect();
            outer.sort_unstable();
            Some(outer.into_iter().map(|(_, n)| n).collect())
        };
        row().unwrap_or_default()
    }

    /// Whether another open place of `ready` waits for place `slot` of `plan`: one behind it ([`Self::inner_first`]), or
    /// one nearer the middle of its row where its part is handed up ([`Self::outer_of`]).
    fn awaited(&self, tree: &Tree, plan: Id, ready: &BTreeMap<u64, Vec<u64>>, slot: u64) -> bool {
        let handed = self.hand_up_plans.handed(plan, slot);
        ready.keys().any(|&other| {
            self.inner_first(tree, plan, ready, other) == Some(slot)
                || handed && self.outer_of(tree, plan, ready, other).contains(&slot)
        })
    }

    fn member_raise_lay(
        &self,
        tree: &Tree,
        ground: Id,
        (plan, slot): (Id, u64),
        kind: &str,
        spec: Spec,
        load: &Load,
    ) -> R<RaiseLay> {
        let (ph, gh) = tree
            .handle(plan)
            .zip(tree.handle(ground))
            .ok_or_else(invalid_station)?;
        let node = tree.node(ph).ok_or_else(invalid_station)?;
        let pk = node.kind().as_str();
        let entry = self
            .place_entry(pk, slot)
            .ok_or_else(|| refusal("slot.unknown", slot.to_string()))?;
        let yaw = match entry.get("approach_mdeg") {
            None | Some(Json::Int(0)) => 0,
            Some(Json::Int(180_000)) if spec.symmetric => 180_000,
            _ => return Err(refusal("raise.approach", "a reverse lay needs symmetry")),
        };
        let world =
            sim::ground::scene::xform_to(tree, ph, gh).map_err(|e| refusal("part-pose", e))?;
        let rot = crate::assembly::slot_turn(
            &self.asm.as_ref().ok_or_else(invalid_station)?.slot_turns,
            pk,
            slot,
        )?;
        let at = sim::ground::scene::slot_points(tree, ph, gh)
            .map_err(|e| refusal("part-pose", e))?
            .into_iter()
            .find(|x| x.0 == slot)
            .ok_or_else(invalid_station)?
            .1;
        let lie = world
            .rot
            .then(rot)
            .and_then(|q| laid(q, yaw))
            .map_err(|_| invalid_station())?;
        let foot = station_distance(self.entries.get(kind), "member_raise_foot_mm")?.unwrap_or(0);
        let off = lie
            .rotate(Vec3::new(0, foot, 0))
            .map_err(|_| invalid_station())?;
        let p = at
            .plus(Vec3::new(off.x, spec.half_thick, off.z))
            .map_err(|_| invalid_station())?;
        check_delta(at, p)?;
        let normal = ((p, lie), None, None);
        // A symmetric part can stand either way. Keep a declared approach
        // and any balanced lay unchanged. Otherwise try its opposite on
        // clear floor before asking the crew to walk and turn (#9306).
        if !spec.symmetric || entry.get("approach_mdeg").is_some() {
            return Ok(normal);
        }
        // This is a proposed walk only. The joint carry already reads the
        // current walls and seated parts. Check afresh at set-down below.
        let read;
        let fixed = if let Some((_, _, fixed, _)) = self.fixed.get(&ground) {
            fixed
        } else {
            read = fixed_seated(tree, &self.loads, ground)
                .map_err(|_| invalid_station())?
                .0;
            &read
        };
        let at_lay = load.lying((p, lie))?;
        let here = fixed.seen_from(at.y);
        let top = sim::activity::carry::rest_top(&here, load, at_lay, &[])?;
        if top == 0
            || sim::activity::carry::borne_at_top(
                &here,
                top,
                sim::activity::carry::resting_outline(load, at_lay)?,
            )
        {
            return Ok(normal);
        }
        let other = at
            .plus(Vec3::new(-off.x, spec.half_thick, -off.z))
            .map_err(|_| invalid_station())?;
        let reverse = Quat::from_yaw_mdeg(180_000)
            .and_then(|q| q.then(lie))
            .map_err(|_| invalid_station())?;
        let geo = up(spec, (other, reverse), at)?;
        if !geo.clear_to(&here, at) {
            return Ok((normal.0, None, Some((geo, at))));
        }
        Ok(((other, reverse), Some(at), None))
    }

    /// Whether take-apart crew `crew`, bound for `point` with its first member at `feet`, has been bound there from
    /// the same place for more than [`TOLD_WALK_WAIT`]. Another place or another point starts the count again, and so
    /// does a minute of being held up there: it is tried again.
    fn takes_held_up(&mut self, crew: Id, point: Vec3, feet: Vec3, now: Micros) -> bool {
        let (_, _, since) = *self
            .told_walks
            .entry(crew)
            .and_modify(|t| {
                if t.0 != point
                    || apart(t.1, feet) > crate::bodies::ON_PLACE
                    || now - t.2 > TOLD_WALK_WAIT + crate::assembly::STALLED_CLEARABLE
                {
                    *t = (point, feet, now);
                }
            })
            .or_insert((point, feet, now));
        now - since > TOLD_WALK_WAIT
    }

    /// #7793: take-apart crew `crew`'s walk to where its part is laid is given up, for `why`: the way there is searched
    /// once more from where it stands, then the place is given up.
    fn lay_way_over(&mut self, crew: Id, why: Option<Refusal>) {
        let kept = self.lay_tries.entry(crew).or_default();
        let (tried, again) = (kept.tried, !std::mem::replace(&mut kept.again, true));
        if again {
            kept.why = why.or_else(|| kept.why.take());
            self.told_walks.remove(&crew);
            self.lay_ways.remove(&crew);
            self.led_stalls.remove(&crew);
        } else {
            self.next_lay_place(crew, tried, why);
        }
    }

    /// #7793: take-apart crew `crew` gives up the place it was to lay its part at, the `tried`th, for `why`.
    fn next_lay_place(&mut self, crew: Id, tried: usize, why: Option<Refusal>) {
        let kept = self.lay_tries.entry(crew).or_default();
        kept.tried = tried + 1;
        kept.again = false;
        kept.why = why.or_else(|| kept.why.take());
        self.told_walks.remove(&crew);
        self.lay_ways.remove(&crew);
        self.led_stalls.remove(&crew);
    }

    /// #7793: what stands or lies on `ground` within [`LAY_NEAR`] of `at`, each where it is: things on it, and bodies
    /// other than the crew `hands`.
    fn lies_round(
        &self,
        tree: &Tree,
        c: &Controller,
        ground: Id,
        at: Vec3,
        hands: &[Member],
    ) -> Vec<(Id, Vec3)> {
        let things = tree.handle(ground).and_then(|g| tree.children(g));
        let things = things.unwrap_or(&[]).iter().filter_map(|h| {
            let n = tree.node(*h)?;
            let body = c.body(n.id()).is_some();
            let still = !body && n.slot().is_none() && self.activities.everyone(n.id()).is_none();
            still.then_some((n.id(), n.place()?.position))
        });
        let bodies = c
            .bodies()
            .filter(|m| m.pose.frame.node == ground && hands.iter().all(|h| h.body != m.id))
            .map(|m| (m.id, m.pose.position));
        things
            .chain(bodies)
            .filter(|(_, p)| apart(*p, at) <= LAY_NEAR)
            .collect()
    }

    /// #7794: whether take-apart crew `crew` goes on with `part`, out of its place and out of its hands: it lies on
    /// the ground it came from, farther from where it lay than a part is laid beside its pile ([`LAY_BESIDE`]), and has
    /// not been taken up again [`TAKEN_ON`] times already.
    fn taken_on(&self, tree: &Tree, crew: Id, part: Id) -> bool {
        let on = || {
            let n = tree.node(tree.handle(part)?)?;
            let o = sim::activity::carry::origin(tree, part)?;
            let load = self.loads.get(plain(n.kind().as_str()))?;
            let middle = |at: Vec3, q: Quat| at.plus(q.rotate(load.middle).ok()?).ok();
            let here = n.place()?;
            let off = apart(
                middle(here.position, here.orientation)?,
                middle(o.position, o.orientation)?,
            );
            let beside = LAY_BESIDE.iter().copied().max()? * 1000;
            let crewed = self.activities.members(crew)?.len() as u64 >= load.crew;
            let times = self.lay_tries.get(&crew).map_or(0, |t| t.taken_on);
            Some(
                crewed
                    && times < TAKEN_ON
                    && n.slot().is_none()
                    && o.frame.slot.is_none()
                    && n.parent() == Some(o.frame.node)
                    && off > beside + sim::activity::carry::ORIGIN_NEAR,
            )
        };
        on().unwrap_or(false)
    }

    /// #9142: why crew `crew` does not take its part up again now: whoever it was let down beside still stands there.
    fn lies_beside(&self, tree: &Tree, c: &Controller, crew: Id, now: Micros) -> Option<Refusal> {
        let (who, stood) = self.lay_tries.get(&crew)?.kept_by?;
        let at = stands_at(tree, &self.entries, c, who, now);
        if crate::assembly::moved_off(stood, at) {
            return None;
        }
        let part = show(named_load(tree, crew)?);
        let name = "member.part-blocked";
        let said = crate::assembly::in_the_way(name, tree, &self.closed, who, |who| {
            format!(
                "{part} lies where it was let down, for {who} stands in its way; it is carried on \
                 once {who} has moved"
            )
        });
        Some(said.refusal)
    }

    /// #9142: take-apart crew `crew` was given a way to its part (`goes`), or refused it. One that lies out of its place
    /// already, and that they have no way to take up again, stays where it lies ([`LayTries::left_lying`]). #11082: one
    /// still in its place in `plan`, that they cannot take out of it for a minute, stays there a minute more, `why` said,
    /// and they are free for another. One that the world does not take while somebody is up there (`up`, and where)
    /// stays at once, for as long as they stand there. One that stands is held.
    fn tried_where_it_is(
        &mut self,
        (tree, c, plan): (&Tree, Option<&Controller>, Id),
        crew: Id,
        (why, up): (Option<&Refusal>, Option<(Id, Vec3)>),
        now: Micros,
    ) {
        let part = named_load(tree, crew).filter(|_| !self.carries.contains_key(&crew));
        let Some(n) = part.and_then(|p| tree.node(tree.handle(p)?)) else {
            return;
        };
        let slot = n.slot();
        if slot.is_some() && self.part_stands(tree, n.id()) {
            return;
        }
        let tries = self.lay_tries.entry(crew).or_default();
        let Some(slot) = slot else {
            if tries.left_lying(why.is_none(), now) {
                tries.taken_on = TAKEN_ON;
            }
            return;
        };
        let Some(why) = why else { return };
        let since = *tries.kept_since.get_or_insert(now);
        if up.is_some() || now - since >= crate::assembly::STALLED_CLEARABLE {
            let (until, why) = (now + STATION_AGAIN, why.clone());
            if up.is_none()
                && let Some(tried) = c.and_then(|c| self.take_tried(tree, c, (plan, crew), n.id()))
            {
                self.takes_tried.insert((plan, slot), tried);
            }
            (self.takes_left).insert((plan, slot), TakeLeft { until, why, up });
        }
    }

    /// #11640: how the build at `plan` is as `crew` is refused `part`, and who that does not take it apart stands still
    /// within [`LAY_NEAR`] of it: they may have been in the way.
    fn take_tried(
        &self,
        tree: &Tree,
        c: &Controller,
        (plan, crew): (Id, Id),
        part: Id,
    ) -> Option<TakeTried> {
        let by = member_parent(tree, crew)?;
        let members = self.activities.members(by)?;
        let ground = tree.node(tree.handle(plan)?)?.parent()?;
        let at = sim::ground::scene::xform_to(tree, tree.handle(part)?, tree.handle(ground)?);
        let at = at.ok()?.pos;
        let beside = c
            .bodies()
            .filter(|m| m.pose.frame.node == ground && m.linear == Vec3::ZERO)
            .filter(|m| members.iter().all(|o| o.body != m.id))
            .map(|m| (m.id, m.pose.position))
            .filter(|(_, p)| apart(*p, at) <= LAY_NEAR);
        Some(TakeTried {
            by,
            filled: self
                .asm
                .as_ref()?
                .structure()
                .keeps(tree, plan)?
                .into_keys()
                .collect(),
            beside: beside.collect(),
        })
    }

    /// #9142: where one of the two goes who are to take `part` up again off `ground`, where crew `crew` laid it down on
    /// its way: to its ends, each to the nearer. Laid by its foot, its middle comes to lie farther from where they stood
    /// for that than anybody takes a part from, and then no grip of it says where to stand. None with both there, or with
    /// one of them no nearer for ten seconds.
    fn led_to_its_ends(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (crew, part, ground): (Id, Id, Id),
        hands: &[Member],
        now: Micros,
    ) -> Option<ApproachWalk> {
        let node = tree.node(tree.handle(part)?)?;
        let load = self.loads.get(plain(node.kind().as_str()))?;
        let at = node.place()?;
        let axis = load.lies_along(at.orientation).ok()??;
        let middle = at.orientation.rotate(load.middle).ok()?;
        let middle = at.position.plus(middle).ok()?;
        let entry = self.entries.get(plain(node.kind().as_str()));
        let ways = takers(load, entry, ([middle.x, middle.z], axis), false).ok()?;
        // Its front and its back, as the take reads them.
        let bodies: Vec<Id> = hands.iter().map(|h| h.body).collect();
        let first = grips::holders_first(&bodies, holds_on(tree, crew).as_ref(), part);
        let mut two = Vec::new();
        for body in first.iter().take(2) {
            let (on, feet) = stands(&b.runner.controller, *body).ok()?;
            let who = hands.iter().find(|h| h.body == *body)?;
            two.push((who, feet, (on == ground).then_some(())?));
        }
        let [(a, from_a, ()), (z, from_z, ())] = two[..] else {
            return None;
        };
        let point = |[x, z]: [i64; 2], feet: Vec3| Vec3::new(x, feet.y, z);
        let (to_a, to_z) = (ways.iter())
            .flat_map(|&[one, other]| [(one, other), (other, one)])
            .map(|(one, other)| (point(one, from_a), point(other, from_z)))
            .min_by_key(|(one, other)| apart(from_a, *one).max(apart(from_z, *other)))?;
        for (who, feet, to) in [(a, from_a, to_a), (z, from_z, to_z)] {
            if apart(feet, to) <= crate::bodies::ON_PLACE {
                continue;
            }
            if self.takes_held_up(crew, to, feet, now) {
                return None;
            }
            let face = sim::activity::carry::yaw_toward([middle.x - to.x, middle.z - to.z]).ok()?;
            return Some(ApproachWalk::Lead(who.clone(), ground, to, face));
        }
        None
    }

    /// #7794: a take-apart crew's part that stands and that its entry says is turned is laid down where it stands, as
    /// its members would ask it: toward where it lay when it was stood up there, or the other way. One who does not
    /// reach walks to its place beside the part; every other refusal is the build's wait.
    fn member_lays_down(
        &mut self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        crew: Id,
        (plan, slot, part): (Id, u64, Id),
        hands: &[Member],
        now: Micros,
    ) -> R<Option<ApproachWalk>> {
        let stale = || refusal("member.work-changed", show(crew));
        let (ground, _) = stands(&b.runner.controller, hands.first().ok_or_else(stale)?.body)?;
        let gh = tree.handle(ground).ok_or_else(stale)?;
        let ph = tree.handle(part).ok_or_else(stale)?;
        let node = tree.node(ph).ok_or_else(stale)?;
        let kind = plain(node.kind().as_str());
        let grips = self.grips.get(kind).cloned().unwrap_or_default();
        let (spec, [x, z]) = self.down_way(tree, ground, (plan, slot), part)?;
        let at = sim::ground::scene::xform_to(tree, ph, gh).map_err(|_| stale())?;
        // Each way: why it is refused, and where each of them stands for it.
        let mut refused = Vec::new();
        for way in [[x, z], [-x, -z]] {
            let c = &b.runner.controller;
            let who = hands
                .iter()
                .map(|h| Ok((body_class(c, h.body), stands(c, h.body)?.1, false)))
                .collect::<R<Vec<_>>>()?;
            let mut places =
                raise::down_stations((spec, &grips), (part, at.pos, at.rot), way, &who)?;
            // #9142: with two at a side, where they hold it from until it turns.
            if places.len() > 2 {
                let held = held_from(at, &spec, &places, |k| who[k].0).ok_or_else(stale)?;
                for ((_, p), (.., near)) in places.iter_mut().zip(held) {
                    *p = Vec3::new(near.x, p.y, near.z);
                }
            }
            // Either of two may ask; of more, the one at the lead's place.
            let ask = if places.len() > 2 { 1 } else { places.len() };
            let mut first = None;
            for &(k, _) in &places[..ask] {
                let toward = Value::Array([way[0], 0, way[1]].map(replica::sky::int).to_vec());
                let params = BTreeMap::from([(1, part.to_value()), (3, toward)]);
                let a = at_member(&hands[k], crew, Verb::Lower, params);
                let c = &mut b.runner.controller;
                match self.act(tree, c, &mut b.slots, &b.town, &a, now) {
                    Ok(()) => {
                        self.told_walks.remove(&crew);
                        return Ok(None);
                    }
                    Err(r) => _ = first.get_or_insert(r),
                }
            }
            refused.push((first.ok_or_else(stale)?, places));
        }
        // #9142: more than two stand on the side the part is laid toward. They go round to its other side once that one
        // has been refused for ten seconds from their places there, and back the same way: never to and fro.
        let afar = |r: &Refusal| {
            let afar = ["part.grip-out-of-reach", "raise.crew-out-of-order"];
            afar.contains(&r.name)
        };
        let tries = self.lay_tries.entry(crew).or_default();
        let mut way = usize::from(tries.other_way);
        if !afar(&refused[way].0) {
            let since = *tries.way_shut.get_or_insert(now);
            if !afar(&refused[1 - way].0) || now - since <= TOLD_WALK_WAIT {
                return Err(refused.swap_remove(way).0);
            }
            way = 1 - way;
            tries.other_way = !tries.other_way;
        }
        tries.way_shut = None;
        let (why, places) = refused.swap_remove(way);
        // Whoever is farthest from its place goes there first, or if one stands in its way who has to go as well, that one.
        let c = &b.runner.controller;
        let mut goes: Vec<(i64, usize, Vec3, Vec3)> = Vec::new();
        for (k, to) in places {
            let here = stands(c, hands[k].body)?.1;
            let point = Vec3::new(to.x, here.y, to.z);
            goes.push((apart(here, point), k, here, point));
        }
        goes.sort_by_key(|(far, ..)| std::cmp::Reverse(*far));
        let class = |k: usize| body_class(c, hands[k].body);
        let is_shut = |&(_, k, here, point): &(i64, usize, Vec3, Vec3)| {
            goes.iter().any(|&(far, o, at, _)| {
                let room = class(k).apart_mm(class(o)) * 1000;
                o != k && far > skills::route::AT_SPOT && bars(here, point, at, room)
            })
        };
        let first = goes
            .iter()
            .find(|g| !is_shut(g) && g.0 > skills::route::AT_SPOT);
        let (far, k, here, point) = *first.or(goes.first()).ok_or_else(stale)?;
        if far <= skills::route::AT_SPOT {
            return Err(why);
        }
        check_delta(here, point)?;
        if self.takes_held_up(crew, point, here, now) {
            return Err(why);
        }
        let face = sim::activity::carry::yaw_toward([at.pos.x - point.x, at.pos.z - point.z])?;
        Ok(Some(ApproachWalk::Lead(
            hands[k].clone(),
            ground,
            point,
            face,
        )))
    }

    /// #7793, a take-apart crew's next step, asked as its members would ask it. Its part still seated: the unseat,
    /// asked as each member in turn; one told where to stand walks there, and the refusal is the build's wait
    /// otherwise. Its part in hand: the crew walks to where the part lay ([`sim::activity::carry::origin`]) and
    /// puts it on the ground there. The withdrawal and the put are the engine's own, judged as any crew's.
    fn member_takes(
        &mut self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        crew: Id,
        now: Micros,
        busy: &impl Fn(Id, Id) -> bool,
        walking: &BTreeSet<(Id, Id)>,
    ) -> R<Option<ApproachWalk>> {
        let c = &b.runner.controller;
        let stale = || refusal("member.work-changed", show(crew));
        if self.working(c, crew, now) || self.kept.contains_key(&crew) {
            return Ok(None);
        }
        let parent = member_parent(tree, crew).ok_or_else(stale)?;
        let (plan, _) = self.scope(tree, parent).ok_or_else(stale)?;
        let hands = self.activities.members(crew).ok_or_else(stale)?.to_vec();
        let m = hands.first().ok_or_else(stale)?.clone();
        let (ground, front) = stands(c, m.body)?;
        let stock = self
            .carries
            .get(&crew)
            .map(|k| k.board)
            .or_else(|| named_load(tree, crew))
            .ok_or_else(stale)?;
        if self
            .activities
            .members(parent)
            .ok_or_else(stale)?
            .iter()
            .any(|h| private(tree, plan, stock, h.soul))
        {
            return Err(refusal("object.private", ""));
        }
        if hands.iter().any(|h| {
            self.follower_join(tree, h.body, h.soul) != Some((crew, h.intent)) || c.carried(h.body)
        }) {
            return Err(stale());
        }
        // #11485: with a part it gets no further with, it is on its way to set it down elsewhere.
        if let Some(step) = self.walks_aside(tree, b, (parent, crew), now, busy) {
            return step;
        }
        let c = &b.runner.controller;
        // #9201's count, for a walk with the part in hand: its leader no nearer for [`LED_SAID`] is said, and for
        // [`LED_GIVEN_UP`] the walk is given up, as it is once the place walker gives it up or it is held up.
        let mut over = None;
        if self.carries.contains_key(&crew) {
            let goal = self
                .led
                .get(&crew)
                .filter(|l| l.walk == m.intent && l.front == m.body)
                .and_then(|l| l.goal)
                .filter(|g| apart(front, *g) > skills::route::AT_SPOT);
            match goal {
                Some(goal) => {
                    let was = self.led_stalls.get(&crew).copied();
                    let seen = led_seen(was, goal, apart(front, goal), now);
                    self.led_stalls.insert(crew, seen);
                    if led_stalled(seen.2, now) == Stalled::GivenUp {
                        over = Some(led_held_up(m.body, goal, LED_GIVEN_UP / 1_000_000));
                    }
                }
                None => {
                    self.led_stalls.remove(&crew);
                }
            }
            if let Some(wait @ (BuildWait::Held(join, ..) | BuildWait::Off { join, .. })) =
                self.build_waits.get(&crew)
                && *join == m.intent
            {
                over = Some(wait.said().0);
            }
        } else {
            self.led_stalls.remove(&crew);
        }
        if let Some(r) = over {
            let mut tr = tree.frozen();
            self.build_wait(&mut tr, crew, None, now);
            self.lay_way_over(crew, Some(r.clone()));
            return Err(r);
        }
        if walking.contains(&(crew, m.body))
            && let Some(led) = self
                .led
                .get(&crew)
                .filter(|l| l.walk == m.intent && l.front == m.body)
            && let Some(goal) = led.goal
        {
            let (_, axis) = led.turn.ok_or_else(stale)?;
            let face = sim::activity::carry::yaw_toward(axis)?;
            for h in hands.iter().skip(1) {
                b.release_pickup(parent, h.body, h.intent);
            }
            return Ok(Some(ApproachWalk::Lead(m, ground, goal, face)));
        }
        // One told where to stand for its part is on its way there: its walk is its crew's only as long as each pass asks
        // for it (`Bodies::retain_place_walks`). No nearer for ten seconds, it ends, and what the act is refused for is
        // said.
        if !self.carries.contains_key(&crew)
            && let Some((point, ..)) = self.told_walks.get(&crew).copied()
            && let Some(h) = hands
                .iter()
                .find(|h| walking.contains(&(crew, h.body)))
                .cloned()
            && let Ok((_, feet)) = stands(c, h.body)
            && !self.takes_held_up(crew, point, feet, now)
        {
            let gh = tree.handle(ground).ok_or_else(stale)?;
            let middle = tree
                .handle(stock)
                .and_then(|p| sim::ground::scene::xform_to(tree, p, gh).ok())
                .ok_or_else(stale)?
                .pos;
            let face = sim::activity::carry::yaw_toward([middle.x - point.x, middle.z - point.z])?;
            return Ok(Some(ApproachWalk::Lead(h, ground, point, face)));
        }
        let asked = hands
            .iter()
            .any(|h| busy(crew, h.body) || b.asking(h.body) || b.moving(h.body).is_some());
        if asked
            || hands.iter().any(|h| {
                c.body(h.body).is_none_or(|p| p.linear != Vec3::ZERO)
                    || c.input(h.body).is_none_or(|v| v.velocity != Vec3::ZERO)
            })
        {
            // Its part in hand, no walk of it under way, and its first member no nearer anything for ten seconds
            // (one of it is kept from its place in the carry): the crew sets the part down where it is. The engine
            // judges where it lands as for any crew, and a refusal is the build's wait. Never a crew standing with
            // a part in hand and no word.
            if !asked
                && self.carries.contains_key(&crew)
                && self.takes_held_up(crew, Vec3::ZERO, front, now)
            {
                let a = at_member(&m, crew, Verb::SetDown, BTreeMap::new());
                let c = &mut b.runner.controller;
                if let Err(no) = self.may_leave(tree, c, crew, now) {
                    let why = crate::assembly::Stated {
                        refusal: no.clone(),
                        tested: None,
                    };
                    let cause = Because::Refused(0);
                    self.looks_aside(tree, b, (parent, crew), (why, None), cause, now);
                    return Err(no);
                }
                self.act(tree, c, &mut b.slots, &b.town, &a, now)?;
                self.told_walks.remove(&crew);
            }
            return Ok(None);
        }
        let n = tree
            .handle(stock)
            .and_then(|h| tree.node(h))
            .ok_or_else(stale)?;
        let Some(carry) = self.carries.get(&crew) else {
            // #8500: laid down as far as somebody in the way let it be: asked again, refused while they are.
            if self.raise_parked(crew) {
                let part = BTreeMap::from([(1, stock.to_value())]);
                let a = at_member(&m, crew, Verb::Lower, part);
                let c = &mut b.runner.controller;
                self.act(tree, c, &mut b.slots, &b.town, &a, now)?;
                return Ok(None);
            }
            let seated = n.parent() == Some(plan) && n.slot().is_some();
            if !seated && (n.parent() != Some(ground) || n.slot().is_some()) {
                return Err(stale());
            }
            if let Some(slot) = n.slot().filter(|_| seated)
                && self.raise_specs.contains_key(plain(n.kind().as_str()))
                && self.part_stands(tree, stock)
            {
                return self.member_lays_down(tree, b, crew, (plan, slot, stock), &hands, now);
            }
            // What is carried out standing is taken by its ends: one who held it may have stepped in from its own, to
            // let another part by.
            if let Some(slot) = n.slot().filter(|_| seated)
                && self.part_stands(tree, stock)
                && let Some(on) = holds_on(tree, crew).filter(|h| h.load == stock)
            {
                for h in &hands {
                    let Some(x) = on.holds.iter().find(|x| x.body == h.body) else {
                        continue;
                    };
                    let other = Some(-x.hands[0].x.signum());
                    let (c, at) = (&b.runner.controller, (ground, plan));
                    let places = self.holder_places(tree, c, at, (stock, slot), &[h], other)?;
                    let feet = stands(c, h.body)?.1;
                    if let Some(&(_, point, face)) = places.first()
                        && apart(feet, point) > crate::bodies::ON_PLACE
                        && !self.takes_held_up(crew, point, feet, now)
                    {
                        return Ok(Some(ApproachWalk::Lead(h.clone(), ground, point, face)));
                    }
                }
            }
            // #9142: what stopped it would stop it again, and it would be held over them. Down safely it waits for them to
            // go, for a minute at most.
            if !seated && let Some(r) = self.lies_beside(tree, &b.runner.controller, crew, now) {
                return Err(r);
            }
            // Out of its place and not yet back where it lay (it was laid down first, or set down on the way), it is
            // taken up again.
            let verb = if seated { Verb::Unseat } else { Verb::Take };
            let gh = tree.handle(ground).ok_or_else(stale)?;
            let middle = tree
                .handle(stock)
                .and_then(|h| sim::ground::scene::xform_to(tree, h, gh).ok())
                .map(|x| x.pos)
                .ok_or_else(stale)?;
            // Refused, it is asked again once a second while the crew stands where it stood, as a refused put is (#9186).
            let feet: Vec<Vec3> = (hands.iter())
                .map(|h| stands(&b.runner.controller, h.body).map(|s| s.1))
                .collect::<R<_>>()?;
            if let Some((at, was, why)) = self
                .lay_tries
                .get(&crew)
                .and_then(|t| t.unseat_refused.as_ref())
                && now - at < UNSEAT_AGAIN
                && *was == feet
            {
                return Err(why.clone());
            }
            let mut first = None;
            for h in &hands {
                let a = at_member(h, crew, verb, BTreeMap::from([(1, stock.to_value())]));
                let c = &mut b.runner.controller;
                let told = match self.act_told(tree, c, &mut b.slots, &b.town, &a, now) {
                    Ok(()) => {
                        if !seated {
                            self.lay_tries.entry(crew).or_default().took_up_again();
                        }
                        return Ok(None);
                    }
                    Err(told) => told,
                };
                let feet = stands(&b.runner.controller, h.body)?.1;
                if let Some(place) = &told.place
                    && place.stand.on == ground
                    && !place.stand.carried
                {
                    let [x, y, z] = place.stand.at;
                    let point = Vec3::new(x, y, z);
                    if apart(feet, point) > crate::bodies::ON_PLACE {
                        check_delta(feet, point)?;
                        // Told the same place for ten seconds and no nearer it: the build says so, by the refusal
                        // that names who stands where. Never a walk asked over and over with no word.
                        if self.takes_held_up(crew, point, feet, now) {
                            return Err(told.refusal);
                        }
                        let face = sim::activity::carry::yaw_toward([middle.x - x, middle.z - z])?;
                        return Ok(Some(ApproachWalk::Lead(h.clone(), ground, point, face)));
                    }
                }
                first.get_or_insert(told.refusal);
            }
            if !seated
                && let Some(walk) =
                    self.led_to_its_ends(tree, b, (crew, stock, ground), &hands, now)
            {
                return Ok(Some(walk));
            }
            let why = first.unwrap_or_else(stale);
            let tries = self.lay_tries.entry(crew).or_default();
            tries.unseat_refused = Some((now, feet, why.clone()));
            return Err(why);
        };
        let lay = sim::activity::carry::origin(tree, stock)
            .filter(|o| o.frame.node == ground && o.frame.slot.is_none())
            .ok_or_else(|| {
                refusal(
                    "member.origin-missing",
                    format!("{} has no place on this ground it lay at", show(stock)),
                )
            })?;
        let (center, mut turn) = carry.load.lying((lay.position, lay.orientation))?;
        let c = &b.runner.controller;
        let radius = hands.iter().map(|h| class_radius(c, h.body) * 1000).max();
        let past_them = comes_down_past(carry.span, carry.load.half_length, radius.unwrap_or(0));
        // A put on bare ground turns a part as the ground is. One that lay turned otherwise, on its side say, is set down
        // as its crew holds it, which is as it took it up. #9142: so is one whose crew stands as near to it as whoever
        // took it from a floor above: a put would bring it down on its own carriers.
        let is_put = turned_as_its_ground(lay.orientation) && past_them;
        // #9142: what is set down covers the same ground either way round, so its crew lays it the way it comes.
        let other = |h: &Member| -> R<bool> {
            let (at, behind) = ends_at(carry, center, turn)?;
            Ok(the_other_way([front, stands(c, h.body)?.1], [at, behind]))
        };
        let comes = hands.get(1).filter(|_| !is_put);
        let comes = comes.map_or(Ok(false), other)?;
        let tries = self.lay_tries.entry(crew).or_default();
        if *tries.other_way_round.get_or_insert(comes) {
            let half = Quat::from_yaw_mdeg(180_000).and_then(|half| half.then(turn));
            turn = half.map_err(|_| invalid_station())?;
        }
        let (at, face) = guide(carry, center, turn)?;
        let (_, behind) = ends_at(carry, center, turn)?;
        let here = self.lays_it_here(tree, &b.runner.controller, (parent, crew), now);
        // Where it lay, or beside it: a place the crew is not getting to in ten seconds (another part lies there
        // now, or beside it) is given up for the next one across the part's line, 250 mm further each side in turn; one
        // where it would come to lie on something is given up at once.
        // All given up, the first is tried again once something that was there has moved or gone. A minute on the crew
        // sets the part down where it stands, and where it cannot, farther off (#7794): nobody is left holding it.
        let tries = self.lay_tries.entry(crew).or_default();
        tries.pile = Some([at, behind]);
        let tried = tries.tried;
        let (farther, places) = (tries.kept_down.is_some(), lay_places(tries));
        // #11082: or somebody who stays keeps it from there: down where it stands, at once.
        let here = here && !farther;
        let Some(off) = places.get(tried).copied().filter(|_| !here) else {
            let c = &b.runner.controller;
            let round = self.lies_round(tree, c, ground, lay.position, &hands);
            let kept = self.lay_tries.entry(crew).or_default();
            let (since, was) = kept.blocked.get_or_insert_with(|| (now, round.clone()));
            let there = |(id, p): &(Id, Vec3)| {
                let same =
                    |(o, q): &(Id, Vec3)| o == id && apart(*q, *p) < crate::assembly::MOVED_OFF;
                round.iter().any(same)
            };
            let over = here || now - *since >= crate::assembly::STALLED_CLEARABLE;
            if !was.iter().all(there) || (over && farther) {
                self.lay_tries.remove(&crew);
                self.told_walks.remove(&crew);
                self.lay_ways.remove(&crew);
            } else if over {
                // Where it is laid now it stays: the crew does not take it up again for the same pile.
                kept.taken_on = TAKEN_ON;
                let a = at_member(&m, crew, Verb::SetDown, BTreeMap::new());
                let c = &mut b.runner.controller;
                match self.act(tree, c, &mut b.slots, &b.town, &a, now) {
                    Ok(()) => return Ok(None),
                    // Neither there nor here: farther off.
                    Err(r) => {
                        let kept = self.lay_tries.entry(crew).or_default();
                        (kept.blocked, kept.kept_down) = (None, Some(r));
                        (kept.tried, kept.again) = (0, false);
                    }
                }
            }
            let why = match self.lay_tries.get(&crew).and_then(|t| t.why.as_ref()) {
                Some(r) => format!(" ({}: {})", r.name, r.detail),
                None => String::new(),
            };
            let here = match self.lay_tries.get(&crew).and_then(|t| t.kept_down.as_ref()) {
                Some(r) => format!(
                    "or a minute on; it cannot be set down where they stand either ({}: {})",
                    r.name, r.detail
                ),
                None => "and a minute on sets it down where they stand or farther off".to_owned(),
            };
            return Err(refusal(
                "member.lay-blocked",
                format!(
                    "{} cannot be laid where it lay, nor up to {} mm beside it: its crew holds it, tries again once \
                     something there has moved, {here}{why}",
                    show(stock),
                    places.iter().copied().max().unwrap_or(0)
                ),
            ));
        };
        let along = [at.x - center.x, at.z - center.z];
        let long = (i128::from(along[0]).pow(2) + i128::from(along[1]).pow(2))
            .isqrt()
            .max(1);
        let across = |d: i64| (i128::from(d) * i128::from(off) * 1000 / long) as i64;
        let shift = [across(-along[1]), across(along[0])];
        let at = Vec3::new(at.x + shift[0], front.y, at.z + shift[1]);
        let behind = Vec3::new(behind.x + shift[0], front.y, behind.z + shift[1]);
        if apart(front, at) <= skills::route::AT_SPOT {
            let point = [
                lay.position.x + shift[0],
                front.y,
                lay.position.z + shift[1],
            ]
            .map(replica::sky::int);
            let a = if is_put {
                let put =
                    BTreeMap::from([(1, ground.to_value()), (3, Value::Array(point.to_vec()))]);
                at_member(&m, crew, Verb::Put, put)
            } else {
                at_member(&m, crew, Verb::SetDown, BTreeMap::new())
            };
            let c = &mut b.runner.controller;
            if let Err(r) = self.act(tree, c, &mut b.slots, &b.town, &a, now) {
                // #11474: what lies under the part there is at rest, so waiting opens nothing: the next place at once.
                let tips = r.name == sim::activity::carry::UNBALANCED;
                if tips || self.takes_held_up(crew, at, front, now) {
                    self.next_lay_place(crew, tried, Some(r.clone()));
                }
                return Err(r);
            }
            return Ok(None);
        }
        // The way there with the part in hand: straight, or pose by pose round what stands between, searched off the
        // clock. Searched anew for another place, and after a walk that came no nearer.
        let there = ([at.x, at.z], [behind.x, behind.z]);
        if self.lay_ways.get(&crew).is_none_or(|l| l.to != there) {
            let c = &b.runner.controller;
            let back = stands(c, hands.get(1).ok_or_else(stale)?.body)?.1;
            self.ask_lay_way(tree, c, crew, (front, back), (at, behind))?;
            return Ok(None);
        }
        let Some(l) = self.lay_ways.get_mut(&crew) else {
            return Err(stale());
        };
        let (at, face) = match &l.way {
            None => return Ok(None),
            Some(Err(r)) => {
                let r = r.clone();
                self.next_lay_place(crew, tried, Some(r));
                return Ok(None);
            }
            Some(Ok(None)) => (at, face),
            Some(Ok(Some(way))) => {
                let on = |(f, _): &([i64; 2], [i64; 2])| Vec3::new(f[0], front.y, f[1]);
                while way
                    .get(l.next)
                    .is_some_and(|p| apart(front, on(p)) <= crate::bodies::ON_PLACE)
                {
                    l.next += 1;
                }
                match way.get(l.next) {
                    Some(p) => {
                        let axis = [p.0[0] - p.1[0], p.0[1] - p.1[1]];
                        (on(p), sim::activity::carry::yaw_toward(axis)?)
                    }
                    None => (at, face),
                }
            }
        };
        check_delta(front, at)?;
        let params = BTreeMap::from([(CREW_WALK, crew.to_value())]);
        if let Some(r) = self.bound(tree, m.body, "carry:walk", Some(ground), &params) {
            return Err(r);
        }
        if self.takes_held_up(crew, at, front, now) {
            self.lay_way_over(crew, None);
            return Ok(None);
        }

        Ok(Some(ApproachWalk::Lead(m, ground, at, face)))
    }

    fn member_part(
        &mut self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        crew: Id,
        now: Micros,
        busy: &impl Fn(Id, Id) -> bool,
        walking: &BTreeSet<(Id, Id)>,
    ) -> R<Option<ApproachWalk>> {
        let c = &b.runner.controller;
        let stale = || refusal("member.work-changed", show(crew));
        let parent = member_parent(tree, crew).ok_or_else(stale)?;
        // #9144: a part whose raise was given up and stopped held where it leans (a body stood where it would lie) is
        // laid down by the build, since no joined Soul asks it: asked on each pass as its first member would. Refused
        // while the body still stands there (`raise.lower-blocked`), that is the build's wait.
        if let Some(part) = self.raise_given_up_held(crew) {
            let m = self
                .activities
                .members(crew)
                .and_then(|ms| ms.first().cloned())
                .ok_or_else(stale)?;
            let ask = |e: &mut Self, b: &mut crate::bodies::Bodies, verb| {
                let a = at_member(&m, crew, verb, BTreeMap::from([(1, part.to_value())]));
                let c = &mut b.runner.controller;
                e.act(tree, c, &mut b.slots, &b.town, &a, now)
            };
            let Err(no) = ask(self, b, Verb::Lower) else {
                return Ok(None);
            };
            // #9242: over somebody who stays, it is stood up again where it was going.
            let over = no.name == raise::LOWER_BLOCKED_REFUSAL;
            if over
                && self.rises_again(tree, &b.runner.controller, crew, now)?
                && ask(self, b, Verb::Raise).is_ok()
            {
                return Ok(None);
            }
            return Err(no);
        }
        if self.working(c, crew, now) || self.raise_parked(crew) || self.kept.contains_key(&crew) {
            // #8717: nothing is asked of this crew on this pass, so nothing is said of its settling either. A crew
            // whose carry is broken off and kept is not counted either: that break-off sets the part down (part 1b).
            let broken_off = self.kept.contains_key(&crew);
            // Its leader's walk is over: the build says who stands beneath, not how long that walk has stood still (#9242).
            if broken_off {
                self.led_stalls.remove(&crew);
            }
            if let Some(asm) = self.asm.as_mut() {
                asm.settled(crew);
                if broken_off {
                    asm.unstalled(crew);
                }
            }
            return Ok(None);
        }
        // #9242: held because of somebody who stands beneath its part or whom it keeps from walking on, it carries the
        // part aside, sets it down there and takes it up again once they have gone.
        if let Some(step) = self.walks_aside(tree, b, (parent, crew), now, busy) {
            return step;
        }
        self.lets_by(tree, b, (parent, crew), now);
        let c = &b.runner.controller;
        let (plan, _) = self.scope(tree, parent).ok_or_else(stale)?;
        let hands = self.activities.members(crew).ok_or_else(stale)?;
        let (goal, slot) = goal_of(tree, crew).ok_or_else(stale)?;
        // #8717 part 1b: the world has asked this crew's part set down and its place is passed over. Nothing more is
        // asked of the crew for that place while it is: no put, no second set-down as the part goes down, and the part
        // is not taken up again. The build says why.
        let carry = self.carries.get(&crew);
        let stock = carry.map(|k| k.board).or_else(|| named_load(tree, crew));
        if let Some(asm) = &self.asm
            && let Some(said) = match stock {
                Some(part) => asm.skipped_with(plan, slot, part),
                None => asm.skipped(plan, slot),
            }
        {
            return Err(said.refusal.clone());
        }
        let stock = stock.ok_or_else(stale)?;
        let m = hands.first().ok_or_else(stale)?.clone();
        let (ground, front) = stands(c, m.body)?;
        if hands.iter().any(|h| private(tree, plan, stock, h.soul)) {
            return Err(refusal("object.private", ""));
        }
        let node = |id| tree.node(tree.handle(id)?);
        let n = node(stock).ok_or_else(stale)?;
        let kind = plain(n.kind().as_str());
        let load = self.loads.get(kind).ok_or_else(stale)?;
        let asm = self.asm.as_ref().ok_or_else(stale)?;
        // #11574: a part that is only taken aside is not raised where it lies.
        let raise = if carry.is_none() && !self.own_way.has(crew) {
            self.raise_here(tree, ground, (plan, slot), stock, front)?
        } else {
            None
        };
        let takes = step_crew(load, raise.as_ref());
        if plan != goal
            || hands.len() as u64 != takes
            || node(plan).and_then(|n| n.parent()) != Some(ground)
            || hands.iter().any(|h| {
                self.follower_join(tree, h.body, h.soul) != Some((crew, h.intent))
                    || c.carried(h.body)
                    || c.body(h.body).is_none_or(|body| {
                        body.pose.frame.node != ground || body.pose.frame.slot.is_some()
                    })
            })
        {
            return Err(stale());
        }
        asm.goal_admits(tree, &self.rules, plan, slot, Some(stock))?;
        let waits = asm.structure().waits(tree, plan).ok_or_else(stale)?;
        // #11574: or it lies in the way of another of the build and is only taken aside.
        let ready = waits.get(&slot).is_some_and(Vec::is_empty);
        if !ready && !self.own_way.has(crew) {
            return Err(refusal(WAITS_FOR, show(stock)));
        }
        if carry.is_some() && self.working_part(tree, c, crew, now).is_none() {
            return Err(stale());
        }
        if carry.is_some() && !ready {
            return Err(self.lays_clear(tree, b, (parent, crew), stock, now));
        }
        // #9142: what lies on a floor of the build is taken off it and set down first.
        if carry.is_none() && lies_above(tree, stock, (plan, ground)) {
            return self
                .fetches_down(tree, b, (crew, stock), now)
                .map(|()| None);
        }
        if carry.is_some() && self.fetches.took(crew) {
            return self
                .lays_fetched(tree, b, (parent, crew), now)
                .map(|()| None);
        }
        // #9201: the leader's walk with the part lifted, counted while it comes no nearer its place. Given up (by this
        // count, by the place walker, or held up), nothing more walks: the world asks the ordinary set-down below.
        let led_goal = self
            .led
            .get(&crew)
            .filter(|l| l.walk == m.intent && l.front == m.body)
            .and_then(|l| l.goal);
        let ended_off = led_goal.filter(|g| b.retrying_place(crew, m.body, *g));
        let mut given_up = None;
        // A failed station walk records the person on that walk. None inside Some means that
        // no outside body may be named. Neither case can fall back to a nearer bystander.
        let mut off_walk = None;
        let mut fixed_stop = false;
        // #9242: given up while a carrier still tries to come to its place, not on the leader's walk.
        let mut unsettles = false;
        if carry.is_some() {
            // The count starts only while the walk is going or waits to be tried again: a leader that has arrived, or
            // whose crew waits on a refused put (#8717 counts that), is not stalled on its way. Once the build has said
            // it, the count runs on through the pause between a walk given up and the next.
            let said = self
                .led_stalls
                .get(&crew)
                .is_some_and(|l| led_stalled(l.2, now) > Stalled::Going);
            match led_goal.filter(|g| {
                let walks = walking.contains(&(crew, m.body)) || b.retrying_place(crew, m.body, *g);
                led_on(apart(front, *g), walks || said)
            }) {
                Some(goal) => {
                    let seen = led_seen(
                        self.led_stalls.get(&crew).copied(),
                        goal,
                        apart(front, goal),
                        now,
                    );
                    self.led_stalls.insert(crew, seen);
                }
                None => {
                    self.led_stalls.remove(&crew);
                }
            }
            match self.build_waits.get(&crew) {
                Some(BuildWait::Held(join, at, r)) if *join == m.intent => {
                    // Held up by a body that is not of the crew, the crew holds: such a body may go by. The way clear
                    // of it, the walk is asked again; after [`LED_SAID`] it is given up as any other. Held up by what
                    // does not leave by itself (a seated part, the ground, one of the crew), it is given up at once.
                    let by = self.held_by.get(&crew).copied();
                    let clear = |(id, at): (Id, Vec3)| {
                        hands.iter().all(|h| {
                            c.body(h.body).is_none_or(|p| {
                                apart(p.pose.position, at)
                                    > (class_radius(c, h.body) + class_radius(c, id)) * 1000
                                        + HELD_CLEAR
                            })
                        })
                    };
                    // Given up only once the walk asked again from where the crew stands is the same walk (below):
                    // another approach from here is walked first.
                    match by {
                        Some(HeldBy::Body(id, _))
                            if c.body(id).is_none_or(|p| clear((id, p.pose.position))) =>
                        {
                            self.held_by.remove(&crew);
                            self.held_over.remove(&crew);
                            self.build_waits.remove(&crew);
                        }
                        _ if self.held_over.remove(&crew) => {
                            // Keep the original cause across a refused or pending
                            // landing. A passing body never becomes a fixed stop.
                            fixed_stop = self.seated_stop(tree, crew);
                            given_up = Some((*at, r.clone()));
                        }
                        _ => {}
                    }
                }
                // #11082: nobody is in the leader's own way, but by the way of what it leads stands one whom the build has
                // named: the count goes on to its end, and the place is passed over for them.
                Some(BuildWait::Off { join, kept, .. })
                    if *join == m.intent
                        && kept.by.is_none()
                        && matches!(kept.until, Until::At(_))
                        && (self.led_stalls.get(&crew))
                            .is_some_and(|l| led_stalled(l.2, now) > Stalled::Going)
                        && (self.led_near.get(&crew).and_then(|s| s.named)).is_some_and(
                            |(id, was)| {
                                (c.body(id))
                                    .is_some_and(|p| apart(was, p.pose.position) < LED_NEARER)
                                    && self.visible_beside(tree, parent, id)
                            },
                        ) => {}
                Some(BuildWait::Off { join, at, kept, .. }) if *join == m.intent => {
                    let (why, named) = off_given_up(kept, |id| {
                        self.open_obstacle(tree, id) && self.visible_beside(tree, parent, id)
                    });
                    off_walk = Some(named);
                    given_up = Some((*at, why));
                }
                _ => {}
            }
            if given_up.is_none()
                && let Some(&(goal, _, since)) = self.led_stalls.get(&crew)
                && led_stalled(since, now) == Stalled::GivenUp
            {
                given_up = Some((goal, led_held_up(m.body, goal, LED_GIVEN_UP / 1_000_000)));
            }
        } else {
            self.led_stalls.remove(&crew);
        }
        if self
            .led_stalls
            .get(&crew)
            .is_none_or(|l| now - l.2 < LED_SAMPLE)
            && given_up.is_none()
        {
            self.led_near.remove(&crew);
        }
        if given_up.is_none()
            && walking.contains(&(crew, m.body))
            && let Some(led) = self
                .led
                .get(&crew)
                .filter(|l| l.walk == m.intent && l.front == m.body)
            && let Some(goal) = led.goal
        {
            let (_, axis) = led.turn.ok_or_else(stale)?;
            let face = sim::activity::carry::yaw_toward(axis)?;
            // The child actually started this lead under the current join.
            // Its followers move with the part, leaving the pickup behind.
            // A failed start or a holder of another support keeps its spot.
            for h in hands.iter().skip(1) {
                b.release_pickup(parent, h.body, h.intent);
            }
            if let Some(asm) = self.asm.as_mut() {
                asm.settled(crew);
            }
            return Ok(Some(ApproachWalk::Lead(m, ground, goal, face)));
        }
        let failed = |body, order| short_of_its_place(b.orders.ended(body), order);
        if let Some(asm) = self.asm.as_mut() {
            asm.failed_follow(crew, failed, |body, goal| {
                let from = c.body(body)?.pose.position;
                let radius = class_radius(c, body);
                let members = self.activities.everyone(parent).unwrap_or_default();
                c.bodies()
                    .filter(|o| o.pose.frame.node == ground && o.pose.frame.slot.is_none())
                    .filter(|o| !members.iter().any(|m| m.body == o.id))
                    .map(|o| {
                        (
                            off_way(o.pose.position, [from, goal]),
                            o.id,
                            o.pose.position,
                        )
                    })
                    .filter(|(off, id, _)| *off <= (radius + class_radius(c, *id)) * 1000)
                    .min_by_key(|(off, id, _)| (*off, *id))
                    .map(|(_, id, at)| (id, at))
            });
        }
        let occupied = |body| busy(crew, body) || b.asking(body) || b.moving(body).is_some();
        let waiting = hands.iter().any(|h| {
            occupied(h.body)
                || c.body(h.body).is_none_or(|p| p.linear != Vec3::ZERO)
                || c.input(h.body).is_none_or(|v| v.velocity != Vec3::ZERO)
        });
        if given_up.is_none() && waiting {
            // Only the crew's own Follow names a place to wait for. A carrier at its
            // offset, or busy with an act of its own, cannot hold up this count.
            let mut gaps = Vec::new();
            if carry.is_some() && !walking.contains(&(crew, m.body)) {
                for h in hands.iter().skip(1) {
                    if let Some(order) = b.orders.open(h.body)
                        && let Some((gap, goal)) = follow_gap(
                            &order.what,
                            m.body,
                            front,
                            c.body(h.body).ok_or_else(stale)?.pose.position,
                            occupied(h.body),
                        )
                    {
                        gaps.push((h.body, order.intent, gap, goal));
                    } else if !occupied(h.body)
                        && b.orders.open(h.body).is_none()
                        && let Some((order, gap, goal)) =
                            self.asm.as_ref().and_then(|a| a.last_follow(crew, h.body))
                        && failed(h.body, order)
                    {
                        gaps.push((h.body, order, gap, goal));
                    }
                }
            }
            let asm = self.asm.as_mut().ok_or_else(stale)?;
            if let Some((mover, waited)) = asm.settling(crew, &gaps, LED_NEARER, now) {
                if waited >= SETTLING_SAID && asm.short(crew).is_none() {
                    let near = self
                        .beside_way(tree, c, crew, parent)
                        .filter(|&(id, _)| self.visible_beside(tree, parent, id));
                    let refusal = beside_its_way(unsettled(mover, waited), near.map(|p| p.0));
                    self.asm.as_mut().ok_or_else(stale)?.say_short(
                        crew,
                        mover,
                        near,
                        crate::assembly::Stated {
                            refusal,
                            tested: None,
                        },
                    );
                }
                if waited >= LED_GIVEN_UP {
                    given_up = Some((front, unsettled(mover, waited)));
                    unsettles = true;
                }
            }
            if given_up.is_none() {
                // The leader's walk ended short of its place and is to go again: it stays on that walk while its
                // carriers come to theirs, or each time they do its tries would count from none, for good.
                if led_goal.is_some_and(|g| b.retrying_place(crew, m.body, g)) {
                    b.stand_by.insert((crew, m.body));
                }
                return Ok(None);
            }
        }
        if given_up.is_some() {
            let mut seen = self.led_near.get(&crew).copied().unwrap_or_default();
            seen.give_up(|| self.beside_way(tree, c, crew, parent));
            self.led_near.insert(crew, seen);
        }
        let back = stands(&b.runner.controller, hands.get(1).ok_or_else(stale)?.body)?.1;
        // #9142: with some of the crew on a floor above, the part is raised beside its place, where they reach it.
        let beside = match carry {
            Some(k) => match self.beside.get(&crew) {
                Some(to) => *to,
                None => {
                    // Its look round is one of those that a pass makes one of ([`super::hand_up::Plans`]).
                    let up =
                        (self.activities.everyone(crew)).is_some_and(|m| m.len() > hands.len());
                    if up && given_up.is_none() && !self.hand_up_plans.turn(plan) {
                        return Ok(None);
                    }
                    let lies = k.node_at(front, back)?.1.then(k.load.turn);
                    let lies = lies.map_err(|_| invalid_station())?;
                    let to = self.raises_beside(tree, b, crew, (plan, slot), (stock, k, lies));
                    self.beside.insert(crew, to);
                    to
                }
            },
            None => None,
        };
        let c = &mut b.runner.controller;
        let standing = hands
            .iter()
            .map(|h| (h.body, h.intent, stands(c, h.body).ok().map(|s| s.1)))
            .collect();
        let mut act = |e: &mut Self, c: &mut Controller, verb, params| {
            let a = at_member(&m, crew, verb, params);
            e.act_at(tree, c, &mut b.slots, &b.town, (&a, fixed_stop), now)
                .map_err(Told::words_only)
                .map_err(would_tip)
        };
        // #9201: the walk given up, the part is set down where it is and its place passed over, as a stalled put's is
        // (#8717 part 1b). A set-down refused (a body where the part would rest) leaves the crew holding: that refusal
        // is the build's wait, asked again each pass.
        if let Some((_, why)) = given_up {
            let left = self.may_leave(tree, c, crew, now);
            if let Err(r) = left.and_then(|()| act(self, c, Verb::SetDown, BTreeMap::new())) {
                // An upright stalled over a single edge still needs its hands.
                // Once the recorded obstruction really clears, retry the walk
                // from here under all the ordinary checks, with those same hands.
                if r.name == sim::activity::carry::UNBALANCED
                    && !unsettles
                    && self.raise_specs.contains_key(kind)
                    && self.led_stalls.contains_key(&crew)
                    && let Some((id, was)) = self.led_near.get(&crew).and_then(|s| s.obstruction)
                    && retry_after_clearance(was, c.body(id).map(|p| p.pose.position), || {
                        // If the way is still occupied, watch that position.
                        // Only another move triggers another route scan.
                        let next = self.beside_way(tree, c, crew, parent);
                        self.led_near.entry(crew).or_default().obstruction = next;
                        next.is_none()
                    })
                {
                    self.led_stalls.remove(&crew);
                    self.led_near.remove(&crew);
                    self.led.remove(&crew);
                }
                // #9242: over somebody, or where it would tip, it is carried aside and set down there.
                if carried_aside::rests_elsewhere(&r) {
                    let c = &b.runner.controller;
                    let near = off_walk.unwrap_or_else(|| {
                        self.beside_way(tree, c, crew, parent)
                            .filter(|&(id, _)| self.visible_beside(tree, parent, id))
                    });
                    let why = crate::assembly::Stated {
                        refusal: beside_its_way(why, near.map(|n| n.0)),
                        tested: near.map(|n| sim::activity::Tested::Body(n.0)),
                    };
                    let stood = near.map(|n| n.1);
                    let cause = Because::Refused(carried_aside::goes_by(&r));
                    self.looks_aside(tree, b, (parent, crew), (why, stood), cause, now);
                }
                return Err(r);
            }
            if !self.carries.get(&crew).is_some_and(|k| k.lowering()) {
                // Its landing is judged for the very pose it was asked at ([`Engine::judge_landing`]). A carrier that
                // walks on the spot moves the part a little each tick, and no verdict would ever fit (#9242): it stops.
                if unsettles {
                    self.led.remove(&crew);
                }
                if let Some(named) = off_walk {
                    let tested = named.map(|(body, _)| sim::activity::Tested::Body(body));
                    let asm = self.asm.as_mut().ok_or_else(stale)?;
                    return Err(asm.keep_stated(
                        crew,
                        crate::assembly::Stated {
                            refusal: why,
                            tested,
                        },
                    ));
                }
                return Err(why);
            }
            self.led_stalls.remove(&crew);
            self.led.remove(&crew);
            let old = self.led_near.remove(&crew).and_then(|s| s.named);
            // The settling sample may no longer be the person beside the crew.
            // Read the way once at the actual set-down. Keep a recorded
            // position for immediate retry when that person has already gone.
            let mut why = why;
            let near = if let Some(named) = off_walk {
                named
            } else {
                let current = self.beside_way(tree, c, crew, parent);
                match current {
                    Some((id, at))
                        if self.visible_beside(tree, parent, id)
                            && c.body(id).is_some_and(|p| p.linear == Vec3::ZERO) =>
                    {
                        why = beside_its_way(why, Some(id));
                        Some((id, at))
                    }
                    // The same body can start walking away between the request
                    // and the landing verdict. Keep where it stood for the retry,
                    // never the moving position or a different person's name.
                    _ => old
                        .filter(|&(id, at)| {
                            current.is_none_or(|(now, _)| now == id)
                                && self.visible_beside(tree, parent, id)
                                && c.body(id).is_some_and(|p| {
                                    p.linear != Vec3::ZERO
                                        || apart(at, p.pose.position) >= LED_NEARER
                                })
                        })
                        .inspect(|(id, _)| {
                            why.detail.push_str(&format!(
                                "; {} stood beside its way while the crew waited",
                                show(*id)
                            ));
                        }),
                }
            };
            let joins = self.build_joins(parent);
            self.asm.as_mut().ok_or_else(stale)?.settled(crew);
            let reason = crate::assembly::Stated {
                refusal: why,
                tested: near.map(|(body, _)| sim::activity::Tested::Body(body)),
            };
            let (place, stood) = ((plan, slot), near.map(|(_, at)| at));
            let (c, who) = (&b.runner.controller, (parent, crew));
            return Err(self.went_there(tree, c, who, place, reason, now, |asm, r| {
                asm.skip(tree, place, r, joins, stood, now)
            })?);
        }
        let Some(carry) = carry else {
            if n.parent() != Some(ground) || n.slot().is_some() {
                return Err(stale());
            }
            let mut params = BTreeMap::from([(1, stock.to_value())]);
            let verb = if raise.is_some() {
                params.extend([(4, plan.to_value()), (5, Value::Uint(slot))]);
                Verb::Raise
            } else {
                Verb::Take
            };
            act(self, c, verb, params)?;
            return Ok(None);
        };
        let errand = Errand {
            part: stock,
            goal: (plan, slot),
            lifted: carry.track.first().map_or(0, |s| s.0),
        };
        let (c, at) = (&b.runner.controller, (front, back));
        // #9142: from where its walk ended off a pose of its way, it goes on to the next.
        if let Some(pose) = ended_off {
            self.past_off(tree, c, (crew, now), errand, at, pose);
        }
        match self.on_route(tree, c, crew, errand, at, now) {
            Next::Free => {}
            Next::Wait => return Ok(None),
            Next::Go(point, face) => return Ok(Some(ApproachWalk::Leg(m, ground, point, face))),
            Next::Turn(h) => {
                let v = [h[0], 0, h[1]].map(replica::sky::int).to_vec();
                let turn = BTreeMap::from([(3, Value::Array(v))]);
                let a = at_member(&m, crew, Verb::Turn, turn);
                let c = &mut b.runner.controller;
                let turned = self.act(tree, c, &mut b.slots, &b.town, &a, now);
                if turned.is_err() || !self.turning_crew(&b.runner.controller, crew) {
                    self.route_over(crew);
                }
                return Ok(None);
            }
            Next::Blocked(reason, stood) => {
                return Err(self.no_way_there(
                    tree,
                    b,
                    (parent, crew),
                    &m,
                    (plan, slot),
                    reason,
                    stood,
                    now,
                )?);
            }
        }
        let c = &mut b.runner.controller;
        let carry = self.carries.get(&crew).ok_or_else(stale)?;
        let (center, turn) = carry.node_at(front, back)?;
        let load = &carry.load;
        let orientation = turn.then(load.turn).map_err(|_| invalid_station())?;
        let pos = center
            .minus(Vec3::new(0, load.carried, 0))
            .and_then(|p| p.plus(Vec3::new(0, load.rest, 0)))
            .and_then(|p| p.minus(orientation.rotate(load.middle)?))
            .map_err(|_| invalid_station())?;
        let actual = (pos, orientation);
        let (point, face) = if let Some(&spec) = self.raise_specs.get(kind)
            && load.lies_along(actual.1)?.is_some()
        {
            let laid = Laid {
                spec,
                actual,
                front,
            };
            match self.lays_to_raise(tree, b, crew, &m, (ground, plan, slot), &laid, now) {
                Ok(Some(to)) => to,
                Ok(None) => return Ok(None),
                Err(r) => {
                    let place = (plan, slot);
                    return Err(self.refused_there(tree, b, (parent, crew), &m, place, r, now));
                }
            }
        } else if let Some((at, q)) = beside {
            let (at, face) = guide(carry, at, q)?;
            if apart(front, at) <= skills::route::AT_SPOT {
                // Led there once: from here on the put says where it goes, as for any part.
                if !crate::assembly::turned_as_seated(turn, q)? {
                    let axis = face
                        .rotate(Vec3::new(1_000_000, 0, 0))
                        .map_err(|_| invalid_station())?;
                    let v = [axis.x, 0, axis.z].map(replica::sky::int).to_vec();
                    act(self, c, Verb::Turn, BTreeMap::from([(3, Value::Array(v))]))?;
                    if self.turning_crew(c, crew) {
                        return Ok(None);
                    }
                }
                self.beside.insert(crew, None);
                return Ok(None);
            }
            (at, face)
        } else {
            let asked = crate::assembly::Asked {
                part: stock,
                goal: (plan, slot),
                held: actual.0,
                crew: standing,
            };
            let asm = self.asm.as_mut().ok_or_else(stale)?;
            asm.approaches.remove(&crew);
            // #8717: a put let begin and turned back each time is not asked for ever.
            let given_up = asm.given_up(crew);
            let r = if let Some((why, _)) = &given_up {
                why.refusal.clone()
            } else {
                asm.unstate(crew);
                // #9186: a put refused after a search is asked again once a second while its crew is where it was, and
                // while that search goes on the build says what the last one ended with. A first search that goes on
                // reports progress separately, without counting a refusal or starting a stall.
                if let Some(r) = asm.kept_put(crew, &asked, now, false) {
                    r
                } else {
                    let put = BTreeMap::from([(1, plan.to_value()), (2, Value::Uint(slot))]);
                    let r = act(self, c, Verb::Put, put);
                    let asm = self.asm.as_mut().ok_or_else(stale)?;
                    match r {
                        Ok(()) => {
                            asm.let_begin(crew, now);
                            return Ok(None);
                        }
                        Err(r) if r.name == crate::assembly::SEARCHING => {
                            match asm.kept_put(crew, &asked, now, true) {
                                Some(r) => r,
                                None => {
                                    RoomCheck::observe(
                                        &mut self.room_checks,
                                        parent,
                                        crew,
                                        asked,
                                        now,
                                    );
                                    return Ok(None);
                                }
                            }
                        }
                        Err(r) => {
                            asm.keep_put(crew, asked, &r, now);
                            r
                        }
                    }
                }
            };
            // #8717 part 1b: a put refused for what is at rest and cannot be carried away is counted from its first
            // refusal, and again only when the part is nearer its place than it has been. When its time is up the
            // world asks the ordinary set-down, and the place is passed over once the part is on its way down. A
            // set-down that is refused leaves the crew holding: that refusal is then the build's wait, asked again
            // each pass.
            let off = tree
                .handle(plan)
                .zip(tree.handle(ground))
                .and_then(|(th, gh)| sim::ground::scene::slot_points(tree, th, gh).ok())
                .and_then(|v| v.into_iter().find(|(k, _)| *k == slot))
                .map_or(i64::MAX, |(_, p)| apart(actual.0, p));
            // #8717 part 2: a body in the way, or a thing that can be carried away, is counted the same way for a
            // minute ([`crate::assembly::STALLED_CLEARABLE`]): the body may walk off or a Soul take the thing. So is a
            // refusal that states no fact: what would clear it is not known, and no crew holds its part for good.
            let asm = self.asm.as_mut().ok_or_else(stale)?;
            let tested = match &given_up {
                Some((why, _)) => why.tested,
                None => asm.tested(crew, &r),
            };
            let cause = crate::assembly::Stall::of(tested);
            let up = asm.stalls(crew, now, cause, off, skills::route::AT_SPOT);
            let continued = asm.after_follow(
                crew,
                tested,
                |id| c.body(id).map(|p| p.pose.position),
                LED_GIVEN_UP,
                now,
            );
            if given_up.is_some() || up || continued {
                // Refused where it is, the crew holds on: a put given up may have its way clear by now, so it is asked
                // again. Not while its landing is still being judged, which is no refusal.
                let left = self.may_leave(tree, c, crew, now);
                let down = left.and_then(|()| act(self, c, Verb::SetDown, BTreeMap::new()));
                if let Err(why) = down {
                    if let Some(asm) = self.asm.as_mut() {
                        asm.ask_again(crew);
                    }
                    if carried_aside::rests_elsewhere(&why) {
                        let stood = self.stood_in_way(tree, b, parent, (tested, given_up), now);
                        let held = crate::assembly::Stated { refusal: r, tested };
                        let cause = Because::Refused(0);
                        self.looks_aside(tree, b, (parent, crew), (held, stood), cause, now);
                    }
                    return Err(why);
                }
                // Taken is not yet going down: where the part would rest is judged off the clock first, and a member's
                // join is no open request, so nothing runs that set-down again but this pass, which asks it again.
                if !self.carries.get(&crew).is_some_and(|k| k.lowering()) {
                    return Err(r);
                }
                let joins = self.build_joins(parent);
                let stood = self.stood_in_way(tree, b, parent, (tested, given_up), now);
                let reason = crate::assembly::Stated { refusal: r, tested };
                let (c, place) = (&b.runner.controller, (plan, slot));
                let who = (parent, crew);
                return Err(self.went_there(tree, c, who, place, reason, now, |asm, r| {
                    asm.skip(tree, place, r, joins, stood, now)
                })?);
            }
            let Some(hint) = self
                .asm
                .as_ref()
                .and_then(|a| a.approaches.get(&crew))
                .filter(|h| h.part == stock && h.goal == (plan, slot))
            else {
                return Err(r);
            };
            let (hint, mut across) = (hint.approach.clone(), false);
            let (at, face) = match hint {
                crate::assembly::Approach::Passage(w) => {
                    return Ok(Some(ApproachWalk::Passage(w, r)));
                }
                crate::assembly::Approach::Straight(at) => {
                    let d = front.minus(back).map_err(|_| invalid_station())?;
                    (at, sim::activity::carry::yaw_toward([d.x, d.z])?)
                }
                crate::assembly::Approach::Feed(at, q) => {
                    across = !crate::assembly::turned_as_seated(turn, q)?;
                    guide(self.carries.get(&crew).ok_or_else(stale)?, at, q)?
                }
            };
            if apart(front, at) <= skills::route::AT_SPOT {
                // #9172: a crew's walk turns its load a quarter turn at most ([`Engine::turn_of`]), so a crew that set
                // out facing the other way arrives with it still across. It turns the load where it stands, and is
                // led on from there.
                if across {
                    let axis = face
                        .rotate(Vec3::new(1_000_000, 0, 0))
                        .map_err(|_| invalid_station())?;
                    let v = [axis.x, 0, axis.z].map(replica::sky::int).to_vec();
                    act(self, c, Verb::Turn, BTreeMap::from([(3, Value::Array(v))]))?;
                    if self.turning_crew(&b.runner.controller, crew) {
                        return Ok(None);
                    }
                }
                return Err(r);
            }
            (at, face)
        };
        match self.build_waits.get(&crew) {
            // #9185: tried again once what stood in the way has moved, and a minute on while it has not.
            Some(BuildWait::Off {
                join,
                node,
                at,
                kept,
                ..
            }) if (*join, *node, *at) == (m.intent, ground, point)
                && !(kept.changed(
                    || leads_to(b, m.body, ground, point),
                    |id| stands_at(tree, &self.entries, &b.runner.controller, id, now),
                ) || kept.due(now)) =>
            {
                return Ok(None);
            }
            Some(BuildWait::Held(join, at, _)) if (*join, *at) == (m.intent, point) => {
                self.held_again(crew, now);
                return Ok(None);
            }
            _ => {}
        }
        check_delta(front, point)?;
        let params = BTreeMap::from([(CREW_WALK, crew.to_value())]);
        if let Some(r) = self.bound(tree, m.body, "carry:walk", Some(ground), &params) {
            return Err(r);
        }
        match self.way_there(
            tree,
            &b.runner.controller,
            (crew, now),
            errand,
            (front, back),
            (point, face),
        ) {
            Next::Blocked(reason, stood) => Err(self.no_way_there(
                tree,
                b,
                (parent, crew),
                &m,
                (plan, slot),
                reason,
                stood,
                now,
            )?),
            Next::Wait => {
                // What keeps it standing is no longer what refused its put.
                if let Some(asm) = self.asm.as_mut() {
                    asm.unstalled(crew);
                }
                Ok(None)
            }
            _ => Ok(Some(ApproachWalk::Lead(m, ground, point, face))),
        }
    }

    /// `crew` carries a part that is raised at its place, lying: where it is led to lay it down for that, and how the part
    /// then lies. None when it is there and turns it or lays it down now.
    #[allow(clippy::too_many_arguments)]
    fn lays_to_raise(
        &mut self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        crew: Id,
        m: &Member,
        (ground, plan, slot): (Id, Id, u64),
        &Laid {
            spec,
            actual,
            front,
        }: &Laid,
        now: Micros,
    ) -> R<Option<(Vec3, Quat)>> {
        let stale = || refusal("member.work-changed", show(crew));
        let carry = self.carries.get(&crew).ok_or_else(stale)?;
        let stock = carry.board;
        let node = tree.handle(stock).and_then(|h| tree.node(h));
        let node = node.ok_or_else(stale)?;
        let kind = plain(node.kind().as_str());
        let load = &carry.load;
        let (lay, opposite, _) =
            self.member_raise_lay(tree, ground, (plan, slot), kind, spec, load)?;
        let proposed = up(spec, lay, front)?;
        self.raise_slot(tree, ground, plan, slot, &proposed, stock)?;
        lay.1
            .rotate(load.middle)
            .and_then(|v| lay.0.plus(v))
            .map_err(|_| invalid_station())?;
        let (center, turn) = load.lying(lay)?;
        let (at, face) = guide(carry, center, turn)?;
        let geo = up(spec, actual, front)?;
        let admitted = self.raise_slot(tree, ground, plan, slot, &geo, stock);
        let mut act = |e: &mut Self, verb, params| {
            let a = at_member(m, crew, verb, params);
            let c = &mut b.runner.controller;
            e.act(tree, c, &mut b.slots, &b.town, &a, now)
                .map_err(would_tip)
        };
        if apart(actual.0, lay.0) <= skills::route::AT_SPOT
            && actual.0.y == lay.0.y
            && admitted.is_ok()
            && (opposite.is_none() || geo.same_approach(&proposed))
        {
            if let Some(slot) = opposite
                && !fixed_seated(tree, &self.loads, ground)
                    .is_ok_and(|(fixed, _)| geo.clear_to(&fixed.seen_from(geo.foot.y), slot))
            {
                return Err(refusal(
                    "raise.way-blocked",
                    "the opposite approach needs clear ground through the turn",
                ));
            }
            act(self, Verb::SetDown, BTreeMap::new())?;
            return Ok(None);
        }
        if apart(front, at) > skills::route::AT_SPOT {
            return Ok(Some((at, face)));
        }
        let axis = face
            .rotate(Vec3::new(1_000_000, 0, 0))
            .map_err(|_| invalid_station())?;
        let v = [axis.x, 0, axis.z].map(replica::sky::int).to_vec();
        act(self, Verb::Turn, BTreeMap::from([(3, Value::Array(v))]))?;
        if self.turning_crew(&b.runner.controller, crew) {
            return Ok(None);
        }
        Err(admitted
            .err()
            .unwrap_or_else(|| refusal("raise.not-at-slot", show(stock))))
    }

    /// #9242: `crew`, with its part where it is to turn it or lay it down to be raised, is refused that as `r` says. It is
    /// counted as a refused put is (#8717): something loose can lie in the way of the turn, which nobody else knows to
    /// take away. Past its time the part is set down where it is and its place passed over, so that the crew's hands
    /// are free; over somebody, or where it would tip, it is carried aside. Where it would tip that is after half a minute
    /// (#6503): what lies there does not walk off, and the build names it from the first. What the build says.
    #[allow(clippy::too_many_arguments)]
    fn refused_there(
        &mut self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        (parent, crew): (Id, Id),
        m: &Member,
        place: (Id, u64),
        r: Refusal,
        now: Micros,
    ) -> Refusal {
        let mut tested = self.asm.as_ref().and_then(|a| a.tested(crew, &r));
        let tips = r.name == sim::activity::carry::UNBALANCED;
        let r = match tips {
            true => self.tips_there(tree, crew, place, r, now),
            false => r,
        };
        if tested.is_none() && r.name == replica::edit::BURIES {
            tested = (self
                .beneath(tree, &b.runner.controller, crew, now)
                .into_iter())
            .find(|id| self.visible_beside(tree, parent, *id))
            .map(sim::activity::Tested::Body);
        }
        let Some(asm) = self.asm.as_mut() else {
            return r;
        };
        let cause = match tips {
            true => (crate::assembly::Stall::Loose, LED_GIVEN_UP),
            false => crate::assembly::Stall::of(tested),
        };
        if !asm.stalls(crew, now, cause, i64::MAX, 0) {
            return r;
        }
        let stood = self.stood_in_way(tree, b, parent, (tested, None), now);
        let reason = crate::assembly::Stated {
            refusal: r.clone(),
            tested,
        };
        let a = at_member(m, crew, Verb::SetDown, BTreeMap::new());
        let c = &mut b.runner.controller;
        let left = self.may_leave(tree, c, crew, now);
        if let Err(no) = left.and_then(|()| self.act(tree, c, &mut b.slots, &b.town, &a, now)) {
            if carried_aside::rests_elsewhere(&no) {
                let cause = Because::Refused(0);
                self.looks_aside(tree, b, (parent, crew), (reason, stood), cause, now);
            }
            return if tips { r } else { would_tip(no) };
        }
        // Taken is not yet going down: where it would rest is judged off the clock first, and asked again meanwhile.
        if !self.carries.get(&crew).is_some_and(|k| k.lowering()) {
            return reason.refusal;
        }
        self.passes_over(tree, (parent, crew), place, (reason, stood), now)
    }

    /// Where the body in the way of a put stood at the refusal `tested`, when the reason names one (#8717 part 2): as it
    /// was read then (`given_up`), else as it stands now. One of the build's own members, in this crew or not, is not
    /// waited for: the world itself walks one with empty hands out of the way where it can, and nothing sends another
    /// anywhere.
    fn stood_in_way(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        parent: Id,
        (tested, given_up): (
            Option<sim::activity::Tested>,
            Option<(crate::assembly::Stated, Option<Vec3>)>,
        ),
        now: Micros,
    ) -> Option<Vec3> {
        let members = self.activities.everyone(parent).unwrap_or_default();
        match (tested, given_up) {
            (Some(sim::activity::Tested::Body(body)), _)
                if members.iter().any(|m| m.body == body) =>
            {
                None
            }
            (_, Some((_, stood))) => stood,
            (Some(sim::activity::Tested::Body(body)), None) => {
                stands_at(tree, &self.entries, &b.runner.controller, body, now)
            }
            _ => None,
        }
    }

    pub(super) fn seated_stop(&self, tree: &Tree, crew: Id) -> bool {
        matches!(self.held_by.get(&crew), Some(HeldBy::Seated(part,site))
            if tree.handle(*part).and_then(|h|tree.node(h))
                .is_some_and(|n|n.parent()==Some(*site) && n.slot().is_some()))
    }

    /// #9201: the walk `crew` was held up on, asked again, would be held up again. For a body that may go by the crew
    /// holds up to [`LED_SAID`]; else, and after that, the walk is given up on the next pass.
    pub(super) fn held_again(&mut self, crew: Id, now: Micros) {
        match self.held_by.get_mut(&crew) {
            Some(HeldBy::Body(_, since)) if now - since.unwrap_or(now) < LED_SAID => {
                since.get_or_insert(now);
            }
            _ => {
                self.held_over.insert(crew);
            }
        }
    }

    /// The world sets `crew`'s part down and passes its place over, there being no way to it (#6034): what the build says
    /// of it from now on. The `reason` itself while the set-down is asked and not yet begun: where the part would rest is
    /// judged off the clock first, and a member's join is no open request, so nothing runs that set-down again but the
    /// next pass.
    #[allow(clippy::too_many_arguments)]
    fn no_way_there(
        &mut self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        (parent, crew): (Id, Id),
        m: &Member,
        place: (Id, u64),
        reason: crate::assembly::Stated,
        stood: Option<Vec3>,
        now: Micros,
    ) -> R<Refusal> {
        let a = at_member(m, crew, Verb::SetDown, BTreeMap::new());
        let c = &mut b.runner.controller;
        let fixed = matches!(
            reason.tested,
            Some(sim::activity::Tested::AtRest { loose: false, .. })
        );
        let asked = self.may_leave(tree, c, crew, now).and_then(|()| {
            let asked = self.act_at(tree, c, &mut b.slots, &b.town, (&a, fixed), now);
            asked.map_err(Told::words_only)
        });
        if let Err(no) = asked {
            // #9242: where it would tip, or come to rest on somebody, it goes aside first, as one refused at its place.
            if carried_aside::rests_elsewhere(&no) {
                let cause = Because::Refused(0);
                self.looks_aside(tree, b, (parent, crew), (reason, stood), cause, now);
            }
            return Err(no);
        }
        if !self.carries.get(&crew).is_some_and(|k| k.lowering()) {
            return Ok(reason.refusal);
        }
        let joins = self.build_joins(parent);
        let about = self.about_way(tree, &b.runner.controller, crew, (m.body, place.0), now)?;
        let ready = (self.asm.as_ref()).and_then(|a| a.structure().waits(tree, place.0));
        let awaited = ready.is_some_and(|ready| self.awaited(tree, place.0, &ready, place.1));
        let about = about.before(awaited);
        let c = &b.runner.controller;
        self.went_there(tree, c, (parent, crew), place, reason, now, |asm, r| {
            asm.skip_no_way(tree, place, r, joins, stood, about)
        })
    }

    /// What may shut the ways between `crew`, its leader's body `front`, and `plan`: every thing at rest on their ground as
    /// near the plan as the crew is, or up to [`ABOUT_WAY`] further, whatever its kind (a table that one body carries off
    /// shuts a way as a crate does), and the bodies there that stand holding something.
    pub(super) fn about_way(
        &self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        (front, plan): (Id, Id),
        now: Micros,
    ) -> R<crate::assembly::About> {
        let stale = || refusal("member.work-changed", show(crew));
        let carry = self.carries.get(&crew).ok_or_else(stale)?;
        let (ground, part) = (carry.ground, carry.board);
        let place = |id| Some(tree.node(tree.handle(id)?)?.place()?.position);
        let site = place(plan).ok_or_else(stale)?;
        let far = apart(stands(c, front)?.1, site) + ABOUT_WAY;
        let gh = tree.handle(ground).ok_or_else(stale)?;
        let things = (tree.children(gh).unwrap_or(&[]).iter())
            .filter_map(|h| tree.node(*h))
            .filter(|n| n.slot().is_none() && n.id() != plan)
            .filter(|n| c.body(n.id()).is_none() && self.activities.everyone(n.id()).is_none())
            .filter(|n| n.place().is_some_and(|p| apart(p.position, site) <= far))
            .map(|n| n.id());
        let bodies = (self.standing(tree, c, (crew, now), ground).into_iter())
            .map(|(id, s)| (id, Vec3::new(s.at[0], 0, s.at[1])))
            .collect();
        let members = member_parent(tree, crew).and_then(|b| self.activities.everyone(b));
        let members = (members.unwrap_or_default().iter())
            .map(|m| (m.body, m.intent))
            .collect();
        Ok(crate::assembly::About::new(tree, part, things, bodies, now).of(members))
    }
}

#[cfg(test)]
mod stand_back_tests {
    use super::*;
    use replica::kinds::sizes::Build;
    use replica::pose::Frame;

    fn id(n: u64) -> Id {
        Id::new(replica::ids::Scope([9; 16]), n).unwrap()
    }

    fn at(x: i64, z: i64) -> Vec3 {
        Vec3::new(x * 1000, 0, 30_000_000 + z * 1000)
    }

    /// Bodies 1, 2, … at `feet` (mm) on open ground, and that ground.
    fn standing(feet: &[(i64, i64)]) -> (Controller, sim::walk::town::Town, Id) {
        let (town, ground) = crate::testbodies::town().unwrap();
        let mut c = Controller::new();
        for (n, &(x, z)) in (1..).zip(feet) {
            let frame = Frame {
                node: ground,
                slot: None,
            };
            let on = &town.surfaces[&ground];
            let body = on
                .place_built(id(n), frame, at(x, z), Quat::IDENTITY, Build::STANDARD)
                .unwrap();
            let family = replica::bodies::Family {
                name: Name::new("souls:humanoid").unwrap(),
                resources: vec![],
            };
            c.add_built(family, body, Build::STANDARD).unwrap();
        }
        (c, town, ground)
    }

    /// #9142: who stands nearer somebody than they keep apart walks straight away from them, to where there is room, and
    /// no nearer on the way; one with room keeps it.
    #[test]
    fn i9142_one_who_stands_too_near_may_walk_away() {
        let (room, other) = (560_000, at(0, 0));
        let bars = |from, to| bars(from, to, other, room);
        assert!(!bars(at(512, 0), at(762, 0)), "straight away");
        assert!(
            !bars(at(512, 0), at(512, 250)),
            "beside, to where there is room"
        );
        assert!(bars(at(512, 0), at(530, 0)), "still too near");
        assert!(bars(at(512, 0), at(262, 0)), "nearer");
        assert!(bars(at(512, 0), at(-762, 0)), "through");
        assert!(
            bars(at(800, 0), at(-800, 0)),
            "with room it doesn't go through"
        );
        assert!(!bars(at(800, 0), at(1050, 0)) && !bars(at(800, 0), at(800, 250)));
    }

    /// #6499: two who stand almost in each other beside what they built step clear of it and of each other and of the
    /// two who stand clear already, who stay where they are.
    #[test]
    fn i6499_those_who_built_it_stand_clear_of_it_and_of_each_other() {
        let feet = [(1264, 607), (1105, 5), (1022, 2860), (1022, -2860)];
        let (c, town, ground) = standing(&feet);
        let ways: Vec<Way> = [-607, 0, 607]
            .map(|z| ([at(-914, z), at(914, z)], STEP_CLEAR_WORK))
            .to_vec();
        let who = [1, 2, 3, 4].map(id);
        let from = who.map(|b| (b, c.body(b).unwrap().pose.position));
        let to = stand_apart(&c, &town, ground, ways.clone(), &from);
        let places: Vec<Vec3> = who.iter().map(|b| to[b]).collect();
        for (i, p) in places.iter().enumerate() {
            assert!(
                ways.iter().all(|(w, by)| off_way(*p, *w) >= *by),
                "{places:?}"
            );
            for q in &places[..i] {
                assert!(apart(*p, *q) >= STAND_APART, "{places:?}");
            }
        }
        assert_eq!(places[2..], [at(1022, 2860), at(1022, -2860)]);
        assert!(places[0] != at(1264, 607) && places[1] != at(1105, 5));
    }

    /// #6499: one who has nowhere to stand clear stays where it is and turns to what was built; one whose walk ends off
    /// its point turns there, once.
    #[test]
    fn i6499_one_with_nowhere_to_stand_back_to_only_turns_to_what_was_built() {
        let (c, town, ground) = standing(&[(1105, 5)]);
        let ways = vec![([at(0, 0), at(0, 0)], 20_000_000)];
        let to = stand_apart(&c, &town, ground, ways, &[(id(1), at(1105, 5))]);
        assert_eq!(to[&id(1)], at(1105, 5));
        let m = Member {
            role: Name::new(replica::activity::ANY).unwrap(),
            body: id(1),
            soul: id(2),
            link: id(3),
            intent: id(4),
        };
        let toward = |p| sim::controller::facing_toward(p, at(0, 0)).unwrap();
        let step = StepClear::back(id(5), &m, (ground, at(1105, 5)), at(0, 0), 0);
        assert_eq!(step.to, (at(1105, 5), toward(at(1105, 5))));
        assert!(step.short_of_it(at(1105, 5)).is_none());
        let step = StepClear::back(id(5), &m, (ground, at(3000, 0)), at(0, 0), 0);
        let rest = step.short_of_it(at(1500, 900)).unwrap();
        assert_eq!(rest.to, (at(1500, 900), toward(at(1500, 900))));
        assert!(rest.short_of_it(at(1500, 900)).is_none());
        let left = StepClear::new(id(5), (id(2), id(4), id(6)), ground, step_to(), 0);
        assert!(left.short_of_it(at(1500, 900)).is_none());
    }

    fn step_to() -> (Vec3, Quat) {
        (at(3000, 0), Quat::IDENTITY)
    }
}
