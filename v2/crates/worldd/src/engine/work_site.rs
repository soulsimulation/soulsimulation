//! The ground around a piece of work: where one stands, what is near, what is overhead.

use super::*;

/// The assembly an activity works on, for a join's reach (#9184): the activity's own node is on it, and the structure
/// rule reads its kind as an assembly's. Its places are its slots' points, filled or open, on the floor it stands on.
pub(super) struct WorkSite {
    pub(super) id: Id,
    /// The nearest node above it a body stands on.
    pub(super) floor: Id,
    /// Each place's point in `floor`'s frame, µm.
    pub(super) places: Vec<Vec3>,
}

impl WorkSite {
    /// `activity`'s, or None when it works on none, or on one with no place on a floor. One walk up to the floor and
    /// one pass over the assembly's slots.
    pub(super) fn of(
        tree: &Tree,
        asm: Option<&crate::assembly::Assembly>,
        town: &sim::walk::town::Town,
        activity: Id,
    ) -> Option<WorkSite> {
        WorkSite::at(
            tree,
            asm,
            town,
            tree.node(tree.handle(activity)?)?.parent()?,
        )
    }

    /// Assembly `id`'s own (#9242).
    pub(super) fn at(
        tree: &Tree,
        asm: Option<&crate::assembly::Assembly>,
        town: &sim::walk::town::Town,
        id: Id,
    ) -> Option<WorkSite> {
        let h = tree.handle(id)?;
        let n = tree.node(h)?;
        asm.filter(|a| a.is_assembly(n.kind().as_str()))?;
        let mut floor = n.parent()?;
        while !town.surfaces.contains_key(&floor) {
            floor = tree.node(tree.handle(floor)?)?.parent()?;
        }
        let places: Vec<Vec3> = sim::ground::scene::slot_points(tree, h, tree.handle(floor)?)
            .ok()?
            .into_iter()
            .map(|(_, p)| p)
            .collect();
        (!places.is_empty()).then_some(WorkSite { id, floor, places })
    }

    /// The place nearest the point `p` of the floor (x, z µm) on the plan, and how far it is; the first listed of two.
    pub(super) fn nearest(&self, p: [i64; 2]) -> Option<(i128, Vec3)> {
        self.places
            .iter()
            .map(|q| (plan_gap([q.x, q.z], p), *q))
            .min_by_key(|(d, _)| *d)
    }

    /// How far one standing at `(on, p)` is from the nearest place, µm: 0 on a part of the assembly itself (a floor laid
    /// in it), None on any other floor than the assembly's.
    pub(super) fn gap(&self, tree: &Tree, (on, p): (Id, [i64; 2])) -> Option<i128> {
        if on == self.floor {
            return self.nearest(p).map(|(d, _)| d);
        }
        let mut at = on;
        while at != self.id {
            at = tree.node(tree.handle(at)?)?.parent()?;
        }
        Some(0)
    }

    /// Where `body`, at `from`, may stand to join within `most` µm of a place: round the place nearest it, on the side
    /// it comes from first, half of `most` off, then nearer and farther; where a walk of its own may end
    /// ([`sim::walk::town::Town::walk_spot`]) and nobody stands now; clear of `ways` where there is such a place. None
    /// when no place is found.
    pub(super) fn stand(
        &self,
        town: &sim::walk::town::Town,
        c: &Controller,
        body: Id,
        from: Option<(Id, [i64; 2])>,
        most: i64,
        ways: &[steps::Way],
    ) -> Option<Stand> {
        /// The eighths of `most` tried, in order: at least a quarter of it is left for a walk that ends short.
        const EIGHTHS: [i64; 6] = [4, 3, 5, 2, 6, 1];
        let here = from.filter(|f| f.0 == self.floor).map(|f| f.1);
        let (gap, near) = match here {
            Some(p) => self.nearest(p)?,
            None => (0, *self.places.first()?),
        };
        let look = |ways: &[steps::Way]| {
            let look = Look::new(
                self,
                town,
                c,
                body,
                here,
                ([near.x, near.z], gap),
                ways,
                &[],
            )?;
            EIGHTHS.iter().find_map(|k| look.at(most / 8 * k, &ROUND))
        };
        // #9242: clear of the work first, for whoever joins last or stays apart waits there; else as near as it must be.
        let at = look(ways).or_else(|| look(&[]))?;
        Some(Stand {
            on: self.floor,
            at: [at.x, at.y, at.z],
            again: true,
            carried: false,
        })
    }

    /// What one who doesn't work on it stands clear of (#9242): its places, filled or open, and the loose parts they take
    /// ([`steps::loose_ways`]).
    pub(super) fn ways(
        &self,
        of: (&Rules, &BTreeMap<String, Load>),
        tree: &Tree,
    ) -> Option<Vec<steps::Way>> {
        let mut ways = (self.places.iter())
            .map(|p| ([*p, *p], steps::STEP_CLEAR_WORK))
            .collect();
        steps::loose_ways(of, tree, self.id, self.floor, None, &mut ways)?;
        Some(ways)
    }

    /// Where `body` may stand beside it, clear of `ways` and of the points `taken` (#9242): out from the middle of its
    /// places, the nearest such point on the side the body comes from, else the nearest on any other, where a walk of
    /// its own may end and nobody stands now, within [`steps::STEP_CLEAR_MOST`] of that middle, then within
    /// [`steps::STEP_CLEAR_FAR`]. With all of that taken it is sent into the crowd, still clear of `ways`: its walk ends
    /// as near as they let it. None where no ground is clear of them.
    pub(super) fn aside(
        &self,
        town: &sim::walk::town::Town,
        c: &Controller,
        body: Id,
        ways: &[steps::Way],
        taken: &[(Id, [i64; 2])],
    ) -> Option<Vec3> {
        let n = i64::try_from(self.places.len()).ok().filter(|n| *n > 0)?;
        let mean = |of: fn(&Vec3) -> i64| self.places.iter().map(|p| of(p) / n).sum::<i64>();
        let middle = [mean(|p| p.x), mean(|p| p.z)];
        let here = Some(sim::index::place_of(c.body(body)?)).filter(|(on, _)| *on == self.floor);
        let here = here.map(|(_, p)| p);
        let gap = here.map_or(0, |p| plan_gap(middle, p));
        let mut look = Look::new(self, town, c, body, here, (middle, gap), ways, taken)?;
        let (ahead, round) = ROUND.split_at(5);
        let rings = |to: i64| to / steps::STEP_CLEAR_PITCH;
        let find = |look: &Look<'_>, of: std::ops::RangeInclusive<i64>| {
            [ahead, round].into_iter().find_map(|side| {
                (of.clone()).find_map(|k| look.at(k * steps::STEP_CLEAR_PITCH, side))
            })
        };
        let (near, far) = (rings(steps::STEP_CLEAR_MOST), rings(steps::STEP_CLEAR_FAR));
        find(&look, 0..=near)
            .or_else(|| find(&look, near + 1..=far))
            .or_else(|| {
                look.taken.clear();
                find(&look, 0..=near)
            })
    }
}

/// Sixteen ways round, the nearest to straight first: (cos, sin) in thousandths.
pub(super) const ROUND: [(i64, i64); 16] = [
    (1000, 0),
    (924, 383),
    (924, -383),
    (707, 707),
    (707, -707),
    (383, 924),
    (383, -924),
    (0, 1000),
    (0, -1000),
    (-383, 924),
    (-383, -924),
    (-707, 707),
    (-707, -707),
    (-924, 383),
    (-924, -383),
    (-1000, 0),
];

/// A look round a point of an assembly's floor for ground `body` may be sent to stand on ([`WorkSite`]).
struct Look<'a> {
    pub(super) town: &'a sim::walk::town::Town,
    pub(super) body: &'a sim::mover::Body,
    pub(super) floor: Id,
    pub(super) from: [i64; 2],
    /// The unit way from there to the body, in millionths; along the floor's x when there is none.
    pub(super) way: (i64, i64),
    /// The height to look for ground at: the body's own on its floor, else the lowest place's.
    pub(super) level: i64,
    /// What it is to stand clear of, and how much farther from it than that says: its own room.
    pub(super) ways: &'a [steps::Way],
    pub(super) more: i64,
    /// Where others stand on that floor, or are sent to.
    pub(super) taken: Vec<[i64; 2]>,
}

impl<'a> Look<'a> {
    /// Round `from`, which is `gap` from where the body stands, at `here` on that floor.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        site: &WorkSite,
        town: &'a sim::walk::town::Town,
        c: &'a Controller,
        id: Id,
        here: Option<[i64; 2]>,
        (from, gap): ([i64; 2], i128),
        ways: &'a [steps::Way],
        taken: &[(Id, [i64; 2])],
    ) -> Option<Self> {
        let way = match here {
            Some(p) if gap > 0 => {
                let unit = |to: i64, at: i64| {
                    i64::try_from((i128::from(to) - i128::from(at)) * 1_000_000 / gap).ok()
                };
                (unit(p[0], from[0])?, unit(p[1], from[1])?)
            }
            _ => (1_000_000, 0),
        };
        let body = c.body(id)?;
        let level = match here.and_then(|_| feet(body)) {
            Some(f) if body.pose.frame.node == site.floor => f.y,
            _ => site.places.iter().map(|p| p.y).min()?,
        };
        let others = (c.bodies().filter(|b| b.id != id)).map(sim::index::place_of);
        let others = others.chain(taken.iter().copied());
        Some(Look {
            town,
            body,
            floor: site.floor,
            from,
            way,
            level,
            ways,
            more: class_radius(c, id) * 1000 + steps::STEP_CLEAR_MORE,
            taken: (others.filter(|(on, _)| *on == site.floor))
                .map(|(_, p)| p)
                .collect(),
        })
    }

    /// The first point `r` from there, one of `round` after the other, that is clear and where a walk of the body's own
    /// may end ([`sim::walk::town::Town::walk_spot`]).
    pub(super) fn at(&self, r: i64, round: &[(i64, i64)]) -> Option<Vec3> {
        // More than this from each of them, as squares: asked of many points and many bodies.
        let room = i128::from(2 * replica::kinds::sizes::Size::Large.radius_mm() * 1000 + 1);
        let apart = |t: &[i64; 2], p: Vec3| {
            let (dx, dz) = (
                i128::from(t[0]) - i128::from(p.x),
                i128::from(t[1]) - i128::from(p.z),
            );
            dx * dx + dz * dz >= room * room
        };
        let way = self.way;
        round.iter().find_map(|(cos, sin)| {
            let (x, z) = (way.0 * cos - way.1 * sin, way.0 * sin + way.1 * cos);
            let off = |u: i64| i64::try_from(i128::from(u) * i128::from(r) / 1_000_000_000).ok();
            let p = Vec3::new(
                self.from[0].checked_add(off(x)?)?,
                self.level,
                self.from[1].checked_add(off(z)?)?,
            );
            let clear = self.clear(p) && self.taken.iter().all(|t| apart(t, p));
            clear
                .then(|| self.town.walk_spot(self.body, self.floor, p))
                .flatten()
        })
    }

    /// Whether `p` is clear of all it is to stand clear of.
    pub(super) fn clear(&self, p: Vec3) -> bool {
        (self.ways.iter()).all(|(w, by)| steps::clear_of_way(p, *w, by + self.more))
    }
}

/// Where a carry with no sample is found, for [`Carry::release`]: the node's pose, and its carriers' floor when known.
pub(crate) type Here = ((Vec3, replica::pose::Quat), Option<i64>);

/// Count only an automatic stop on the way. A recovered carry has an explicit
/// landing pose. A Soul's request (including a departure) has its own cause.
pub(super) fn interrupted_delivery(why: &str, by: Option<(Id, Id)>, here: Option<Here>) -> bool {
    by.is_none() && here.is_none() && matches!(why, "souls:carry-blocked" | "souls:carriers-apart")
}

/// The bodies outside `holders` that stand inside `outline` (a load's on the plan, in `ground`'s frame), each by its
/// own class's radius (#7129: where a load would land on a body that does not hold it): those on `ground`, and (#9122)
/// those on another node that stand there beside the carriers' floor at `level` ([`beside_in`]: just inside a doorway),
/// each read in `ground`'s frame, one in a place where the thing's entry puts it too (#9224, `places`).
pub(super) fn under(
    c: &Controller,
    tree: &Tree,
    on: (Id, i64),
    outline: &sim::activity::carry::Quad,
    holders: &[Id],
    places: carry_room::PlacesNow<'_>,
) -> BTreeSet<Id> {
    let on = (&Onto::with_places(on.0, places), on.1);
    c.ids()
        .filter(|id| !holders.contains(id))
        .filter(|id| {
            let Some(p) = beside_in(tree, c, on, *id) else {
                return false;
            };
            let r = c
                .build(*id)
                .map_or(sim::ground::HUMAN_RADIUS, |b| b.size.radius_mm())
                * 1000;
            stands_in(outline, p, r)
        })
        .collect()
}

/// Whether a body of radius `r` at `p` (µm) stands inside `outline`.
pub(super) fn stands_in(outline: &sim::activity::carry::Quad, p: [i64; 2], r: i64) -> bool {
    let square = [
        [p[0] - r, p[1] - r],
        [p[0] + r, p[1] - r],
        [p[0] + r, p[1] + r],
        [p[0] - r, p[1] + r],
    ];
    sim::activity::carry::overlap(outline, &square)
}

/// Where side carrier `body` is among `carry`'s sides when the carry goes on without it (0.135 C5): its load's crew is
/// still there with it gone. None for a front or back, or a side the load cannot do without.
pub(super) fn side_goes_on(carry: &Carry, body: Id) -> Option<usize> {
    carry
        .sides
        .iter()
        .position(|(b, _)| *b == body)
        .filter(|_| (carry.sides.len() + 1) as u64 >= carry.load.crew)
}

pub(super) fn for_ends(load: Load, c: &Controller, front: Id, back: Id) -> R<Load> {
    load.for_ends(
        [front, back].map(|b| c.build(b).unwrap_or(replica::kinds::sizes::Build::STANDARD)),
    )
}

/// Carry geometry uses the supporting surface in the body's own frame. A floating root rides above it.
pub(super) fn feet(m: &sim::mover::Body) -> Option<Vec3> {
    let mut at = m.pose.position;
    if let replica::pose::Support::Surface { height, .. } = m.pose.support {
        at.y = at.y.checked_sub(height)?;
    }
    Some(at)
}

/// #8833: a crew's refusal as its asker is answered it. A carrier out of reach of its grip ([`OffGrip`]) is told
/// where to stand in the words, as before, and as a fact too, the place on the floor the crew stands on (`ground`)
/// at that carrier's own height, when the carrier is the one that asks: `asker`, its body and the open ground, on
/// which the words give the plan alone. Another member's place is no step of the asker's, so it stays words. The
/// ends and the sides are each carrier's body and where it stands; `about` is the load.
pub(super) fn grip_told(
    n: NoLift,
    ground: Id,
    ((front, f), (back, k)): ((Id, Vec3), (Id, Vec3)),
    sides: &[(Id, Vec3)],
    about: Id,
    asker: Option<(Id, Id)>,
) -> Told {
    let o = match n {
        NoLift::Refused(r) => return Told::from(r),
        NoLift::OffGrip(o) => o,
    };
    let (who, y) = match o.who {
        Holder::Front => (front, f.y),
        Holder::Back => (back, k.y),
        Holder::Side(b) => (b, sides.iter().find(|s| s.0 == b).map_or(f.y, |s| s.1.y)),
    };
    let stand = Stand {
        on: ground,
        at: [o.to[0], y, o.to[1]],
        again: true,
        carried: false,
    };
    let open = asker.is_none_or(|(_, open)| open == ground);
    let told = Told::at(
        o.name,
        &format!("{}; next: ", o.words),
        (stand, open),
        "",
        "stand nearer to that grip, then ask again",
        Some(about),
    );
    if asker.is_some_and(|(body, _)| body == who) {
        told
    } else {
        // The words alone, as before, with no hiding check: safe only because a grip is measured only on a load that
        // is a child of the floor its carriers stand on (the lift refuses any other first, naming no place).
        Told::from(told.refusal)
    }
}

pub(super) fn stands(c: &Controller, body: Id) -> R<(Id, Vec3)> {
    c.body(body)
        .and_then(|m| Some((sim::index::place_of(m).0, feet(m)?)))
        .ok_or_else(|| refusal("body-unknown", show(body)))
}

/// #9123: whether crew `activity`'s member may step from `was` to `next` onto node `to` with its load: `to` is a floor
/// a carry may work on (one that stays put, [`one_floor`]) and the step keeps the member level with its crew (within
/// [`STEP_LEVEL`] of where it stood, read in the carry's frame): a doorway's threshold, not a lift's cabin or a drop.
pub(super) fn may_cross(
    tree: &Tree,
    carry: &Carry,
    activity: Id,
    step: Option<[sim::mover::Body; 2]>,
    to: Id,
) -> bool {
    let level = |m: &sim::mover::Body| feet_on(tree, carry.ground, m).map(|p| p.y);
    one_floor(tree, activity, to, Some(to)).is_ok()
        && step
            .and_then(|[was, next]| Some((level(&was)? - level(&next)?).abs() <= STEP_LEVEL))
            .unwrap_or(false)
}

/// The most a member's step onto another floor may raise or lower it, µm (#9123, [`may_cross`]).
const STEP_LEVEL: i64 = 250_000;

/// #9123: the floor carry `carry` is handed over to now, if any: the one node every one of `bodies` (its carriers and
/// its sides) stands on, when that is not the floor it works on, a carry may work there ([`one_floor`]) and the node
/// is on no track of a lift or a set-down with no step unwritten.
pub(super) fn handed_to(tree: &Tree, c: &Controller, carry: &Carry, bodies: &[Id]) -> Option<Id> {
    let mut on = bodies
        .iter()
        .map(|b| c.body(*b).map(|m| sim::index::place_of(m).0));
    let to = on.next()??;
    let all = on.all(|n| n == Some(to));
    (all && to != carry.ground
        && carry.hoist.is_none()
        && carry.staged.is_none()
        && one_floor(tree, carry.activity, to, Some(to)).is_ok())
    .then_some(to)
}

/// #9122: where body `m` stands, said in `ground`'s frame, whatever node it stands on: one on `ground` as [`feet`]
/// has it; one on another node (through a doorway, on another floor, in a place of a thing) carried from that node's
/// frame into `ground`'s. A carry reads every body so, its members and the bodies round it: positions of two nodes are
/// never compared as they are written. None for a body with no feet or whose node is not in `ground`'s tree.
///
/// A body in a slot is read at its slot's point plus its own, the slot's turn left out: right only for a slot that
/// is not turned against its node.
pub(super) fn feet_on(tree: &Tree, ground: Id, m: &sim::mover::Body) -> Option<Vec3> {
    feet_in(tree, &Onto::of(ground), m)
}

/// A ground and its move to the root, built once at the first body read on another node: for a call that reads many
/// bodies in one ground's frame ([`feet_in`]).
pub(super) struct Onto<'a> {
    pub(super) ground: Id,
    pub(super) at: std::cell::OnceCell<Option<sim::ground::scene::Xform>>,
    /// #9224: how a body in a place is placed ([`carry_room::place_now`]); none for a reader of a crew's own carriers,
    /// who stand, and of bodies in no place.
    pub(super) places: Option<carry_room::PlacesNow<'a>>,
}

impl<'a> Onto<'a> {
    /// For the crew's own carriers and bodies in no place: one in a place is read at the point its thing lists.
    pub(super) fn of(ground: Id) -> Self {
        Onto {
            ground,
            at: std::cell::OnceCell::new(),
            places: None,
        }
    }

    /// For the bodies round a carry, some of them seated (#9224).
    pub(super) fn with_places(ground: Id, places: carry_room::PlacesNow<'a>) -> Self {
        Onto {
            places: Some(places),
            ..Onto::of(ground)
        }
    }
}

/// [`feet_on`] in `on`'s ground, its move to the root built once for every body read through the same `on`.
pub(super) fn feet_in(tree: &Tree, on: &Onto<'_>, m: &sim::mover::Body) -> Option<Vec3> {
    point_in(tree, on, m, feet(m)?)
}

/// Point `p` of the frame body `m` is written in, said in `on`'s ground ([`feet_on`], for a reader that compares
/// poses as they are written, a floating root's height included).
pub(super) fn point_in(tree: &Tree, on: &Onto<'_>, m: &sim::mover::Body, p: Vec3) -> Option<Vec3> {
    let ground = on.ground;
    if sim::index::place_of(m).0 == ground {
        return Some(p);
    }
    let frame = m.pose.frame;
    let p = match frame.slot {
        Some(slot) => {
            let at = match on.places {
                Some(s) => carry_room::place_now(tree, frame, Some(s.points), s.now)?,
                None => sim::ground::scene::slot_point(tree, tree.handle(frame.node)?, slot)?,
            };
            p.plus(at).ok()?
        }
        None => p,
    };
    let read = || sim::ground::scene::xform_to(tree, tree.handle(ground)?, tree.root()).ok();
    let at = on.at.get_or_init(read);
    crate::swing::into(tree, frame.node, p, at.as_ref()?)
}

/// [`feet_on`] for the body `body` of `c`, `body-unknown` when it has none or cannot be read there.
pub(super) fn stands_on(tree: &Tree, c: &Controller, ground: Id, body: Id) -> R<Vec3> {
    c.body(body)
        .and_then(|m| feet_on(tree, ground, m))
        .ok_or_else(|| refusal("body-unknown", show(body)))
}

/// How far a member of `kind` steps to its place, µm: as far as its moves at another member reach (0.134 T1), the
/// shortest of them; none where it makes none, or moves on the beat.
pub(super) fn step_of(library: &[Move], kind: &ActivityKind) -> Option<i64> {
    let roles = kind.roles.iter().filter(|_| !kind.beat);
    roles
        .flat_map(|r| r.moves().map(|m| (m, r.at_own_place())))
        .filter_map(|(mv, listed)| {
            (library.iter()).find(|m| m.name == *mv && sim::moves::at_other(m, listed))
        })
        .map(|m| m.reach)
        .min()
}

/// Where the two of `pair` (each with its role, in the order the activity will hold them) will stand once they have
/// taken their places (`places::ahead`), on free ground (#11932, `places::lay`, as `pending_places` lays them).
/// Refused where a thing stands on a place or between the two and there is no free ground as near as `kind` allows: it
/// is named; ground not yet asked about after [`AT_ONCE`](sim::activity::places::AT_ONCE) refuses nothing. Nor does what
/// is no thing (water, a slope): they stay where they stand. With no `town` they are not
/// laid: those of an activity that has begun, or whose kind doesn't say they stand across from each other.
pub(super) fn laid_ahead(
    c: &Controller,
    town: Option<&sim::walk::town::Town>,
    kind: &ActivityKind,
    step: Option<i64>,
    pair: [(Id, &replica::activity::Role); 2],
) -> R<Vec<Option<Vec3>>> {
    use sim::activity::places::{AT_ONCE, Laid, Lay, Search, ahead, lay};
    let at = |b: Id| (c.body(b)).map(|m| (sim::index::place_of(m).0, m.pose.position));
    let size = |b: Id| (c.build(b)).map_or(replica::kinds::sizes::Size::Standard, |x| x.size);
    let members = pair.map(|(b, r)| (r, at(b)));
    let mut places = ahead(&members, &pair.map(|(b, _)| size(b)));
    let (Some(town), [(_, Some((_, p0))), (_, Some((_, p1)))], [Some(a0), Some(a1)]) =
        (town, members, &places[..])
    else {
        return Ok(places);
    };
    let middle = Vec3::new((p0.x + p1.x) / 2, p0.y, (p0.z + p1.z) / 2);
    let of = |k: usize, place: Vec3, stands: Vec3| Laid {
        body: pair[k].0,
        size: size(pair[k].0),
        place,
        stands,
        within: pair[k].1.within,
        step,
    };
    let laid = [of(0, *a0, p0), of(1, *a1, p1)];
    let by = |p: Vec3, (dx, dz): (i64, i64)| Vec3::new(p.x + dx, p.y, p.z + dz);
    let (mut search, mut asks) = (Search::default(), AT_ONCE);
    let v = lay(
        &laid,
        middle,
        &[],
        None,
        &mut search,
        &mut asks,
        |m, v, _| {
            c.body(m.body)
                .is_some_and(|b| town.leads_from(b, by(m.place, v), by(middle, v)))
        },
    );
    match v {
        Lay::At(v) => {
            for p in places.iter_mut().flatten() {
                *p = by(*p, v);
            }
            return Ok(places);
        }
        // `pending_places` looks on, from tick to tick.
        Lay::GoesOn => return Ok(places),
        Lay::Nowhere => {}
    }
    let met = |m: &Laid| town.between(c.body(m.body)?, m.place, middle);
    match laid.iter().find_map(met) {
        Some(thing) => Err(refusal(
            "together.no-room",
            format!(
                "{}: {} stands between you and {}, and there is no free ground for you both as near as this allows; next: \
                 walk to open ground, both of you, then accept again",
                plain(kind.name.as_str()),
                show(thing),
                show(pair[0].0),
            ),
        )),
        None => Ok(places),
    }
}

/// #5434: whether `body` stands on a floor, so that it can hold: not in a slot (seated, lying) and not crossing a
/// link (a ladder, a stair's run). A body the world itself walks beside a part or steps aside, on a track or a glide
/// that is no link's, stands and holds as it goes.
pub(super) fn stands_to_hold(c: &Controller, body: Id) -> bool {
    c.body(body).is_some_and(|m| {
        m.pose.frame.slot.is_none()
            && matches!(m.pose.support, replica::pose::Support::Surface { .. })
    }) && c.crossing(body).is_none()
}

/// `not-a-member` for `body` asking crew `activity` to lift or take; `crew.apart` (#5434) when it is a member apart
/// from the crew, which carries nothing.
pub(super) fn not_a_carrier(acts: &Activities, activity: Id, body: Id) -> Refusal {
    let apart = acts
        .everyone(activity)
        .is_some_and(|ms| ms.iter().any(|m| m.body == body));
    match apart {
        true => refusal(
            "crew.apart",
            format!(
                "{} is in {} apart from its crew: it carries nothing, so it lifts and takes nothing; next: one of \
                 its carriers asks",
                show(body),
                show(activity)
            ),
        ),
        false => refusal("not-a-member", show(body)),
    }
}

/// #9122: how far above or below a carry's carriers' floor a body on another node stands and is still beside the
/// carry, µm: under its load, in its way, named in its words. One a storey up or down is not.
pub(super) const NEAR_LEVEL: i64 = 1_500_000;

/// The height of `carry`'s carriers' floor in its ground's frame, µm (#9122): under its last sample, else under
/// `here` (its node's pose, for one with no sample), else 0.
pub(super) fn level_of(carry: &Carry, here: Option<(Vec3, replica::pose::Quat)>) -> i64 {
    carry
        .track
        .last()
        .map(|t| t.1)
        .or(here.map(|h| h.0))
        .map_or(0, |p| p.y - carry.load.carried)
}

/// Where body `id` stands on the plan of `ground` (#9122, [`feet_on`]) when it is beside what is carried at `level`
/// there: any body on `ground` itself, and one on another node within [`NEAR_LEVEL`] of `level`.
///
/// The ground's move to the root is built once for every body read through the same `on`.
pub(super) fn beside_in(
    tree: &Tree,
    c: &Controller,
    (on, level): (&Onto<'_>, i64),
    id: Id,
) -> Option<[i64; 2]> {
    let m = c.body(id)?;
    let p = feet_in(tree, on, m)?;
    (sim::index::place_of(m).0 == on.ground || (p.y - level).abs() < NEAR_LEVEL)
        .then_some([p.x, p.z])
}
