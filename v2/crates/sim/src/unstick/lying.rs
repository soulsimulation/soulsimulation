//! Past one who lies before a way (#11528). No step aside moves whoever lies on the floor, and a walk that stands before
//! a doorway or a step at whose ends they lie, with no room beside, stood there until it ended.
//!
//! - **Another way first.** At [`REROUTE`] the walk is planned again without that way ([`Town::plan_off`]): a second
//!   door is taken, however far.
//! - **Then the world's word.** With no other way the caller is told who lies there ([`Ladder::lie_before`]). It says who
//!   of them goes ([`Ladder::goes`]), one who sleeps and is walked aside by the world, or that they stay
//!   ([`Ladder::stay`]): then the walk ends and says who is in the way. A ladder nobody asks for the world ends it at
//!   once. The walk's clock stands while it waits, at most [`GOING`].
//! - **Where they go** ([`off_the_ways`]): the nearest place on the same floor that shuts no doorway, step or stairs near
//!   it, so whoever is moved is moved once.

use super::*;
use crate::walk::town::LAND;

/// How long a walk waits at most for those who lie before it to be out of the way, µs: up, some ten steps and down again.
const GOING: Micros = 20_000_000;
/// How long it waits for the plan that keeps off the way they lie before, µs.
const PLANS: Micros = 5_000_000;
/// How far apart the places tried for one who lies are, and how far from where they lie the farthest, µm.
const PITCH: i64 = 300_000;
const FAR: i64 = 6_000_000;
/// How far from its middle a body lies to either side, µm: its head and its feet.
const ENDS: i64 = 570_000;
/// What one who lies keeps from a way's end beyond both radii, µm, and how far out before it the way is kept free where
/// there is room.
const APART: i64 = 100_000;
const AHEAD: i64 = 1_200_000;
/// How much nearer than both radii its way goes past others who lie there, µm: the ground's rounding.
const ROUNDS: i64 = 10_000;
/// How near a way's end one who comes up to it stands when somebody lies there, µm.
pub(super) const LYING_BY: i64 = 1_500_000;

/// A walk that stands before a way at whose end somebody lies.
pub(super) struct Lying {
    pub(super) order: Id,
    link: Id,
    /// Who lies there, with how far from its end each.
    by: OnLine,
    state: State,
}

enum State {
    /// Planned again round that way, since when.
    Asked(Micros),
    /// No other way: the caller is to say.
    Only,
    Stay,
    /// These go, until when it waits for them at most. It stays so once they are gone: nobody is moved twice for one walk.
    Goes(BTreeSet<Id>, Micros),
}

/// What a walk does now that stood before such a way.
pub(super) enum Past {
    /// Nobody lies in its way: it goes on as any other, its time beginning anew while whoever lay there is on their way.
    Open(bool),
    Waits,
    /// Its order ends: these lie there.
    Shut(OnLine),
}

impl Ladder {
    /// What `who`'s walk for `order` does before `link`, at whose ends `lies` lie with no room beside.
    pub(super) fn past_lying(
        &mut self,
        runner: &mut Runner,
        town: &mut Town,
        (who, order): (Id, Id),
        link: Option<Id>,
        lies: OnLine,
    ) -> Past {
        let now = runner.now;
        if (self.lying.get(&who))
            .is_some_and(|l| l.order != order || link.is_some_and(|k| k != l.link))
        {
            self.lying.remove(&who);
        }
        let Some(link) = link else {
            return Past::Open(false);
        };
        let open = lies.is_empty();
        let Some(l) = self.lying.get_mut(&who) else {
            if open {
                return Past::Open(false);
            }
            if !self.served {
                return self.by_another_way(runner, town, who, link, lies);
            }
            runner.keep_off(who, link);
            let (by, state) = (lies, State::Asked(now));
            self.lying.insert(
                who,
                Lying {
                    order,
                    link,
                    by,
                    state,
                },
            );
            return Past::Waits;
        };
        if !open {
            l.by = lies;
        }
        match &l.state {
            State::Goes(going, until) => {
                let on_their_way = !going.is_empty() && now < *until;
                match (open, on_their_way) {
                    (true, _) => {
                        runner.off_no_more(who, link);
                        return Past::Open(on_their_way);
                    }
                    (false, true) => return Past::Waits,
                    (false, false) => {}
                }
            }
            _ if open => {
                self.lying.remove(&who);
                runner.off_no_more(who, link);
                return Past::Open(true);
            }
            State::Asked(since) if !runner.only_way(who) && now - since < PLANS => {
                return Past::Waits;
            }
            State::Asked(_) if self.asks_who_lies => {
                l.state = State::Only;
                return Past::Waits;
            }
            State::Only => return Past::Waits,
            State::Asked(_) | State::Stay => {}
        }
        Past::Shut(self.lying.remove(&who).map_or(OnLine::new(), |l| l.by))
    }

    /// Without a planner: `who`'s walk planned again without `link` at once, or shut by `lies`.
    fn by_another_way(
        &mut self,
        runner: &mut Runner,
        town: &mut Town,
        who: Id,
        link: Id,
        lies: OnLine,
    ) -> Past {
        let (Some(w), Some(body)) = (self.walkers.get_mut(&who), runner.controller.body(who))
        else {
            return Past::Open(false);
        };
        let (node, goal) = w.goal;
        match town.plan_off(body, node, goal, Some(&BTreeSet::from([link]))) {
            (Ok((legs, _)), false) => {
                runner.route(who, &legs);
                (w.legs, w.leg) = (legs, 0);
                Past::Open(true)
            }
            _ => Past::Shut(lies),
        }
    }

    /// The walks that wait for the caller's word: who walks, for which order, over which link, and who lies there, the
    /// nearest to its landing first.
    pub fn lie_before(&self) -> Vec<(Id, Id, Id, Vec<Id>)> {
        let waits = |l: &&Lying| matches!(l.state, State::Only);
        (self.lying.iter().filter(|(_, l)| waits(l)))
            .map(|(&who, l)| {
                let mut by: Vec<_> = l.by.iter().map(|&(id, d, _)| (d, id)).collect();
                by.sort_unstable();
                (who, l.order, l.link, by.into_iter().map(|b| b.1).collect())
            })
            .collect()
    }

    /// Whether the way `who` waits before stays shut when `gone` lie there no more.
    pub fn shut_without(&self, runner: &Runner, town: &Town, who: Id, gone: &BTreeSet<Id>) -> bool {
        self.lying.get(&who).is_some_and(|l| {
            let to = self.walkers.get(&who).and_then(|w| w.legs.get(w.leg));
            let to = to.filter(|t| t.link == Some(l.link)).map(|t| t.to);
            !lie_at(runner, town, who, (l.link, to), gone).is_empty()
        })
    }

    /// `going` are walked out of the way `who` waits before.
    pub fn goes(&mut self, who: Id, going: BTreeSet<Id>, now: Micros) {
        if let Some(l) = self.lying.get_mut(&who) {
            l.state = State::Goes(going, now + GOING);
        }
    }

    /// Nobody of those who lie before `who`'s way goes.
    pub fn stay(&mut self, who: Id) {
        if let Some(l) = self.lying.get_mut(&who) {
            l.state = State::Stay;
        }
    }

    /// `body` is on its way no more: it lies again, or its Soul has it back.
    pub fn gone(&mut self, body: Id) {
        for l in self.lying.values_mut() {
            if let State::Goes(going, _) = &mut l.state {
                going.remove(&body);
            }
        }
    }
}

/// Who lies so near an end of `link` that `who`, on its way to the near one at `to`, does not come up to it, or lands
/// nowhere at the far one ([`Town::lies_before`]), each with how far from that end; `gone` left out.
pub(super) fn lie_at(
    runner: &Runner,
    town: &Town,
    who: Id,
    (link, to): (Id, Option<Vec3>),
    gone: &BTreeSet<Id>,
) -> OnLine {
    let c = &runner.controller;
    let Some(body) = c.body(who) else {
        return OnLine::new();
    };
    let lying = |node: Id, at: Vec3| {
        let near = c.near().bodies_within(node, [at.x, at.z], LYING_NEAR);
        (near.into_iter())
            .filter_map(|(id, _)| Some((id, c.body(id)?)))
            .filter(|(id, b)| *id != who && !gone.contains(id) && lies_on_floor(c, b))
            .collect::<Vec<_>>()
    };
    let mut by = OnLine::new();
    let here = body.pose.position;
    // Up to the near end: with anybody's middle, head or feet there, no body stands within reach of it.
    if let Some(to) = to.filter(|&to| len(here, to) > skills::route::NEAR_LINK) {
        for (id, b) in lying(node_of(body), to) {
            let radii = (size_of(runner, who).radius_mm() + size_of(runner, id).radius_mm()) * 1000;
            let near = crate::host::near_points(c, b)
                .map(|(_, p)| len(p, to))
                .min();
            by.extend(near.filter(|&d| d < radii).map(|d| (id, d, true)));
        }
    }
    if let Some((k, node, end)) = town.far_side(link, node_of(body), here) {
        let lying: Vec<_> = (lying(node, end).into_iter())
            .map(|(id, b)| (id, b.pose.position))
            .collect();
        if !lying.is_empty() {
            let far = town.lies_before(who, link, k, &lying);
            by.extend(far.into_iter().map(|(id, d)| (id, d, true)));
        }
    }
    by
}

/// Whether `who`, lying down where it stands, would shut a way: its middle, head or feet as near an end of it as
/// [`off_the_ways`] keeps them from every one.
pub fn before_a_way(runner: &Runner, town: &Town, who: Id) -> bool {
    let c = &runner.controller;
    let Some(body) = c.body(who) else {
        return false;
    };
    let (node, at) = (node_of(body), body.pose.position);
    let near = size_of(runner, who).radius_mm() * 1000 + LAND + APART;
    let ways = town.ends_near(node, at, LYING_NEAR);
    ways.iter().any(|w| w.far_from(at, 0) < near + ENDS)
}

/// The nearest place on its own floor where `who`, who lies there, shuts no way out: its middle, head and feet clear of
/// every end of a doorway, a step or stairs, with the ground just before each free as well where there is such a place;
/// clear of every other body, of where walks are on their way to, and of `kept`; where a walk may end, and straight
/// ahead: a few steps in its sleep, round no corner, over no step and over nobody else who lies there. Never where
/// nobody is to fall asleep, as `barred` says of a place on a floor (ground others build on, #11441): nobody moves it
/// from there again. None within [`FAR`].
pub fn off_the_ways(
    runner: &Runner,
    town: &Town,
    who: Id,
    kept: &[Vec3],
    barred: impl Fn(Id, Vec3) -> bool,
) -> Option<(Id, Vec3)> {
    let c = &runner.controller;
    let body = c.body(who)?;
    let (node, from) = (node_of(body), body.pose.position);
    let radius = |id: Id| size_of(runner, id).radius_mm() * 1000;
    let mine = radius(who);
    let reach = FAR + LYING_NEAR;
    // Each way's end here, where a body stands who has crossed it, and that point a little farther out.
    let ways = town.ends_near(node, from, reach);
    let mut others: Vec<(Vec3, i64)> = Vec::new();
    // Who lies on this floor as well: nobody is walked over them.
    let mut lying: Vec<(Vec3, i64)> = Vec::new();
    for (id, _) in c.near().bodies_within(node, [from.x, from.z], reach) {
        if id != who
            && let Some(b) = c.body(id)
        {
            let far = mine + radius(id) + APART;
            others.extend(crate::host::near_points(c, b).map(|(_, p)| (p, far)));
            if lies_on_floor(c, b) {
                // One it lies beside already is left as near as it is.
                let past = mine + radius(id);
                lying.extend(
                    crate::host::near_points(c, b).map(|(_, p)| (p, past.min(len(from, p)))),
                );
            }
        }
    }
    let on_their_way = runner.granted.iter().filter(|&(&id, _)| {
        id != who && (runner.asks.get(&id)).is_some_and(|(t, _)| t.node == node)
    });
    others.extend(on_their_way.map(|(&id, &p)| (p, mine + radius(id) + APART)));
    others.extend(kept.iter().map(|&p| (p, 2 * (mine + APART) + ENDS)));

    let most = FAR / PITCH;
    let mut tried: Vec<(i64, i64, i64)> = (-most..=most)
        .flat_map(|i| (-most..=most).map(move |j| (i * i + j * j, i, j)))
        .filter(|&(d, ..)| d > 0 && d <= most * most)
        .collect();
    tried.sort_unstable();
    let place = |ahead: i64| {
        tried.iter().find_map(|&(_, i, j)| {
            let (dx, dz) = (i * PITCH, j * PITCH);
            let to = Vec3::new(from.x + dx, from.y, from.z + dz);
            if barred(node, to) {
                return None;
            }
            // It lies down as it came, its head and feet along its way.
            let long =
                i64::try_from((i128::from(dx).pow(2) + i128::from(dz).pow(2)).isqrt()).ok()?;
            let (ex, ez) = (
                dx * (ENDS / 1000) / (long / 1000),
                dz * (ENDS / 1000) / (long / 1000),
            );
            let lies =
                [(0, 0), (ex, ez), (-ex, -ez)].map(|(x, z)| Vec3::new(to.x + x, to.y, to.z + z));
            let clear = lies.iter().all(|&p| {
                others.iter().all(|&(o, far)| len(o, p) >= far)
                    && ways
                        .iter()
                        .all(|w| w.far_from(p, ahead) >= mine + LAND + APART)
            });
            let stands = |p: Vec3| town.walk_spot(body, node, p);
            (clear && lies[1..].iter().all(|&p| stands(p).is_some())).then_some(())?;
            let to = stands(to)?;
            let past = |&(o, far): &(Vec3, i64)| to_segment(from, to, o) >= far - ROUNDS;
            (lying.iter().all(past) && town.walks_straight(body, to)).then_some((node, to))
        })
    };
    place(AHEAD).or_else(|| place(0))
}
