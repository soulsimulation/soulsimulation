//! #9142: a loose part that lies on a floor of a build (let down there, or laid there by a creator) is of use from the
//! ground only. Those who carry such a part take it off that floor as one that is seated there is taken out: along its
//! length to whichever side is clear, one of them walking out with it ([`crate::engine::feed_out`]). They set it down where it
//! comes out, and from then on it is a part that lies ready like any other. Here: which parts those are, where the two
//! stand, and what their crew does. Every way is judged by the taking out itself.
use super::carried_aside::{self, Because};
use super::*;
use crate::assembly::{Crew, Stated, Stood};
use crate::bodies::Bodies;
use crate::engine::{feed_out, for_ends, reach_more};
use sim::activity::carry::{Holder, NoLift, yaw_toward};
use sim::ground::scene::{FLOOR, floors_held, stood_on, xform_to};
use std::slice::from_ref;

/// How long the places found for two who fetch a part down serve, µs.
const FOUND_AGAIN: Micros = 10_000_000;
/// How long a crew at its places is refused the part before its place is passed over, µs.
const REFUSED_FOR: Micros = 10_000_000;
/// How high over the ground of its plan a part lies that lies on a floor of the build, at the least, µm: what is lower is
/// lifted from the ground.
const ABOVE: i64 = 500_000;

/// How long a part on its way off a floor may stand still before it is let down there, µs.
const STOPPED: Micros = 10_000_000;
/// How long two who stopped with a part on its way off a floor are not asked for it again, µs.
const LEFT_FOR: Micros = 600_000_000;

/// How long after a member was asked off the floors of a build it is asked again, µs.
const OFF_AGAIN: Micros = 10_000_000;

/// What a build can do next about a part that stays up there.
const ANOTHER: &str = "; next: another such part is brought, or its sides are cleared";

/// The loose things that hang on the floors of the parts seated in `plan`.
pub(in crate::engine) fn on_floors(tree: &Tree, plan: Id) -> Vec<replica::tree::Handle> {
    let of = |h: replica::tree::Handle| tree.children(h).unwrap_or(&[]).iter().copied();
    let node = |h: &replica::tree::Handle| tree.node(*h);
    (tree.handle(plan).into_iter().flat_map(of))
        .filter(|h| node(h).is_some_and(|n| n.slot().is_some()))
        .flat_map(of)
        .filter(|h| node(h).is_some_and(|n| plain(n.kind().as_str()) == FLOOR))
        .flat_map(of)
        .filter(|h| node(h).is_some_and(|n| n.slot().is_none()))
        .collect()
}

/// Whether loose `part` lies on a floor of the build at `plan`, whose ground is `ground`: hung on that floor, or on the
/// ground's own node as high as a floor there (as a carry lets its part down).
pub(crate) fn lies_above(tree: &Tree, part: Id, (plan, ground): (Id, Id)) -> bool {
    let node = |id: Id| tree.node(tree.handle(id)?);
    let Some(n) = node(part).filter(|n| n.slot().is_none()) else {
        return false;
    };
    match (n.parent(), n.place(), node(plan).and_then(|p| p.place())) {
        (Some(on), Some(at), Some(stands)) if on == ground => {
            if at.position.y < stands.position.y.saturating_add(ABOVE) {
                return false;
            }
            let seated = tree.handle(plan).and_then(|h| tree.children(h));
            let mut seated = (seated.unwrap_or(&[]).iter())
                .filter_map(|h| tree.node(*h))
                .filter(|n| n.slot().is_some());
            seated.any(|n| stood_on(&floors_held(tree, n.id(), ground), at.position, 0))
        }
        (Some(on), ..) => on_build(tree, plan, on),
        _ => false,
    }
}

/// Who is up on the build at `plan`, whose ground is `ground`, as high as the floors that its seated `part` holds, or
/// higher: they would lose that floor, or their way down. One on a ladder or a stair counts where its way there begins
/// or ends. Of a part with a way up and no floor, everybody up there. Nobody for any other part.
pub(in crate::engine) fn up_there(
    tree: &Tree,
    c: &Controller,
    (plan, ground): (Id, Id),
    part: Id,
) -> Vec<Id> {
    let held = |id| floors_held(tree, id, ground);
    let level = held(part).iter().map(|f| f.y).min();
    let climbed = || {
        let kids = tree.handle(part).and_then(|h| tree.children(h));
        let mut kids = kids.unwrap_or(&[]).iter().filter_map(|h| tree.node(*h));
        kids.any(|n| n.fields().contains_key(&sim::links::F_STAIRS))
    };
    let Some(level) = level.or_else(|| climbed().then_some(i64::MIN)) else {
        return Vec::new();
    };
    let level = level.saturating_sub(sim::ground::STEP * 1000);
    let seated = tree.handle(plan).and_then(|h| tree.children(h));
    let floors: Vec<_> = (seated.unwrap_or(&[]).iter())
        .filter_map(|h| tree.node(*h))
        .filter(|n| n.slot().is_some())
        .flat_map(|n| held(n.id()))
        .filter(|f| f.y >= level)
        .collect();
    let up = |id: &Id| {
        let Some((m, room)) = c.body(*id).map(|m| (m, class_radius(c, *id) * 1000)) else {
            return false;
        };
        let (from, to) = (tree.handle(m.pose.frame.node), tree.handle(ground));
        let Some(x) = from.zip(to).and_then(|(f, g)| xform_to(tree, f, g).ok()) else {
            return false;
        };
        let way = c.track_line(*id).unwrap_or(&[]).iter().copied();
        (feet(m).into_iter().chain(way))
            .filter_map(|p| x.point(p).ok())
            .any(|p| stood_on(&floors, p, room))
    };
    c.ids().filter(up).collect()
}

/// The middle, on the plan of `ground`, of the floor of the build at `plan` that what lies at `at` there lies on.
pub(in crate::engine) fn middle_of_floor(
    tree: &Tree,
    (plan, ground): (Id, Id),
    at: Vec3,
) -> Option<[i64; 2]> {
    let seated = tree.children(tree.handle(plan)?)?.iter();
    let mut seated = (seated.filter_map(|h| tree.node(*h))).filter(|n| n.slot().is_some());
    seated.find_map(|n| {
        let mut floors = floors_held(tree, n.id(), ground).into_iter();
        let floor = floors.find(|f| stood_on(from_ref(f), at, 0))?;
        let middle = |k: usize| {
            let of = || floor.ring.iter().map(|p| p[k]);
            Some((of().min()? + of().max()?) / 2)
        };
        Some([middle(0)?, middle(1)?])
    })
}

/// Where two stand to fetch a part down, found while it lay at `pose` in a build of `built` parts, or why nowhere.
struct Found {
    pose: (Vec3, Quat),
    built: usize,
    made: Micros,
    places: R<[Vec3; 2]>,
}

/// What is known of the parts that are to be fetched down.
#[derive(Default)]
pub(in crate::engine) struct Fetches {
    /// By part and who, front and back.
    found: std::sync::Mutex<BTreeMap<(Id, [Id; 2]), Found>>,
    /// The crews that took one off its floor, and are to set it down.
    took: BTreeSet<Id>,
    /// The crews that are refused it: since when, and why.
    refused: BTreeMap<Id, (Micros, Refusal)>,
    /// Whom the build sent down from its floors for a part that lies there.
    down: BTreeSet<(Id, Id)>,
    /// Whom the build asked off its floors before one of them is taken, and when last.
    off: BTreeMap<Id, Micros>,
    /// Where the part of each crew on its way off a floor is, and since when it is there.
    way: BTreeMap<Id, ((Vec3, Quat), Micros)>,
    /// The two who stopped with a part on that way, and when.
    left: BTreeMap<(Id, [Id; 2]), Micros>,
}

impl Fetches {
    /// Forgets the crews that `are` no more, and what was found long ago.
    pub(super) fn retain(&mut self, are: impl Fn(&Id) -> bool, now: Micros) {
        self.took.retain(|crew| are(crew));
        self.refused.retain(|crew, _| are(crew));
        self.left.retain(|_, at| now - *at < LEFT_FOR);
        self.off.retain(|_, at| now - *at < OFF_AGAIN);
        if let Ok(found) = self.found.get_mut() {
            found.retain(|_, f| now - f.made < 6 * FOUND_AGAIN);
            self.down
                .retain(|(part, _)| found.keys().any(|k| k.0 == *part));
        }
    }

    pub(super) fn took(&self, crew: Id) -> bool {
        self.took.contains(&crew)
    }

    /// Why `crew` is given up at the part it is to fetch down, when it has been refused it for [`REFUSED_FOR`].
    pub(super) fn gives_up(&mut self, crew: Id, now: Micros) -> Option<Refusal> {
        let (since, _) = self.refused.get(&crew)?;
        let long = now - since >= REFUSED_FOR;
        long.then(|| self.refused.remove(&crew))?.map(|r| r.1)
    }

    /// Whether `body` is now sent down for `part` for the first time.
    pub(super) fn sent_down(&mut self, part: Id, body: Id) -> bool {
        self.down.insert((part, body))
    }

    /// Whether `body` is now to be asked off the floors of its build: not again for [`OFF_AGAIN`].
    pub(super) fn asked_off(&mut self, body: Id, now: Micros) -> bool {
        let due = self.off.get(&body).is_none_or(|at| now - *at >= OFF_AGAIN);
        if due {
            self.off.insert(body, now);
        }
        due
    }
}

impl Engine {
    /// Where `hands`, the front first, stand on `ground` to take `part` off the floor of the build at `plan` that it lies
    /// on, for a crew of the kind of `build`. None while it is still to be looked for: one look in a pass
    /// ([`super::super::hand_up::Plans`]).
    pub(super) fn fetch_places(
        &self,
        tree: &Tree,
        (b, now): (&Bodies, Micros),
        (build, plan, ground): (Id, Id, Id),
        part: Id,
        hands: &[&Member],
    ) -> R<Option<Stations>> {
        let unread = || refusal("part-nowhere", show(part));
        let [front, back] = hands else {
            let many = format!(
                "{} lies on a floor of this build and is carried by {}, and only two take a part down from there; next: \
                 another such part is brought",
                show(part),
                hands.len()
            );
            return Err(refusal("member.part-by-more", many));
        };
        let gh = tree.handle(ground).ok_or_else(unread)?;
        let ph = tree.handle(part).ok_or_else(unread)?;
        let x = xform_to(tree, ph, gh).map_err(|_| unread())?;
        let pose = (x.pos, x.rot);
        let built = (tree.handle(plan).and_then(|h| tree.children(h))).map_or(0, <[_]>::len);
        let who = [front.body, back.body];
        // Those two had it on its way and it stood still: others of the build may bring it out.
        if self.fetches.left.contains_key(&(part, in_order(who))) {
            self.hand_up_plans.takes_more();
            let [a, b] = who.map(|m| seen_as(tree, &self.closed, m));
            let why = format!(
                "{} lies on a floor of this build; {a} and {b} came to a stop with it on its way out and are not asked \
                 for it again for {} minutes; next: another member joins, or another such part is brought",
                show(part),
                LEFT_FOR / 60_000_000
            );
            return Err(refusal("member.part-above", why));
        }
        let mut found = self.fetches.found.lock().map_err(|_| unread())?;
        let old = found.get(&(part, who));
        let old = old.filter(|f| f.pose == pose && f.built == built);
        let old = match old {
            Some(f) if now - f.made < FOUND_AGAIN => f.places.clone(),
            old => {
                if self.hand_up_plans.turn(plan) {
                    let places = self.finds_fetch(tree, b, (build, plan, ground), part, who);
                    let made = now;
                    let kept = Found {
                        pose,
                        built,
                        made,
                        places: places.clone(),
                    };
                    found.insert((part, who), kept);
                    places
                } else if let Some(f) = old {
                    f.places.clone()
                } else {
                    self.hand_up_plans.puts_off();
                    return Ok(None);
                }
            }
        };
        // Where these two have no way with it, others of the build may.
        if old.is_err() {
            self.hand_up_plans.takes_more();
        }
        let middle = x.point(Vec3::ZERO).map_err(|_| unread())?;
        let faces = |p: Vec3| Ok((ground, p, yaw_toward([middle.x - p.x, middle.z - p.z])?));
        old?.into_iter().map(faces).collect::<R<_>>().map(Some)
    }

    /// The places of [`Engine::fetch_places`], looked for: the taking out tells one of the two at a time where to stand.
    fn finds_fetch(
        &self,
        tree: &Tree,
        b: &Bodies,
        (build, plan, ground): (Id, Id, Id),
        part: Id,
        [front, back]: [Id; 2],
    ) -> R<[Vec3; 2]> {
        let c = &b.runner.controller;
        let unread = || refusal("part-nowhere", show(part));
        let node = |id: Id| tree.node(tree.handle(id)?);
        let level = (node(plan).and_then(|n| n.place())).ok_or_else(unread)?;
        let level = level.position.y;
        let thing = node(part).ok_or_else(unread)?;
        let kind = plain(thing.kind().as_str());
        let load: &Load = self.loads.get(kind).ok_or_else(unread)?;
        let load = for_ends(*load, c, front, back)?;
        let grips = self.grips.get(kind).ok_or_else(unread)?;
        let asm = self.asm.as_ref().ok_or_else(unread)?;
        let reach = b.slots.shared_reach(&[front, back]);
        let stood = |body: Id, feet: Vec3| Stood {
            body,
            feet,
            reach: b.slots.reach_of(body),
            more: reach_more(c, body),
        };
        let take = |(f, k): (Vec3, Vec3)| {
            let crew = Crew {
                grips,
                load: &load,
                front: stood(front, f),
                back: stood(back, k),
                sides: &[],
            };
            let acts = &self.activities;
            asm.take_check(
                tree,
                acts,
                build,
                part,
                (f, k),
                ground,
                true,
                reach,
                Some(&crew),
            )
        };
        let x = xform_to(
            tree,
            tree.handle(part).ok_or_else(unread)?,
            tree.handle(ground).ok_or_else(unread)?,
        );
        let at = x.map_err(|_| unread())?.pos;
        // From wherever: the first told is told by the nearest way out, and with it in place the other by the same one.
        let mut feet = [front, back].map(|m| match stands(c, m) {
            Ok((on, p)) if on == ground => p,
            _ => Vec3::new(at.x, level, at.z),
        });
        for _ in 0..4 {
            let ends = [(front, feet[0]), (back, feet[1])];
            let loads = &self.loads;
            let got = feed_out(
                tree,
                loads,
                c,
                &b.town,
                (ground, Some(plan)),
                part,
                &load,
                ends,
                &take,
            );
            match got {
                Ok(Some(_)) => return Ok(feet),
                Err((Some(NoLift::OffGrip(o)), ..)) => {
                    let k = usize::from(o.who != Holder::Front);
                    feet[k] = Vec3::new(o.to[0], level, o.to[1]);
                }
                Err((_, why, _)) => return Err(stays_up(part, &why)),
                Ok(None) => break,
            }
        }
        Err(stays_up(part, "no way along its length is clear"))
    }

    /// `crew` stands where it takes `stock` off the floor of a build that it lies on, and does.
    pub(super) fn fetches_down(
        &mut self,
        tree: &Tree,
        b: &mut Bodies,
        (crew, stock): (Id, Id),
        now: Micros,
    ) -> R<()> {
        let hands: Vec<Member> = self.activities.members(crew).unwrap_or_default().to_vec();
        let mut first = None;
        for m in &hands {
            let part = BTreeMap::from([(1, stock.to_value())]);
            let a = at_member(m, crew, Verb::Unseat, part);
            let c = &mut b.runner.controller;
            match self.act(tree, c, &mut b.slots, &b.town, &a, now) {
                Ok(()) => {
                    self.fetches.refused.remove(&crew);
                    self.fetches.took.insert(crew);
                    return Ok(());
                }
                Err(why) => first.get_or_insert(why),
            };
        }
        // What they could do next by themselves is not for a crew of a build: that is let go by the build.
        let lies = |why: Refusal| {
            let at = why.detail.find("; next: ").unwrap_or(why.detail.len());
            refusal(why.name, format!("{}{ANOTHER}", &why.detail[..at]))
        };
        let first = first.map(lies);
        let why = first.unwrap_or_else(|| refusal("member.work-changed", show(crew)));
        let since = self.fetches.refused.get(&crew).map_or(now, |r| r.0);
        self.fetches.refused.insert(crew, (since, why.clone()));
        Err(why)
    }

    /// A part on its way off a floor whose crew is no longer whole, or that stands still for [`STOPPED`], comes down
    /// where it is, and nobody holds it any more.
    pub(in crate::engine) fn fetches_end(&mut self, tree: &mut Tree, c: &Controller, now: Micros) {
        let Some(asm) = self.asm.as_ref() else {
            return;
        };
        let on = (self.fetches.took.iter())
            .filter_map(|crew| asm.on_way_back(*crew).map(|(part, at)| (*crew, part, at)))
            .collect::<Vec<_>>();
        self.fetches
            .way
            .retain(|crew, _| on.iter().any(|o| o.0 == *crew));
        for (crew, part, at) in on {
            let seen = self.fetches.way.entry(crew).or_insert((at, now));
            if seen.0 != at {
                *seen = (at, now);
            }
            let stopped = now - seen.1 >= STOPPED;
            let hands = self.activities.members(crew).unwrap_or_default();
            let whole = match hands {
                [a, b] => Some([a.body, b.body]).filter(|w| w.iter().all(|h| c.body(*h).is_some())),
                _ => None,
            };
            match whole {
                Some(_) if !stopped => continue,
                Some(who) => {
                    self.fetches.left.insert((part, in_order(who)), now);
                }
                None => {}
            }
            self.fetches.way.remove(&crew);
            self.way_let_down(tree, c, crew, now);
        }
    }

    /// `crew` has in its hands what it took off a floor, and sets it down where it came out.
    pub(super) fn lays_fetched(
        &mut self,
        tree: &Tree,
        b: &mut Bodies,
        (parent, crew): (Id, Id),
        now: Micros,
    ) -> R<()> {
        let gone = || refusal("member.work-changed", show(crew));
        let m = self.activities.members(crew).and_then(|m| m.first());
        let a = at_member(m.ok_or_else(gone)?, crew, Verb::SetDown, BTreeMap::new());
        let c = &mut b.runner.controller;
        let left = self.may_leave(tree, c, crew, now);
        let done = left.and_then(|()| self.act(tree, c, &mut b.slots, &b.town, &a, now));
        // Over somebody, or where it would tip, it is carried aside and set down there.
        if let Err(r) = &done
            && carried_aside::rests_elsewhere(r)
        {
            let why = Stated {
                refusal: r.clone(),
                tested: None,
            };
            let cause = Because::Refused(carried_aside::goes_by(r));
            self.looks_aside(tree, b, (parent, crew), (why, None), cause, now);
        }
        done
    }
}

/// Two bodies, whoever of them is in front.
fn in_order([a, b]: [Id; 2]) -> [Id; 2] {
    if b < a { [b, a] } else { [a, b] }
}

/// Why a part stays where it lies on a floor of a build.
fn stays_up(part: Id, why: &str) -> Refusal {
    let part = show(part);
    let why = why.split("; next: ").next().unwrap_or(why);
    let said = format!(
        "{part} lies on a floor of this build and cannot be taken down from there ({why}){ANOTHER}"
    );
    refusal("member.part-above", said)
}
