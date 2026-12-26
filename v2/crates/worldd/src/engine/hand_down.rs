//! #9142: the way out of its place of a part that those who carry it do not reach there. Members apart from them, on
//! another level, have it in its place and hand it down to them: the way it is handed up ([`crate::held_way`]) run
//! backwards. The crew stands beside the place, where it would raise the part from. Its whole way in from there is
//! judged as a put's is, with everybody where they stand now, before anything moves; the part then leaves on the track
//! that a way in goes back on ([`crate::assembly::Assembly::withdraw`]).
//!
//! Nothing here names a kind or a role.
use super::*;
use crate::assembly::{Carrier, Feed, reach_of};
use crate::held_way::{Grip as Point, Stands};
use replica::pose::Quat;

/// Prints a line once.
pub(super) fn say_once(line: String) {
    static SAID: std::sync::Mutex<BTreeSet<String>> = std::sync::Mutex::new(BTreeSet::new());
    if SAID.lock().is_ok_and(|mut s| s.insert(line.clone())) {
        eprintln!("NUM {line}");
    }
}

/// How near two grips' points lie that are the same one, µm.
const SAME: i64 = 1_000;

/// Each of `bodies` where it stands on `ground`, as one apart from the crew that has `load` takes hold of that: on
/// whatever level, with the hands it has free for it.
pub(super) fn stand_apart(
    (tree, c, slots, rules): (&Tree, &Controller, &Slots, &Rules),
    (ground, load): (Id, Id),
    bodies: impl Iterator<Item = Id>,
) -> Vec<Stands> {
    let stands = |body: Id| {
        Some(Stands {
            body,
            feet: stands_on(tree, c, ground, body).ok()?,
            more: reach_more(c, body),
            reach: crate::assembly::reach_standing(stands_to_hold(c, body), slots.reach_of(body)),
            spare: spare_hands(c, tree, rules, load, body),
        })
    };
    bodies.filter_map(stands).collect()
}

/// How high its node is, held at `turn`, once `load` is over the heads of all of `crew`, µm in their ground's frame.
pub(super) fn over_heads(c: &Controller, load: &Load, crew: &[Carrier], turn: Quat) -> Option<i64> {
    let (_, band) = sim::activity::carry::outline_at(load, (Vec3::ZERO, turn), 0).ok()?;
    let head = |k: &Carrier| k.feet.y + body_room(c, k.body).high * 1000;
    Some(crew.iter().map(head).max()? - band[0])
}

/// Whether whoever reaches as high as `to` reaches none of a part's `grips`, points in one frame: such a part goes into
/// its place, and out of it, from hand to hand. The one measure of that, for both ways.
pub(super) fn beyond(grips: &[Vec3], to: i64) -> bool {
    !grips.is_empty() && grips.iter().all(|g| g.y > to)
}

/// How far over a crew's `feet` a part is reached that the crew reaches to `reach`, or the highest of those `above`.
pub(super) fn reach_with(reach: i64, feet: i64, above: &[Stands]) -> i64 {
    let own = |s: &Stands| {
        (
            s.body,
            s.reach.saturating_add(s.feet.y.saturating_sub(feet)),
        )
    };
    let above: Vec<(Id, i64)> = above.iter().map(own).collect();
    reach_of(reach, &above)
}

/// The grip of `points` at `at` and `body`'s hold of it.
pub(super) fn taken_at(
    points: &[(Point, grips::Hold)],
    body: Id,
    at: Vec3,
) -> Option<(Point, grips::Hold)> {
    let near = |p: Vec3| {
        let d = [p.x - at.x, p.y - at.y, p.z - at.z];
        d.into_iter().all(|v| v.abs() < SAME)
    };
    let (point, hold) = points.iter().find(|p| near(p.0.at))?;
    let hold = hold.clone();
    Some((point.clone(), grips::Hold { body, ..hold }))
}

fn pose(e: impl std::fmt::Debug) -> Refusal {
    refusal("part-pose", format!("{e:?}"))
}

/// A part's grips as it lies in a crew's slot.
type Grips<'a> = dyn Fn((Vec3, Quat)) -> Vec<Point> + 'a;

/// The way out of its place of `part`, a `load` for two who stand at `ends` on `ground`, front and back, beside it, with
/// `above` the members apart from them and `points` its grips in the crew's slot. `check` is what the take would be from
/// two places, asked for those the two have when the part is over their hands, moved to its place.
pub(super) fn handed_out(
    (tree, loads, c): (&Tree, &BTreeMap<String, Load>, &Controller),
    (ground, part, load): (Id, Id, &Load),
    ends: [Vec3; 2],
    (above, points): (&[Stands], &Grips),
    check: &TakeFrom,
) -> R<FedOut> {
    let unread = || refusal("carry-geometry", show(ground));
    let (ph, gh) = tree
        .handle(part)
        .zip(tree.handle(ground))
        .ok_or_else(unread)?;
    let bay = tree.node(ph).and_then(|n| n.parent()).ok_or_else(unread)?;
    let at = sim::ground::scene::xform_to(tree, ph, gh).map_err(|_| unread())?;
    // As a take measures it: one that lies by its middle, any other by its origin.
    let middle = match load.lies_along(at.rot)? {
        Some(_) => at.rot.rotate(load.middle).map_err(pose)?,
        None => Vec3::ZERO,
    };
    let [f, k] = ends;
    let beside = Vec3::new(
        (f.x + k.x) / 2 - at.pos.x - middle.x,
        0,
        (f.z + k.z) / 2 - at.pos.z - middle.z,
    );
    let moved = |p: Vec3| Vec3::new(p.x - beside.x, p.y, p.z - beside.z);
    let ends = (moved(f), moved(k));
    let (t, slot) = check(ends)?;
    let held = load.held_at(slot.0, slot.1)?;
    let floor = t.to.0.y - held.carried;
    // Judged against what a way in is: the part goes out where it came in.
    let fixed = bay_fixed(tree, loads, ground, bay, part, floor).ok_or_else(unread)?;
    let clear = |_: &Tree, a: (Vec3, Quat), b: (Vec3, Quat)| {
        sim::activity::carry::node_way(&fixed, &held, floor, a, b)
    };
    let bears =
        |_: &Tree, at| sim::activity::carry::node_bears(&fixed, &held, floor, at).unwrap_or(false);
    // Those below take the part as it comes down to them, where they stand.
    let walk = |_: &Tree, _: Id, _: Vec3, _: Vec3| false;
    let radius = |b: Id| class_radius(c, b);
    let points = points(slot);
    let over = |crew: &[Carrier], turn: Quat| over_heads(c, &held, crew, turn);
    let feed = Feed {
        apart: above,
        grips: &points,
        over: &over,
        ..Feed::out(&held, &clear, &bears, &walk, &radius)
    };
    let start = (t.to.0.plus(beside).map_err(pose)?, t.to.1);
    let stood = |e: &Carrier| {
        let feet = Vec3::new(e.feet.x + beside.x, e.feet.y, e.feet.z + beside.z);
        Carrier { feet, ..*e }
    };
    let from: Vec<Carrier> = t.carriers.iter().map(stood).collect();
    let mm = |p: Vec3| [p.x / 1000, p.y / 1000, p.z / 1000];
    let line = format!(
        "out {} in place {:?} from start {:?} ; crew {:?} ; above {:?} ; points {:?} ; bears there {}",
        show(part), mm(t.from.0), mm(start.0),
        from.iter().map(|c| (show(c.body), mm(c.feet), mm(c.grip), c.reach / 1000)).collect::<Vec<_>>(),
        above.iter().map(|a| (show(a.body), mm(a.feet), a.reach / 1000, a.spare)).collect::<Vec<_>>(),
        points.iter().map(|g| (mm(g.at), g.needs, g.by.len())).collect::<Vec<_>>(),
        bears(tree, (Vec3::new(start.0.x, t.from.0.y, start.0.z), start.1)),
    );
    let fed = crate::assembly::fed(tree, &from, start, t.from, &feed);
    say_once(format!("{line} ; {}", match &fed { Ok(f) => format!("OK legs {} holds {:?}", f.before.len(), f.takes.iter().map(|t| (show(t.0), t.2, t.3)).collect::<Vec<_>>()), Err(r) => format!("NO {r}") }));
    let fed = fed?;
    Ok(FedOut { ends, fed, start })
}
