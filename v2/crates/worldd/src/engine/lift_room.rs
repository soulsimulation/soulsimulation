//! #8446: a load lifted by two opposed side holds rises straight up from where it lies, its carriers beside it. The
//! whole rise is judged before the load changes hands: no body stands where it passes, its own carriers included.
use super::{Controller, Id, Load, R, Tree, Vec3, carry_room, refusal, show};
use replica::pose::Quat;

/// `carry-load-blocked`, naming the first body the rise meets ([`body_in_rise`]).
pub(super) fn bodies_clear(
    tree: &Tree,
    c: &Controller,
    ground: Id,
    load: &Load,
    [from, to]: [(Vec3, Quat); 2],
    places_at: &carry_room::PlacesAt,
) -> R<()> {
    named(body_in_rise(
        tree,
        c,
        ground,
        load,
        [from, to],
        places_at,
        c.ids(),
    )?)
}

/// The refusal for the body a rise meets, if any.
fn named(met: Option<Id>) -> R<()> {
    match met {
        None => Ok(()),
        Some(who) => Err(refusal(
            "carry-load-blocked",
            format!(
                "{} stands where the load rises; next: ask it to stand clear (a carrier stands beside its hold, \
                 off the load's side), then lift again",
                show(who)
            ),
        )),
    }
}

/// [`bodies_clear`] for a load held where it lies beside its carriers `crew` (#8486), of the bodies near its rise
/// ([`near_rise`]) but its own carriers: [`sim::activity::carry::clear::meets`] judges those, and lets one keep an
/// overlap it has where the load rests. A crew that waits beside its load asks this each tick, so nobody farther off is
/// looked at.
#[allow(clippy::too_many_arguments)]
pub(super) fn others_clear(
    tree: &Tree,
    c: &Controller,
    ground: Id,
    load: &Load,
    [from, to]: [(Vec3, Quat); 2],
    crew: &[sim::activity::carry::clear::Stands],
    points: Option<&carry_room::EntryPoints<'_>>,
    now: i64,
) -> R<()> {
    let mut near = near_rise(tree, c, ground, load, from.0);
    near.retain(|b| crew.iter().all(|h| h.body != *b));
    let places_at = carry_room::places_of(tree, c, near.iter().copied(), points, now);
    let near = near.into_iter();
    named(body_in_rise(
        tree,
        c,
        ground,
        load,
        [from, to],
        &places_at,
        near,
    )?)
}

/// The first body of `ids`, on `ground` (or any other the crew's frame reaches), that the material of
/// `load` would meet as its carry's node goes from `from` to `to` (on `ground`, µm), each body where it stands now: the
/// same sweep a carry's every step is judged by ([`carry_room::Sweep`]). A body in a place is where `places_at` has it
/// (#9097); one whose place is not known (its thing away on its own course, a place nothing gives a point for) is left
/// out, as a step leaves it out. Any other whose place cannot be read in the crew's frame is taken to be in the way, as
/// a step takes it.
pub(super) fn body_in_rise(
    tree: &Tree,
    c: &Controller,
    ground: Id,
    load: &Load,
    [from, to]: [(Vec3, Quat); 2],
    places_at: &carry_room::PlacesAt,
    ids: impl Iterator<Item = Id>,
) -> R<Option<Id>> {
    let sweep = carry_room::Sweep::new(load, load.held()?, [from, to])
        .ok_or_else(|| refusal("carry-pose", "the load's rise cannot be read"))?;
    for id in ids {
        if carry_room::place_unknown(c, places_at, id) {
            continue;
        }
        if !clear_at(tree, c, ground, &sweep, places_at, id, None) {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

/// Whether body `id` is clear of `sweep` where it stands, or would be with its feet at `at` on its own node (#9257).
pub(super) fn clear_at(
    tree: &Tree,
    c: &Controller,
    ground: Id,
    sweep: &carry_room::Sweep,
    places_at: &carry_room::PlacesAt,
    id: Id,
    at: Option<Vec3>,
) -> bool {
    let still = |b: Id| {
        let mut body = *c.body(b)?;
        body.pose.position = at.unwrap_or(body.pose.position);
        Some([body; 2])
    };
    carry_room::body_path(tree, ground, c, &still, id, Some(places_at))
        .is_some_and(|path| sweep.clear(path))
}

/// The way `load` rises as its crew lifts it: from where it lies at `pose` to carrying height over a floor at `floor`,
/// µm. None where the load does not lie so.
pub(super) fn rise(load: &Load, pose: (Vec3, Quat), floor: i64) -> Option<[(Vec3, Quat); 2]> {
    let from = load.lying(pose).ok()?;
    let up = Vec3::new(from.0.x, floor.checked_add(load.carried)?, from.0.z);
    Some([from, (up, from.1)])
}

/// The bodies near enough to `load`, its middle at `at` on `ground`, for its material to meet one as it rises straight
/// up: those the index holds, standing or in a place, within half its length and [`ROOM`] on the plan of whichever
/// floor they are on. Of a crowd farther off none is looked at, so a build that waits costs the same however many the
/// world holds.
pub(super) fn near_rise(tree: &Tree, c: &Controller, ground: Id, load: &Load, at: Vec3) -> Vec<Id> {
    let square = |n: i64| i128::from(n) * i128::from(n);
    let half = (square(load.half.x) + square(load.half.y) + square(load.half.z)).isqrt();
    let reach = i64::try_from(half).unwrap_or(i64::MAX).saturating_add(ROOM);
    let near = c.near();
    near.peopled()
        .filter_map(|n| {
            let here = if n == ground {
                at
            } else {
                crate::swing::into_frame(tree, ground, at, n)?
            };
            Some(near.bodies_within(n, [here.x, here.z], reach))
        })
        .flatten()
        .map(|(id, _)| id)
        .collect()
}

/// More than the widest class's radius and the length of a body lying down, µm. A longer one that is left out is still
/// met by the lift's own check.
const ROOM: i64 = 4_000_000;

#[cfg(test)]
mod tests {
    use super::*;
    use replica::bodies::{Class, Family, Resource};
    use replica::encode::Name;
    use replica::kinds::sizes::Build;
    use replica::pose::{Frame, Pose, Support};
    use sim::activity::carry::Carry;
    use sim::ground::Piece;
    use sim::mover::Surface;

    fn humanoid() -> Family {
        let r = |s: &str| Resource {
            name: Name::new(s).unwrap(),
            class: Class::Locomotion,
            slot: None,
        };
        Family {
            name: Name::new("souls:humanoid").unwrap(),
            resources: vec![r("souls:leg-left"), r("souls:leg-right")],
        }
    }

    /// A long table (not a rack's part) lying on open ground with its length along x, lifted by its two side holds:
    /// straight up from where it lies to carrying height. Its two carriers beside their holds, 450 mm off its sides,
    /// are clear of it all the way; a third body standing on the table's place, or a carrier standing inside its
    /// outline, is named and the lift refused; a third body 2 m off is not in its way. For a load held beside its
    /// carriers (#8486) that same carrier is `clear::meets`' to judge, and the third body is named as before.
    #[test]
    fn a_body_where_the_load_rises_is_named_before_the_lift() {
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
        let floor = Surface::new(
            ground,
            vec![Piece {
                outline: vec![vec![
                    [-20_000, 0, -20_000],
                    [20_000, 0, -20_000],
                    [20_000, 0, 20_000],
                    [-20_000, 0, 20_000],
                ]],
                vertices: vec![
                    [-20_000, 0, -20_000],
                    [20_000, 0, -20_000],
                    [20_000, 0, 20_000],
                    [-20_000, 0, 20_000],
                ],
                triangles: vec![[0, 2, 1], [0, 3, 2]],
                ground: sim::gaits::Ground::Dry,
            }],
        );
        let scope = replica::ids::Scope([0x46; 16]);
        let id = |n| Id::new(scope, n).unwrap();
        let risen = |feet: &[Vec3], beside: bool| {
            let mut c = Controller::new();
            for (k, at) in feet.iter().enumerate() {
                let frame = Pose {
                    frame: Frame {
                        node: ground,
                        slot: None,
                    },
                    position: *at,
                    orientation: Quat::IDENTITY,
                    support: Support::Surface {
                        surface: ground,
                        height: 0,
                    },
                }
                .frame;
                let placed = floor
                    .place_built(
                        id(k as u64 + 1),
                        frame,
                        *at,
                        Quat::IDENTITY,
                        Build::STANDARD,
                    )
                    .unwrap();
                c.add_built(humanoid(), placed, Build::STANDARD).unwrap();
            }
            let from = load.lying((Vec3::ZERO, Quat::IDENTITY)).unwrap();
            let hands = Carry::pose_at(feet[0], feet[1], load.carried).unwrap();
            let up = Carry::straight_up(from, hands);
            let way = [from, up];
            if beside {
                let ends = [0, 1].map(|k| (id(k as u64 + 1), feet[k]));
                let crew = super::super::holders_stand(&c, ends.iter());
                assert_eq!(crew.len(), 2);
                for holder in &crew {
                    assert_eq!((holder.radius, holder.height), (280_000, 1_750_000));
                }
                let met = sim::activity::carry::clear::meets(&load, &way, &crew).unwrap();
                assert_eq!(met, None, "no deeper into its carriers straight up");
                others_clear(tree, &c, ground, &load, way, &crew, None, 0)
            } else {
                bodies_clear(tree, &c, ground, &load, way, &Default::default())
            }
            .map_err(|r| (r.name, r.detail))
        };
        let rise = |feet: &[Vec3]| risen(feet, false);
        let (front, back) = (
            Vec3::new(700_000, 0, 900_000),
            Vec3::new(-700_000, 0, -900_000),
        );
        assert_eq!(
            rise(&[front, back]),
            Ok(()),
            "its carriers beside their holds"
        );
        assert_eq!(
            rise(&[front, back, Vec3::new(0, 0, 2_500_000)]),
            Ok(()),
            "a body 2 m off its side"
        );
        let (name, detail) = rise(&[front, back, Vec3::new(300_000, 0, 100_000)]).unwrap_err();
        assert_eq!(name, "carry-load-blocked");
        assert!(
            detail.contains(&show(id(3))),
            "names the body on its place: {detail}"
        );
        // A carrier inside its outline (200 mm off its long axis, the table 450 mm to each side).
        let over = Vec3::new(700_000, 0, 200_000);
        let (name, detail) = rise(&[over, back]).unwrap_err();
        assert_eq!(name, "carry-load-blocked");
        assert!(detail.contains(&show(id(1))), "names the carrier: {detail}");
        assert_eq!(risen(&[over, back], true), Ok(()), "it keeps that overlap");
        let third = Vec3::new(-300_000, 0, 100_000);
        let (name, detail) = risen(&[over, back, third], true).unwrap_err();
        assert_eq!(name, "carry-load-blocked");
        assert!(
            detail.contains(&show(id(3))),
            "names the other body: {detail}"
        );
        let off = Vec3::new(0, 0, 9_000_000);
        assert_eq!(risen(&[over, back, off], true), Ok(()), "one 9 m off");
    }
}
