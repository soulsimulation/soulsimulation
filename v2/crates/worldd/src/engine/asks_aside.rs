//! #11082: somebody who has nothing to do with a joined build stands where it needs the ground. They are asked aside
//! first, once where they stand, by name, with a place to step to. They have a minute to answer. The first
//! thing their agent does meanwhile shows that somebody is there, and gives them the minute once more; only the answer or
//! going gives them longer. One who is idle after it is led there by the world, a step or two where such ground is clear and
//! some metres where it isn't ([`LED_FAR`], [`LED_PAST`]), and told why. So is one who sits or lies there on the ground: it
//! walks. Whoever is at something, or holds something by a claim or with others (a load, a rope, a hand), has
//! [`FINISHES`] for that and is asked once more, to finish it or to let go. With no answer to that either, an act of its
//! own ends as if it had stopped it, and it is led; nobody is taken from what it holds or from others. Whoever says that
//! it stays, or is asleep, is left alone. What one only has in its hand, a mug say, goes with it.
//! Meanwhile the build does without that ground, sooner than it would for something that may move by itself, and says
//! what it goes without. The build's own members are walked by the build ([`Engine::clear_pass`]).
//!
//! Whoever stands up on what is taken down is asked by name to come down, and where to. Who does not answer walks
//! down there after the same minute, as on an order of its own ([`crate::bodies::Bodies::lead_off`]). Whatever their agent
//! does but speak ends that walk; with no answer they are led on once they are idle again. While they are up there the
//! part they stand on stays, and so do the one that the world does not take because they come down by it, and all that
//! bears these ([`Engine::stays_for`]). The rest is taken out round them, and the builders walk past one who stays
//! ([`sim::host::Runner::staying`]).
use super::*;
use sim::ground::scene::{floors_held, stood_on, xform_to};

/// How long somebody stands in a build's way before they are asked aside, µs of world time.
const ASKS: Micros = 5_000_000;
/// How long one who is asked has to answer before it is led off when it is idle and still there: an agent has to be woken,
/// to think and to act. Counted anew once, from the first thing its agent does after the asking.
const LEADS: Micros = 60_000_000;
/// How long one who is at something is let be, µs of world time, before it is asked to finish that.
const FINISHES: Micros = 180_000_000;
/// How long a question that nobody waits on any more still counts, µs of world time: whoever is in the way again later is
/// asked anew, for what is needed then.
const LAPSES: Micros = 180_000_000;
/// How far one on the ground goes for it to have gone, µm: a shift of its feet is none.
const GOES: i64 = 500_000;
/// How long after they were asked the build does without the ground of one who is still there.
const DOES_WITHOUT: Micros = 10_000_000;
/// One that was not asked yet and is not found in the way for this long is in nobody's way any more: a crew that tries
/// another place meanwhile comes back to it sooner.
const LET_GO: Micros = 30_000_000;
/// How far anybody is led where ground that near is clear, µm: a step or two.
const LED_MOST: i64 = 1_500_000;
/// How far where a build goes up or nothing as near is clear of it, µm: as far as one who leaves a build steps clear.
const LED_FAR: i64 = STEP_CLEAR_MOST;
/// The same where it goes past the whole site of a build that goes up, µm.
const LED_PAST: i64 = 12_000_000;
/// How far from the middle of a build its parts are looked for over somebody, µm.
const BENEATH_FAR: i64 = 10_000_000;

/// What somebody in a build's way is at, as the world sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum At {
    /// Nothing: it stands, sits or lies there on the ground, and may be led.
    Nothing,
    /// An act of its own that nobody else has a part in.
    ItsOwn,
    /// It holds something, or is at something with others: it is taken from neither.
    Held,
    /// On its way, or asleep: it is asked nothing more.
    Away,
}

/// Somebody in a build's way.
#[derive(Clone, Debug)]
struct InWay {
    /// Up on what is taken down: they are there until they are on `ground`.
    up: bool,
    /// What the build stands on: the open ground, or a floor of something.
    ground: Id,
    /// Where they stand, on which floor: read again once the world has moved them, which is no going of their own.
    stood: Option<(Id, Vec3)>,
    since: Micros,
    /// When they were last found there.
    seen: Micros,
    /// When they were asked, or would have been: whom a member may not see is not named.
    asked: Option<Micros>,
    /// When their agent did anything first after that.
    heard: Option<Micros>,
    /// They were told, and where to go when there was a place to name.
    told: bool,
    to: Option<(Id, Vec3)>,
    /// What they are at.
    at: At,
    /// An act of theirs runs, one that goes on until they stop it as well.
    acts: bool,
    /// They sit, kneel or lie by an act of their own.
    down: bool,
    /// When they were asked to finish what they are at.
    finish: Option<Micros>,
    /// They answered nothing to that, and are still at something with others.
    keeps: bool,
    /// They are in another build, which walks its own idle members clear of this one's crew ([`Engine::crossed_passage`]):
    /// they are waited for as long as a thing is, and what this one says of them stays as it was tested.
    elsewhere: bool,
    /// When they were to be led off last.
    led: Option<Micros>,
    /// They said that they stay.
    stays: bool,
    /// What the build needed of them last.
    needs: Option<Needs>,
}

impl InWay {
    /// Whether `body` is there still, `now`.
    fn is_there(&mut self, b: &crate::bodies::Bodies, body: Id, now: Micros) -> bool {
        let c = &b.runner.controller;
        let Some(m) = c.body(body) else {
            return false;
        };
        let asked = self.finish.or(self.asked);
        self.heard = (self.heard).or_else(|| {
            b.last_acted(body)
                .filter(|at| asked.is_some_and(|asked| *at > asked))
        });
        if b.leads_off(body) {
            self.stood = None;
            return true;
        }
        // On its way by itself: it may still say that it stays.
        if b.moving(body).is_some() || c.crossing(body).is_some() {
            return self.told;
        }
        if c.carried(body) {
            self.stood = None;
            return true;
        }
        let (node, at) = (m.pose.frame.node, m.pose.position);
        let (on, stood) = *self.stood.get_or_insert((node, at));
        let seen = now - self.seen <= LET_GO;
        if asked.is_none() {
            return seen && !crate::assembly::moved_off(stood, Some(at));
        }
        if self.up {
            let left = self.stays && (on != node || apart(stood, at) >= GOES);
            return node != self.ground && !left;
        }
        // On another floor, where it was sent, or away from where it stays, it is asked anew. In the way elsewhere it was
        // asked already.
        if on != node || apart(stood, at) < GOES {
            return on == node && (self.stays || now - self.seen <= LAPSES);
        }
        self.stood = Some((node, at));
        let sent = (self.to).is_some_and(|(on, to)| on == node && apart(to, at) < GOES);
        seen && !sent && !self.stays
    }

    /// Whether they are waited for no more: they said that they stay, or are at something that they aren't taken from.
    fn remains(&self) -> bool {
        self.stays || self.keeps
    }
}

/// Who stands in the way of which build, by build and body; and who of those the runner lets nobody move because they said
/// that they stay; and whom a build with no crew at work finds in its way as it chooses its next part; and whose act ends
/// now. In memory only: after a restart they are asked again.
#[derive(Default)]
pub(in crate::engine) struct AskedAside(
    BTreeMap<(Id, Id), InWay>,
    BTreeSet<Id>,
    BTreeMap<Id, Id>,
    BTreeSet<Id>,
    /// #11635: by build, the part it needed room for last, and whom it found in the way of that one, each where it stood
    /// when it was found there first.
    BTreeMap<Id, (Id, BTreeMap<Id, Vec3>)>,
);

impl AskedAside {
    /// `build` has no crew at work and finds no part to begin with for `who`, or it is not so any more.
    pub(in crate::engine) fn chooses_past(&mut self, build: Id, who: Option<Id>) {
        match who {
            Some(who) => self.2.insert(build, who),
            None => self.2.remove(&build),
        };
    }

    /// The place of `part` is passed over: whom `build` found in its way, each where it stood then (#11635). They are told
    /// once: at the next lift only who is in its way then counts.
    pub(in crate::engine) fn take_found(&mut self, build: Id, part: Id) -> BTreeMap<Id, Vec3> {
        let found = self.4.remove(&build).filter(|(of, _)| *of == part);
        found.map(|(_, who)| who).unwrap_or_default()
    }

    /// `build` finds `body`, who stands `at`, in the way of `part`, which its crew holds (#11635).
    fn found(&mut self, (build, part): (Id, Id), body: Id, at: Vec3) {
        let (of, who) = (self.4.entry(build)).or_insert_with(|| (part, BTreeMap::new()));
        if *of != part {
            (*of, *who) = (part, BTreeMap::new());
        }
        who.entry(body).or_insert(at);
    }

    /// `body` was asked aside by `build` where it stands, and says that it stays: there, or where it comes to stand when
    /// that is on its way. Whether it was asked.
    pub(in crate::engine) fn stays(&mut self, build: Id, body: Id) -> bool {
        let asked = self.0.get_mut(&(build, body)).filter(|w| w.asked.is_some());
        asked.map(|w| (w.stays, w.stood) = (true, None)).is_some()
    }

    /// A new pass over the builds: who said that it stays says so again in it, for as long as it stands there. Whoever
    /// stays by an order of its own goes on.
    pub(in crate::engine) fn next_pass(&mut self, runner: &mut sim::host::Runner) {
        for who in std::mem::take(&mut self.1) {
            runner.staying.remove(&who);
        }
    }

    /// Only for the builds that `are` still there.
    pub(in crate::engine) fn retain(&mut self, are: impl Fn(&Id) -> bool) {
        self.0.retain(|(build, _), _| are(build));
        self.2.retain(|build, _| are(build));
        self.4.retain(|build, _| are(build));
    }

    /// What `build` says of `body`, which it names `who`, besides that it is in its way: that it was asked, and how long
    /// it is waited for. Nothing of one that was not told.
    pub(in crate::engine) fn told(&self, build: Id, body: Id, who: &str) -> String {
        let way = self.0.get(&(build, body));
        let Some(w) = way.filter(|w| w.told && (w.stays || !w.elsewhere)) else {
            return String::new();
        };
        match (w.at, w.finish.is_some()) {
            _ if w.stays => format!(" {who} says that it stays."),
            _ if w.keeps => {
                format!(
                    " {who} was asked twice to make room, and is still at something with others."
                )
            }
            (At::Nothing, _) if w.to.is_some() => format!(
                " {who} was asked to make room and has a minute to answer; with no answer the world leads it off."
            ),
            (At::ItsOwn, true) => format!(
                " {who} was asked twice to make room; with no answer for a minute the world ends what it is at and \
                 leads it off."
            ),
            (At::ItsOwn | At::Held, false) => format!(
                " {who} was asked to make room, and has three minutes to finish what it is at."
            ),
            _ => format!(" {who} was asked to make room."),
        }
    }

    /// Whether `build` does without the ground that `body` stands on: it had its time to go.
    pub(in crate::engine) fn does_without(&self, build: Id, body: Id, now: Micros) -> bool {
        let had = |w: &InWay| !w.elsewhere && w.asked.is_some_and(|at| now - at >= DOES_WITHOUT);
        self.0
            .get(&(build, body))
            .is_some_and(|w| w.stays || had(w))
    }

    /// Whether `body` keeps its place in the way of `build`: it said so, or it had its whole time to answer and is still
    /// there, at something that is not broken off.
    pub(in crate::engine) fn keeps_there(&self, build: Id, body: Id, now: Micros) -> bool {
        let had = |w: &InWay| (w.heard.or(w.asked)).is_some_and(|at| now - at >= LEADS);
        self.0
            .get(&(build, body))
            .is_some_and(|w| w.stays || had(w))
    }

    /// Whether `body` stays in the way of `build` for as long as it likes, and is waited for no more
    /// ([`InWay::remains`]): nobody who is only busy for now.
    pub(in crate::engine) fn remains_there(&self, build: Id, body: Id) -> bool {
        (self.0.get(&(build, body))).is_some_and(InWay::remains)
    }
}

/// What a build waits for somebody to leave free.
#[derive(Clone, Debug)]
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

/// Whether `body` stands up on what is in its place in `plan`.
fn up_on(tree: &Tree, c: &Controller, plan: Id, body: Id) -> bool {
    stands(c, body).is_ok_and(|(on, _)| on_build(tree, plan, on))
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
    /// They keep the only place that it is handed down from.
    Blocks,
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
        self.asked_aside
            .0
            .retain(|(build, id), w| *build != parent || w.is_there(b, *id, now));
        if crate::l21_mut("noask") {
            return;
        }
        // Who said that it stays is moved for nobody's walk either, and the builders walk past it.
        let said = self.asked_aside.0.iter();
        let said =
            said.filter(|((build, id), w)| *build == parent && w.stays && b.moving(*id).is_none());
        let stay: Vec<Id> = said.map(|((_, id), _)| *id).collect();
        for ((build, who), w) in &self.asked_aside.0 {
            if let Some(asm) = self
                .asm
                .as_mut()
                .filter(|_| *build == parent && w.remains())
            {
                asm.passed_for_one_who_stays(plan, *who);
            }
        }
        for who in stay {
            if b.runner.staying.insert(who) {
                self.asked_aside.1.insert(who);
                // The place its last walk was granted is free: where it stands it keeps the room that anybody does.
                if !b.runner.running(who) {
                    b.runner.end_order(who);
                }
            }
        }
        let mut all: Vec<Needs> = self.needs_clear(tree, b, parent, now).into_iter().collect();
        all.extend(self.up_on_it(tree, b, (parent, plan)));
        all.extend(self.beneath_it(tree, b, (parent, plan)));
        // While a place is passed over for them it is still what the build needs of them, with no crew before it.
        let last = self.asked_aside.0.iter();
        let last = last.filter(|((build, id), w)| {
            let over = |asm: &crate::assembly::Assembly| asm.skipped_for_body(plan, *id);
            let there = || all.iter().any(|n| n.by.contains(id));
            *build == parent && !w.up && !there() && self.asm.as_ref().is_some_and(over)
        });
        let last: Vec<Needs> = last.filter_map(|(_, w)| w.needs.clone()).collect();
        let ours = self.activities.everyone(parent).unwrap_or_default();
        let last = last.into_iter();
        all.extend(last.filter(|n| ours.iter().any(|m| m.body == n.waiter.body)));
        let stands = (tree.handle(plan).and_then(|h| tree.node(h))).and_then(|n| n.parent());
        let Some(ground) = stands else {
            return;
        };
        for (needs, by) in all.iter().flat_map(|n| n.by.iter().map(move |by| (n, *by))) {
            let c = &b.runner.controller;
            // One on its way already is asked nothing.
            if c.body(by).is_none() || b.moving(by).is_some() || c.crossing(by).is_some() {
                continue;
            }
            if let Some(part) = needs.part
                && self.carries.values().any(|k| k.board == part)
                && let Some(at) = stands_at(tree, &self.entries, c, by, now)
            {
                self.asked_aside.found((parent, part), by, at);
            }
            let up = self.takes_from_under(tree, c, (parent, plan), by);
            let seen = self.visible_beside(tree, parent, by);
            let elsewhere = (self.activities.memberships())
                .filter(|(id, kind, _)| *id != parent && self.member_mode(kind) == Some("assembly"))
                .any(|(_, _, ms)| ms.iter().any(|m| m.body == by));
            let way = (self.asked_aside.0.entry((parent, by))).or_insert(InWay {
                up,
                ground,
                stood: None,
                since: now,
                seen: now,
                asked: None,
                heard: None,
                told: false,
                to: None,
                at: At::Away,
                acts: false,
                down: false,
                finish: None,
                keeps: false,
                elsewhere,
                led: None,
                stays: false,
                needs: None,
            });
            (way.seen, way.elsewhere) = (now, elsewhere);
            way.needs = Some(Needs {
                by: vec![by],
                ..needs.clone()
            });
            let (asked, told, stays, down) = (way.asked, way.told, way.stays, way.down);
            if asked.is_none() && now - way.since >= ASKS {
                way.asked = Some(now);
            }
            if way.asked.is_none() || stays || !seen {
                continue;
            }
            let at = self.is_at(b, (parent, by, needs.ground), busy);
            let asks = |step_to: Option<(Id, Vec3)>, again: bool| crate::unstick::AsksAside {
                at: now,
                waiter: (needs.waiter.body, needs.waiter.intent),
                by,
                until: now + LEADS,
                place: (needs.ground, needs.to),
                step_to,
                build: parent,
                again,
            };
            // One who couldn't be seen until now has not been asked yet: its minute begins with the question.
            let Some(asked) = asked.filter(|_| told) else {
                let down = self.comes_down_to(tree, b, (parent, plan), by);
                let aside = || {
                    Some((
                        needs.ground,
                        self.led_to(tree, b, (parent, plan, by), needs)?,
                    ))
                };
                let step_to = down.or_else(aside);
                if let Some(way) = self.asked_aside.0.get_mut(&(parent, by)) {
                    (way.asked, way.heard) = (Some(now), None);
                    (way.told, way.to, way.at) = (true, step_to, at);
                }
                self.push(vec![asks(step_to, false).entry()], None);
                continue;
            };
            let Some(way) = self.asked_aside.0.get_mut(&(parent, by)) else {
                continue;
            };
            way.at = at;
            let had = now - way.heard.or(way.finish).unwrap_or(asked) >= LEADS;
            // At something still: it is asked to finish that. An act of its own ends then, as its own stop would end it.
            // Nobody is taken from others, nor from what it holds.
            let works = matches!(at, At::ItsOwn | At::Held) && !way.elsewhere;
            if works && way.finish.is_none() && now - asked >= FINISHES {
                (way.finish, way.heard) = (Some(now), None);
                let to = way.to;
                self.push(vec![asks(to, true).entry()], None);
                continue;
            }
            let over = works && way.finish.is_some() && had;
            way.keeps = over && at == At::Held;
            if over && at == At::ItsOwn {
                self.asked_aside.3.insert(by);
            }
            // Its agent ended the walk with no answer: it is led on. Where no way was found it is tried less often.
            let again = if up && !b.broke_lead(by) { LEADS } else { ASKS };
            if crate::l21_mut("nolead") || at != At::Nothing || !had || way.led.is_some_and(|at| now - at < again) {
                continue;
            }
            way.led = Some(now);
            let step = (needs.waiter.body, needs.waiter.intent);
            let why = |what: String| {
                let (who, build) = (show(needs.waiter.body), show(parent));
                format!("{who} takes part in {build}: {what}")
            };
            // Up on what comes down: it walks down by itself, by the way that is kept for it.
            if up {
                let down = self.comes_down_to(tree, b, (parent, plan), by);
                let from = |ground| stands_on(tree, &b.runner.controller, ground, by).ok();
                let way = down.and_then(|(ground, to)| Some((ground, from(ground)?, to)));
                if let Some((ground, from, to)) = way
                    && b.lead_off(by, (ground, to))
                {
                    let why = why("it takes down what you stood on".to_owned());
                    let led = crate::unstick::led_aside(now, step, (by, ground), (from, to), &why);
                    self.push(vec![led], None);
                }
                continue;
            }
            let Some(to) = self.led_to(tree, b, (parent, plan, by), needs) else {
                continue;
            };
            let from = b.runner.controller.body(by).map(|m| m.pose.position);
            // One who sits or lies there gets up and walks.
            let near = !down && from.is_some_and(|from| apart(from, to) <= LED_MOST);
            let crate::bodies::Bodies {
                unstuck,
                runner,
                town,
                ..
            } = &mut *b;
            let aside = near.then(|| unstuck.ladder.lead_aside(runner, town, step, (by, to)));
            // Farther than a step or two it walks there as on an order of its own, by the way every walk takes: on the
            // floor it stands on, as high as it stands.
            let led = aside.unwrap_or_else(|| {
                let goal = Vec3::new(to.x, from?.y, to.z);
                (b.lead_off(by, (needs.ground, goal))).then_some((from?, to))
            });
            if let Some((from, to)) = led {
                let what = needs.part.map_or_else(
                    || "it needs the place where you stood".to_owned(),
                    |part| format!("it needs the room for {}", show(part)),
                );
                let led = crate::unstick::led_aside(
                    now,
                    step,
                    (by, needs.ground),
                    (from, to),
                    &why(what),
                );
                self.push(vec![led], None);
                // Where it stands now it is asked anew.
                self.asked_aside.0.remove(&(parent, by));
            }
        }
    }

    /// What each of those in a build's way is at: `is` says whether an act of its own runs, one that goes on until it stops
    /// it as well, and whether it sits, kneels or lies by one.
    pub fn those_asked(&mut self, is: impl Fn(Id) -> (bool, bool)) {
        for ((_, who), way) in &mut self.asked_aside.0 {
            (way.acts, way.down) = is(*who);
        }
    }

    /// Whose act ends now, as its own stop would end it: asked twice to make room for a build, they answered nothing.
    pub fn acts_to_end(&mut self) -> BTreeSet<Id> {
        std::mem::take(&mut self.asked_aside.3)
    }

    /// What build `activity` of `plan` says besides when it finds nothing to begin with for `who`, who stays there:
    /// how much stands, and that the rest waits for them. Nothing where any other place waits for something else.
    /// `left`: the places whose parts nobody could go to, each with whoever stood in the way of that.
    pub(super) fn rest_waits(
        &self,
        tree: &Tree,
        (activity, plan): (Id, Id),
        who: Id,
        left: &BTreeMap<u64, Id>,
    ) -> String {
        let read = || {
            let way = self.asked_aside.0.get(&(activity, who));
            way.filter(|w| w.told && w.remains())?;
            let build = tree.node(tree.handle(activity)?)?;
            let up = !self.member_takes_apart(build.kind());
            let asm = self.asm.as_ref().filter(|_| up)?;
            let waits = asm.structure().waits(tree, plan)?;
            let open = || waits.iter().filter(|(_, on)| on.is_empty());
            let theirs = |slot: u64| {
                asm.passed_over_for(plan, slot) == Some(who) || left.get(&slot) == Some(&who)
            };
            // An outer place of a row waits for the inner one; and what stands only while held, for what braces it.
            let brace = |slot: u64, ready: &dyn Fn(u64) -> bool| {
                let ready = |k: u64| ready(k).then_some(1);
                (asm.structure()).hands_to_brace(tree, plan, slot, ready, |_| true)
            };
            let hangs = |slot: u64| {
                self.inner_first(tree, plan, &waits, slot).is_some()
                    || brace(slot, &|_| true).is_some() && brace(slot, &|k| !theirs(k)).is_none()
            };
            let only = open().all(|(slot, _)| theirs(*slot) || hangs(*slot));
            let any = open().any(|(slot, _)| theirs(*slot));
            (only && any).then(|| (crate::assembly::filled(tree, plan), waits.len()))
        };
        let who = show(who);
        match read() {
            None => String::new(),
            Some((0, all)) => format!(" None of the {all} parts can go in before {who} goes."),
            Some((stand, rest)) => {
                let all = stand + rest;
                format!(" {stand} of {all} parts stand; the rest can go in only once {who} goes.")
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
                .or_else(|| self.lift_room(tree, c, crew, now))
                .or_else(|| self.put_room(tree, b, crew, now))
                .or_else(|| self.way_room(tree, c, crew, now))?;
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
        // The part it would take next lies where somebody stands: it is lifted from there by nobody.
        let before = self.asked_aside.2.get(&parent).filter(|id| outside(id));
        if let Some(needs) = before.and_then(|by| self.stock_room(tree, c, parent, *by)) {
            return Some(needs);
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

    /// The loose parts for build `parent` that `by` stands beside or among, as what it needs clear.
    fn stock_room(&self, tree: &Tree, c: &Controller, parent: Id, by: Id) -> Option<Needs> {
        let plan = self.build_parent(tree, parent)?;
        let at = c.body(by)?.pose;
        let mut ways = Vec::new();
        self.loose_ways(tree, plan, at.frame.node, None, &mut ways)?;
        let more = class_radius(c, by) * 1000;
        ways.retain(|(way, wide)| off_way(at.position, *way) < wide + more);
        let ([a, z], _) = *ways.first()?;
        Some(Needs {
            by: vec![by],
            ground: at.frame.node,
            ways,
            waiter: self.activities.everyone(parent)?.first()?.clone(),
            to: Vec3::new((a.x + z.x) / 2, (a.y + z.y) / 2, (a.z + z.z) / 2),
            part: None,
        })
    }

    /// Whether take-apart `parent` of `plan` is to take away what `body` stands on: a floor of a part in its place.
    fn takes_from_under(&self, tree: &Tree, c: &Controller, of: (Id, Id), body: Id) -> bool {
        let (parent, plan) = of;
        let apart = tree.handle(parent).and_then(|h| tree.node(h));
        apart.is_some_and(|n| self.member_takes_apart(n.kind())) && up_on(tree, c, plan, body)
    }

    /// Whoever of no part in take-apart `parent` stands still up on what it takes down, each where it stands. Of a build
    /// that goes up it is nobody.
    fn up_on_it(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (parent, plan): (Id, Id),
    ) -> Vec<Needs> {
        let c = &b.runner.controller;
        let apart = tree.handle(parent).and_then(|h| tree.node(h));
        if !apart.is_some_and(|n| self.member_takes_apart(n.kind())) {
            return Vec::new();
        }
        let members = self.activities.everyone(parent).unwrap_or_default();
        let Some(waiter) = members.first() else {
            return Vec::new();
        };
        c.bodies()
            .filter(|m| m.linear == Vec3::ZERO && !members.iter().any(|o| o.body == m.id))
            .filter(|m| up_on(tree, c, plan, m.id))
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
            Some(stood_on(&floors, to.point(at).ok()?, room))
        };
        c.ids()
            .filter(|id| !members.iter().any(|m| m.body == *id))
            .find(|id| {
                c.body(*id).is_some_and(|m| {
                    let (on, at) = (m.pose.frame.node, m.pose.position);
                    on != ground
                        && (floor_of(on) == Some(part) || beside(*id, on, at).unwrap_or(false))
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

    /// The first of no part in take-apart `activity` who is on the way from up on what it takes down to the ground.
    pub(super) fn comes_down(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (activity, plan, ground): (Id, Id, Id),
    ) -> Option<Id> {
        let c = &b.runner.controller;
        let members = self.activities.everyone(activity).unwrap_or_default();
        c.bodies()
            .filter(|m| !members.iter().any(|o| o.body == m.id))
            .filter(|m| b.unstuck.ladder.goes_to(m.id) == Some(ground))
            .find(|m| {
                let link = c.crossing(m.id).map(|(link, _)| link);
                on_build(tree, plan, link.unwrap_or(m.pose.frame.node))
            })
            .map(|m| m.id)
    }

    /// The `filled` places of `plan` whose parts take-apart `activity` leaves for somebody up on it, with what is said of
    /// each: what they stand on, what they come down by, and whatever bears one of these, down to the ground. So it does
    /// with `blocks`, each with who keeps the only place that it is handed down from.
    pub(super) fn stays_for(
        &self,
        tree: &Tree,
        c: &Controller,
        (activity, plan, ground): (Id, Id, Id),
        filled: impl Iterator<Item = u64>,
        blocks: &BTreeMap<u64, Id>,
    ) -> BTreeMap<u64, Refusal> {
        let mut out: BTreeMap<u64, (Id, Stays)> = BTreeMap::new();
        let kind = |id: Id| Some(tree.node(tree.handle(id)?)?.kind().clone());
        let (Some(asm), Some(of)) = (self.asm.as_ref(), kind(plan)) else {
            return BTreeMap::new();
        };
        if blocks.is_empty() && self.up_there(tree, c, (activity, plan)).is_none() {
            return BTreeMap::new();
        }
        let part = |slot: u64| crate::assembly::in_slot(tree, plan, slot);
        let parts: BTreeMap<u64, Id> = filled.filter_map(|k| Some((k, part(k)?))).collect();
        for (slot, id) in &parts {
            let on = self.stands_on_part(tree, c, (activity, *id, ground));
            let by = || self.takes_left.get(&(plan, *slot))?.up;
            let on = on.map(|who| (who, Stays::StoodOn));
            let kept = || Some((*blocks.get(slot)?, Stays::Blocks));
            let by = || Some((by()?.0, Stays::WayDown));
            if let Some(why) = on.or_else(by).or_else(kept) {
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
            let words = |shown: String| {
                let told = self.asked_aside.told(activity, who, &shown);
                let while_there = match why {
                    Stays::StoodOn => format!("{shown} stands on it"),
                    Stays::WayDown => format!("{shown} is up there, who comes down by it"),
                    Stays::Blocks => {
                        format!("{shown} stands where it would be handed down from")
                    }
                    Stays::Bears => {
                        format!(
                            "{shown} is there: it bears what they stand on, come down by or are in the way of"
                        )
                    }
                };
                let next = match why {
                    Stays::Blocks | Stays::Bears => "makes room",
                    Stays::StoodOn | Stays::WayDown => "comes down",
                };
                format!("{part} stays while {while_there}.{told} Next, {shown} {next}.")
            };
            let name = match why {
                Stays::Blocks => "member.part-blocked",
                _ => STOOD_ON,
            };
            let why = crate::assembly::in_the_way(name, tree, &self.closed, who, words);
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
        self.room_held(tree, c, crew, by)
    }

    /// The same for crew `crew` that stands with its part before a place it is refused for a body: that one, or else who
    /// stands where the part would be laid down.
    fn put_room(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        crew: Id,
        now: Micros,
    ) -> Option<(Id, Id, Option<Id>, Vec<Way>)> {
        let c = &b.runner.controller;
        let refused = self.asm.as_ref()?.put_refused(crew)?;
        let hands = self.activities.members(crew)?;
        if hands.iter().any(|m| b.moving(m.body).is_some()) {
            return None;
        }
        let under = || self.beneath(tree, c, crew, now).first().copied();
        self.room_held(tree, c, crew, refused.or_else(under)?)
    }

    /// The same for crew `crew` that comes no nearer its place with its part, for who stands in the room that the part takes
    /// on its way there.
    fn way_room(
        &self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        now: Micros,
    ) -> Option<(Id, Id, Option<Id>, Vec<Way>)> {
        let by = self.held_up_beside(crew, now)?;
        let (ground, ways) = self.carried_way(tree, crew)?;
        let way = *ways.first()?;
        let in_it = stand_in(c, ground, &[way]).contains(&by);
        let part = self.carries.get(&crew)?.board;
        in_it.then(|| (part, ground, Some(by), vec![way]))
    }

    /// The part of `crew`, its ground, `by`, and the room it takes where it would come down now and its first two stand.
    fn room_held(
        &self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        by: Id,
    ) -> Option<(Id, Id, Option<Id>, Vec<Way>)> {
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

    /// What `needs` names and all that whoever only comes to see `plan` stands clear of, while build `parent` puts it up:
    /// its places, the parts that lie for them, and where those that are raised are laid down first. None for one that is
    /// taken apart.
    fn site_to_come(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (parent, plan): (Id, Id),
        needs: &Needs,
    ) -> Option<Vec<Way>> {
        if self.member_takes_apart(tree.node(tree.handle(parent)?)?.kind()) {
            return None;
        }
        let site = self.unfinished(tree, &b.town, plan)?;
        let mut ways = needs.ways.clone();
        ways.extend(self.work_ways(tree, &site)?);
        Some(ways)
    }

    /// Where `by` steps to clear of what `needs` names, a step or two from where it stands: clear of where the parts of
    /// `plan` that are still in their places will lie as well, where such ground is as near.
    fn led_to(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (parent, plan, by): (Id, Id, Id),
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
        let to = |most: i64, may: &dyn Fn(Vec3) -> bool, ways: &[Way]| {
            step_clear_where(c, &b.town, by, needs.ground, ways, (most, may))
        };
        // Clear of all that is still to go up at once, or whoever goes is in the way of the next part again.
        let site = self.site_to_come(tree, b, (parent, plan), needs);
        let near = |may| to(LED_MOST, may, &wide).or_else(|| to(LED_MOST, may, &needs.ways));
        // Past its far side first: between its places and its loose parts the crews come and go.
        let past = |site: &Vec<Way>| {
            let ends = || site.iter().flat_map(|(way, _)| *way);
            let (x, z) = (ends().map(|p| p.x), ends().map(|p| p.z));
            let x = (x.clone().min()?, x.max()?);
            let z = (z.clone().min()?, z.max()?);
            let past = |p: Vec3| p.x < x.0 || p.x > x.1 || p.z < z.0 || p.z > z.1;
            to(LED_PAST, &past, site)
        };
        (site.and_then(|site| past(&site).or_else(|| to(LED_FAR, &walks, &site))))
            .or_else(|| any.into_iter().find_map(near))
            .or_else(|| to(LED_FAR, &walks, &needs.ways))
    }

    /// What `body` is at, whom build `build` asks off `ground`. For one with nothing to do, what the ladder asks of one it
    /// steps aside comes on top ([`sim::unstick::Ladder::lead_aside`]).
    fn is_at(
        &self,
        b: &crate::bodies::Bodies,
        (build, body, ground): (Id, Id, Id),
        busy: &impl Fn(Id, Id) -> bool,
    ) -> At {
        let r = &b.runner;
        let Some(m) = r.controller.body(body).filter(|_| !b.asleep(body)) else {
            return At::Away;
        };
        let seated = m.pose.frame.slot.is_some() || b.slots.holding_bodies().any(|id| id == body);
        let with = |ms: &[Member]| ms.iter().any(|m| m.body == body);
        if seated || r.holding(body) || (self.activities.memberships()).any(|(_, _, ms)| with(ms)) {
            return At::Held;
        }
        let acts = self.asked_aside.0.get(&(build, body));
        if acts.is_some_and(|w| w.acts) || busy(build, body) {
            return At::ItsOwn;
        }
        let still = m.pose.frame.node == ground && m.linear == Vec3::ZERO;
        match still && b.moving(body).is_none() && !b.asking(body) {
            false => At::Away,
            true if sim::unstick::walks_off(r, body) => At::Nothing,
            true => At::Held,
        }
    }
}

/// #11635: whom a build finds in the way of a part it holds is told once, where it stood first. At the next lift of the
/// same part nobody is in the list who left before it, nor anybody who stood in the way of another part.
#[test]
fn i11635_whom_a_build_found_in_a_parts_way_is_told_once() {
    let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
    let at = |x| Vec3::new(x, 0, 0);
    let (build, part, other, body) = (id(1), id(2), id(3), id(4));
    let mut asked = AskedAside::default();
    asked.found((build, part), body, at(1));
    asked.found((build, part), body, at(2));
    let first = BTreeMap::from([(body, at(1))]);
    assert_eq!(asked.take_found(build, part), first);
    assert_eq!(asked.take_found(build, part), BTreeMap::new());
    asked.found((build, part), body, at(1));
    asked.found((build, other), id(5), at(3));
    assert_eq!(asked.take_found(build, part), BTreeMap::new());
}
