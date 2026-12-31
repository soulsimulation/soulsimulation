//! How a part rests, and the way one is fed out of its place.

use super::*;

/// One kind's resting geometry, as [`Engine::resting`] looked it up: its entry, and the boxes and slot points it gives.
pub(super) struct KindRest<'a> {
    pub(super) entry: std::borrow::Cow<'a, Json>,
    pub(super) solids: Result<Option<Value>, String>,
    pub(super) slots: Option<Value>,
    /// The places for things to which the entry gives a point; read at a start alone.
    pub(super) pointed: BTreeSet<u64>,
}

/// The joined-part rule read from the engine's entries, kept for as long as they are the same allocation (#9440): it
/// takes every entry parsed again. A definition gives the engine other entries, and they are read then.
#[derive(Default)]
pub(super) struct Resting(std::sync::Mutex<Option<(Arc<Json>, Arc<sim::structure::Structure>)>>);

impl Resting {
    pub(super) fn structure(&self, entries: &Arc<Json>) -> Arc<sim::structure::Structure> {
        let mut kept = self.0.lock().unwrap_or_else(|e| e.into_inner());
        match &*kept {
            Some((of, s)) if Arc::ptr_eq(of, entries) => Arc::clone(s),
            _ => {
                let s = Arc::new(sim::structure::Structure::from_entries(entries));
                *kept = Some((Arc::clone(entries), Arc::clone(&s)));
                s
            }
        }
    }
}

/// What a part fed into bay `bay` must not meet (FOR-FABLE 6): `ground`'s fixed geometry, and every other part
/// seated in the bay by its kind's bounds as `loads` has them, each with the heights it spans above `floor` (the
/// crew's feet, µm in the ground's frame, as [`sim::activity::carry::node_way`] reads them). A
/// beam or a joist is too low to be cut out of a walker's ground where it lies, so the ground's own geometry leaves
/// it out; seated at knee or head height it is still there to a part slid past it. `but` moves, the crew's own node or
/// a seated part, and is not read: neither among the seated parts nor, with boxes of its own, among the ground's. The
/// bay itself, asked where nothing of it moves, leaves out nothing.
pub(super) fn bay_fixed(
    tree: &Tree,
    loads: &BTreeMap<String, Load>,
    ground: Id,
    bay: Id,
    but: Id,
    floor: i64,
) -> Option<Fixed> {
    let mut fixed = Fixed::of(tree, ground).ok()?;
    if but != bay {
        fixed = fixed.without(tree, ground, but).ok()?;
    }
    let (mut quads, mut heights) = (fixed.quads.clone(), fixed.heights.clone());
    let (bh, gh) = (tree.handle(bay)?, tree.handle(ground)?);
    for &c in tree.children(bh)?.iter() {
        let n = tree.node(c)?;
        if n.id() == but {
            continue;
        }
        let Some(l) = loads.for_kind(n.kind().as_str()) else {
            continue;
        };
        let x = sim::ground::scene::xform_to(tree, c, gh).ok()?;
        let (m, h) = (l.middle, l.half);
        let corner = |sx: i64, sz: i64| {
            x.point(Vec3::new(m.x + sx * h.x, m.y, m.z + sz * h.z))
                .ok()
                .map(|p| [p.x, p.z])
        };
        let q = [
            corner(1, 1)?,
            corner(1, -1)?,
            corner(-1, -1)?,
            corner(-1, 1)?,
        ];
        let y = x.point(m).ok()?.y;
        quads.push(q);
        heights.push([y - h.y - floor, y + h.y - floor]);
    }
    Some(Fixed::with_heights(quads, heights))
}

/// A planned way out of a place ([`way_out`]): the place left, the track from it, and the crew's reach.
pub(super) type WayOut = (
    replica::pose::Frame,
    Vec<(Vec3, replica::pose::Quat)>,
    i64,
    Option<crate::assembly::Fed>,
);

/// #9169: a seated part fed out, admitted ([`feed_out`]): the ends its take is written from (where its end carriers
/// stand when it is over their hands, brought back to its seat), the feed in from where the way out ends, and the
/// crew's node there.
pub(super) struct FedOut {
    pub(super) ends: (Vec3, Vec3),
    pub(super) fed: crate::assembly::Fed,
    pub(super) start: (Vec3, replica::pose::Quat),
}

/// Why a crew does not feed its part out from where it stands ([`feed_out`]): the one told to stand elsewhere, else why
/// it is fed out from neither side, and how many of the crew stand in place.
pub(super) type NotFed = (Option<NoLift>, String, usize);

/// How long a refused feed-out's answer is kept while its crew stands where it stood (#7793, as #9186 keeps a put's), µs.
pub(super) const FEED_KEPT: Micros = 1_000_000;

/// #7793: what a feed-out was refused with, and what it was asked for: the part, and the crew's ends where they stood.
/// It costs a sweep along the part's whole length for two orders and two sides, and one unseat asks it up to three
/// times, each member in turn.
pub(super) struct FeedKept {
    pub(super) part: Id,
    pub(super) ends: [(Id, Vec3); 2],
    pub(super) at: Micros,
    pub(super) why: NotFed,
}

/// `ask`, or what it was refused with less than [`FEED_KEPT`] ago for the same part and the same ends. A feed-out that
/// is admitted is never kept: it is used at once.
pub(super) fn kept_feed(
    kept: &mut BTreeMap<Id, FeedKept>,
    crew: Id,
    (part, ends, now): (Id, [(Id, Vec3); 2], Micros),
    ask: impl FnOnce() -> Result<Option<FedOut>, NotFed>,
) -> Result<Option<FedOut>, NotFed> {
    if let Some(k) = kept.get(&crew)
        && k.part == part
        && k.ends == ends
        && now - k.at < FEED_KEPT
    {
        return Err(k.why.clone());
    }
    let r = ask();
    match &r {
        Ok(_) => {
            kept.remove(&crew);
        }
        Err(why) => {
            let why = why.clone();
            let at = now;
            kept.insert(
                crew,
                FeedKept {
                    part,
                    ends,
                    at,
                    why,
                },
            );
        }
    }
    r
}

/// The `grips` of a load of `kind` in its carry's slot, at `at` there, and with them the points only one apart from the
/// crew takes it at: each as a member apart may take it, `held` by some already, and its hold.
pub(super) fn grip_points(
    [grips, over]: [&BTreeMap<String, Vec<Grip>>; 2],
    (kind, l): (&str, &Load),
    (load, at): (Id, (Vec3, replica::pose::Quat)),
    held: &[grips::Hold],
) -> Vec<(crate::held_way::Grip, grips::Hold)> {
    let Some(g) = grips.for_kind(kind) else {
        return Vec::new();
    };
    let over = over.for_kind(kind).into_iter().flatten();
    g.iter()
        .chain(over)
        .filter_map(|g| {
            let hold = grips::hold_at(g, l, at, load).ok()?;
            let point = |p| at.0.plus(at.1.rotate(p).ok()?).ok();
            let [a, b] = hold.hands;
            let holds = held.iter().filter(|x| x.grip == g.name);
            let grip = crate::held_way::Grip {
                at: point(hold.middle())?,
                hands: match g.hand_offsets {
                    Some(_) => Some([point(a)?, point(b)?]),
                    None => None,
                },
                needs: hold.needs(),
                by: holds.map(|x| x.body).collect(),
            };
            Some((grip, hold))
        })
        .collect()
}

/// What an unseat's take would be from two ends' places ([`crate::assembly::Assembly::take_check`]).
pub(super) type TakeFrom<'a> =
    dyn Fn((Vec3, Vec3)) -> R<(crate::assembly::Taken, (Vec3, replica::pose::Quat))> + 'a;

/// #9169: the way out of its place of a part that rests on others, for a crew of two: the feed in run backwards.
/// Along its length as it is seated, to either side, it is slid level off what bears it until it is clear, then
/// lowered into its carriers' hands; [`crate::assembly::fed`] admits it as the feed in from there, so the one who
/// would walk it in stands at its outer end and walks it out, and the one who would let it go takes hold again as
/// it comes within reach. `front` and `back` are the crew's ends where each stands now. Admitted only for a crew
/// standing where that feed in would have left it (within [`crate::assembly::PLACED`]); else the first one out of
/// place and where it stands, or None when the part is fed out from neither side. `lies_in`: the build on a floor of
/// which the part lies loose (#9142), when it is not in a place of one.
#[allow(clippy::too_many_arguments)]
pub(super) fn feed_out(
    tree: &Tree,
    loads: &BTreeMap<String, Load>,
    c: &Controller,
    town: &sim::walk::town::Town,
    (ground, lies_in): (Id, Option<Id>),
    part: Id,
    load: &Load,
    [(front, f), (_, k)]: [(Id, Vec3); 2],
    check: &TakeFrom,
) -> Result<Option<FedOut>, NotFed> {
    use crate::assembly::{Carrier, PLACED};
    // Why the first way tried is not one, for the refusal of a part with no way out at all.
    let mut why: Option<String> = None;
    let pose = (|| {
        let x =
            sim::ground::scene::xform_to(tree, tree.handle(part)?, tree.handle(ground)?).ok()?;
        let axis = load.lies_along(x.rot).ok()??;
        let m = x.rot.rotate(load.middle).ok()?;
        Some(([x.pos.x + m.x, x.pos.z + m.z], axis, x.pos.y))
    })();
    let Some((middle, axis, lies)) = pose else {
        return Ok(None);
    };
    let stands_in = || tree.node(tree.handle(part)?)?.parent();
    let Some(bay) = lies_in.or_else(stands_in) else {
        return Ok(None);
    };
    // #9142: one that lies on a floor is slid out as if it lay in the middle of it, wherever it does.
    let off_floor = lies_in.and_then(|plan| {
        let at = Vec3::new(middle[0], lies, middle[1]);
        let m = steps::lies_above::middle_of_floor(tree, (plan, ground), at)?;
        Some([m[0] - middle[0], m[1] - middle[1]])
    });
    let [lo, hi] = load.places();
    let at = |along: i64, y: i64| {
        let p = Load::stand_at(middle, axis, [along, 0]);
        Vec3::new(p[0], y, p[1])
    };
    let walkable =
        |body: Id, a: Vec3, b: Vec3| !c.carried(body) && way_is_ground(c, town, ground, body, a, b);
    let off =
        |a: Vec3, b: Vec3| (i128::from(a.x - b.x).pow(2) + i128::from(a.z - b.z).pow(2)).isqrt();
    // The nearest way to being in place: how far its crew is from it, who is told, and how many stand in place.
    // Nearest: the least to walk for those who hold it at its seat, then for all of them.
    let mut told: Option<((i128, i128), NoLift, usize)> = None;
    for (fv, kv) in [(at(hi, f.y), at(lo, k.y)), (at(lo, f.y), at(hi, k.y))] {
        let (t, slot) = match check((fv, kv)) {
            Ok(v) => v,
            Err(r) => {
                why.get_or_insert(format!("taken from its ends: {}: {}", r.name, r.detail));
                continue;
            }
        };
        let Ok(held) = load.held_at(slot.0, slot.1) else {
            continue;
        };
        let floor = t.to.0.y - held.carried;
        // What the feed in is judged against ([`bay_fixed`]), the part itself left out: it is the one that moves.
        let Some(fixed) = bay_fixed(tree, loads, ground, bay, part, floor) else {
            continue;
        };
        let fx = &fixed;
        // Each leg is swept as a way out of a place is (#8511): seated, the part touches what bears it, and what
        // it is seated in is not in its way.
        let Some((material, _)) = installed(tree, loads, ground, part) else {
            continue;
        };
        let material = material.seen_from(floor);
        let rest = t.from;
        let clear = |_: &Tree, a: (Vec3, replica::pose::Quat), b: (Vec3, replica::pose::Quat)| {
            let (place, hands) = if b == rest { (b, a) } else { (a, b) };
            match sim::assembly::straight(&material, &held, floor, place, hands)? {
                None => Ok(()),
                Some(_) => Err(crate::assembly::way_blocked(
                    None,
                    "would pass through what is installed on its way out",
                )
                .refusal),
            }
        };
        let bears =
            |_: &Tree, at| sim::activity::carry::node_bears(fx, &held, floor, at).unwrap_or(false);
        let walk = |_: &Tree, body: Id, a: Vec3, b: Vec3| {
            walkable(body, a, b) && walks_beside(&material, a, b, class_radius(c, body))
        };
        let radius = |b: Id| class_radius(c, b);
        // How far the floor's middle is from the part's, the way its crew faces.
        let off_middle = off_floor.map_or(0, |[x, z]| {
            let faces = t.from.1.rotate(Vec3::new(1 << 20, 0, 0));
            faces.map_or(0, |u| {
                let along = i128::from(x) * i128::from(u.x) + i128::from(z) * i128::from(u.z);
                i64::try_from(along >> 20).unwrap_or(0)
            })
        });
        for side in [1, -1] {
            let mut feed = crate::assembly::Feed::out(&held, &clear, &bears, &walk, &radius);
            feed.place = (feed.place + side * off_middle).max(-feed.half_length);
            let Some(p) = crate::assembly::fed_from_side(tree, t.from, t.to.0.y, &feed, side)
            else {
                why.get_or_insert(
                    "no place along its length is clear to slide it out to".to_owned(),
                );
                continue;
            };
            let start = (p, t.to.1);
            let (dx, dz) = (p.x - t.to.0.x, p.z - t.to.0.z);
            let from: Vec<Carrier> = t
                .carriers
                .iter()
                .map(|e| Carrier {
                    feet: Vec3::new(e.feet.x + dx, e.feet.y, e.feet.z + dz),
                    ..*e
                })
                .collect();
            let mut fed = match crate::assembly::fed(tree, &from, start, t.from, &feed) {
                Ok(fed) => fed,
                Err(r) => {
                    why.get_or_insert(format!("{}: {}", r.name, r.detail));
                    continue;
                }
            };
            // Where each stands as the way out starts: a walker at its walk's end, by the seated part; one who let
            // go where it stepped off the line, or on the line where it let go; any other where it stood.
            let mut missed: Option<(i128, NoLift)> = None;
            let (mut total, mut holders, mut placed) = (0, 0, 0);
            for e in &from {
                let here = if e.body == front { f } else { k };
                let walks = fed.walks.iter().position(|w| w.body == e.body);
                let aside = fed.asides.iter().position(|(w, _)| w.body == e.body);
                let (stands, also, what) = match (walks, aside) {
                    (Some(n), _) => (fed.walks[n].to, None, "holds the part where it is seated"),
                    (None, Some(n)) => (
                        fed.asides[n].0.to,
                        Some(e.feet),
                        "waits to take hold of the part as it comes out",
                    ),
                    (None, None) => (e.feet, None, "holds the part as it comes out"),
                };
                let d = also.map_or(off(here, stands), |a| off(here, stands).min(off(here, a)));
                if d <= i128::from(PLACED) {
                    // Its step back onto the line starts from where it stands.
                    if let Some(n) = aside {
                        fed.asides[n].0.to = here;
                    }
                    placed += 1;
                    continue;
                }
                total += d;
                if walks.is_some() {
                    holders += d;
                }
                let who = if e.body == front {
                    Holder::Front
                } else {
                    Holder::Back
                };
                missed.get_or_insert((
                    0,
                    NoLift::OffGrip(OffGrip {
                        name: "part.grip-out-of-reach",
                        words: format!(
                            "fed out, {} stands {} mm from where it {what}",
                            show(e.body),
                            d / 1000
                        ),
                        who,
                        to: [stands.x, stands.z],
                    }),
                ));
            }
            match missed {
                None => {
                    return Ok(Some(FedOut {
                        ends: (fv, kv),
                        fed,
                        start,
                    }));
                }
                Some((_, n)) => {
                    if told
                        .as_ref()
                        .is_none_or(|(least, ..)| (holders, total) < *least)
                    {
                        told = Some(((holders, total), n, placed));
                    }
                }
            }
        }
    }
    match (told, why) {
        (Some((_, n, placed)), _) => Err((Some(n), String::new(), placed)),
        (None, Some(why)) => Err((None, why, 0)),
        (None, None) => Ok(None),
    }
}
