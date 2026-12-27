//! #11082: somebody who has nothing to do with a joined build stands where it needs the ground. They are asked aside
//! first, once where they stand, by name, with a place to step to. Only one who is idle is then led there by the world, a
//! step or two, and told why. Whoever holds something, sits, is up on something, is at anything of its own or says that it
//! stays is left alone: the build does without that ground, sooner than it would for something that may move by itself,
//! and says what it goes without. The build's own members are walked by the build ([`Engine::clear_pass`]).
//!
//! Nobody is led off a floor. Whoever stands up on what is taken down is asked by name to come down, and where to. While
//! they stay up there the part they stand on stays, and so do the one that the world does not take because they come down
//! by it, and all that bears these ([`Engine::stays_for`]). The rest is taken out round them.
use super::*;
use sim::ground::scene::{floors_held, stood_on, xform_to};

/// How long somebody stands in a build's way before they are asked aside, µs of world time.
const ASKS: Micros = 5_000_000;
/// How long after that one who is idle and still there is led aside.
const LEADS: Micros = 5_000_000;
/// How long after they were asked the build does without the ground of one who is still there.
const DOES_WITHOUT: Micros = 10_000_000;
/// One not found in the way for this long is in nobody's way any more: a crew that tries another place meanwhile comes
/// back to it sooner.
const LET_GO: Micros = 30_000_000;
/// How far anybody is led at once, µm: a step or two.
const LED_MOST: i64 = 1_500_000;
/// How far from the middle of a build its parts are looked for over somebody, µm.
const BENEATH_FAR: i64 = 10_000_000;

/// Somebody in a build's way.
#[derive(Clone, Copy, Debug)]
struct InWay {
    /// Where they stood when they were found there first.
    stood: Vec3,
    since: Micros,
    /// When they were last found there.
    seen: Micros,
    /// When they were asked, or would have been: whom a member may not see is not named.
    asked: Option<Micros>,
    /// They said that they stay.
    stays: bool,
}

/// Who stands in the way of which build, by build and body. In memory only: after a restart they are asked again.
#[derive(Default)]
pub(in crate::engine) struct AskedAside(BTreeMap<(Id, Id), InWay>);

impl AskedAside {
    /// `body` was asked aside by `build` where it stands, and says that it stays. Whether it was asked.
    pub(in crate::engine) fn stays(&mut self, build: Id, body: Id) -> bool {
        let asked = self.0.get_mut(&(build, body)).filter(|w| w.asked.is_some());
        asked.map(|w| w.stays = true).is_some()
    }

    /// Whether `build` does without the ground that `body` stands on: it had its time to go.
    pub(in crate::engine) fn does_without(&self, build: Id, body: Id, now: Micros) -> bool {
        let had = |w: &InWay| w.asked.is_some_and(|at| now - at >= DOES_WITHOUT);
        self.0
            .get(&(build, body))
            .is_some_and(|w| w.stays || had(w))
    }
}

/// What a build waits for somebody to leave free.
struct Needs {
    /// Who stands there.
    by: Vec<Id>,
    ground: Id,
    /// What they are to be clear of, the one they are in the way of first.
    ways: Vec<Way>,
    /// The member that waits for it, and where to on that ground.
    waiter: Member,
    to: Vec3,
    /// The part it is for, when the crew has one.
    part: Option<Id>,
}

/// The ground that a part takes between the two who walk beside it on `ways`: along the middle of the two, as wide as they
/// walk apart.
fn between(ways: &[Way]) -> Option<Way> {
    let [(a, _), (z, _), ..] = ways else {
        return None;
    };
    let half = |p: Vec3, q: Vec3| Vec3::new((p.x + q.x) / 2, (p.y + q.y) / 2, (p.z + q.z) / 2);
    let way = [half(a[0], z[0]), half(a[1], z[1])];
    let wide = [a, z].into_iter().flatten().map(|p| off_way(*p, way));
    Some((way, wide.max()?))
}

/// Whoever stands on `ground` no further from one of `ways` than one steps clear of it.
fn stand_in(c: &Controller, ground: Id, ways: &[Way]) -> Vec<Id> {
    let near = |id: Id, at: Vec3| {
        let more = class_radius(c, id) * 1000 + STEP_CLEAR_MORE;
        ways.iter().any(|(way, by)| off_way(at, *way) < by + more)
    };
    c.bodies()
        .filter(|m| m.pose.frame.node == ground && near(m.id, m.pose.position))
        .map(|m| m.id)
        .collect()
}

/// Why a part stays in its place for somebody up on the build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stays {
    /// They stand on it.
    StoodOn,
    /// They come down by it.
    WayDown,
    /// It bears one of these.
    Bears,
}

impl Engine {
    /// Asks and leads aside whoever of no part in build `parent` stands where it needs the ground now. `busy`: a body at
    /// something of its own that the runner does not know of.
    pub(super) fn asks_aside(
        &mut self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        (parent, plan): (Id, Id),
        now: Micros,
        busy: &impl Fn(Id, Id) -> bool,
    ) {
        let c = &b.runner.controller;
        let there = |id: Id, w: &InWay| {
            let at = c.body(id).map(|m| m.pose.position);
            // Who said that it stays has said so for as long as it stands there.
            !crate::assembly::moved_off(w.stood, at) && (w.stays || now - w.seen <= LET_GO)
        };
        self.asked_aside
            .0
            .retain(|(build, id), w| *build != parent || there(*id, w));
        let mut all: Vec<Needs> = self.needs_clear(tree, b, parent, now).into_iter().collect();
        let up = self.up_on_it(tree, b, (parent, plan));
        // Nobody who works here pushes them about either: up there a step aside may lead off all they can come down by.
        let said = self.asked_aside.0.iter();
        let said = said.filter(|((build, _), w)| *build == parent && w.stays);
        let put = up.iter().flat_map(|n| n.by.iter().copied());
        let put = put.chain(said.map(|((_, id), _)| *id));
        b.unstuck.ladder.stays_put.extend(put);
        all.extend(up);
        all.extend(self.beneath_it(tree, b, (parent, plan)));
        for (needs, by) in all.iter().flat_map(|n| n.by.iter().map(move |by| (n, *by))) {
            let c = &b.runner.controller;
            let Some(stood) = c.body(by).map(|m| m.pose.position) else {
                continue;
            };
            let seen = self.visible_beside(tree, parent, by);
            let way = (self.asked_aside.0.entry((parent, by))).or_insert(InWay {
                stood,
                since: now,
                seen: now,
                asked: None,
                stays: false,
            });
            way.seen = now;
            let (asked, stays) = (way.asked, way.stays);
            if asked.is_none() && now - way.since >= ASKS {
                way.asked = Some(now);
            }
            if way.asked.is_none() || stays || !seen {
                continue;
            }
            let Some(asked) = asked else {
                let down = self.comes_down_to(tree, b, (parent, plan), by);
                let aside = || Some((needs.ground, self.led_to(tree, b, (plan, by), needs)?));
                let ask = crate::unstick::AsksAside {
                    at: now,
                    waiter: (needs.waiter.body, needs.waiter.intent),
                    by,
                    until: now + LEADS,
                    place: (needs.ground, needs.to),
                    step_to: down.or_else(aside),
                    build: parent,
                };
                self.push(vec![ask.entry()], None);
                continue;
            };
            if now - asked < LEADS || !self.idles(b, (parent, by, needs.ground), busy) {
                continue;
            }
            let Some(to) = self.led_to(tree, b, (plan, by), needs) else {
                continue;
            };
            let crate::bodies::Bodies {
                unstuck,
                runner,
                town,
                ..
            } = &mut *b;
            let step = (needs.waiter.body, needs.waiter.intent);
            let led = unstuck.ladder.lead_aside(runner, town, step, (by, to));
            if let Some((from, to)) = led {
                let what = needs.part.map_or_else(
                    || "it needs the place where you stood".to_owned(),
                    |part| format!("it needs the room for {}", show(part)),
                );
                let why = format!(
                    "{} takes part in {}: {what}",
                    show(needs.waiter.body),
                    show(parent)
                );
                let led =
                    crate::unstick::led_aside(now, step, (by, needs.ground), (from, to), &why);
                self.push(vec![led], None);
            }
        }
    }

    /// What build `parent` waits for that somebody who has nothing to do with it stands on, or in the way to.
    fn needs_clear(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        parent: Id,
        now: Micros,
    ) -> Option<Needs> {
        let c = &b.runner.controller;
        let members = self.activities.everyone(parent)?;
        let outside = |id: &Id| !members.iter().any(|m| m.body == *id) && c.body(*id).is_some();
        let middle = |(way, _): &Way| {
            let [a, z] = *way;
            Vec3::new((a.x + z.x) / 2, (a.y + z.y) / 2, (a.z + z.z) / 2)
        };
        if let Some(crew) = self.crew_at_work(tree, parent) {
            let waiter = self.activities.members(crew)?.first()?.clone();
            let (part, ground, by, mut ways) = (self.waits_for_room(tree, b, crew, now))
                .or_else(|| self.lift_room(tree, c, crew, now))?;
            if (self.asm.as_ref()).is_some_and(|asm| asm.paused_pass(crew).is_some()) {
                ways.splice(0..0, between(&ways));
            }
            let by: Vec<Id> = match by {
                Some(by) => vec![by],
                None => stand_in(c, ground, &ways),
            };
            let by: Vec<Id> = by.into_iter().filter(outside).collect();
            let to = middle(ways.first()?);
            return (!by.is_empty()).then_some(Needs {
                by,
                ground,
                ways,
                waiter,
                to,
                part: Some(part),
            });
        }
        // A place that somebody kept a member off, or stands across the way to: on the ground, or on a floor.
        let off = self.stations_off.get(&parent)?;
        let (s, by) = off.iter().find_map(|s| {
            let by = s.kept.by.filter(|w| !w.member && outside(&w.body))?;
            (!s.kept.due(now)).then_some((s, by.body))
        })?;
        let waiter = members.iter().find(|m| m.body == s.body)?.clone();
        let wide = class_radius(c, s.body) * 1000;
        let there = off.iter().filter(|o| o.node == s.node);
        let mut ways: Vec<Way> = there.map(|o| ([o.at, o.at], wide)).collect();
        if let Some(m) = (c.body(s.body)).filter(|m| m.pose.frame.node == s.node) {
            ways.push(([m.pose.position, s.at], wide));
        }
        ways.insert(0, ([s.at, s.at], wide));
        Some(Needs {
            by: vec![by],
            ground: s.node,
            ways,
            waiter,
            to: s.at,
            part: None,
        })
    }

    /// Whether take-apart `parent` of `plan` is to take away what `body` stands on: a floor of a part in its place.
    fn takes_from_under(&self, tree: &Tree, c: &Controller, of: (Id, Id), body: Id) -> bool {
        let (parent, plan) = of;
        let apart = tree.handle(parent).and_then(|h| tree.node(h));
        apart.is_some_and(|n| self.member_takes_apart(n.kind()))
            && stands(c, body).is_ok_and(|(on, _)| on_build(tree, plan, on))
    }

    /// Whoever of no part in take-apart `parent` stands still up on what it takes down, each where it stands.
    fn up_on_it(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (parent, plan): (Id, Id),
    ) -> Vec<Needs> {
        let c = &b.runner.controller;
        let members = self.activities.everyone(parent).unwrap_or_default();
        let Some(waiter) = members.first() else {
            return Vec::new();
        };
        c.bodies()
            .filter(|m| m.linear == Vec3::ZERO && !members.iter().any(|o| o.body == m.id))
            .filter(|m| self.takes_from_under(tree, c, (parent, plan), m.id))
            .map(|m| Needs {
                by: vec![m.id],
                ground: m.pose.frame.node,
                ways: Vec::new(),
                waiter: waiter.clone(),
                to: m.pose.position,
                part: None,
            })
            .collect()
    }

    /// Whoever of no part in take-apart `parent` stands still on the ground of `plan` under a part that is in its place:
    /// asked out from under it before that comes down.
    fn beneath_it(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (parent, plan): (Id, Id),
    ) -> Vec<Needs> {
        let c = &b.runner.controller;
        let read = || {
            let h = tree.handle(plan)?;
            let site = tree.node(h)?;
            let apart = tree.node(tree.handle(parent)?)?;
            let (at, ground) = (site.place()?.position, site.parent()?);
            let takes = self.member_takes_apart(apart.kind());
            takes.then_some((tree.children(h)?, at, ground, tree.handle(ground)?))
        };
        let members = self.activities.everyone(parent).unwrap_or_default();
        let (Some((parts, at, ground, gh)), Some(waiter)) = (read(), members.first()) else {
            return Vec::new();
        };
        let near: Vec<(Id, Vec3)> = c
            .bodies()
            .filter(|m| m.pose.frame.node == ground && m.linear == Vec3::ZERO)
            .filter(|m| apart(m.pose.position, at) <= BENEATH_FAR)
            .filter(|m| !members.iter().any(|o| o.body == m.id))
            .map(|m| (m.id, m.pose.position))
            .collect();
        if near.is_empty() {
            return Vec::new();
        }
        let part = |h: &replica::tree::Handle| {
            let n = tree.node(*h).filter(|n| n.slot().is_some())?;
            let load = self.loads.get(plain(n.kind().as_str()))?;
            let on = sim::ground::scene::xform_to(tree, *h, gh).ok()?;
            Some((n.id(), middle_of_lay(&own_outline(load, &on)?)))
        };
        let parts: Vec<(Id, Way)> = parts.iter().filter_map(part).collect();
        let beneath = |(id, stood): (Id, Vec3)| {
            let over = |(_, (way, by)): &&(Id, Way)| {
                off_way(stood, *way) < by + class_radius(c, id) * 1000 + STEP_CLEAR_MORE
            };
            let (first, _) = parts.iter().find(over)?;
            Some(Needs {
                by: vec![id],
                ground,
                ways: parts.iter().map(|(_, way)| *way).collect(),
                waiter: waiter.clone(),
                to: stood,
                part: Some(*first),
            })
        };
        near.into_iter().filter_map(beneath).collect()
    }

    /// Whoever of no part in take-apart `activity` stands on `ground` where a part of `load` that is at `at` comes
    /// straight down.
    pub(super) fn stands_beneath(
        &self,
        c: &Controller,
        (activity, ground): (Id, Id),
        load: &Load,
        at: &sim::ground::scene::Xform,
    ) -> Option<Id> {
        let way = middle_of_lay(&own_outline(load, at)?);
        let members = self.activities.everyone(activity).unwrap_or_default();
        (stand_in(c, ground, &[way]).into_iter()).find(|id| !members.iter().any(|m| m.body == *id))
    }

    /// Where `by`, up on what take-apart `parent` takes down, comes down to: the nearest ground it may walk to that is
    /// clear of the build and of its parts, as for a member with no more to do ([`Engine::stand_back`]).
    fn comes_down_to(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (parent, plan): (Id, Id),
        by: Id,
    ) -> Option<(Id, Vec3)> {
        let c = &b.runner.controller;
        if !self.takes_from_under(tree, c, (parent, plan), by) {
            return None;
        }
        let (ground, ways, _) = self.site_ways(tree, plan)?;
        let level = tree.node(tree.handle(plan)?)?.place()?.position.y;
        let at = stands_on(tree, c, ground, by).ok()?;
        let who = [(by, Vec3::new(at.x, level, at.z))];
        let to = stand_apart(c, &b.town, ground, ways, &who);
        Some((ground, *to.get(&by)?))
    }

    /// Whoever of no part in take-apart `activity` stands on a floor of `part` in its place on `ground`, or so close
    /// beside it that it would come up through them: it is taken from under nobody.
    pub(super) fn stands_on_part(
        &self,
        tree: &Tree,
        c: &Controller,
        (activity, part, ground): (Id, Id, Id),
    ) -> Option<Id> {
        let floors = floors_held(tree, part, ground);
        if floors.is_empty() {
            return None;
        }
        let members = self.activities.everyone(activity).unwrap_or_default();
        let floor_of = |on: Id| tree.node(tree.handle(on)?)?.parent();
        // On another floor of the build, right beside this one: the world does not take a part from there either
        // (`edit.would-bury`).
        let beside = |id: Id, on: Id, at: Vec3| {
            let room = (class_radius(c, id) + sim::ground::MARGIN) * 1000;
            let to = xform_to(tree, tree.handle(on)?, tree.handle(ground)?).ok()?;
            Some(on != ground && stood_on(&floors, to.point(at).ok()?, room))
        };
        c.ids()
            .filter(|id| !members.iter().any(|m| m.body == *id))
            .find(|id| {
                c.body(*id).is_some_and(|m| {
                    let (on, at) = (m.pose.frame.node, m.pose.position);
                    floor_of(on) == Some(part) || beside(*id, on, at).unwrap_or(false)
                })
            })
    }

    /// The first of no part in take-apart `activity` who stands up on what it takes down, and where.
    pub(crate) fn up_there(&self, tree: &Tree, c: &Controller, of: (Id, Id)) -> Option<(Id, Vec3)> {
        let members = self.activities.everyone(of.0).unwrap_or_default();
        c.bodies()
            .filter(|m| !members.iter().any(|o| o.body == m.id))
            .find(|m| self.takes_from_under(tree, c, of, m.id))
            .map(|m| (m.id, m.pose.position))
    }

    /// The `filled` places of `plan` whose parts take-apart `activity` leaves for somebody up on it, with what is said of
    /// each: what they stand on, what they come down by, and whatever bears one of these, down to the ground.
    pub(super) fn stays_for(
        &self,
        tree: &Tree,
        c: &Controller,
        (activity, plan, ground): (Id, Id, Id),
        filled: impl Iterator<Item = u64>,
    ) -> BTreeMap<u64, Refusal> {
        let mut out: BTreeMap<u64, (Id, Stays)> = BTreeMap::new();
        let kind = |id: Id| Some(tree.node(tree.handle(id)?)?.kind().clone());
        let (Some(asm), Some(of)) = (self.asm.as_ref(), kind(plan)) else {
            return BTreeMap::new();
        };
        if self.up_there(tree, c, (activity, plan)).is_none() {
            return BTreeMap::new();
        }
        let part = |slot: u64| crate::assembly::in_slot(tree, plan, slot);
        let parts: BTreeMap<u64, Id> = filled.filter_map(|k| Some((k, part(k)?))).collect();
        for (slot, id) in &parts {
            let on = self.stands_on_part(tree, c, (activity, *id, ground));
            let by = || self.takes_left.get(&(plan, *slot))?.up;
            let on = on.map(|who| (who, Stays::StoodOn));
            if let Some(why) = on.or_else(|| Some((by()?.0, Stays::WayDown))) {
                out.insert(*slot, why);
            }
        }
        let bears = |k: &u64, slot: u64| {
            let (over, under) = (parts.get(&slot), parts.get(k));
            let (over, under) = (over.and_then(|p| kind(*p)), under.and_then(|p| kind(*p)));
            (over.zip(under)).is_some_and(|(over, under)| {
                asm.structure().rests_on(over.as_str(), under.as_str())
            })
        };
        let mut next: Vec<u64> = out.keys().copied().collect();
        while let Some(slot) = next.pop() {
            let Some((who, _)) = out.get(&slot).copied() else {
                continue;
            };
            for under in asm.structure().plan_joins(of.as_str(), slot) {
                if bears(&under, slot) && !out.contains_key(&under) {
                    out.insert(under, (who, Stays::Bears));
                    next.push(under);
                }
            }
        }
        let said = |(slot, (who, why)): (u64, (Id, Stays))| {
            let part = show(*parts.get(&slot)?);
            let words = |who| match why {
                Stays::StoodOn => {
                    format!("{part} stays while {who} stands on it. Next, {who} comes down.")
                }
                Stays::WayDown => format!(
                    "{part} stays while {who} is up there, who comes down by it. Next, {who} comes down."
                ),
                Stays::Bears => format!(
                    "{part} stays while {who} is up there: it bears what they stand on or come down by. Next, {who} \
                     comes down."
                ),
            };
            let why = crate::assembly::in_the_way(STOOD_ON, tree, &self.closed, who, words);
            Some((slot, why.refusal))
        };
        out.into_iter().filter_map(said).collect()
    }

    /// The body that keeps crew `crew`, its part in hand, from its next step now, where one does.
    pub(super) fn step_held_by(&self, crew: Id, now: Micros) -> Option<Id> {
        let (_, last, by) = *self.lift_holds.get(&crew)?;
        by.filter(|_| now - last <= super::LIFT_HELD_GAP)
    }

    /// Whether take-apart crew `crew` of build `parent` comes no further with its part in hand past one who had its time
    /// to go: it lays the part down where it stands.
    pub(super) fn lays_it_here(
        &self,
        tree: &Tree,
        c: &Controller,
        (parent, crew): (Id, Id),
        now: Micros,
    ) -> bool {
        self.laying_ways(tree, c, crew, now)
            .is_some_and(|(_, ground, ways)| {
                (stand_in(c, ground, &ways).into_iter())
                    .any(|id| self.asked_aside.does_without(parent, id, now))
            })
    }

    /// Crew `crew`'s lift of its part, held by a body, or its part kept in hand for one it would come down on: the part,
    /// its ground, that body, and the room it takes where it comes down and where its carriers stand.
    fn lift_room(
        &self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        now: Micros,
    ) -> Option<(Id, Id, Option<Id>, Vec<Way>)> {
        let lifts = || {
            self.lift_held_for(crew, now)?;
            self.lift_held_by(crew)
        };
        let by = lifts().or_else(|| self.kept_from(crew)?.first().copied())?;
        let k = self.carries.get(&crew)?;
        let [f, h, ..] = self.activities.members(crew)? else {
            return None;
        };
        let feet = |m: &Member| stands_on(tree, c, k.ground, m.body).ok();
        let (a, z) = (feet(f)?, feet(h)?);
        let mut ways = vec![middle_of_lay(&k.landing(a, z).ok()?)];
        for (m, at) in [(f, a), (h, z)] {
            ways.push(([at, at], class_radius(c, m.body) * 1000));
        }
        Some((k.board, k.ground, Some(by), ways))
    }

    /// Where `by` steps to clear of what `needs` names, a step or two from where it stands: clear of where the parts of
    /// `plan` that are still in their places will lie as well, where such ground is as near.
    fn led_to(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (plan, by): (Id, Id),
        needs: &Needs,
    ) -> Option<Vec3> {
        let c = &b.runner.controller;
        let parts = tree.handle(plan).and_then(|h| tree.children(h));
        let pile = |h: &replica::tree::Handle| {
            let n = tree.node(*h).filter(|n| n.slot().is_some())?;
            let load = self.loads.get(plain(n.kind().as_str()))?;
            let lay = sim::activity::carry::origin(tree, n.id())
                .filter(|o| o.frame.node == needs.ground && o.frame.slot.is_none())?;
            let lies = sim::ground::scene::Xform {
                pos: lay.position,
                rot: lay.orientation,
            };
            Some(middle_of_lay(&own_outline(load, &lies)?))
        };
        let mut wide = needs.ways.clone();
        wide.extend(parts.into_iter().flatten().filter_map(pile));
        // Where the world may lead it now, or else where it may walk by itself.
        let led = |p: Vec3| b.unstuck.ladder.may_lead(&b.runner, &b.town, by, p);
        let walks = |_: Vec3| true;
        let any: [&dyn Fn(Vec3) -> bool; 2] = [&led, &walks];
        any.into_iter().find_map(|may| {
            let to = |ways: &[Way]| {
                step_clear_where(c, &b.town, by, needs.ground, ways, (LED_MOST, may))
            };
            to(&wide).or_else(|| to(&needs.ways))
        })
    }

    /// Whether `body` stands on `ground` with nothing to do and nothing in its hands, for the world to lead it a step.
    /// What the ladder asks of one it steps aside comes on top ([`sim::unstick::Ladder::lead_aside`]).
    fn idles(
        &self,
        b: &crate::bodies::Bodies,
        (build, body, ground): (Id, Id, Id),
        busy: &impl Fn(Id, Id) -> bool,
    ) -> bool {
        let r = &b.runner;
        let upright = r.controller.body(body).is_some_and(|m| {
            m.pose.frame.node == ground && m.pose.frame.slot.is_none() && m.linear == Vec3::ZERO
        }) && (r.controller.input(body))
            .is_some_and(|i| i.stance == sim::controller::Stance::Stand);
        let mut at_work = self.activities.memberships();
        upright
            && b.moving(body).is_none()
            && !b.asking(body)
            && !b.slots.holding_bodies().any(|id| id == body)
            && !busy(build, body)
            && !at_work.any(|(_, _, ms)| ms.iter().any(|m| m.body == body))
    }
}
