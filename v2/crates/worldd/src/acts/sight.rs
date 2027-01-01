//! What a body sees and stands on: the [`Sight`] of a tick.

use super::*;

/// What a point of a thing is on, up the world's tree ([`Sight::host_below`]).
pub(super) enum Host {
    /// A floor a body stands on, and the point in its frame.
    Floor(Id, Vec3),
    /// The body that holds it.
    Holder(Id),
}

/// The move a body's walk in progress comes right before.
pub(super) struct MoveNext {
    /// Its reach, µm.
    pub(super) reach: i64,
    /// The thing it is made at, and the point of it, if it names one.
    pub(super) thing: Id,
    pub(super) point: Option<Name>,
    /// Every body on its way now, by its own walk or a form's: the others rest.
    pub(super) walking: Arc<BTreeSet<Id>>,
}

/// A walk before a sit: its step, the seat's floor and stand point, and the still body that held it off twice, with
/// where that stood ([`Forms::walk_around`]).
pub(super) type SeatApproach = (usize, Id, Vec3, Option<(Id, Vec3)>);

/// #12142: a thing none of whose corners is farther than this from one of its places, µm, is at hand wherever one stands by it: a
/// walk to it ends by its outline. One to a larger thing with places (a ride, a long boat) ends by the nearest of them.
pub(super) const AT_HAND: i64 = 4_000_000;

/// A walk's step, the thing it goes to, and where one stands for the place of it that it ends by: its floor, the point.
pub(super) type ByPlace = (usize, Id, (Id, Vec3));

/// How far round such a place its walk's end lies, µm: beside the point where one gets in, not on it.
const BY_PLACE: i64 = 500_000;

/// How many places of one thing are tried when no way leads to them, before its outline is.
pub(super) const PLACES_TRIED: usize = 4;

/// What the runner sees: the bodies as the controller had them at the call, the town's corners and the tree.
pub(super) struct Sight<'a> {
    pub(super) bodies: Arc<BTreeMap<Id, Moved>>,
    /// The bodies carried across a link now.
    pub(super) carrying: Arc<BTreeSet<Id>>,
    pub(super) split: Option<RefCell<Split<'a>>>,
    pub(super) builds: Arc<BTreeMap<Id, Build>>,
    pub(super) tree: &'a Tree,
    pub(super) kind: Name,
    /// The world's entries by kind, for a thing's points and bounds.
    pub(super) kinds: &'a Json,
    /// What the closed kinds of those entries keep from whom.
    pub(super) closed: &'a Closed,
    /// The thing argument each body's run moves at or toward ([`AT_ARG`]).
    pub(super) toward: &'a BTreeMap<Id, Id>,
    /// Each walker that asked its way this call (C21): the node it stands on, where it stands, the corner it aims at
    /// and its leg's end, x and z µm.
    pub(super) asked: RefCell<BTreeMap<Id, Way>>,
    pub(super) context: BTreeMap<Id, (Id, usize, usize)>,
    /// Each run's walk in progress to a named point: its step, the point's node and the point's name (C34, #3599).
    pub(super) walks: BTreeMap<Id, (usize, Id, Name)>,
    /// The bodies whose walk in progress is an approach to a move's point (#3688).
    pub(super) approaches: BTreeSet<Id>,
    /// #8300: of those, each one whose form sets fields of its thing: the thing and those fields' new values, so the
    /// approach is aimed clear of what a moving part would sweep.
    pub(super) swing_sets: BTreeMap<Id, (Id, Vec<(u64, replica::encode::Value)>)>,
    /// Each run's walk in progress right before a sit into a slot the places hold: its step, the seat's floor and its
    /// stand point on that floor (moved clear at registration when the entry's point is blocked).
    pub(super) sit_walks: BTreeMap<Id, SeatApproach>,
    /// The bodies whose walk in progress is to be there, not to act from there ([`Forms::goal_walks`]).
    pub(super) goals: BTreeSet<Id>,
    /// Of those, to a thing with places: where one stands for the nearest of them ([`Bodies::nearest_place`]).
    pub(super) by_place: BTreeMap<Id, ByPlace>,
    /// Of those, the ones going out at the far end of a way they cross ([`Forms::walks_over`], #11970).
    pub(super) over: BTreeSet<Id>,
    /// The move each walk in progress comes right before ([`Forms::walk_moves`]).
    pub(super) walk_moves: BTreeMap<Id, MoveNext>,
    pub(super) planning: &'a RefCell<Planning>,
    pub(super) map: Arc<Versions>,
    /// The forms' things made where the body stands, asked and answered (#6520).
    pub(super) makes: &'a RefCell<Makes>,
    /// Each form walker's near bodies and carried loads, as the bodies' own walks see them (`Runner::near`, within
    /// the walk's [`skills::route::RANGE`]): a form's walk keeps apart from them on the same terms (#7261).
    pub(super) near: BTreeMap<Id, Vec<replica::host::Near>>,
    /// The marks of each form walker and the bodies near it, as a body's own walk reads them (`Runner::marks_of`,
    /// #7273): waiting for a link, giving way, standing on a granted spot.
    pub(super) marks: BTreeMap<Id, BTreeMap<u64, replica::encode::Value>>,
    /// World time of this call: where a body in a seat that runs about its thing is ([`sim::reach::body_now`], #8917).
    pub(super) now: Micros,
}

impl Sight<'_> {
    /// #8744: the stand point `point` of `target`, `at` in the zone's frame, when `body` can walk to it now: a place to
    /// stand ([`Sight::stand_within`]) no further from it than a walk ends from its goal ([`skills::route::AT_GOAL`]).
    /// Else why not, as far as [`Sight::no_stand`] knows.
    pub(super) fn put_stand(
        &self,
        body: Id,
        target: Id,
        point: &Name,
        at: Option<Vec3>,
    ) -> Result<[i64; 2], Option<sim::moves::NoStand>> {
        // The least reach whose search takes a walk's end in on every side.
        let reach = 2 * skills::route::AT_GOAL;
        match self.stand_within(body, target, point, reach) {
            Some([x, z]) => {
                let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
                let goal = i128::from(skills::route::AT_GOAL);
                at.filter(|p| d(p.x, x) + d(p.z, z) <= goal * goal)
                    .map(|_| [x, z])
                    .ok_or(None)
            }
            None => Err(self.no_stand(body, target, point, reach)),
        }
    }

    /// #9480: where `body` may walk to now to stand within a form's reach of `target` ([`within_reach`]), for a refusal
    /// that says to walk to it: the place nearest the thing where a body may stand, joined on foot to where this one
    /// stands, from which the thing is in reach wherever a walk there ends ([`skills::route::AT_GOAL`]). Lookups only, as
    /// [`Sight::stand_within`]. Where somebody stands at that place, a walk there would end beside it, perhaps out of
    /// reach: another side of the thing is named (#10315), the one nearest the body that nobody stands at, of eight. None
    /// for a body in a slot (it rises first), a body as the thing, a thing on another floor, or no such place.
    pub(super) fn form_stand(&self, body: Id, target: Id) -> Option<replica::intents::Stand> {
        let seated = |b: &Moved| b.pose.support == replica::pose::Support::Slot;
        let me = self.bodies.get(&body)?;
        if seated(me) || self.bodies.contains_key(&target) {
            return None;
        }
        let n = self.tree.node(self.tree.handle(target)?)?;
        let entry = entry_in(self.kinds, self.tree, &n)?;
        let thing = node_where(self.tree, self.kinds, target, self.now)?;
        let more = Geometry::reach_more(self, body);
        let short = i128::from(skills::route::AT_GOAL);
        let (_, reach) = reach_measured(&entry, thing, thing, more);
        let within = i64::try_from(reach - short).ok()?.min(STAND_WITHIN_MOST);
        let (floor, _) = self.body_on_floor(body, me);
        let from = (sim::walk::node_of(me), me.pose.position);
        let apart = |p: Vec3, q: Vec3| {
            let d = |u: i64, v: i64| (i128::from(u) - i128::from(v)).pow(2);
            d(p.x, q.x) + d(p.z, q.z)
        };
        let room = i128::from(2 * replica::kinds::sizes::Size::Large.radius_mm() * 1_000);
        let free = |at: Vec3| {
            self.bodies.iter().all(|(id, b)| {
                *id == body
                    || seated(b)
                    || sim::walk::node_of(b) != floor
                    || apart(b.pose.position, at) > room * room
            })
        };
        let reaches = |at: Vec3| {
            carried_when(self.tree, Some(floor), at, Some(self.now))
                .is_some_and(|there| reach_measured(&entry, there, thing, more).0 + short <= reach)
        };
        let at = self
            .with_view(body, |view| {
                let keep = |f: Id| self.same_frame(f, floor);
                let (on, p) = self.carry_now(view, target, Vec3::ZERO, &keep)?;
                if on != floor {
                    return None;
                }
                let stands = |aim: Vec3, within: i64| {
                    let near = view.stand_near(on, aim, within, None)?;
                    view.stand_reached(on, near, from).filter(|at| reaches(*at))
                };
                let nearest = stands(p, within)?;
                if free(nearest) {
                    return Some(nearest);
                }
                let mut sides = SIDES.map(|[x, z]| {
                    let off = |n: i64| n * (within / 1_000);
                    Vec3::new(p.x.saturating_add(off(x)), p.y, p.z.saturating_add(off(z)))
                });
                sides.sort_by_key(|q| apart(*q, from.1));
                (sides.into_iter())
                    .filter_map(|q| stands(q, skills::route::AT_GOAL))
                    .find(|at| free(*at))
            })
            .flatten()?;
        Some(replica::intents::Stand {
            on: floor,
            at: [at.x, at.y, at.z],
            again: true,
            carried: false,
        })
    }

    /// #8799: a spot beside `on` from which `body` reaches every one of `needs` wherever a walk onto it ends
    /// ([`skills::route::AT_SPOT`] round it), as its offset from `on` in `on`'s parent's frame: on each of the four sides
    /// the point nearest the first of them, a body's radius and room off, the nearest first, where the ground has a place
    /// to stand joined on foot to where the body stands. Four lookups at the most, and no walk searched for. Who stands
    /// there now is not read.
    pub(super) fn spot_beside(&self, body: Id, on: Id, needs: &[Id]) -> Option<Vec3> {
        let me = self.bodies.get(&body)?;
        let n = self.tree.node(self.tree.handle(on)?)?;
        let entry = entry_in(self.kinds, self.tree, &n)?;
        let ([_, _, half, _], _) = sim::spots::footprint(&entry)?;
        let more = Geometry::reach_more(self, body);
        let things = needs
            .iter()
            .map(|t| {
                let n = self.tree.node(self.tree.handle(*t)?)?;
                Some((
                    entry_in(self.kinds, self.tree, &n)?,
                    node_where(self.tree, self.kinds, *t, self.now)?,
                ))
            })
            .collect::<Option<Vec<_>>>()?;
        let first = into_frame(self.tree, on, things.first()?.1, self.now)?;
        let (x, z) = (
            first.x.clamp(-half.x, half.x),
            first.z.clamp(-half.z, half.z),
        );
        let off = self.builds.get(&body)?.size.radius_mm() * 1_000 + skills::route::ROOM;
        // A walk ends this near the spot, and the ground's place this near it.
        let short = i128::from(2 * skills::route::AT_SPOT);
        let mut spots: Vec<(i128, Vec3)> = [
            Vec3::new(x, 0, half.z + off),
            Vec3::new(x, 0, -half.z - off),
            Vec3::new(half.x + off, 0, z),
            Vec3::new(-half.x - off, 0, z),
        ]
        .into_iter()
        .filter_map(|spot| {
            let from = carried_when(self.tree, Some(on), spot, Some(self.now))?;
            let gaps = things.iter().map(|(e, at)| {
                let (gap, reach) = reach_measured(e, from, *at, more);
                (gap + short <= reach).then_some(gap)
            });
            Some((gaps.collect::<Option<Vec<_>>>()?.first().copied()?, spot))
        })
        .collect();
        spots.sort_by_key(|(gap, _)| *gap);
        let (floor, _) = self.body_on_floor(body, me);
        let spot = self.with_view(body, |view| {
            spots.iter().map(|(_, spot)| *spot).find(|spot| {
                let stands = || {
                    // #9075: the ground under the spot where `on` is now, as the gaps above are measured
                    let (f, p) = self.carry_now(view, on, *spot, &|f| self.same_frame(f, floor))?;
                    let near = view.stand_near(f, p, skills::route::AT_SPOT, None)?;
                    let end =
                        view.stand_reached(f, near, (sim::walk::node_of(me), me.pose.position))?;
                    let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
                    let most = i128::from(skills::route::AT_SPOT);
                    (d(end.x, p.x) + d(end.z, p.z) <= most * most).then_some(())
                };
                stands().is_some()
            })
        })??;
        let turn = n
            .place()
            .map_or(replica::pose::Quat::IDENTITY, |p| p.orientation);
        turn.rotate(spot).ok()
    }

    pub(super) fn with_view<T>(&self, body: Id, f: impl FnOnce(&View<'_>) -> T) -> Option<T> {
        let size = self.builds.get(&body)?.size;
        let mut split = self.split.as_ref()?.try_borrow_mut().ok()?;
        let Split {
            shared,
            scratches,
            lines,
            spent,
        } = &mut *split;
        let view = shared
            .view_for(
                size,
                &mut scratches[0],
                sim::walk::town::Lines::All(lines),
                spent,
            )
            .ok()?;
        Some(f(&view))
    }
    pub(super) fn key(&self, body: Id, step: usize, kind: FormKind) -> Option<FormKey> {
        let &(intent, stage, _) = self.context.get(&body)?;
        Some(FormKey {
            body,
            intent,
            stage,
            step,
            kind,
        })
    }

    /// Point `at` of node `node`'s frame carried onto the floor of `node` nearest its height (#3688), when `node` has
    /// floors: `None` when it has none. A floor's heights are its surfaces' (N1's `F_SURFACES`, mm in the thing's
    /// frame) and its rooms': every floor node stands at the thing's origin, so its place says nothing of its height
    /// (#1960: an upper landing's door was carried onto the ground floor, where no place is within an arm of it).
    pub(super) fn floor_of(&self, node: Id, at: Vec3) -> Option<(Id, Vec3)> {
        use import_eden::{FLOOR, ROOM};
        use replica::encode::Value;
        let mm = |v: &Value| match v {
            Value::Uint(n) => i64::try_from(*n).ok(),
            Value::Nint(n) => i64::try_from(*n).ok().map(|n| -1 - n),
            _ => None,
        };
        let floor = self
            .tree
            .children(self.tree.handle(node)?)?
            .iter()
            .filter_map(|&c| self.tree.node(c))
            .filter(|f| plain(f.kind()) == FLOOR)
            .filter_map(|f| {
                let place = f.place()?;
                let surfaces = match f.fields().get(&sim::ground::scene::F_SURFACES) {
                    Some(Value::Array(rows)) => rows.as_slice(),
                    _ => &[],
                };
                let rooms = self
                    .tree
                    .children(self.tree.handle(f.id())?)?
                    .iter()
                    .filter_map(|&c| self.tree.node(c))
                    .filter(|r| plain(r.kind()) == ROOM)
                    .filter_map(|r| Some(r.place()?.position.y));
                let off = surfaces
                    .iter()
                    .filter_map(|r| match r {
                        Value::Array(r) => r.first().and_then(mm).map(|y| y * 1000),
                        _ => None,
                    })
                    .chain(rooms)
                    .map(|y| (y - at.y).abs())
                    .min()
                    .unwrap_or((place.position.y - at.y).abs());
                Some((off, f.id(), place))
            })
            .min_by_key(|(off, _, _)| *off)
            .map(|(_, id, place)| (id, place))?;
        let [w, x, y, z] = floor.1.orientation.parts();
        // Its turn back; a half turn (w 0) is its own, with every sign changed (#5629).
        let back = replica::pose::Quat::new(w, -x, -y, -z)
            .or_else(|_| replica::pose::Quat::new(-w, x, y, z))
            .ok()?;
        let local = back.rotate(at.minus(floor.1.position).ok()?).ok()?;
        Some((floor.0, local))
    }

    /// A walk to a building's named area, resolved onto the building's own room and floor (C34, #3599). `body`'s run
    /// walks, at step `step`, to point `at` of node `node`'s frame, a point its entry names as an `areas` entry of a
    /// thing on `node` that has floors: the area is the thing's room of that name, on that room's floor (a lantern room
    /// four floors up, whatever height the kind's area gives), else the thing's only floor; the point is carried into
    /// the floor's frame (the thing's), at the room's height. An area that is no room is on the thing's floor where a
    /// body may stand within `reach` of it, the nearest such in height; with none, it is off the thing's floors (a
    /// house's back garden, a bridge's ends) and planned as any other point, on the open ground under it, as today's
    /// game walks to an area by its centre. `None` for any other walk, planned as before. With `drawn`, `at` is already
    /// laid on the thing's own drawn shape ([`Sight::on_shape`]), so it is not fitted to the thing's floors again.
    pub(super) fn area_floor(
        &self,
        body: Id,
        step: usize,
        node: Id,
        at: Vec3,
        reach: i64,
        drawn: bool,
    ) -> Option<(Id, Vec3)> {
        use import_eden::{F_ORIGIN, FLOOR, ROOM};
        let &(at_step, thing, ref point) = self.walks.get(&body)?;
        if at_step != step {
            return None;
        }
        let th = self.tree.handle(thing)?;
        let n = self.tree.node(th)?;
        if n.parent() != Some(node) {
            return None;
        }
        entry_in(self.kinds, self.tree, &n)?
            .get("areas")?
            .get(point.as_str())?;
        let place = n.place()?;
        let floors: Vec<_> = self
            .tree
            .children(th)?
            .iter()
            .filter_map(|&c| self.tree.node(c))
            .filter(|f| plain(f.kind()) == FLOOR)
            .collect();
        if floors.is_empty() {
            return None;
        }
        // The room the area names: its origin is `<thing>/<area>` (an area's `_` is a room id's `-`).
        let names = [point.as_str().to_owned(), point.as_str().replace('_', "-")];
        let room = floors.iter().find_map(|f| {
            self.tree
                .children(self.tree.handle(f.id())?)?
                .iter()
                .filter_map(|&c| self.tree.node(c))
                .filter(|r| plain(r.kind()) == ROOM)
                .find(|r| match r.fields().get(&F_ORIGIN) {
                    Some(replica::encode::Value::Bytes(o)) => names
                        .iter()
                        .any(|nm| o.ends_with(format!("/{nm}").as_bytes())),
                    _ => false,
                })
                .map(|r| (f.id(), r.place().map(|p| p.position.y)))
        });
        let [w, x, yq, z] = place.orientation.parts();
        // Its turn back; a half turn (w 0) is its own, with every sign changed (#5629).
        let back = replica::pose::Quat::new(w, -x, -yq, -z)
            .or_else(|_| replica::pose::Quat::new(-w, x, yq, z))
            .ok()?;
        let local = back.rotate(at.minus(place.position).ok()?).ok()?;
        if let Some((floor, y)) = room {
            return Some((floor, Vec3::new(local.x, y.unwrap_or(local.y), local.z)));
        }
        let own: Vec<Id> = floors.iter().map(|f| f.id()).collect();
        if let Some(on) = self.stand_on(body, th, &own, local, reach, false) {
            return Some(on);
        }
        // Deck-stand (#1960): a thing with no rooms is sized by its own floors and stairs, not by its kind's frame (a
        // bridge laid along a path in the world's frame, its pose the world's origin; a flight three times the kind's
        // height). Its kind's areas are fitted to them, axis by axis (the areas' span onto the floors' and stairs'),
        // and the area is on a floor that stands a body near the fitted point, else on the ground under it.
        let roomless = floors.iter().all(|f| {
            self.tree
                .handle(f.id())
                .and_then(|h| self.tree.children(h))
                .is_some_and(|cs| {
                    cs.iter()
                        .filter_map(|&c| self.tree.node(c))
                        .all(|r| plain(r.kind()) != ROOM)
                })
        });
        if !roomless {
            return None;
        }
        let entry = self.kinds.get(entry_of(&n))?;
        // A point on the thing's own drawn shape is in its floors' frame already: fitted again, the kind's areas'
        // span stretched onto the floors would carry it off the thing (a flower garden's path 670 m away, #6820).
        let fitted = if drawn {
            local
        } else {
            fit(&areas_span(entry)?, &extent(self.tree, &own)?, local)
        };
        // A body is in an area within its radius: its floor is sought within that and `reach`.
        let reach = match entry.get("areas")?.get(point.as_str())?.get("radius_mm") {
            Some(Json::Int(r)) => {
                reach.saturating_add(i64::try_from(*r).unwrap_or(0).saturating_mul(1000))
            }
            _ => reach,
        };
        if let Some(on) = self.stand_on(body, th, &own, fitted, reach, true) {
            return Some(on);
        }
        let on_node = place
            .position
            .plus(place.orientation.rotate(fitted).ok()?)
            .ok()?;
        Some((node, on_node))
    }

    /// Where a body may stand within `reach` of point `p` of thing `th`'s frame on one of the floors `own` of the thing,
    /// else, when `beyond`, on a floor its links land on (the roof its flight leads up to, #1960): that floor and the
    /// place, in that floor's frame, the one nearest `p` in height.
    fn stand_on(
        &self,
        body: Id,
        th: replica::tree::Handle,
        own: &[Id],
        p: Vec3,
        reach: i64,
        beyond: bool,
    ) -> Option<(Id, Vec3)> {
        let thing = self.tree.node(th)?.id();
        self.with_view(body, |v| {
            let others: Vec<Id> = if beyond {
                v.floors_reached(thing)
                    .into_iter()
                    .filter(|f| !own.contains(f))
                    .collect()
            } else {
                Vec::new()
            };
            [own, &others[..]]
                .iter()
                .find_map(|floors| self.nearest_on(v, th, floors, p, reach))
        })
        .flatten()
    }

    /// [`Sight::stand_on`] on the floors `floors` alone.
    fn nearest_on(
        &self,
        v: &View<'_>,
        th: replica::tree::Handle,
        floors: &[Id],
        p: Vec3,
        reach: i64,
    ) -> Option<(Id, Vec3)> {
        floors
            .iter()
            .filter_map(|&f| {
                let owner = self.tree.node(self.tree.handle(f)?)?.parent()?;
                let oh = self.tree.handle(owner)?;
                // Carried through the frame both stand in (the open ground, for two things on it).
                let at = if oh == th {
                    p
                } else {
                    let up = self.tree.handle(self.tree.node(th)?.parent()?)?;
                    let w = xform_to(self.tree, th, up).ok()?.point(p).ok()?;
                    sim::links::back(&xform_to(self.tree, oh, up).ok()?, w).ok()?
                };
                let s = v.stand_near(f, at, reach, None)?;
                Some(((s.y - at.y).abs(), f, s))
            })
            .min_by_key(|c| c.0)
            .map(|(_, f, s)| (f, s))
    }
}

/// The span `[least, most]` of an entry's areas on each axis, µm in its kind's frame.
fn areas_span(entry: &Json) -> Option<[[i64; 2]; 3]> {
    let mut span: Option<[[i64; 2]; 3]> = None;
    for (_, a) in entry.get("areas")?.obj()? {
        let at = a.get("at_mm")?.arr()?;
        let mut p = [0i64; 3];
        for (k, v) in at.iter().take(3).enumerate() {
            match v {
                Json::Int(n) => p[k] = i64::try_from(*n).ok()?.checked_mul(1000)?,
                _ => return None,
            }
        }
        let s = span.get_or_insert([[p[0]; 2], [p[1]; 2], [p[2]; 2]]);
        for k in 0..3 {
            s[k] = [s[k][0].min(p[k]), s[k][1].max(p[k])];
        }
    }
    span
}

/// #8563: how far past its building's floors on the plan a point may lie and still be measured from them, µm: a door
/// in an outer wall and its handles stand at, or a hand past, the floors' edge.
pub(super) const OVER_FLOOR: i64 = 1_500_000;

/// The span on each axis of a thing's floors' surfaces and stairs (the floors `floors`, `F_SURFACES` and `F_STAIRS`),
/// µm in the thing's frame (its floors stand at its origin).
pub(super) fn extent(tree: &replica::tree::Tree, floors: &[Id]) -> Option<[[i64; 2]; 3]> {
    use replica::encode::Value as V;
    let int = |v: &V| match v {
        V::Uint(n) => i64::try_from(*n).ok(),
        V::Nint(n) => i64::try_from(*n).ok().map(|n| -1 - n),
        _ => None,
    };
    let arr = |v: &V| match v {
        V::Array(a) => a.clone(),
        _ => Vec::new(),
    };
    let mut span: Option<[[i64; 2]; 3]> = None;
    let mut add = |x: i64, y: i64, z: i64| {
        let p = [x * 1000, y * 1000, z * 1000];
        let s = span.get_or_insert([[p[0]; 2], [p[1]; 2], [p[2]; 2]]);
        for k in 0..3 {
            s[k] = [s[k][0].min(p[k]), s[k][1].max(p[k])];
        }
    };
    let points = |v: &V| -> Vec<(i64, i64)> {
        arr(v)
            .iter()
            .filter_map(|p| match arr(p).as_slice() {
                [x, z, ..] => Some((int(x)?, int(z)?)),
                _ => None,
            })
            .collect()
    };
    for &f in floors {
        let n = tree.node(tree.handle(f)?)?;
        if let Some(v) = n.fields().get(&import_eden::F_SURFACES) {
            for s in arr(v) {
                if let [y, ring] = arr(&s).as_slice() {
                    let y = int(y)?;
                    points(ring).into_iter().for_each(|(x, z)| add(x, y, z));
                }
            }
        }
        if let Some(v) = n.fields().get(&import_eden::F_STAIRS) {
            for r in arr(v) {
                let r = arr(&r);
                let (Some(y0), Some(y1)) = (r.get(4).and_then(int), r.get(5).and_then(int)) else {
                    continue;
                };
                for (x, z) in r.get(6).map(points).unwrap_or_default() {
                    add(x, y0, z);
                    add(x, y1, z);
                }
            }
        }
    }
    span
}

/// Point `p` of a kind's frame fitted to a thing, axis by axis: the areas' span `areas` onto the thing's span `thing`;
/// on an axis where the areas do not spread, the middle of the thing's span.
fn fit(areas: &[[i64; 2]; 3], thing: &[[i64; 2]; 3], p: Vec3) -> Vec3 {
    let axis = |k: usize, v: i64| {
        let ([a0, a1], [t0, t1]) = (areas[k], thing[k]);
        if a1 > a0 {
            let f = i128::from(v - a0) * i128::from(t1 - t0) / i128::from(a1 - a0);
            t0 + i64::try_from(f).unwrap_or(0)
        } else {
            t0 + (t1 - t0) / 2
        }
    };
    Vec3::new(axis(0, p.x), axis(1, p.y), axis(2, p.z))
}

impl Sight<'_> {
    /// The radius of the area a body walks to, at step `step`, to be there (no move or sit after it): the walk may end
    /// within reach of the area's circle. `None` for any other walk.
    fn area_radius(&self, body: Id, step: usize) -> Option<i64> {
        if !self.goals.contains(&body) {
            return None;
        }
        let &(at_step, thing, ref point) = self.walks.get(&body)?;
        if at_step != step {
            return None;
        }
        let n = self.tree.node(self.tree.handle(thing)?)?;
        let r = self
            .kinds
            .get(entry_of(&n))?
            .get("areas")?
            .get(point.as_str())?
            .get("radius_mm")?;
        match r {
            Json::Int(mm) => i64::try_from(*mm).ok()?.checked_mul(1000),
            _ => None,
        }
    }

    /// Where a walk that goes out at the far end `end` of a way ends (#11970): on the ground a metre past it, straight on
    /// from the way's middle, where that end is an area. Before, it ended as every walk into an area does, on its near side:
    /// 1.6 m before the end, on the planks. The nearest such place to the line on, with nothing between it and the end that
    /// stops a body on a straight line; no route is searched, for this runs on the clock. `None` for any other walk, and
    /// where there is no such place: it ends as before.
    fn past_the_end(&self, body: Id, step: usize, node: Id, end: Vec3) -> Option<Vec3> {
        // From how far out, µm, and between the places tried there; how far to either side.
        const OUT: i64 = 1_000_000;
        const PITCH: i64 = 100_000;
        const SIDE: i64 = 300_000;
        let &(at_step, thing, _) = self.walks.get(&body)?;
        if at_step != step || !self.over.contains(&body) {
            return None;
        }
        self.area_radius(body, step)?;
        let n = self.tree.node(self.tree.handle(thing)?)?;
        if n.parent() != Some(node) {
            return None;
        }
        let entry = entry_in(self.kinds, self.tree, &n)?;
        let middle = match laid_on_drawn_shape(&n, &entry, Vec3::ZERO) {
            Some(p) => p,
            None => n.place()?.position,
        };
        let [dx, dz] = [end.x - middle.x, end.z - middle.z].map(i128::from);
        let long = (dx * dx + dz * dz).isqrt().max(1);
        let spot = |out: i64, side: i64| {
            let [out, side] = [out, side].map(i128::from);
            let on = |d: i128| i64::try_from(d / long).ok();
            let [x, z] = [on(dx * out - dz * side)?, on(dz * out + dx * side)?];
            Some(Vec3::new(end.x + x, end.y, end.z + z))
        };
        let me = self.bodies.get(&body)?.pose;
        let build = *self.builds.get(&body)?;
        let radius = build.size.radius_mm() * 1000;
        self.with_view(body, |v| {
            // Where the way's own end covers the ground there, nobody stands on the end's point: what stands beside it says
            // whether the line on is free.
            let stood = v.on_map(node, end);
            let round = OUT + 6 * PITCH + SIDE + radius;
            let bb = [end.x - round, end.z - round, end.x + round, end.z + round];
            let solids = match stood {
                true => Vec::new(),
                false if node == v.ground() => v.ground_solids_near(bb, thing),
                false => return None,
            };
            (0..=5)
                .flat_map(|k| [0, SIDE, -SIDE].map(|side| (OUT + k * PITCH, side)))
                .filter_map(|(out, side)| spot(out, side))
                .find_map(|p| {
                    let p = v.stand_reached(node, p, (me.frame.node, me.position))?;
                    let free = match stood {
                        true => v.straight_on(node, end, p, build),
                        false => sim::links::swept::clear(&[end, p], &solids, radius),
                    };
                    free.then_some(p)
                })
        })
        .flatten()
    }

    /// What a form's own walk of `body` at step `step` to the stand point `at` of `node` is planned with for the move
    /// right after it: the floor the point is on, the point there, whether another body rests on it, so that the walk
    /// cannot end there, and what the move reaches ([`sim::spots::Taken`]). None for a move at no point its thing's entry
    /// declares, and for a thing drawn over its own shape. An approach has no stand point: it goes to the move's own
    /// point, and who rests about that is not asked. It has none for a thing above or below the body's reach from that
    /// floor, which no other side brings nearer.
    pub(super) fn taken(
        &self,
        body: Id,
        step: usize,
        node: Id,
        at: Vec3,
    ) -> Option<(Id, Vec3, sim::spots::Taken)> {
        let next = self.walk_moves.get(&body)?;
        if self.walks.get(&body)?.0 != step {
            return None;
        }
        let approach = self.approaches.contains(&body);
        let n = self.tree.node(self.tree.handle(next.thing)?)?;
        let entry = entry_in(self.kinds, self.tree, &n)?;
        let points = entry.get("points")?;
        let contact = um(points.get(next.point.as_ref()?.as_str())?.get("at_mm"))?;
        if drawn_in_parent(&n) {
            return None;
        }
        let size = self.builds.get(&body)?.size;
        self.with_view(body, |view| {
            let (floor, stand) = self.on_floor(view, node, at)?;
            let flat = |p: Vec3| [p.x, p.z];
            if approach {
                let point = next.point.as_ref()?;
                let feet = (floor == view.ground())
                    .then(|| on_surface(view, floor, body, stand))
                    .flatten()
                    .unwrap_or(stand);
                if self.to_thing_in(view, body, floor, feet, (&n, &entry), point)? > 0 {
                    return None;
                }
            }
            // Near enough to keep a place this walk may end on from it.
            let about =
                sim::spots::TAKEN_MOST + 2 * replica::kinds::sizes::Size::Giant.radius_mm() * 1000;
            let mut rests: Vec<(i64, Id, i64)> = (self.bodies.iter())
                .filter(|(id, b)| {
                    !approach
                        && **id != body
                        && !next.walking.contains(id)
                        && b.pose.support != replica::pose::Support::Slot
                        && sim::walk::node_of(b) == floor
                })
                .filter_map(|(id, b)| {
                    let far = sim::reach::flat(flat(b.pose.position), flat(stand));
                    let apart = size.apart_mm(self.builds.get(id)?.size) * 1000;
                    (far < about).then_some((far, *id, apart))
                })
                .collect();
            rests.sort_unstable();
            // A walk passes a body at rest this far off, so none ends nearer.
            let on_it = sim::unstick::APART + skills::route::AT_SPOT;
            let on_it = rests.first().filter(|r| r.0 < on_it).map(|r| r.1);
            let by = on_it.filter(|by| self.closed.tells_of(self.tree, *by, Some(body)));
            let on = |p: Vec3| {
                self.carry_now(view, next.thing, p, &|f| self.same_frame(f, floor))
                    .filter(|(f, _)| *f == floor)
                    .map(|(_, p)| flat(p))
            };
            let outline = sim::spots::footprint(&entry)
                .and_then(|([a, b, c, d], _)| Some([on(a)?, on(b)?, on(c)?, on(d)?]));
            let taken = sim::spots::Taken {
                rested: on_it.is_some(),
                by,
                contact: on(contact)?,
                outline,
                within: next.reach + size.radius_mm() * 1000 - skills::route::AT_SPOT,
                rests: (rests.iter())
                    .map(|&(_, id, apart)| (flat(self.bodies[&id].pose.position), apart))
                    .collect(),
            };
            Some((floor, stand, taken))
        })
        .flatten()
    }

    pub(super) fn on_shape(&self, body: Id, step: usize, node: Id) -> Option<Vec3> {
        let &(at_step, thing, ref point) = self.walks.get(&body)?;
        if at_step != step {
            return None;
        }
        let n = self.tree.node(self.tree.handle(thing)?)?;
        if n.parent() != Some(node) {
            return None;
        }
        let entry = self.kinds.get(entry_of(&n));
        if let Some(at) = entry.and_then(|e| on_drawn_shape(&n, e, point.as_str())) {
            return Some(at);
        }
        // A thing argument names no point of the thing (#4072): the walk goes to the nearest place on its own shape,
        // from where the body stands, carried into the thing's parent's frame.
        let me = self.bodies.get(&body)?;
        let p = crate::swing::into_frame(self.tree, me.pose.frame.node, me.pose.position, node)?;
        nearest_on_drawn_shape(&n, [p.x, p.z])
    }

    /// The footprint of the thing argument a body walks to at step `step` (#4072), when the thing is a child of `node`,
    /// not a body, names no point of its entry (a base form's `go_to`, `wait_by`, `touch`, `lean_on`) and its entry
    /// gives bounds ([`sim::spots::footprint`], the rule [`Sight::to_thing`] judges reach by): the floor it stands
    /// over, its corners and its middle carried onto that floor, whether the walk ends on it, and how near its outline
    /// it ends.
    ///
    /// - A walk to be at a walkable thing ([`sim::spots::walkable`]: a stage, a rug, a deck, a court) ends on it.
    /// - A walk right before a move ends within that move's own reach of the outline, as [`Sight::to_thing`] measures
    ///   it from the body's edge, less how near a walk comes to its end ([`skills::route::AT_GOAL`]): so a `touch`
    ///   after it is in reach.
    /// - Any other walk ends within `reach` (the form's) of the outline.
    fn footprint_walk(
        &self,
        body: Id,
        step: usize,
        node: Id,
        reach: i64,
    ) -> Option<(Id, [Vec3; 4], Vec3, bool, i64)> {
        let &(at_step, thing, ref point) = self.walks.get(&body)?;
        if at_step != step || self.bodies.contains_key(&thing) {
            return None;
        }
        let n = self.tree.node(self.tree.handle(thing)?)?;
        if n.parent() != Some(node) {
            return None;
        }
        let entry = self.kinds.get(entry_of(&n))?;
        let named = ["points", "slots", "areas"]
            .iter()
            .any(|s| entry.get(s).and_then(|x| x.get(point.as_str())).is_some());
        if named {
            return None;
        }
        let (corners, _) = sim::spots::footprint(entry)?;
        let on = self.goals.contains(&body) && sim::spots::walkable(entry);
        let reach = match self.walk_moves.get(&body) {
            Some(&MoveNext { reach: r, .. }) => {
                let radius = self.builds.get(&body)?.size.radius_mm() * 1000;
                (r + radius - skills::route::AT_GOAL).clamp(sim::spots::REACH_PITCH, reach)
            }
            None => reach,
        };
        // #8812: carried up the world's tree, each slot's point included, as every other point of an act's walk is: the
        // thing it stands on may have been moved since the walking map last heard of it. #9048: and one riding in a seat
        // that runs where the run has it now ([`running_step`]), as [`Sight::read`] reads it.
        let step = running_step(self.tree, self.kinds, thing, self.now).unwrap_or(Vec3::ZERO);
        let moved = step_in(self.tree, node, step)?;
        let (floor, ring, middle) = self.with_view(body, |v| {
            let on_floor = |p: Vec3| {
                let (parent, p) = up_one(self.tree, &n, p)?;
                let p = p.plus(moved).ok()?;
                match self.host_below(v, Some(thing), parent, p)? {
                    Host::Floor(floor, p) => Some((floor, p)),
                    Host::Holder(_) => None,
                }
            };
            let (floor, middle) = on_floor(Vec3::ZERO)?;
            let mut ring = [Vec3::ZERO; 4];
            for (r, c) in ring.iter_mut().zip(corners) {
                let (f, p) = on_floor(c)?;
                if f != floor {
                    return None;
                }
                *r = p;
            }
            Some((floor, ring, middle))
        })??;
        Some(match self.place_ring(body, floor, &ring, on) {
            Some((floor, ring, stand)) => (floor, ring, stand, false, reach),
            None => (floor, ring, middle, on, reach),
        })
    }

    /// For a walk to be at a thing far larger than what one gets into (a cable car's box reaches from the valley to the
    /// top), `ring` its outline on `floor`: the ground about the nearest of its places, that place's floor and where one
    /// stands for it; with no way there, the next one ([`Planning::tried`]), at last the outline. `None` where the outline is
    /// right as it is: a walk that comes before a move or ends in a lean, a thing one walks onto
    /// (`on`), one with no place, one that is at hand from any side ([`AT_HAND`]), and one whose place is not by it.
    fn place_ring(
        &self,
        body: Id,
        floor: Id,
        ring: &[Vec3; 4],
        on: bool,
    ) -> Option<(Id, [Vec3; 4], Vec3)> {
        if on || self.walk_moves.contains_key(&body) {
            return None;
        }
        let &(.., (its, stand)) = self.by_place.get(&body)?;
        let by = crate::swing::into_frame(self.tree, its, stand, floor)?;
        let far = |p: &Vec3| (p.x - by.x).abs().max((p.z - by.z).abs()) > AT_HAND;
        if !ring.iter().any(far) || sim::spots::to_outline(by, ring) > AT_HAND {
            return None;
        }
        let corner = |x: i64, z: i64| Vec3::new(stand.x + x, stand.y, stand.z + z);
        let (a, b) = (BY_PLACE, -BY_PLACE);
        Some((
            its,
            [corner(b, b), corner(a, b), corner(a, a), corner(b, a)],
            stand,
        ))
    }
}

/// Point `point` of entry `entry` laid on thing `n`'s own shape, when `n` is drawn in its parent's frame (placed at its
/// origin, with a line or an outline field), as Eden's land features are: on its line ([`on_line`]) when the entry
/// is long along x (a hedge's, a bridge's: x at least twice z), else on the box of its line's or outline's points
/// ([`on_outline`]: a pond, a garden, a winding channel). `None` for any other thing or point.
pub fn on_drawn_shape(n: &replica::tree::NodeRef<'_>, entry: &Json, point: &str) -> Option<Vec3> {
    let p = ["points", "areas"]
        .iter()
        .find_map(|k| um(entry.get(k)?.get(point)?.get("at_mm")))?;
    laid_on_drawn_shape(n, entry, p)
}

/// Eight ways off a thing, x and z, thousandths ([`Sight::form_stand`]).
const SIDES: [[i64; 2]; 8] = [
    [1_000, 0],
    [707, 707],
    [0, 1_000],
    [-707, 707],
    [-1_000, 0],
    [-707, -707],
    [0, -1_000],
    [707, -707],
];

/// How far round the point of a move out of reach [`Sight::stand_within`] looks for a place to stand, at the most,
/// µm (#8187): `sim::spots::within`'s rings, a tenth of a metre apart, are 30 at this, about 2,900 places, each one
/// lookup on the walk map, in the one pass it makes with no walker; the clock thread asks it once per refusal
/// answered. A bound only: no hand's or foot's move reaches beyond 700 mm, about 130 places.
pub const STAND_WITHIN_MOST: i64 = 3_000_000;

/// Point `p` of entry `entry`'s own frame (µm) laid on thing `n`'s own shape, as [`on_drawn_shape`] lays a named point:
/// the rule a walk to such a thing's point goes by, which its reach is measured by too (#8187: a garden bed's soil,
/// drawn over its area, was measured at the world's origin, where the thing is placed). `None` for a thing not drawn
/// in its parent's frame, or an entry with no bounds.
pub fn laid_on_drawn_shape(n: &replica::tree::NodeRef<'_>, entry: &Json, p: Vec3) -> Option<Vec3> {
    use import_eden::{F_LINE, F_OUTLINE};
    if n.place().is_some_and(|p| p.position != Vec3::ZERO) {
        return None;
    }
    let bounds = um(entry.get("geometry")?.get("bounds_mm"))?;
    if let Some(line) = n.fields().get(&F_LINE).and_then(drawn) {
        if bounds.x >= 2 * bounds.z {
            return on_line(p, bounds, &line);
        }
        return on_outline(p, bounds, &line);
    }
    on_outline(p, bounds, &n.fields().get(&F_OUTLINE).and_then(drawn)?)
}

/// Point `q` of thing `n` drawn in its parent's frame ([`laid_on_drawn_shape`]) raised by the height of the parent's
/// ground under it, when the parent is a surface the view holds (the open ground): a drawn thing's heights are above
/// the ground, as its shape's are. `None` off that ground.
pub(super) fn over_ground(
    view: &View<'_>,
    n: &replica::tree::NodeRef<'_>,
    q: Vec3,
) -> Option<Vec3> {
    let under = on_surface(view, n.parent()?, n.id(), Vec3::new(q.x, 0, q.z))?;
    Some(Vec3::new(q.x, q.y + under.y, q.z))
}

/// Where `who` stands at `at` (µm, `node`'s frame) on surface `node`: at its height there (the open ground's terrain).
/// `None` when `node` is no surface of the view, or `at` is off it.
pub(super) fn on_surface(view: &View<'_>, node: Id, who: Id, at: Vec3) -> Option<Vec3> {
    let frame = replica::pose::Frame { node, slot: None };
    let placed = view
        .surfaces()
        .get(&node)?
        .place(who, frame, at, replica::pose::Quat::IDENTITY)
        .ok()?;
    Some(placed.pose.position)
}

/// Where a walk to `feet` (on surface `node`) may leave `who`, at its farthest (#8187): sixteen points of the circle it
/// ends in ([`skills::route::AT_GOAL`]), each at the surface's height there. A point off the surface, where no walk
/// ends, is left out.
pub(super) fn ends_round<'a>(
    view: &'a View<'_>,
    node: Id,
    who: Id,
    feet: Vec3,
) -> impl Iterator<Item = Vec3> + 'a {
    // A quarter of them, in thousandths of the circle's radius, rounded so that none lies outside it.
    const QUARTER: [(i64, i64); 4] = [(1_000, 0), (923, 382), (707, 707), (382, 923)];
    let part = |k: i64| skills::route::AT_GOAL * k / 1000;
    QUARTER
        .into_iter()
        .flat_map(|(u, v)| [(u, v), (-v, u), (-u, -v), (v, -u)])
        .filter_map(move |(u, v)| {
            let at = Vec3::new(feet.x + part(u), feet.y, feet.z + part(v));
            on_surface(view, node, who, at)
        })
}

/// Whether thing `n` is drawn in its parent's frame: placed at its origin, with a line or an outline field, as Eden's
/// land features are ([`laid_on_drawn_shape`], [`nearest_on_drawn_shape`]).
pub(super) fn drawn_in_parent(n: &replica::tree::NodeRef<'_>) -> bool {
    use import_eden::{F_LINE, F_OUTLINE};
    n.place().is_none_or(|p| p.position == Vec3::ZERO)
        && (n.fields().contains_key(&F_LINE) || n.fields().contains_key(&F_OUTLINE))
}

/// The surface of thing `n` drawn in its parent's frame, from a body whose feet are at `from` in that frame (#8187): how
/// far across x and z it is from the shape ([`nearest_on_drawn_shape`]: 0 inside an outline, else to its nearest edge;
/// to a line, less half the line's width, its width field else its entry's z), and the heights the shape spans there,
/// from the ground under that point up its entry's height. `None` when it has no such shape.
pub(super) fn drawn_surface(
    view: &View<'_>,
    n: &replica::tree::NodeRef<'_>,
    entry: &Json,
    from: Vec3,
) -> Option<(i64, i64, i64)> {
    use import_eden::{F_LINE, F_LINE_WIDTH};
    let near = nearest_on_drawn_shape(n, [from.x, from.z])?;
    let bounds = um(entry.get("geometry").and_then(|g| g.get("bounds_mm")));
    let half = match n.fields().get(&F_LINE) {
        Some(_) => {
            n.fields()
                .get(&F_LINE_WIDTH)
                .and_then(int_of)
                .map(|w| w * 1000)
                .or(bounds.map(|b| b.z))
                .unwrap_or(0)
                / 2
        }
        None => 0,
    };
    let gap = flat([from.x, from.z], [near.x, near.z])
        .saturating_sub(half)
        .max(0);
    let lo = over_ground(view, n, near).map_or(0, |p| p.y);
    Some((gap, lo, lo + bounds.map_or(0, |b| b.y.max(0))))
}

/// A line's or an outline's points (`[[x, z], ...]` mm) as `[x, z]` µm.
pub(super) fn drawn(v: &replica::encode::Value) -> Option<Vec<[i64; 2]>> {
    let replica::encode::Value::Array(rows) = v else {
        return None;
    };
    rows.iter()
        .map(|r| match r {
            replica::encode::Value::Array(c) => {
                Some([int_of(c.first()?)? * 1000, int_of(c.get(1)?)? * 1000])
            }
            _ => None,
        })
        .collect()
}

/// The place on thing `n`'s own shape nearest `q` (`[x, z]` µm in its parent's frame), when `n` is drawn in its
/// parent's frame (placed at its origin, with a line or an outline field), as Eden's land features are: the nearest
/// point of its line, or of its outline's edge, or `q` itself when it is inside the outline (#4072). `None` for any
/// other thing.
pub fn nearest_on_drawn_shape(n: &replica::tree::NodeRef<'_>, q: [i64; 2]) -> Option<Vec3> {
    use import_eden::{F_LINE, F_OUTLINE};
    if n.place().is_some_and(|p| p.position != Vec3::ZERO) {
        return None;
    }
    let (points, closed) = match n.fields().get(&F_LINE).and_then(drawn) {
        Some(line) => (line, false),
        None => (n.fields().get(&F_OUTLINE).and_then(drawn)?, true),
    };
    let k = points.len();
    if k == 0 {
        return None;
    }
    if closed && inside(q, &points) {
        return Some(Vec3::new(q[0], 0, q[1]));
    }
    let edges = if closed { k } else { (k - 1).max(1) };
    let near = (0..edges)
        .map(|i| on_segment(q, points[i], points[(i + 1) % k]))
        .min_by_key(|p| flat(q, *p))?;
    Some(Vec3::new(near[0], 0, near[1]))
}

/// The point of segment `a`..`b` nearest `q`, across x and z (µm).
fn on_segment(q: [i64; 2], a: [i64; 2], b: [i64; 2]) -> [i64; 2] {
    let d = [i128::from(b[0] - a[0]), i128::from(b[1] - a[1])];
    let w = [i128::from(q[0] - a[0]), i128::from(q[1] - a[1])];
    let len = d[0] * d[0] + d[1] * d[1];
    if len == 0 {
        return a;
    }
    let t = (d[0] * w[0] + d[1] * w[1]).clamp(0, len);
    [0, 1].map(|k| a[k] + i64::try_from(d[k] * t / len).unwrap_or(0))
}

/// Whether `q` is inside the closed outline `ring` (its corners in order), by the even-odd rule.
pub(super) fn inside(q: [i64; 2], ring: &[[i64; 2]]) -> bool {
    let mut odd = false;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        if (a[1] > q[1]) != (b[1] > q[1]) {
            let x = i128::from(a[0])
                + i128::from(b[0] - a[0]) * i128::from(q[1] - a[1]) / i128::from(b[1] - a[1]);
            if i128::from(q[0]) < x {
                odd = !odd;
            }
        }
    }
    odd
}

/// `v` stretched from `from` to `to` (µm).
fn stretch(v: i64, from: i64, to: i64) -> Option<i64> {
    i64::try_from(i128::from(v) * i128::from(to) / i128::from(from.max(1))).ok()
}

/// Point `p` of an entry whose bounds are `bounds` laid on `line` (`[x, z]` µm): its x along the line from the first
/// point to the last, stretched from the bounds' x to the line's length, from the line's middle; its z across it, as
/// it is; its y as it is.
pub(super) fn on_line(p: Vec3, bounds: Vec3, line: &[[i64; 2]]) -> Option<Vec3> {
    let (a, b) = (line.first()?, line.last()?);
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let len = flat(*a, *b);
    if len == 0 {
        return None;
    }
    let along = stretch(p.x, bounds.x, len)?;
    let on = |u: i64, w: i64| i64::try_from(i128::from(u) * i128::from(w) / i128::from(len)).ok();
    // The line's way is (dx, dz), and across it (-dz, dx), each over its length.
    Some(Vec3::new(
        (a[0] + b[0]) / 2 + on(along, dx)? - on(p.z, dz)?,
        p.y,
        (a[1] + b[1]) / 2 + on(along, dz)? + on(p.z, dx)?,
    ))
}

/// Point `p` of an entry whose bounds are `bounds` laid on `outline` (`[x, z]` µm): from the middle of the outline's
/// box, each of x and z stretched from the bounds to the box; its y as it is.
pub(super) fn on_outline(p: Vec3, bounds: Vec3, outline: &[[i64; 2]]) -> Option<Vec3> {
    let lo = [0, 1].map(|k| outline.iter().map(|q| q[k]).min());
    let hi = [0, 1].map(|k| outline.iter().map(|q| q[k]).max());
    let ([Some(x0), Some(z0)], [Some(x1), Some(z1)]) = (lo, hi) else {
        return None;
    };
    Some(Vec3::new(
        (x0 + x1) / 2 + stretch(p.x, bounds.x, x1 - x0)?,
        p.y,
        (z0 + z1) / 2 + stretch(p.z, bounds.z, z1 - z0)?,
    ))
}

/// A whole number of the encoding as an `i64`.
pub(crate) fn int_of(v: &replica::encode::Value) -> Option<i64> {
    match v {
        replica::encode::Value::Uint(u) => i64::try_from(*u).ok(),
        replica::encode::Value::Nint(n) => i64::try_from(*n).ok().map(|n| -n - 1),
        _ => None,
    }
}

impl Geometry for Sight<'_> {
    fn ask(&self, body: Id, q: &Ask) -> Option<Answer> {
        match q {
            Ask::Toward { to, .. } => {
                let me = self.bodies.get(&body)?;
                let waiting = std::cell::Cell::new(false);
                let left = std::cell::Cell::new(None);
                let [x, z] = match &self.split {
                    Some(_) => self.with_view(body, |v| {
                        let step = self.context.get(&body)?.2;
                        let key = self.key(body, step, FormKind::Line)?;
                        let found = self
                            .planning
                            .borrow_mut()
                            .line(key, *me, *to, &self.map)
                            .map(|line| BTreeMap::from([(body, (*to, line))]))
                            .unwrap_or_default();
                        let asked = RefCell::new(Vec::new());
                        let corner = v
                            .corner_planned(
                                me,
                                *to,
                                &sim::walk::town::Plans {
                                    found: &found,
                                    asked: &asked,
                                },
                            )
                            .ok()?;
                        let pending = asked.into_inner();
                        for (sample, goal) in &pending {
                            self.planning.borrow_mut().ask(
                                key,
                                *sample,
                                FormQuery::Line { to: *goal },
                                &self.map,
                            );
                        }
                        // Waiting for the existing planner is not evidence that a physical walk stalled.
                        if !pending.is_empty() {
                            waiting.set(true);
                            return Some([me.pose.position.x, me.pose.position.z]);
                        }
                        left.set(v.way_left(me, *to));
                        Some(corner)
                    })??,
                    None => [to.x, to.z],
                };
                let y = if [x, z] == [to.x, to.z] { to.y } else { 0 };
                let here = [me.pose.position.x, me.pose.position.z];
                // A tick spent waiting for the planner is no tick of walking: the stall watch starts again (C21).
                if !waiting.get() {
                    let way = (
                        sim::walk::node_of(me),
                        here,
                        [x, z],
                        [to.x, to.z],
                        left.get(),
                    );
                    self.asked.borrow_mut().insert(body, way);
                }
                Some(Answer::Point(Vec3::new(x, y, z)))
            }
            // #7261: the bodies near a form's walker, as near its walk asks, so it steers round them, waits or is held
            // as a body's own walk is; before, none, and it walked through them.
            Ask::Near { radius } => {
                let me = self.bodies.get(&body).map(|b| b.pose.position);
                let within = |p: Vec3| {
                    me.is_some_and(|m| {
                        i128::from(p.x - m.x).pow(2) + i128::from(p.z - m.z).pow(2)
                            <= i128::from(*radius).pow(2)
                    })
                };
                Some(Answer::Near(
                    self.near
                        .get(&body)
                        .map(|n| n.iter().filter(|n| within(n.position)).copied().collect())
                        .unwrap_or_default(),
                ))
            }
            Ask::Distance { .. } => None,
        }
    }

    /// #6520: the first ask of a cursor is kept with the body's pose now, for the clock to send to the edit checker's
    /// thread ([`Acts::make_asks`]); the answer, judged at a later tick ([`Acts::tick`]), is handed to the next ask.
    fn plan_makes(&self, body: Id, step: usize, kinds: &[Name]) -> MakePlan {
        if self.split.is_none() {
            return MakePlan::Refused(name("setdown.no-ground"), String::new());
        }
        let Some(&(intent, stage, _)) = self.context.get(&body) else {
            return MakePlan::Pending;
        };
        let key = MakeKey {
            body,
            intent,
            stage,
            step,
        };
        let mut makes = self.makes.borrow_mut();
        if let Some(plan) = makes.ready.remove(&key) {
            makes.asked.remove(&key);
            return plan;
        }
        if makes.asked.contains_key(&key) {
            return MakePlan::Pending;
        }
        let Some(me) = self.bodies.get(&body) else {
            return MakePlan::Refused(name("intent.no-body"), NO_BODY.into());
        };
        makes.asked.insert(
            key,
            MakeAsked {
                pose: me.pose,
                kinds: kinds.to_vec(),
                again: false,
                sent: false,
            },
        );
        MakePlan::Pending
    }

    fn kept_off(&self, body: Id, step: usize, node: Id, at: Vec3) -> bool {
        let Some(next) = self.walk_moves.get(&body) else {
            return false;
        };
        let far = |p: &Name| {
            self.distance(body, &Effector::Held, None, next.thing, p)
                .is_some_and(|d| d > next.reach)
        };
        next.point.as_ref().is_some_and(far)
            && (self.taken(body, step, node, at)).is_some_and(|(_, _, t)| t.rested)
    }

    fn plan_walk(&self, body: Id, step: usize, node: Id, at: Vec3, reach: i64) -> WalkPlan {
        if self.split.is_none() {
            return WalkPlan::Unplanned;
        }
        let Some(key) = self.key(body, step, FormKind::Walk) else {
            return WalkPlan::Pending;
        };
        // A body the world does not hold has no legs to plan: its own reason, never no way there (#7914 review).
        let Some(me) = self.bodies.get(&body) else {
            return WalkPlan::Refused(name("body-unknown"), format!("{body:?} is not a body here"));
        };
        // Carried over a link (part way up a stair) it stands on no floor its way could begin at: asked once it lands.
        if self.carrying.contains(&body) {
            return WalkPlan::Pending;
        }
        let shape = self.on_shape(body, step, node);
        // A thing argument with a footprint and no drawn shape (#4072): the walk ends within reach of its outline, or
        // on it.
        let foot = shape
            .is_none()
            .then(|| self.footprint_walk(body, step, node, reach))
            .flatten();
        let at = shape.unwrap_or(at);
        // The place of its thing that it ends by, if it does.
        let by_place = (self.by_place.get(&body))
            .filter(|(s, _, by)| *s == step && foot.is_some_and(|(f, _, m, ..)| (f, m) == *by))
            .map(|(.., (_, stand))| *stand);
        let (node, at, ring, reach) = match foot {
            Some((floor, ring, middle, on, near)) => (floor, middle, Some((ring, on)), near),
            None => (node, at, None, reach),
        };
        // A walk to be in an area ends within reach of the area's circle, not of its middle; one over a way, on the
        // other side of it.
        let past = self.past_the_end(body, step, node, at);
        let reach = match past {
            Some(_) => reach,
            None => reach.saturating_add(self.area_radius(body, step).unwrap_or(0)),
        };
        // A walk before a sit goes to the seat's own stand point, the one its sit is measured from.
        let sat = matches!(self.sit_walks.get(&body), Some(&(at_step, ..)) if at_step == step);
        let (node, at, held) = match self.sit_walks.get(&body) {
            Some(&(at_step, floor, stand, held)) if at_step == step => (floor, stand, held),
            _ => (node, at, None),
        };
        let (node, at) = match past {
            Some(p) => (node, p),
            None => self
                .area_floor(body, step, node, at, reach, shape.is_some())
                .unwrap_or((node, at)),
        };
        // A point of a thing placed in or on another thing, or held, is resolved through that host to the floor the
        // host stands on (#8529). An approach's point is left as it is: with no way to it, its move is tried from
        // where the body stands.
        let (node, at) = (!self.approaches.contains(&body))
            .then(|| self.through_host(body, step, node, at))
            .flatten()
            .unwrap_or((node, at));
        let taken = (shape.is_none() && ring.is_none() && !sat && !self.approaches.contains(&body))
            .then(|| self.taken(body, step, node, at))
            .flatten();
        let (node, at, taken) = match taken {
            Some((floor, p, t)) if t.rested => (floor, p, Some(t)),
            t => (node, at, t.map(|t| t.2)),
        };
        // An approach to a move's point (#3688): a point of a thing on a building with floors (an inner door) is on
        // the building's floor nearest its height, so the walk goes in to it, and once in through a link the runner
        // approaches again from that floor; on the floor the body stands on, it is aimed short of the point, on the
        // body's side. When the body is not before the point (behind the building whose door it is), the point moved
        // toward it may have no place within an arm (#1960): then the walk aims at the point itself, and the search
        // for a place to stand, from the body, finds the body's side.
        // An approach's move acts on the run's own thing: when that is a doorway's door, the walk may end in its
        // doorway (#3688). Whether a body may stand by the aim is the planner's to find (a route search), never the
        // clock's: the walk waits for its answer as any walk does.
        let door = self
            .approaches
            .contains(&body)
            .then(|| self.walks.get(&body).map(|w| w.1))
            .flatten();
        let (node, at, aim) = if self.approaches.contains(&body) {
            let (node, at) = self.floor_of(node, at).unwrap_or((node, at));
            // #8812: up the world's tree, as any other walk's point ([`Sight::host_below`]): the map's may have the thing it
            // is on where it stood before it was moved. One in a hand is left as it is.
            self.with_view(body, |v| {
                let below = self.walked_in(body, step, node);
                let Host::Floor(floor, p) = self.host_below(v, below, node, at)? else {
                    return None;
                };
                let aim = (floor == sim::walk::node_of(me)).then(|| {
                    // #8860: never further short of the point than the walk's reach of it, less 100 mm (the reach an
                    // arm allows to a thing on the floor is under the usual 500 mm for a small body).
                    let short = skills::form_runner::APPROACH_SHORT.min(
                        reach
                            .saturating_add(skills::route::AT_SPOT - 100_000)
                            .max(0),
                    );
                    skills::form_runner::short_of(p, me.pose.position, short)
                });
                Some((floor, p, aim))
            })
            .flatten()
            .unwrap_or((node, at, None))
        } else {
            (node, at, None)
        };
        let (node, at, aim) = match aim {
            Some(a) => {
                let (node, at, aim) = self.clear_of_swing(body, a, node, at, door);
                (node, at, Some(aim))
            }
            None => (node, at, None),
        };
        // With no place by the point or short of it in the move's reach (a wide planter by a wall, its soil in the
        // middle), the approach ends on another side its move reaches from. Not where a part would swing: only the aim
        // is kept clear of that.
        let taken = taken.or_else(|| {
            let swings = (self.swing_sets.get(&body))
                .is_some_and(|(thing, sets)| self.sweeps_of(*thing, sets).is_some());
            (self.approaches.contains(&body) && shape.is_none() && !swings)
                .then(|| self.taken(body, step, node, at))
                .flatten()
                .filter(|(floor, ..)| *floor == node)
                .map(|(.., t)| t)
        });
        let mut planning = self.planning.borrow_mut();
        // Whether it still stands there, alone in the way and on the same dry floor, is read at every ask, the one that
        // takes the answer too.
        let around = held.and_then(|(by, was)| {
            let [other] = self.near.get(&body)?.as_slice() else {
                return None;
            };
            let b = self.bodies.get(&by)?;
            if other.id != by
                || other.end
                || other.position != was
                || other.velocity != Vec3::ZERO
                || b.pose.position != was
                || b.linear != Vec3::ZERO
                || b.pose.frame != me.pose.frame
                || b.pose.frame.node != node
                || !matches!(
                    b.pose.support,
                    replica::pose::Support::Surface { height: 0, .. }
                )
                || !matches!(
                    me.pose.support,
                    replica::pose::Support::Surface { height: 0, .. }
                )
                || self.carrying.contains(&by)
                || self.carrying.contains(&body)
            {
                return None;
            }
            let room = self
                .builds
                .get(&body)?
                .size
                .apart_mm(self.builds.get(&by)?.size)
                * 1_000;
            let previous = planning.current.get(&key).map(|(q, _)| &q.query);
            keep_around(previous, (was, room))
        });
        let query = FormQuery::Walk {
            node,
            at,
            reach,
            door,
            ring: (ring.filter(|_| !self.approaches.contains(&body) && !sat)).map(Box::new),
            aim,
            taken: taken.map(Box::new),
            around,
        };
        match planning.ask(key, *me, query, &self.map) {
            Some(FormResult::Walk(walk)) => {
                // A later stage may start in this same call before Sight's context is refreshed: it must request its
                // own answer, even when its step number and target repeat the preceding stage.
                planning.current.remove(&key);
                planning.answers.remove(&key);
                planning.queued.remove(&key);
                let no_way = |r: &Refusal| r.name == sim::planner::NO_WAY;
                if walk.as_ref().is_err_and(no_way)
                    && let Some(stand) = by_place
                {
                    planning.tried.entry(key).or_default().push(stand);
                    return WalkPlan::Pending;
                }
                match walk {
                    Ok(legs) => WalkPlan::Legs(legs.into_iter().map(|l| (l.to, l.link)).collect()),
                    // The planner's refusal reaches the form by its own name and words (S13d, #7192): no way says
                    // why; a name the profile does not allow (none does today) is no way.
                    Err(r) if r.name == sim::planner::NO_WAY => WalkPlan::NoWay(r.detail),
                    Err(r) => Name::new(r.name).map_or(WalkPlan::NoWay(r.detail.clone()), |n| {
                        WalkPlan::Refused(n, r.detail)
                    }),
                }
            }
            _ => WalkPlan::Pending,
        }
    }

    /// A body where the controller has it; a seated, lying or riding one at its slot's point in the frame of the thing
    /// it is in now ([`Sight::body_now`], 0.135 E21; a rider where its seat's run has it, #8917), so a walk to it goes
    /// to its seat, not to the thing's origin. A
    /// thing in a slot its holder gives a point likewise at that point (#4120: a walk to a thing just made into a
    /// bench's slot goes to the slot); any other thing is read from the tree by the host.
    fn read(&self, node: Id) -> Option<Seen> {
        let Some(b) = self.bodies.get(&node) else {
            // #7273: a link taken in turns reads as it reads to a body's own walk (its turns, the walker let in).
            if let Some(seen) = self
                .split
                .as_ref()
                .and_then(|s| s.try_borrow().ok()?.shared.read_link(node))
            {
                return Some(seen);
            }
            let n = self.tree.node(self.tree.handle(node)?)?;
            // #9048: one riding in a seat that runs (in a cabin's slot, or on a thing in one) where the run has it now,
            // so a walk to it goes to where it is, not to the seat's still point
            let step = running_step(self.tree, self.kinds, node, self.now).unwrap_or(Vec3::ZERO);
            let slot = match slot_at(self.tree, &n) {
                Some(s) => s,
                None if step != Vec3::ZERO => Vec3::ZERO,
                None => return None,
            };
            let at = n.place().map_or(Vec3::ZERO, |p| p.position);
            let moved = n
                .parent()
                .and_then(|p| step_in(self.tree, p, step))
                .unwrap_or(Vec3::ZERO);
            return Some(Seen {
                id: node,
                kind: n.kind().clone(),
                parent: n.parent(),
                position: at.plus(slot).ok()?.plus(moved).ok()?,
                fields: n.fields().clone(),
            });
        };
        let mut fields = self.marks.get(&node).cloned().unwrap_or_default();
        if self.carrying.contains(&node) {
            fields.insert(F_CROSSING, replica::encode::Value::Uint(1));
        }
        let (parent, position) = self
            .body_now(&b.pose, |n, p| Some((n, p)))
            .unwrap_or((sim::index::place_of(b).0, b.pose.position));
        Some(Seen {
            id: node,
            kind: self.kind.clone(),
            parent: Some(parent),
            position,
            fields,
        })
    }

    /// The body's class's reach beyond a standard body's (#6521), µm.
    fn reach_more(&self, body: Id) -> i64 {
        self.builds
            .get(&body)
            .map_or(0, |b| b.size.reach_more_mm() * 1000)
    }

    /// A form's reach ([`within_reach`]) from where the controller has the body now, carried into the zone's frame,
    /// to the node where it is now ([`node_where`]: as the tree places it, one in a seat that runs where its run has
    /// it, #8990), measured by the node's own entry (#4086).
    fn reach_gap(&self, body: Id, node: Id) -> Option<(i64, i64)> {
        let seen = self.read(body)?;
        // #9049: a body on a thing under way on its own course (a rider in a punt rowed out) where the course has it.
        let b = carried_when(self.tree, seen.parent, seen.position, Some(self.now))?;
        let n = self.tree.node(self.tree.handle(node)?)?;
        let entry = entry_in(self.kinds, self.tree, &n);
        let entry = entry.as_deref().unwrap_or(&Json::Null);
        // Counted from the body's edge (#6521): a larger body reaches further by its class.
        let more = Geometry::reach_more(self, body);
        let at = node_where(self.tree, self.kinds, node, self.now)?;
        let (gap, reach) = reach_measured(entry, b, at, more);
        Some((i64::try_from(gap).ok()?, i64::try_from(reach).ok()?))
    }

    /// How far a thing in a closed container that keeps it from `body`'s Soul is would tell where it is (#8799).
    fn reach_told(&self, body: Id, node: Id) -> Option<(i64, i64)> {
        (!hidden_from(self.tree, self.closed, node, body))
            .then(|| self.reach_gap(body, node))
            .flatten()
    }

    /// #8860: the rule of a hand's place ([`sim::slots::hand_places::from_shoulder`]) for a take of `thing`, in the
    /// zone's frame. The hold is the nearest of the grips its kind names, else its origin. The body stands at `from`
    /// (the frame of the floor it is on; on the open ground at the terrain's height there), or is where the controller
    /// has it: one in a seat is measured from the seat's point by a seated body's span. Not measured for a thing
    /// kept from the body's Soul ([`hidden_from`]), one a body holds, a body, or a place `from` where no body of
    /// this class stands. One tree walk for each point, and for `from` two lookups (the walk map, the places).
    fn hand_reach(
        &self,
        body: Id,
        thing: Id,
        from: Option<Vec3>,
        held: replica::host::Held,
    ) -> Option<replica::host::HandReach> {
        use replica::host::Held;
        use sim::slots::hand_places as hp;
        if self.bodies.contains_key(&thing) || hidden_from(self.tree, self.closed, thing, body) {
            return None;
        }
        let me = self.bodies.get(&body)?;
        let build = *self.builds.get(&body)?;
        let n = self.tree.node(self.tree.handle(thing)?)?;
        if n.parent().is_some_and(|p| self.bodies.contains_key(&p)) {
            return None;
        }
        let entry = entry_in(self.kinds, self.tree, &n);
        let grips = entry.as_deref().map(hp::grips_of).unwrap_or_default();
        // #9048: a thing riding in a seat that runs, its holds where the run has them now ([`running_step`])
        let step = running_step(self.tree, self.kinds, thing, self.now).unwrap_or(Vec3::ZERO);
        let at = |g: Vec3| carried(self.tree, Some(thing), g)?.plus(step).ok();
        let origin = at(Vec3::ZERO)?;
        let holds: Vec<Vec3> = if grips.is_empty() {
            vec![origin]
        } else {
            grips.into_iter().filter_map(at).collect()
        };
        // A body in a place of a thing, measured where it is: one a moving thing carries is not measured (only that
        // thing's forms take it out, so no rise would bring it within its arm); one in a standing place stands there.
        let in_place = from.is_none() && me.pose.support == replica::pose::Support::Slot;
        if in_place && held == Held::Riding {
            return None;
        }
        let seated = in_place && held == Held::Seated;
        let feet = match from {
            Some(at) => {
                let floor = sim::walk::node_of(me);
                // A point where no body of this class stands (inside a solid, off the floor) is no place to reach
                // from: lookups on its walk map and its places, no route.
                let stands = |v: &View<'_>| {
                    v.on_map(floor, at)
                        && v.stand_near(floor, at, skills::route::AT_SPOT, None)
                            .is_some()
                };
                let stood = self.with_view(body, |v| {
                    stands(v).then(|| {
                        (floor == v.ground())
                            .then(|| on_surface(v, floor, body, at))
                            .flatten()
                            .unwrap_or(at)
                    })
                })??;
                // #9075: a floor that rides a thing on its course where the course has it, as the holds are
                carried_when(self.tree, Some(floor), stood, Some(self.now))?
            }
            None => {
                let seen = self.read(body)?;
                carried_when(self.tree, seen.parent, seen.position, Some(self.now))?
            }
        };
        let (gap, hold) = holds
            .into_iter()
            .map(|h| {
                let gap = if seated {
                    hp::from_seated_shoulder(feet, h, build)
                } else {
                    hp::from_shoulder(feet, h, build)
                };
                (gap, h)
            })
            .min_by_key(|(gap, _)| *gap)?;
        Some(replica::host::HandReach {
            gap,
            arm: hp::arm(build),
            across: hp::across(hold.y - feet.y, build),
            off: flat([origin.x, origin.z], [hold.x, hold.z]),
            hold,
        })
    }

    /// #8860: the one maker of a place to stand that a refusal names: the floor `body` stands on, the point in its
    /// frame, and the point on the ground's plan for the words. None for a body in a seat, or a floor the ground's
    /// plan does not reach.
    fn stand_told(&self, body: Id, at: Vec3) -> Option<replica::host::Stand> {
        let me = self.bodies.get(&body)?;
        if me.pose.support == replica::pose::Support::Slot {
            return None;
        }
        let node = sim::walk::node_of(me);
        let plan = self
            .with_view(body, |view| {
                let to_plan = xform_to(
                    self.tree,
                    self.tree.handle(node)?,
                    self.tree.handle(view.ground())?,
                )
                .ok()?;
                to_plan.point(at).ok()
            })
            .flatten()?;
        Some(replica::host::Stand {
            node,
            at,
            plan: [plan.x, plan.z],
        })
    }

    fn took_beyond_arm(&self) {
        crate::measures::TAKES_BEYOND_ARM.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}
