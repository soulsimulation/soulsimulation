//! A set-in, slide, step aside and reversal are the same operation as far as room is concerned.
//! The controller checks its actual proposed body motions together before keeping any of them.
use super::carry_room::{PlacesAt, Sweep, apart, body_path, place_unknown};
use super::walk_track;
use crate::assembly::{OCCUPIED, Setting, Stated, WAY_BLOCKED, Walk, in_the_way, way_blocked};
use replica::ids::Id;
use replica::pose::{Quat, Vec3};
use replica::time::Micros;
use replica::tree::Tree;
use replica::world_model::show;
use sim::activity::carry::Load;
use sim::controller::Controller;
use sim::mover::Body;
use std::collections::BTreeSet;

type Motion = (Vec3, Quat);
type Step<'a> = (&'a mut Setting, Motion, bool);

pub(super) fn sweep(
    tree: &Tree,
    key: Id,
    s: &Setting,
    load: &Load,
    samples: [Motion; 2],
) -> Option<Sweep> {
    let part = tree.node(tree.handle(s.part)?)?;
    if part.parent() != Some(key) {
        return None;
    }
    let slot = part.place()?;
    Sweep::new(load, (slot.position, slot.orientation), samples)
}

/// Why a body outside the crew holds a fit up: where it is cannot be read (named), it stands in a crew member's way
/// (the member, then the body, #8717), or the part's sweep meets it (named).
#[derive(Debug, PartialEq, Eq)]
enum InWay {
    Unread(Id),
    Crew(Id, Id),
    Part(Id),
}

/// Each body `c` holds outside the crew (`ids`), where `body` has it: apart from every crew member's path and clear of
/// the part's `sweep`, or, one that stands still ([`stands`]), clear of it `in_pieces` (#9202): the whole of a long
/// slide taken at once covers ground the part never comes over. A body in a place is where `places_at` has it (#9097);
/// one whose place is not known (its thing away on its own course, a place nothing gives a point for) is left out, as
/// a carry's step leaves it out.
fn others(
    body: &dyn Fn(Id) -> Option<super::carry_room::Path>,
    c: &Controller,
    ids: &[Id],
    crew: &[(Id, super::carry_room::Path)],
    sweep: &Sweep,
    in_pieces: &dyn Fn(super::carry_room::Path) -> bool,
    places_at: &PlacesAt,
) -> Result<(), InWay> {
    for id in c.ids().filter(|id| !ids.contains(id)) {
        if place_unknown(c, places_at, id) {
            continue;
        }
        let other = body(id).ok_or(InWay::Unread(id))?;
        if let Some(&(walker, _)) = crew.iter().find(|(_, p)| !apart(*p, other)) {
            return Err(InWay::Crew(walker, id));
        }
        if !(sweep.clear(other) || stands(c, id) && in_pieces(other)) {
            return Err(InWay::Part(id));
        }
    }
    Ok(())
}

/// Whether body `id` stands on its own feet and goes nowhere, as one that holds a standing part does. A walker is only
/// observed where it is now, one the world walks goes on along its track, and one in a place goes where its thing goes.
fn stands(c: &Controller, id: Id) -> bool {
    c.body(id)
        .is_some_and(|m| m.linear == Vec3::ZERO && m.pose.frame.slot.is_none())
        && c.input(id).is_some_and(|i| i.velocity == Vec3::ZERO)
        && !c.carried(id)
}

/// Whether a part is clear of `body`'s whole path in each of 16 pieces of its way between two poses of its crew's node,
/// `sweep` the room it takes between two of them. None where a piece cannot be read.
fn clear_in_pieces(
    sweep: &dyn Fn([Motion; 2]) -> Option<Sweep>,
    [from, to]: [Motion; 2],
    body: super::carry_room::Path,
) -> Option<bool> {
    let mut a = from;
    for k in 1..=16 {
        let b = sim::activity::carry::between(from, to, (0, 16), k).ok()?;
        let mut piece = sweep([a, b])?;
        piece.reserve(0)?;
        if !piece.clear(body) {
            return Some(false);
        }
        a = b;
    }
    Some(true)
}

/// How far apart the starts are that [`Fit::further_round`] tries, µm, and how many it tries.
const ROUND_STEP: i64 = 50_000;
const ROUND_TRIES: i64 = 12;

/// What a crew looked for once, its put refused for a holder of its build (#11617): that holder, where they stood and
/// where its part was, and how far it shifts to set it in past them, if it can ([`Fit::further_round`]).
#[derive(Clone, Copy)]
pub(super) struct Round {
    pub(super) at: (Id, Vec3, Vec3),
    pub(super) by: Option<Vec3>,
}

impl Round {
    /// Whether the crew comes round `who`, who stays meanwhile.
    pub(super) fn past(&self, who: Id) -> bool {
        self.at.0 == who && self.by.is_some()
    }
}

/// From `start`, a set-in's to `end`, to each place as far from `end` that lies further round it, on the side away
/// from `who`: the nearest first.
fn round_shifts(start: Vec3, end: Vec3, who: Vec3) -> Vec<Vec3> {
    let flat = |a: Vec3| [i128::from(a.x - end.x), i128::from(a.z - end.z)];
    let ([x, z], h) = (flat(start), flat(who));
    let far = (x * x + z * z).isqrt();
    let side = -(x * h[1] - z * h[0]).signum();
    if far == 0 || side == 0 {
        return Vec::new();
    }
    let to = |k: i64| {
        let t = side * i128::from(k * ROUND_STEP);
        let long = (far * far + t * t).isqrt();
        // The way there from `end` with `t` across it, as long as the way was.
        let on = |along: i128, across: i128| (along * far + across * t) / long - along;
        Vec3::new(on(x, -z) as i64, 0, on(z, x) as i64)
    };
    (1..=ROUND_TRIES).map(to).collect()
}

pub(super) struct Fit<'a> {
    tree: &'a Tree,
    c: &'a Controller,
    key: Id,
    load: &'a Load,
    /// #9097: where each body in a place is ([`PlacesAt`]): read once per tick.
    places_at: &'a PlacesAt,
    /// #8717: the kinds of closed container: a body in one is never named.
    closed: &'a BTreeSet<String>,
}

impl<'a> Fit<'a> {
    pub(super) fn new(
        tree: &'a Tree,
        c: &'a Controller,
        key: Id,
        load: &'a Load,
        places_at: &'a PlacesAt,
        closed: &'a BTreeSet<String>,
    ) -> Self {
        Self {
            tree,
            c,
            key,
            load,
            places_at,
            closed,
        }
    }

    // A long turn in preview can put the corner bound of a whole quarter
    // turn along an almost stationary axis. Split that arc before refusing.
    // Reserve each short arc against the worker's entire path, so this does
    // not assume a particular timing of their step relative to the turn.
    fn turn_clear(
        &self,
        s: &Setting,
        [from, to]: [Motion; 2],
        member: super::carry_room::Path,
    ) -> Option<bool> {
        if from.1 == to.1 {
            return Some(false);
        }
        let sweep = |leg| sweep(self.tree, self.key, s, self.load, leg);
        clear_in_pieces(&sweep, [from, to], member)
    }

    fn room(
        &self,
        path: &dyn Fn(Id) -> Option<[Body; 2]>,
        s: &Setting,
        samples: [Motion; 2],
        back: bool,
    ) -> Result<Sweep, Stated> {
        let Self {
            tree,
            c,
            key,
            load,
            places_at,
            closed,
        } = *self;
        // Where the way of the part, or of one of its own crew, could not be read: no fact is stated.
        let blocked = |id| way_blocked(None, format!("{} needs room to pass", show(id)));
        let body = |id| body_path(tree, s.ground, c, path, id, Some(places_at));
        let sweep = sweep(tree, key, s, load, samples).ok_or_else(|| blocked(s.part))?;
        let ids = s.workers();
        let mut crew = Vec::new();
        for &id in &ids {
            if back && c.body(id).is_none() {
                continue;
            }
            let member = body(id).ok_or_else(|| blocked(id))?;
            if s.to_surface()
                && !sweep.clear(member)
                && self.turn_clear(s, samples, member) != Some(true)
            {
                // #8998: a carrier stands in the part's way as it is put, and the step a crew can take: set it down.
                return Err(way_blocked(
                    Some(sim::activity::Tested::Body(id)),
                    format!(
                        "{} stands in the way of {} as it is put; next: carry set-down {}",
                        show(id),
                        show(s.part),
                        show(key)
                    ),
                ));
            }
            crew.push((id, member));
        }
        let piece = |leg| self::sweep(tree, key, s, load, leg);
        let in_pieces = |other| clear_in_pieces(&piece, samples, other) == Some(true);
        match others(&body, c, &ids, &crew, &sweep, &in_pieces, places_at) {
            Ok(()) => Ok(sweep),
            // Where that body is was not read, so nothing says that it is in the way.
            Err(InWay::Unread(id)) => Err(Stated {
                tested: None,
                ..in_the_way(WAY_BLOCKED, tree, closed, id, |it| {
                    format!("where {it} is could not be read")
                })
            }),
            // #8717: the body in the way is the one that holds the crew up, never the member that would have moved.
            Err(InWay::Crew(walker, id)) => Err(in_the_way(WAY_BLOCKED, tree, closed, id, |it| {
                format!("{} needs room to pass {it}", show(walker))
            })),
            Err(InWay::Part(id)) => Err(in_the_way(OCCUPIED, tree, closed, id, |it| {
                format!("{it} is in the way of {}", show(s.part))
            })),
        }
    }

    /// The actual body roots and the whole proposed path of the held material, including
    /// the rise of a feed and every short sideways step. Bodies outside the crew stand as observed.
    pub(super) fn preview(&self, s: &Setting) -> Result<(), Stated> {
        self.preview_off(s, Vec3::ZERO)
    }

    /// [`Fit::preview`] with the crew and its part `off` from where they are as it begins.
    fn preview_off(&self, s: &Setting, off: Vec3) -> Result<(), Stated> {
        let c = self.c;
        let crew = s.workers();
        let path = |id| {
            let mut a = *c.body(id)?;
            if off != Vec3::ZERO && crew.contains(&id) {
                a.pose.position = a.pose.position.plus(off).ok()?;
            }
            let mut b = a;
            if let Some(w) = s.paths().find(|w| w.body == id) {
                b.pose.position = super::root_at(c, id, w.to).ok()?;
            }
            Some([a, b])
        };
        let start = s.start.0.plus(off);
        let mut from = (
            start.map_err(|_| way_blocked(None, "its start"))?,
            s.start.1,
        );
        for to in s.legs() {
            self.room(&path, s, [from, to], false)?;
            from = to;
        }
        Ok(())
    }

    /// How far a crew shifts, as it stands and holds its part, to set it in past `who`, who holds another part of its
    /// build and is in the way of the straight set-in `s` (#11617): it sets off from as far away, further round the
    /// place on the side away from them. It `may` stand there and set in from there; and a step short of it as well,
    /// as a walk ends a little off its goal. None when no such start is clear, or `s` is no straight one.
    pub(super) fn further_round(
        &self,
        s: &Setting,
        who: Id,
        may: &dyn Fn(Vec3) -> bool,
    ) -> Option<Vec3> {
        if s.legs().count() != 1 {
            return None;
        }
        let (ground, at) = super::stands(self.c, who).ok()?;
        if ground != s.ground {
            return None;
        }
        let shifts = round_shifts(s.start.0, s.end.0, at);
        let clear: Vec<bool> = (shifts.iter())
            .map(|d| self.preview_off(s, *d).is_ok() && may(*d))
            .collect();
        let k = clear.windows(2).position(|two| two[0] && two[1])?;
        shifts.get(k + 1).copied()
    }

    /// An interruption holds from the last admitted sample. Keep the first refusal across any
    /// additional catch-up ticks so that no later timestamp can step over the obstruction.
    pub(super) fn advance(
        &self,
        path: &dyn Fn(Id) -> Option<[Body; 2]>,
        (s, node, back): Step<'_>,
        at: Micros,
        clear: bool,
    ) -> Option<Sweep> {
        if s.blocked.is_some() || at < s.checked.0 {
            return None;
        }
        let result = if !clear {
            Err(way_blocked(None, "the crew needs room to pass"))
        } else {
            self.room(path, s, [s.checked.1, node], back)
        };
        match result {
            Err(r) => {
                s.blocked = Some(r);
                s.halted = back;
                None
            }
            Ok(sweep) => {
                // Catch-up can accept one step then refuse the next on the same tick.
                if back && node != s.checked.1 {
                    s.refused_return = None;
                }
                s.checked = (at, node);
                s.halted = false;
                Some(sweep)
            }
        }
    }
}

pub(super) fn stop_paths(
    c: &mut Controller,
    town: &sim::walk::town::Town,
    ground: Id,
    paths: Vec<Walk>,
) {
    for w in paths {
        let size = super::body_class(c, w.body);
        if let Ok(track) = walk_track(c, ground, &w)
            && let Some(on) = town.surfaces_for(size).and_then(|m| m.get(&ground))
            && let Err(r) = c.cancel_owned_track(w.body, &track, on)
        {
            eprintln!("worldd: could not stop {} on its ground: {r}", show(w.body));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::bodies::{Class, Family, Resource};
    use replica::encode::Name;
    use replica::kinds::sizes::Build;
    use replica::pose::{Frame, Pose, Support};
    use sim::ground::Piece;
    use sim::mover::Surface;

    /// A crew that sets its beam in slantwise, its end over whoever holds the post beside the place, comes further round
    /// on the side away from them, as far off as it was; from the other side it is the other way round (#11617).
    #[test]
    fn i11617_the_starts_further_round_lead_away_from_the_holder_and_stay_as_far_off() {
        let (start, end) = (Vec3::new(-900_000, 0, 250_000), Vec3::ZERO);
        for z in [1_400_000, -1_400_000] {
            let shifts = round_shifts(start, end, Vec3::new(-390_000, 0, z));
            assert_eq!(shifts.len() as i64, ROUND_TRIES);
            for (k, d) in shifts.iter().enumerate() {
                assert_eq!(d.z.signum(), -z.signum(), "{d:?}");
                let at = start.plus(*d).unwrap();
                let off = sim::spots::flat(at, end) - sim::spots::flat(start, end);
                assert!(off.abs() < 1_000, "{off} at {k}");
            }
            let step = sim::spots::flat(shifts[0], Vec3::ZERO);
            assert!((step - ROUND_STEP).abs() < 1_000, "{step}");
        }
        assert!(round_shifts(end, end, start).is_empty());
    }

    /// #9097 (R112): a Soul seated in a place its thing lists no point for no longer stalls every fitting put. Where its
    /// place's entry puts it (`places_at`), under the part it holds the fit up, named; 6 m off it is in nobody's way;
    /// where that is not known, it is left out, as a carry's step leaves it out. Read as before (the point its thing
    /// lists, none), it held up every fit in the world, wherever it sat.
    #[test]
    fn i9097_a_body_in_a_place_its_thing_lists_no_point_for_stalls_no_fit() {
        let generated = testworld::generate(1, 0).expect("the synthetic world");
        let imported = import_eden::load(&generated.text).expect("the imported world");
        let (tree, ground) = (&imported.tree, imported.nodes["ground"]);
        let entry = replica::rules::json::parse(
            r#"{"geometry":{"bounds_mm":[2400,750,900]},"points":{
                "near":{"role":"grip","at_mm":[-700,700,-450],"hand_offsets_mm":[[-200,0,0],[200,0,0]]},
                "far":{"role":"grip","at_mm":[700,700,450],"hand_offsets_mm":[[-200,0,0],[200,0,0]]}}}"#,
        )
        .unwrap();
        let load = Load::of(&entry).unwrap();
        let square = vec![
            [-20_000, 0, -20_000],
            [20_000, 0, -20_000],
            [20_000, 0, 20_000],
            [-20_000, 0, 20_000],
        ];
        let floor = Surface::new(
            ground,
            vec![Piece {
                outline: vec![square.clone()],
                vertices: square,
                triangles: vec![[0, 2, 1], [0, 3, 2]],
                ground: sim::gaits::Ground::Dry,
            }],
        );
        let sitter = Id::new(replica::ids::Scope([0x97; 16]), 1).unwrap();
        let on_ground = Frame {
            node: ground,
            slot: None,
        };
        let mut seated = floor
            .place_built(
                sitter,
                on_ground,
                Vec3::ZERO,
                Quat::IDENTITY,
                Build::STANDARD,
            )
            .unwrap();
        // In a place of the ground's that it lists no point for: only the place's entry says where it is.
        seated.pose = Pose {
            frame: Frame {
                node: ground,
                slot: Some(1),
            },
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::Slot,
        };
        let leg = |s: &str| Resource {
            name: Name::new(s).unwrap(),
            class: Class::Locomotion,
            slot: None,
        };
        let family = Family {
            name: Name::new("souls:humanoid").unwrap(),
            resources: vec![leg("souls:leg-left"), leg("souls:leg-right")],
        };
        let mut c = Controller::new();
        c.add_built(family.clone(), seated, Build::STANDARD)
            .unwrap();
        let mut with_walker = Controller::new();
        with_walker
            .add_built(family.clone(), seated, Build::STANDARD)
            .unwrap();
        let walker = Id::new(replica::ids::Scope([0x97; 16]), 2).unwrap();
        let standing = floor
            .place_built(
                walker,
                on_ground,
                Vec3::ZERO,
                Quat::IDENTITY,
                Build::STANDARD,
            )
            .unwrap();
        with_walker
            .add_built(family, standing, Build::STANDARD)
            .unwrap();
        let lying = load.lying((Vec3::ZERO, Quat::IDENTITY)).unwrap();
        let sweep = Sweep::new(&load, load.held().unwrap(), [lying, lying]).unwrap();
        let fit = |places_at: &PlacesAt| {
            let path = |id| Some([*c.body(id)?; 2]);
            let body = |id| body_path(tree, ground, &c, &path, id, Some(places_at));
            others(&body, &c, &[], &[], &sweep, &|_| false, places_at)
        };
        let at = |p: Option<Vec3>| PlacesAt::from([((ground, 1), p)]);
        assert_eq!(
            fit(&Default::default()),
            Err(InWay::Unread(sitter)),
            "read as before: held up wherever it sits"
        );
        // #8717: one of the crew walks up to it as well: it is named as in the way of that member, who is not to blame.
        let here = at(Some(Vec3::ZERO));
        let path = |id| {
            let to = *with_walker.body(id)?;
            let mut from = to;
            if id == walker {
                from.pose.position.x += 3_000_000;
            }
            Some([from, to])
        };
        let body = |id| body_path(tree, ground, &with_walker, &path, id, Some(&here));
        let crew = [(walker, body(walker).unwrap())];
        assert_eq!(
            others(
                &body,
                &with_walker,
                &[walker],
                &crew,
                &sweep,
                &|_| false,
                &here
            ),
            Err(InWay::Crew(walker, sitter))
        );
        assert_eq!(
            fit(&at(Some(Vec3::ZERO))),
            Err(InWay::Part(sitter)),
            "under the part, where its entry puts it"
        );
        assert_eq!(
            fit(&at(Some(Vec3::new(0, 0, 6_000_000)))),
            Ok(()),
            "6 m off"
        );
        assert_eq!(fit(&at(None)), Ok(()), "where it is is not known");
    }

    /// #9202: a beam slid 1.8 m to its place past a Soul who stands beside its line, holding a frame up. The whole slide
    /// taken at once covers the Soul; in pieces the beam is never nearer than a body's room. The same Soul walking, and
    /// one the beam would touch in its last piece alone, are in the way.
    #[test]
    fn i9202_a_long_slide_is_judged_in_pieces_past_a_body_that_stands_still() {
        let generated = testworld::generate(1, 0).expect("the synthetic world");
        let imported = import_eden::load(&generated.text).expect("the imported world");
        let (tree, ground) = (&imported.tree, imported.nodes["ground"]);
        let entry = replica::rules::json::parse(
            r#"{"geometry":{"bounds_mm":[2743,89,38]},"points":{
                "near":{"role":"grip","at_mm":[-700,45,0],"hand_offsets_mm":[[-100,0,0],[100,0,0]]},
                "far":{"role":"grip","at_mm":[700,45,0],"hand_offsets_mm":[[-100,0,0],[100,0,0]]}}}"#,
        )
        .unwrap();
        let load = Load::of(&entry).unwrap();
        let square = vec![
            [-20_000, 0, -20_000],
            [20_000, 0, -20_000],
            [20_000, 0, 20_000],
            [-20_000, 0, 20_000],
        ];
        let floor = Surface::new(
            ground,
            vec![Piece {
                outline: vec![square.clone()],
                vertices: square,
                triangles: vec![[0, 2, 1], [0, 3, 2]],
                ground: sim::gaits::Ground::Dry,
            }],
        );
        let leg = |s: &str| Resource {
            name: Name::new(s).unwrap(),
            class: Class::Locomotion,
            slot: None,
        };
        let family = Family {
            name: Name::new("souls:humanoid").unwrap(),
            resources: vec![leg("souls:leg-left"), leg("souls:leg-right")],
        };
        let soul = Id::new(replica::ids::Scope([0x92; 16]), 1).unwrap();
        let standing = |x: i64, z: i64, speed: i64| {
            let on = Frame {
                node: ground,
                slot: None,
            };
            let at = Vec3::new(x * 1000, 0, z * 1000);
            let mut m = floor
                .place_built(soul, on, at, Quat::IDENTITY, Build::STANDARD)
                .unwrap();
            m.linear = Vec3::new(speed, 0, 0);
            let mut c = Controller::new();
            c.add_built(family.clone(), m, Build::STANDARD).unwrap();
            c
        };
        let lying = |x: i64, z: i64| {
            let at = Vec3::new(x * 1000, 0, z * 1000);
            load.lying((at, Quat::IDENTITY)).unwrap()
        };
        let way = [lying(300, 2_400), lying(0, 572)];
        let sweep = |leg| Sweep::new(&load, load.held().unwrap(), leg);
        let none = PlacesAt::default();
        let judged = |c: &Controller, whole: bool| {
            let path = |id| Some([*c.body(id)?; 2]);
            let body = |id| body_path(tree, ground, c, &path, id, Some(&none));
            let pieces = |other| !whole && clear_in_pieces(&sweep, way, other) == Some(true);
            others(&body, c, &[], &[], &sweep(way).unwrap(), &pieces, &none)
        };
        let holder = standing(1_800, 300, 0);
        assert_eq!(judged(&holder, true), Err(InWay::Part(soul)), "at once");
        assert_eq!(judged(&holder, false), Ok(()), "in pieces");
        let walker = standing(1_800, 300, 1_000_000);
        assert_eq!(judged(&walker, false), Err(InWay::Part(soul)), "walking");
        // 100 mm past the beam's end and 200 mm before its last line: touched only as it comes to rest.
        let near = standing(1_472, 353, 0);
        assert_eq!(judged(&near, false), Err(InWay::Part(soul)), "touched");
        let path = |id| Some([*near.body(id)?; 2]);
        let there = body_path(tree, ground, &near, &path, soul, Some(&none)).unwrap();
        let mut from = way[0];
        let touched: Vec<i64> = (1..=16)
            .filter(|k| {
                let to = sim::activity::carry::between(way[0], way[1], (0, 16), *k).unwrap();
                let piece = sweep([from, to]).unwrap();
                from = to;
                !piece.clear(there)
            })
            .collect();
        assert_eq!(touched, [16], "in one piece alone");
    }
}
