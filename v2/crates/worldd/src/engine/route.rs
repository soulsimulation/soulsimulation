//! #6034: how a build's crew walks its part to where it goes in, with room for the part on the way.
//!
//! A crew that stands with its part and is about to be sent on asks first whether its one walk there is clear, as each
//! step of it will be judged ([`room::walk_clear`]). When it is not, the way thread searches one ([`CrewAsk`]), once,
//! while the crew stands and waits; nothing is asked again while it does. Then:
//!
//! - **A way** is walked pose by pose, each pose one walk with its heading. Before each the walk is checked again as
//!   things are then, so a post that has come since or a crew that stopped short has it searched afresh, at most
//!   [`TRIES`] times a lift.
//! - **No way, proven,** and nothing it read has changed: the crew sets its part down and the place is passed over
//!   ([`crate::assembly::Assembly::skip`]), so the build goes on with another.
//! - **None found, but none proven:** the crew is sent as before, once a part and place. The next time that place is
//!   passed over too, so no part is lifted again and again for it.
//!
//! A body that may walk off is no part of the question: the walk waits for it. One that holds a part up stands still
//! and is ([`room::Standing`]).
use std::collections::BTreeMap;
use std::sync::Arc;

use replica::effects::Refusal;
use replica::ids::Id;
use replica::pose::{Quat, Vec3};
use replica::time::Micros;
use replica::tree::Tree;
use sim::activity::carry::room::{self, Ask, Standing};
use sim::activity::carry::turn::Ends;
use sim::activity::carry::{Carry, Fixed};
use sim::controller::Controller;

use super::{Engine, body_class, class_radius, holds_on};
use skills::route::AT_SPOT;

/// How often a crew's way is searched in one lift.
const TRIES: u32 = 3;
/// How far the back of a crew may be from its place at a pose for the crew to stand at it, µm.
const BACK_NEAR: i64 = 3 * AT_SPOT;

/// A crew's way to be searched off the clock: asked by crew `crew` as its `number`th question of the engine.
pub struct CrewAsk {
    pub crew: Id,
    number: u64,
    ask: Ask,
    fixed: Arc<Fixed>,
}

/// The way found ([`room::room_way`]), or why there is none.
pub type CrewWay = Result<Vec<Ends>, Refusal>;

impl CrewAsk {
    pub fn search(&self) -> CrewWay {
        room::room_way(&self.ask, &self.fixed, room::BUDGET)
    }
}

/// What a crew's way was asked about: a part lifted once for one place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Errand {
    pub part: Id,
    pub goal: (Id, u64),
    /// When its lift began.
    pub lifted: Micros,
}

enum State {
    /// The way thread has question `number`.
    Asked(u64),
    /// Walking the way: its poses, and the next to go to.
    Walking(Vec<Ends>, usize),
    /// Proven that there is none, with what the search read.
    Blocked(Refusal, Read),
    /// Nothing asked: walked to its end, or the search gave up.
    Free,
}

/// What a search read of the world: the ground's geometry (as [`super::FixedRead`] tells it from another) and the
/// bodies that stood still.
type Read = (sim::ground::Versions, Vec<(Id, Micros)>, Vec<Standing>);

/// A crew's way: see the module.
pub(super) struct Route {
    errand: Errand,
    state: State,
    read: Read,
    tries: u32,
    /// The last search for this part and place gave up.
    unproven: bool,
}

/// What a crew that stands with its part does next.
pub(super) enum Next {
    /// As a crew with no way does: its part is put, or it is sent where the put would be admitted.
    Free,
    /// It stands: its way is being searched.
    Wait,
    /// One walk: its front to the point, the carry headed so.
    Go(Vec3, Quat),
    /// It turns where it stands, to that heading.
    Turn([i64; 2]),
    /// It has no way: its part is set down and the place passed over.
    Blocked(Refusal),
}

impl Engine {
    /// The crews' ways asked since the last call, to be searched off the clock.
    pub fn routes_asked(&mut self) -> Vec<CrewAsk> {
        std::mem::take(&mut self.routes_asked)
    }

    /// A crew's way come back. One its crew no longer waits for is dropped.
    pub fn route_back(&mut self, ask: &CrewAsk, way: CrewWay) {
        let Some(r) = self.routes.get_mut(&ask.crew) else {
            return;
        };
        if !matches!(r.state, State::Asked(n) if n == ask.number) {
            return;
        }
        r.unproven = false;
        r.state = match way {
            Ok(poses) => State::Walking(poses, 1),
            Err(why) if why.name == "carry-load-blocked" => State::Blocked(why, r.read.clone()),
            Err(why) => {
                eprintln!(
                    "worldd: crew {}'s way was not found, sent as before: {}",
                    super::show(ask.crew),
                    why.detail
                );
                r.unproven = true;
                State::Free
            }
        };
    }

    /// The way thread is gone: every crew that waits for its way goes on as before, and none asks again.
    pub fn routes_off(&mut self) {
        self.no_routes = true;
        self.routes_asked.clear();
        self.routes.clear();
    }

    /// The bodies on `ground` that hold something in place and stand still while they do, but those of `crew`.
    fn standing(&self, tree: &Tree, c: &Controller, crew: Id, ground: Id) -> Vec<Standing> {
        let mine = self.activities.members(crew).unwrap_or(&[]);
        let moving = |a: &Id| {
            self.carries.contains_key(a)
                || self.carry_landings.contains_key(a)
                || self
                    .asm
                    .iter()
                    .flat_map(|asm| asm.fitting())
                    .any(|(k, _)| k == *a)
        };
        c.bodies()
            .filter(|b| {
                b.pose.frame.node == ground
                    && b.pose.frame.slot.is_none()
                    && b.linear == Vec3::ZERO
                    && !mine.iter().any(|m| m.body == b.id)
                    && self
                        .activities
                        .holder(b.id)
                        .filter(|a| !moving(a))
                        .and_then(|a| holds_on(tree, a))
                        .is_some_and(|h| h.of(b.id).is_some())
            })
            .map(|b| Standing {
                at: [b.pose.position.x, b.pose.position.z],
                load: class_radius(c, b.id) * 1000,
                carrier: mine
                    .iter()
                    .map(|m| body_class(c, m.body).apart_mm(body_class(c, b.id)) * 1000)
                    .max()
                    .unwrap_or(0),
            })
            .collect()
    }

    /// What crew `crew` asks, its ends at `from` (their feet) and sent to `to`; none while its ground is not read.
    fn crew_ask(
        &self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        from: (Vec3, Vec3),
        to: Ends,
    ) -> Option<(Ask, Fixed, Read)> {
        let carry: &Carry = self.carries.get(&crew)?;
        let (versions, carries, fixed, _) = self.fixed.get(&carry.ground)?;
        let members = self.activities.members(crew)?;
        let standing = self.standing(tree, c, crew, carry.ground);
        let ask = Ask {
            load: carry.load,
            span: carry.span,
            held: carry.held,
            sides: carry.sides.iter().map(|s| s.1).collect(),
            radius: members
                .iter()
                .map(|m| class_radius(c, m.body) * 1000)
                .max()?,
            from: ([from.0.x, from.0.z], [from.1.x, from.1.z]),
            to,
            began: carry.began_in.clone(),
            standing: standing.clone(),
        };
        // Read from its carriers' height, as its steps read it (#8784).
        let fixed = fixed.seen_from((from.0.y + from.1.y) / 2).into_owned();
        Some((ask, fixed, (versions.clone(), carries.clone(), standing)))
    }

    /// What `crew`, standing with its part for `errand` and its ends at `at`, does before anything else is asked of it.
    pub(super) fn on_route(
        &mut self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        errand: Errand,
        at: (Vec3, Vec3),
    ) -> Next {
        let Some(r) = self.routes.get_mut(&crew) else {
            return Next::Free;
        };
        if r.errand != errand {
            // Another lift. One of the same part for the same place after a search that gave up keeps that.
            let again = (r.errand.part, r.errand.goal) == (errand.part, errand.goal);
            if !(again && r.unproven) {
                self.routes.remove(&crew);
            }
            return Next::Free;
        }
        let ends: Ends = ([at.0.x, at.0.z], [at.1.x, at.1.z]);
        let to = match &mut r.state {
            State::Asked(_) => return Next::Wait,
            State::Free => return Next::Free,
            State::Blocked(why, read) => {
                let (why, read) = (why.clone(), read.clone());
                // Proven of what was read: where that has changed since, it is asked again as any other.
                let same = self
                    .crew_ask(tree, c, crew, at, ends)
                    .is_some_and(|(_, _, now)| now == read);
                if same {
                    return Next::Blocked(why);
                }
                self.route_over(crew);
                return Next::Free;
            }
            State::Walking(poses, next) => {
                let near = |a, b, by| sim::reach::flat(a, b) <= by;
                while poses
                    .get(*next)
                    .is_some_and(|e| near(e.0, ends.0, AT_SPOT) && near(e.1, ends.1, BACK_NEAR))
                {
                    *next += 1;
                }
                match poses.get(*next) {
                    Some(e) => *e,
                    None => {
                        r.state = State::Free;
                        return Next::Free;
                    }
                }
            }
        };
        let clear = self
            .crew_ask(tree, c, crew, at, to)
            .is_some_and(|(ask, fixed, _)| room::walk_clear(&ask, &fixed));
        let h = [to.0[0] - to.1[0], to.0[1] - to.1[1]];
        match sim::activity::carry::yaw_toward(h) {
            Ok(_) if clear && sim::reach::flat(to.0, ends.0) <= AT_SPOT => Next::Turn(h),
            Ok(face) if clear => Next::Go(Vec3::new(to.0[0], at.0.y, to.0[1]), face),
            _ => {
                self.route_over(crew);
                Next::Free
            }
        }
    }

    /// `crew`'s way is walked no further: what it does next is worked out afresh from where it stands.
    pub(super) fn route_over(&mut self, crew: Id) {
        if let Some(r) = self.routes.get_mut(&crew) {
            r.state = State::Free;
        }
    }

    /// Before `crew`, standing with its part for `errand` and its ends at `at`, is sent to `point`, headed `face`:
    /// whether it goes, or stands while its way there is searched. Refused where it was sent once with no way found.
    pub(super) fn way_there(
        &mut self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        errand: Errand,
        at: (Vec3, Vec3),
        (point, face): (Vec3, Quat),
    ) -> Next {
        let go = Next::Go(point, face);
        if self.no_routes {
            return go;
        }
        let Some((x, z)) = face
            .rotate(Vec3::new(1 << 20, 0, 0))
            .ok()
            .map(|v| (i128::from(v.x), i128::from(v.z)))
        else {
            return go;
        };
        let n = (x * x + z * z).isqrt().max(1);
        let span = i128::from(super::apart(at.0, at.1));
        let front = [point.x, point.z];
        let back = [
            front[0] - (x * span / n) as i64,
            front[1] - (z * span / n) as i64,
        ];
        let Some((ask, fixed, read)) = self.crew_ask(tree, c, crew, at, (front, back)) else {
            return go;
        };
        if room::walk_clear(&ask, &fixed) {
            return go;
        }
        let was = self.routes.get(&crew);
        if let Some(r) = was.filter(|r| r.unproven) {
            if r.errand == errand {
                return go;
            }
            return Next::Blocked(super::refusal(
                "carry-unproven",
                format!(
                    "no way for {} with room for it was found, and it was lifted for this place before",
                    super::show(errand.part)
                ),
            ));
        }
        let tries = was.filter(|r| r.errand == errand).map_or(0, |r| r.tries);
        if tries >= TRIES {
            return go;
        }
        self.route_number += 1;
        self.routes.insert(
            crew,
            Route {
                errand,
                state: State::Asked(self.route_number),
                read,
                tries: tries + 1,
                unproven: false,
            },
        );
        self.routes_asked.push(CrewAsk {
            crew,
            number: self.route_number,
            ask,
            fixed: Arc::new(fixed),
        });
        Next::Wait
    }

    /// The ways of crews that are no more are forgotten.
    pub(super) fn routes_kept(&mut self) {
        let live = &self.activities;
        self.routes.retain(|crew, _| live.members(*crew).is_some());
    }
}

/// Each crew's way ([`Route`]), by crew.
pub(super) type Routes = BTreeMap<Id, Route>;

#[cfg(test)]
mod tests {
    use super::super::Seated;
    use super::super::turning::support_tests::fixture;
    use super::*;

    const M: i64 = 1_000_000;

    /// A crew of two that holds a board between them along x at the origin, on ground with `posts` (a body's own
    /// square each, floor to ceiling), and its errand.
    fn crew(posts: &[[i64; 2]]) -> (Engine, Tree, Controller, Id, Errand) {
        let (mut e, tree, c, act) = fixture(None, 400_000);
        let crew = act.target.expect("a crew");
        let carry = &e.carries[&crew];
        let (ground, part) = (carry.ground, carry.board);
        let square = |[x, z]: &[i64; 2]| {
            let r = 100_000;
            [
                [x - r, z - r],
                [x + r, z - r],
                [x + r, z + r],
                [x - r, z + r],
            ]
        };
        let fixed = Fixed::new(posts.iter().map(square).collect());
        let seated = Seated {
            fixed: Fixed::new(Vec::new()),
            parts: Vec::new(),
        };
        let read = (Default::default(), vec![(crew, 0)], fixed, seated);
        e.fixed.insert(ground, read);
        let errand = Errand {
            part,
            goal: (ground, 1),
            lifted: 0,
        };
        (e, tree, c, crew, errand)
    }

    const AT: (Vec3, Vec3) = {
        const fn end(x: i64) -> Vec3 {
            Vec3 { x, y: 0, z: 0 }
        }
        (end(1_500_000), end(-1_500_000))
    };

    fn sent(e: &mut Engine, tree: &Tree, c: &Controller, crew: Id, errand: Errand) -> Next {
        let to = (Vec3::new(1_500_000, 0, 5 * M), Quat::IDENTITY);
        e.way_there(tree, c, crew, errand, AT, to)
    }

    fn blocked(name: &'static str) -> CrewWay {
        Err(super::super::refusal(name, "no way"))
    }

    #[test]
    fn a_clear_way_is_walked_as_before_and_nothing_is_searched() {
        let (mut e, tree, c, crew, errand) = crew(&[[0, 3_500_000 + 3 * M]]);
        let Next::Go(p, _) = sent(&mut e, &tree, &c, crew, errand) else {
            panic!("sent on");
        };
        assert_eq!(p, Vec3::new(1_500_000, 0, 5 * M));
        assert!(e.routes_asked().is_empty() && e.routes.is_empty());
    }

    /// With a post on the straight way the crew stands, its way asked once however many passes it stands for; each
    /// pose found is one walk, and at the last the crew goes on as before.
    #[test]
    fn a_way_is_searched_once_and_walked_pose_by_pose() {
        let (mut e, tree, c, crew, errand) = crew(&[[600_000, 2_500_000]]);
        assert!(matches!(sent(&mut e, &tree, &c, crew, errand), Next::Wait));
        let asked = e.routes_asked();
        assert_eq!(asked.len(), 1);
        for _ in 0..200 {
            assert!(matches!(
                e.on_route(&tree, &c, crew, errand, AT),
                Next::Wait
            ));
        }
        assert!(e.routes_asked().is_empty(), "asked once");
        let way = asked[0].search();
        let poses = way.clone().expect("a way round one post");
        assert!(poses.len() > 2);
        e.route_back(&asked[0], way);
        let mut at = AT;
        for pose in &poses[1..] {
            let Next::Go(p, face) = e.on_route(&tree, &c, crew, errand, at) else {
                panic!("one walk to {pose:?}");
            };
            assert_eq!([p.x, p.z], pose.0);
            let h = [pose.0[0] - pose.1[0], pose.0[1] - pose.1[1]];
            assert_eq!(face, sim::activity::carry::yaw_toward(h).unwrap());
            // It ends 30 mm short of the pose, and the next walk is checked from there.
            at = (
                Vec3::new(pose.0[0], 0, pose.0[1] - 30_000),
                Vec3::new(pose.1[0], 0, pose.1[1] - 30_000),
            );
        }
        assert!(matches!(
            e.on_route(&tree, &c, crew, errand, at),
            Next::Free
        ));
        assert!(e.routes_asked().is_empty());
    }

    /// A post put on the way since it was found: the crew is not sent into it, and its way is asked again, three times a
    /// lift at the most.
    #[test]
    fn a_way_that_is_no_longer_clear_is_searched_again() {
        let (mut e, tree, c, crew, errand) = crew(&[[600_000, 2_500_000]]);
        for _ in 0..TRIES {
            assert!(matches!(sent(&mut e, &tree, &c, crew, errand), Next::Wait));
            let asked = e.routes_asked();
            // An answer to an earlier question is not taken for this one's.
            let stale = CrewAsk {
                crew,
                number: asked[0].number - 1,
                ask: asked[0].ask.clone(),
                fixed: asked[0].fixed.clone(),
            };
            e.route_back(&stale, blocked("carry-load-blocked"));
            assert!(matches!(
                e.on_route(&tree, &c, crew, errand, AT),
                Next::Wait
            ));
            // The way found goes through the post, as if it had been put there since.
            let there: Ends = ([1_500_000, 5 * M], [-1_500_000, 5 * M]);
            e.route_back(&asked[0], Ok(vec![asked[0].ask.from, there]));
            assert!(matches!(
                e.on_route(&tree, &c, crew, errand, AT),
                Next::Free
            ));
        }
        assert!(matches!(
            sent(&mut e, &tree, &c, crew, errand),
            Next::Go(..)
        ));
        assert!(e.routes_asked().is_empty());
    }

    /// Where the search proves that there is none, the part is set down, asked on each pass until it is on its way down;
    /// unless what it read has changed since.
    #[test]
    fn no_way_is_told_while_what_it_read_stands() {
        let (mut e, tree, c, crew, errand) = crew(&[[0, 5 * M]]);
        let _ = sent(&mut e, &tree, &c, crew, errand);
        let asked = e.routes_asked();
        let way = asked[0].search();
        assert_eq!(way.as_ref().unwrap_err().name, "carry-load-blocked");
        e.route_back(&asked[0], way);
        for _ in 0..3 {
            let Next::Blocked(why) = e.on_route(&tree, &c, crew, errand, AT) else {
                panic!("no way");
            };
            assert!(why.detail.contains("meets the box at"), "{}", why.detail);
        }
        for f in e.fixed.values_mut() {
            f.1.push((errand.part, 1));
        }
        assert!(matches!(
            e.on_route(&tree, &c, crew, errand, AT),
            Next::Free
        ));
    }

    /// A search that gave up sends the crew as before, once: lifted again for the same place it is set down, and lifted
    /// for another it asks afresh.
    #[test]
    fn a_search_that_gave_up_sends_the_crew_once() {
        let (mut e, tree, c, crew, errand) = crew(&[[600_000, 2_500_000]]);
        let _ = sent(&mut e, &tree, &c, crew, errand);
        let asked = e.routes_asked();
        e.route_back(&asked[0], blocked("carry-unproven"));
        for _ in 0..3 {
            assert!(matches!(
                e.on_route(&tree, &c, crew, errand, AT),
                Next::Free
            ));
            assert!(matches!(
                sent(&mut e, &tree, &c, crew, errand),
                Next::Go(..)
            ));
        }
        let again = Errand {
            lifted: 9,
            ..errand
        };
        assert!(matches!(e.on_route(&tree, &c, crew, again, AT), Next::Free));
        assert!(matches!(
            sent(&mut e, &tree, &c, crew, again),
            Next::Blocked(_)
        ));
        let other = Errand {
            goal: (errand.goal.0, 2),
            ..again
        };
        assert!(matches!(e.on_route(&tree, &c, crew, other, AT), Next::Free));
        assert!(matches!(sent(&mut e, &tree, &c, crew, other), Next::Wait));
    }

    /// With no thread to search them, crews go as they did before there were ways.
    #[test]
    fn with_nobody_to_search_a_crew_goes_as_before() {
        let (mut e, tree, c, crew, errand) = crew(&[[600_000, 2_500_000]]);
        let _ = sent(&mut e, &tree, &c, crew, errand);
        e.routes_off();
        assert!(matches!(
            e.on_route(&tree, &c, crew, errand, AT),
            Next::Free
        ));
        assert!(matches!(
            sent(&mut e, &tree, &c, crew, errand),
            Next::Go(..)
        ));
    }
}
