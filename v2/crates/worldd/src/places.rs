//! The seats a served world registers at start-up (C17, #3453): each body slot its entries declare, placed on the floor
//! a body stands on, with a stand point a body can stand on. `worldd serve` and the C22 sweep both register them here.

use replica::ids::Id;
use replica::pose::{Quat, Vec3};
use replica::rules::json::Value as Json;
use sim::ground::scene::Solid;
use sim::slots::PlaceAt;
use sim::walk::town::Town;

/// The seats the world's entries `kinds` declare on its things ([`import_eden::body_slots`]), each placed on the floor a
/// body stands on: its point and facing there, and its stand point in the slot's frame. A stand point a body cannot
/// stand on (under a table, against a wall) is moved to the nearest place within a form's reach of it where a body
/// can (C15's rule, `skills::form_runner::REACH`), so a rise always sets the body down on clear ground; one in a
/// doorway's clearance is moved out of it ([`out_of_passage`]), so the gateway's walk to the seat ends at it. One with
/// no such place whose slot has a boarding reach (a boat afloat) is boarded from clear ground ([`board_from`]). Returns the
/// seats, the things they are on, the count of every body slot on those things, the seats that could not be placed (no
/// floor above the thing) and the stand points moved.
/// `thing`'s own boxes in `floor`'s frame (E11d): what a body climbing out of one of its seats may pass over.
pub fn footprint(tree: &replica::tree::Tree, thing: Id, floor: Id) -> sim::slots::Footprint {
    tree.handle(thing)
        .zip(tree.handle(floor))
        .and_then(|(h, f)| sim::ground::scene::solids_under(tree, h, f).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|s| s.ring)
        .collect()
}

pub fn register(
    town: &mut Town,
    kinds: &[(String, Json)],
) -> (Vec<PlaceAt>, usize, usize, usize, usize) {
    register_on(town, kinds, sim::ground::START_THREADS)
}

/// [`register`] on at most `threads` threads: the same places, in the same order, on any number (#7618).
pub fn register_on(
    town: &mut Town,
    kinds: &[(String, Json)],
    threads: usize,
) -> (Vec<PlaceAt>, usize, usize, usize, usize) {
    let (mut found, mut all) = import_eden::body_slots(&town.tree, kinds);
    let own = creator_slots(&town.tree, kinds);
    if !own.is_empty() {
        all += own.len();
        found.extend(own);
        found.sort_by_key(|s| (s.thing, s.slot));
    }
    let ground = town.ground;
    // Each place is judged on its own (the town is only read), so a start judges them on its threads, each with its own
    // view of the town (`Town::split`), a run of them in order, and keeps their order (#7618: one thread took 1.0 s of
    // every start for Eden's).
    let judged = {
        let threads = sim::ground::fan_out(threads, found.len());
        let run = found.len().div_ceil(threads).max(1);
        let split = town.split(threads);
        let shared = split.shared;
        std::thread::scope(|sc| {
            let jobs: Vec<_> = found
                .chunks(run)
                .zip(split.scratches.iter_mut())
                .map(|(part, scratch)| {
                    sc.spawn(move || {
                        let (mut lines, spent) = (Vec::new(), std::cell::Cell::default());
                        let view =
                            shared.view(scratch, sim::walk::town::Lines::All(&mut lines), &spent);
                        let mut boxes = Boxes::default();
                        part.iter()
                            .filter_map(|s| judge_place(&view, ground, s, &mut boxes))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            jobs.into_iter()
                .flat_map(|j| j.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
                .collect::<Vec<_>>()
        })
    };
    let (mut out, mut moved) = (Vec::new(), 0);
    // Seats whose stand point no body can stand on or near, but whose slot has a boarding reach: (index in `out`, the
    // slot, its stand point on the floor), boarded from clear ground below ([`board_from`]).
    let mut boarded = Vec::new();
    for (place, was_moved, board) in judged {
        moved += usize::from(was_moved);
        if let Some((board, stand)) = board {
            boarded.push((out.len(), board, stand));
        }
        out.push(place);
    }
    let view = town.view();
    let mut floors = Floors::default();
    for (i, reach, stand) in boarded {
        let thing = out[i].thing;
        let of_thing = out.iter().filter(|p| p.thing == thing).cloned().collect();
        let place = &mut out[i];
        moved += usize::from(board(&view, place, (reach, stand), of_thing, &mut floors));
    }
    let left = found.len() - out.len();
    let mut things: Vec<Id> = out.iter().map(|p| p.thing).collect();
    things.dedup();
    (out, things.len(), all, left, moved)
}

/// A place as [`judge_place`] judges it: the place, whether its stand point was stepped clear, and the boarding reach
/// and floor stand point of a seat boarded from below.
type Judged = (PlaceAt, bool, Option<(i64, Vec3)>);

/// One place found on a thing ([`import_eden::body_slots`]) as [`register`] judges it: where it is on its floor, its
/// stand point stepped clear when it must be (and whether it was), and, for a seat whose stand point no body can stand
/// on or near but whose slot has a boarding reach, that reach and its stand point on the floor. None off every floor.
fn judge_place(
    view: &sim::walk::town::View<'_>,
    ground: Id,
    s: &import_eden::BodySlot,
    boxes: &mut Boxes,
) -> Option<Judged> {
    let (floor, point, facing) = view.on_floor(s.thing, s.at)?;
    let mut place = PlaceAt {
        turns: s.turns.clone(),
        yaw: s.yaw,
        thing: s.thing,
        place: replica::moves::Place {
            slot: s.slot,
            height: s.at.y.max(0),
            stand: [s.stand.x - s.at.x, s.stand.z - s.at.z],
        },
        point,
        facing,
        floor,
        more: s.more.clone(),
    };
    let floor_y = point.y - s.at.y;
    let (moved, board) = stand_or_board(view, ground, &mut place, (floor_y, s.board), boxes);
    Some((place, moved, board))
}

/// Where `place`, as its entry declares it, is taken from at the floor's height `floor_y` under it: its stand point is
/// stepped clear when it must be ([`stand_clear`]). Whether it was, and, for one whose stand point no body can stand on or
/// near but whose slot has a boarding reach `reach`, that reach and its stand point on the floor ([`board`]).
fn stand_or_board(
    view: &sim::walk::town::View<'_>,
    ground: Id,
    place: &mut PlaceAt,
    (floor_y, reach): (i64, i64),
    boxes: &mut Boxes,
) -> (bool, Option<(i64, Vec3)>) {
    // The stand point on the floor, at the floor's height under the seat.
    let stand = place.stand().map(|p| Vec3::new(p.x, floor_y, p.z));
    if stand_clear(view, ground, place, floor_y, boxes) {
        return (true, None);
    }
    let stand = stand.ok().filter(|_| reach > 0);
    let stand = stand.filter(|p| view.stand_near(place.floor, *p, 1, None).is_none());
    (false, stand.map(|p| (reach, p)))
}

/// Each floor's boxes, in its frame, read once and only for a place that is boarded ([`board`]).
pub type Floors = std::collections::BTreeMap<Id, Vec<Solid>>;

/// `place`, whose stand point `stand` (on its floor) no body can stand on or near, is boarded from the clear ground
/// nearest it within its slot's boarding reach `reach` ([`board_from`]): its stand point is moved there. Whether there is
/// any. The boxes a boarding step may cross are the thing's own, and all on its floor near enough to lie across one.
/// `of_thing`: the places of its thing, which a rise from it may pass over.
fn board(
    view: &sim::walk::town::View<'_>,
    place: &mut PlaceAt,
    (reach, stand): (i64, Vec3),
    of_thing: Vec<PlaceAt>,
    floors: &mut Floors,
) -> bool {
    let (floor, at) = (place.floor, place.point);
    // Far from any ground none of the thousands of points about it needs to be looked up (#10384: 0.1 s a place).
    if !view.dry_near(floor, at, reach) {
        return false;
    }
    let [w, x, y, z] = place.facing.parts();
    // Its turn back; a half turn (w 0) is its own, with every sign changed (#5629).
    let Ok(back) = Quat::new(w, -x, -y, -z).or_else(|_| Quat::new(-w, x, y, z)) else {
        return false;
    };
    let far = reach + BOARD_NEAR;
    let by = |c: &[i64; 2]| (c[0] - at.x).abs() <= far && (c[1] - at.z).abs() <= far;
    let near: Vec<Solid> = (floors.entry(floor))
        .or_insert_with(|| solids_in(view.tree, floor, floor))
        .iter()
        .filter(|s| s.ring.iter().any(by))
        .cloned()
        .collect();
    let own = solids_in(view.tree, place.thing, floor);
    let slot = Vec3::new(at.x, stand.y, at.z);
    let passage = |p: Vec3| view.in_passage(floor, p);
    let off = |c: Vec3| {
        let d = back.rotate(Vec3::new(c.x - slot.x, 0, c.z - slot.z)).ok()?;
        Some([d.x, d.z])
    };
    // Ground a body is then refused the place from is passed over while other ground in reach would do.
    let around = std::sync::Arc::new(sim::slots::Around {
        own: own.iter().map(|s| s.ring).collect(),
        places: of_thing,
    });
    let from = std::cell::RefCell::new(place.clone());
    let takes = |c: Vec3| {
        off(c).is_some_and(|d| {
            from.borrow_mut().place.stand = d;
            crate::place_classes::seats_from(view, &from.borrow(), &around)
        })
    };
    let ends = (slot, stand);
    let clear = board_from(view, floor, ends, reach, (&own, &near), &passage, &takes)
        .or_else(|| board_from(view, floor, ends, reach, (&own, &near), &passage, &|_| true));
    let Some(d) = clear.and_then(off) else {
        return false;
    };
    place.place.stand = d;
    true
}

/// #10384: `place`, as its entry declares it, filed as a start files it ([`register`]), for a creator's edit or an undo
/// on the ground it leaves (`edit_places::Projection`): its stand point stepped clear, or, for one whose slot has a
/// boarding reach `reach` and that nobody can stand beside, moved to the ground it is boarded from. `false`: it is such a
/// one and has no such ground. The search for it asks for up to thousands of points, so with no `floors`, on the clock,
/// it is not made, and such a place has none. `of_thing`: the places of its thing, asked for only then.
pub fn file(
    view: &sim::walk::town::View<'_>,
    ground: Id,
    place: &mut PlaceAt,
    reach: i64,
    of_thing: &[PlaceAt],
    (boxes, floors): (&mut Boxes, Option<&mut Floors>),
) -> bool {
    let floor_y = place.point.y - place.place.height;
    match stand_or_board(view, ground, place, (floor_y, reach), boxes) {
        (_, Some(from)) => floors.is_some_and(|f| board(view, place, from, of_thing.to_vec(), f)),
        _ => true,
    }
}

/// Each place's line of holds (#7373) on the things of `town` whose entries `kinds` (or a creator's kind) declare one, by
/// thing and slot: each hold's offset from the slot's point in the thing's axes, µm, as `sim::slots::Slots::set_holds`
/// takes them, and its grips (#7525) as `set_grips` takes them.
pub fn holds(town: &Town, kinds: &[(String, Json)]) -> Vec<(Id, u64, Vec<Vec3>, Vec<Vec3>)> {
    let (mut found, _) = import_eden::body_slots(&town.tree, kinds);
    found.extend(creator_slots(&town.tree, kinds));
    found
        .into_iter()
        .filter(|s| !s.holds.is_empty())
        .map(|s| (s.thing, s.slot, s.holds, s.grips))
        .collect()
}

/// The body slots of the things of a creator's kind (#6877): those whose entry is none of `kinds` and whose kind is
/// defined in `tree` (`souls:kind`), each read from its own revision's record, as a god edit's places are
/// (`edit_places::Projection::prepare`), so a god's chair has its seat again after a restart.
fn creator_slots(
    tree: &replica::tree::Tree,
    kinds: &[(String, Json)],
) -> Vec<import_eden::BodySlot> {
    use replica::world_model::plain;
    let boot: std::collections::BTreeSet<&str> = kinds.iter().map(|(k, _)| plain(k)).collect();
    let mut records: std::collections::BTreeMap<String, Option<Json>> = Default::default();
    let mut out = Vec::new();
    let mut next = vec![tree.root()];
    while let Some(h) = next.pop() {
        next.extend(tree.children(h).unwrap_or(&[]).iter().copied());
        let Some(n) = tree.node(h) else { continue };
        let kind = n.kind().as_str();
        if boot.contains(import_eden::entry_name(kind, n.fields())) {
            continue;
        }
        let record = records
            .entry(kind.to_owned())
            .or_insert_with(|| replica::kinds::defined::entry_named(tree, kind));
        if let Some(entry) = record {
            out.extend(import_eden::body_slots_of(
                n.id(),
                kind,
                n.fields(),
                &[(kind.to_owned(), entry.clone())],
            ));
        }
    }
    out
}

/// Moves `place`'s stand point, on its floor at height `floor_y`, where a body can stand, as [`register`] does at
/// start-up and a god edit's places do when installed (`edit_places::Projection::install`): one no body can stand on
/// (under a table, inside the thing's own box) to the nearest clear place within a form's reach of it ([`clear_near`]),
/// one in a doorway's clearance out of it ([`out_of_passage`]). By a doorway, one that finds no such place, or finds it
/// in a passage or past the doorway from its slot, goes to clear ground round the slot on its own side ([`OwnSide`]);
/// with none there, it is left as the first two gave it. Never to ground from which the step onto the slot crosses
/// something solid but the thing's own (#8852), while there is other ground in reach, first with room for half a body
/// beside the step, else by the step's own line ([`StepBoxes::board`]); with none, it is left as before it,
/// so that a body that already sits there gets up as it did, and the place is not offered ([`ground_at`]). `boxes` keeps
/// each building's boxes read for the next place. Whether it moved.
pub fn stand_clear(
    view: &sim::walk::town::View<'_>,
    ground: Id,
    place: &mut PlaceAt,
    floor_y: i64,
    boxes: &mut Boxes,
) -> bool {
    let (floor, point) = (place.floor, place.point);
    let Ok(stand) = place.stand().map(|p| Vec3::new(p.x, floor_y, p.z)) else {
        return false;
    };
    let [w, x, y, z] = place.facing.parts();
    // Its turn back; a half turn (w 0) is its own, with every sign changed (#5629).
    let Ok(back) = Quat::new(w, -x, -y, -z).or_else(|_| Quat::new(-w, x, y, z)) else {
        return false;
    };
    // A stand point in a doorway's clearance is one the spot tables never give a walker (N9): a walk to it ends
    // a ring out, beyond the sit's reach, so it is moved out of the doorway as a blocked one is moved clear.
    let buildings = view.buildings();
    let passage = |p: Vec3| view.in_passage(floor, p);
    let blocked = view.stand_near(floor, stand, 1, None).is_none() || view.sealed(floor, stand);
    let clear = if blocked {
        clear_near(view, floor, stand)
    } else if passage(stand) {
        out_of_passage(view, floor, stand, point, &passage)
    } else {
        None
    };
    // By a doorway, the point stays on its slot's side of it (#8754).
    let side = OwnSide::new(view, buildings, ground, place, floor_y);
    let lost = |p: Vec3| passage(p) || side.across(p);
    let clear = if side.reaches(stand) && clear.map_or_else(|| blocked || lost(stand), lost) {
        side.clear(view, stand, &passage).or(clear)
    } else {
        clear
    };
    // #8852: not to ground from which the step onto the place crosses something solid but its own thing (a thin wall
    // the place stands against, its far side within reach), while another point within reach of the slot is clear of it,
    // as the sit boards one: it goes there instead. With none it stays on the ground found: nobody takes the place from
    // there ([`ground_at`]), and a body in it already is not left where its rise has no point to stand on.
    let slot = Vec3::new(point.x, floor_y, point.z);
    let mut boxes = StepBoxes::among(view.tree, buildings, ground, place, boxes);
    let clear = match clear {
        Some(c) if !boxes.steps_onto(view, Vec3::new(c.x, floor_y, c.z), slot) => boxes
            .board(view, floor, (slot, stand), skills::form_runner::REACH)
            .filter(|p| !side.across(*p))
            .or(Some(c)),
        // Nor kept on clear ground whose own step is crossed (a seat under a table, taken from past the table's end),
        // unless the sit boards it from beside the slot by itself.
        None if !blocked && !boxes.steps_onto(view, stand, slot) => boxes
            .board(view, floor, (slot, stand), skills::form_runner::REACH)
            .filter(|p| !side.across(*p))
            .filter(|p| *p != stand && sim::spots::flat(*p, slot) > skills::form_runner::SIT_REACH),
        c => c,
    };
    let Some(d) = clear.and_then(|c| back.rotate(Vec3::new(c.x - point.x, 0, c.z - point.z)).ok())
    else {
        return false;
    };
    place.place.stand = [d.x, d.z];
    true
}

/// What there is to stand on where a place is taken from ([`ground_at`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    /// Somebody can stand there.
    Found,
    /// #8852: somebody can, and from there something solid (a wall built between them since) is in the way of the step
    /// onto the place, which other ground within a sit's reach is clear of.
    Beside,
    /// Nobody can: no body the world has a walk map for has ground there that a walk reaches.
    Nothing,
    /// It could not be looked at: no walk map holds the place's floor, or its stand point cannot be read. Never taken
    /// for [`Ground::Nothing`].
    Unknown,
}

/// Whether somebody can stand where `place` is taken from, as it is registered ([`stand_clear`] or a boarding has moved
/// its stand point where it could, #8794): for one of the sizes `town` has a walk map for, the walk before a sit ends
/// within that step's reach of it ([`sim::walk::town::View::walk_end`], the act's own rule). Ground sealed off from the
/// world's entry is ground: a body already in there can use a place there, so such a place stays offered, and whether
/// there is a way to it is the walk's to answer. Map lookups only, no route search; the first that can ends it, the
/// standard body first. The one rule for every place of every thing, at a start, after a move and after an edit.
pub fn ground_at(town: &mut Town, place: &PlaceAt) -> Ground {
    ground_looked(town, place, &mut Boxes::default()).0
}

/// [`ground_at`], with the number of body sizes it looked for ground for (#8871): what the look cost, one walk map
/// lookup each. Zero when it could not look.
pub fn ground_looked(town: &mut Town, place: &PlaceAt, boxes: &mut Boxes) -> (Ground, u32) {
    use sim::controller::Stance;
    // Each place's walk end, and where its slot is on the floor at the end's height (#8852).
    let ends: Vec<(Vec3, Vec3)> = (0..place.most())
        .filter_map(|k| {
            let end = place.walk_end_of(k, Stance::Stand).ok()?;
            let d = place.facing.rotate(place.spot(k)).ok()?;
            Some((
                end,
                Vec3::new(place.point.x + d.x, end.y, place.point.z + d.z),
            ))
        })
        .collect();
    if ends.is_empty() || !town.surfaces.contains_key(&place.floor) {
        return (Ground::Unknown, 0);
    }
    let read = boxes.read;
    let mut boxes = StepBoxes::among(&town.tree, &town.buildings, town.ground, place, boxes);
    let mut looks = 0;
    let mut beside = false;
    let standard = replica::kinds::sizes::Size::Standard;
    let rest = replica::kinds::sizes::Size::ALL
        .into_iter()
        .filter(|s| *s != standard);
    for size in std::iter::once(standard).chain(rest) {
        let Ok(view) = town.view_for_size(size) else {
            continue;
        };
        looks += 1;
        let reach = skills::form_runner::SIT_REACH + size.reach_more_mm() * 1000;
        // #8852: and the step from where the walk ends onto the place crosses nothing solid but its own thing, there or
        // from ground within reach that the sit would board it from: a stand point moved past a thin wall had ground
        // within reach there, on the wall's far side. A step with something close beside it but nothing across it will
        // do. A walk carried onto another floor is judged as before.
        let mut stands = |(end, at): &(Vec3, Vec3)| match view.walk_end(
            place.floor,
            *end,
            reach,
            None,
            None,
            None,
            None,
        ) {
            Ok((floor, from)) => {
                if floor != place.floor
                    || boxes.steps_onto(&view, from, *at)
                    || boxes.steps(&view, from, *at, false)
                {
                    return true;
                }
                // The search round the slot costs about what the lookup did.
                looks += 1;
                beside |= boxes.board(&view, floor, (*at, from), reach).is_some();
                beside
            }
            Err(_) => false,
        };
        if ends.iter().any(&mut stands) {
            let ground = if beside {
                Ground::Beside
            } else {
                Ground::Found
            };
            return (ground, looks + boxes.boxes.read - read);
        }
    }
    (Ground::Nothing, looks + boxes.boxes.read - read)
}

/// #8852: how far from a place's slot the boxes a step onto it is judged against are read on the open ground, µm: past a
/// giant's reach to its seat and half a body more, and the most a place's slots lie apart.
const STEP_NEAR: i64 = 6_000_000;

/// #8852: each building's boxes, in its frame, kept from place to place so that a tree is not read again for each: a
/// large building has hundreds, and reading them takes longer than all else a place is judged by. A building's are kept
/// until one of its floors is cut again ([`Boxes::forget`]), as any change to a box in it cuts them.
#[derive(Debug, Default)]
pub struct Boxes {
    /// By the building (a floor that is in none, by itself): its floors, and its boxes.
    kept: std::collections::BTreeMap<Id, (Vec<Id>, std::sync::Arc<Vec<Solid>>)>,
    /// How many buildings were read from the tree so far.
    pub read: u32,
}

impl Boxes {
    fn of(
        &mut self,
        tree: &replica::tree::Tree,
        top: Id,
        floors: &[Id],
    ) -> std::sync::Arc<Vec<Solid>> {
        if let Some((_, solids)) = self.kept.get(&top) {
            return solids.clone();
        }
        self.read += 1;
        let solids = std::sync::Arc::new(solids_in(tree, top, top));
        self.kept.insert(top, (floors.to_vec(), solids.clone()));
        solids
    }

    /// Forgets the buildings whose floors `cut` says were read again, and all when the ground was built whole.
    pub fn forget(&mut self, cut: &sim::walk::town::Recut) {
        if cut.whole {
            self.kept.clear();
        }
        self.kept
            .retain(|_, (floors, _)| !floors.iter().any(|f| cut.floors.contains(f)));
    }
}

/// #8852: the boxes a step onto a place is judged against, as the sit's slide is ([`step_clear`]), in its floor's
/// frame: its thing's own, read once, and the others near the step. On the open ground those are read from the scene
/// its walk map is cut from, by the parts that meet the step ([`sim::walk::town::View::ground_solids_near`]), never by
/// reading the tree; the part of the ground's child that holds the thing is left out with it (its boxes under its own
/// seats among them). On a building's floor they are its building's, as [`OwnSide`] reads them, kept in [`Boxes`].
struct StepBoxes<'b> {
    thing: Id,
    /// The node in whose frame the floor's points are read: its building, or the floor itself.
    top: Id,
    /// The floors of `top`, all cut again when a box in it changes.
    floors: Vec<Id>,
    /// On the open ground, the ground's child that holds the thing (the thing itself, or what it stands in).
    on_ground: Option<Id>,
    own: Option<Vec<Solid>>,
    /// The other boxes near the place, read once ([`StepBoxes::solids`]).
    near: Option<std::sync::Arc<Vec<Solid>>>,
    boxes: &'b mut Boxes,
}

impl<'b> StepBoxes<'b> {
    fn among(
        tree: &replica::tree::Tree,
        buildings: &[sim::links::Building],
        ground: Id,
        place: &PlaceAt,
        boxes: &'b mut Boxes,
    ) -> Self {
        let building = buildings
            .iter()
            .find(|b| b.floors.contains_key(&place.floor));
        let (top, floors) = building.map_or_else(
            || (place.floor, vec![place.floor]),
            |b| (b.thing, b.floors.keys().copied().collect()),
        );
        let on_ground = (top == ground).then(|| {
            let mut at = place.thing;
            while let Some(up) = tree
                .handle(at)
                .and_then(|h| tree.node(h))
                .and_then(|n| n.parent())
                .filter(|up| *up != ground)
            {
                at = up;
            }
            at
        });
        StepBoxes {
            thing: place.thing,
            top,
            floors,
            on_ground,
            own: None,
            near: None,
            boxes,
        }
    }

    /// Whether a body standing at `from` (µm, the floor's frame) reaches the place's thing on the straight step onto
    /// `slot` with nothing solid between ([`reaches_thing`]), the boxes judged as the sit's slide judges them
    /// ([`board_solids`]): a box between a step and a body's height above the ground (a wall, a rail) stands across
    /// it, one low enough to step over does not, and a doorway is the gap between its walls.
    fn steps_onto(&mut self, view: &sim::walk::town::View<'_>, from: Vec3, slot: Vec3) -> bool {
        self.steps(view, from, slot, true)
    }

    /// [`StepBoxes::steps_onto`], or with no `room` whether the step's own line is clear.
    fn steps(
        &mut self,
        view: &sim::walk::town::View<'_>,
        from: Vec3,
        slot: Vec3,
        room: bool,
    ) -> bool {
        let reach = sim::spots::flat(from, slot);
        let (own, near) = step_solids(self.solids(view, slot), slot, reach);
        reaches_thing(from, slot, (&own, &near), room)
    }

    /// Where a body standing at `stand` (µm, the floor's frame) steps onto `slot` from when the step from where it
    /// stands is not clear, searched as the sit boards ([`board_ring`]): the ground within `board` of the slot, nearest
    /// it, from which the thing is reached with nothing solid between ([`reaches_thing`]), out of any passage. Where
    /// none has room for half a body beside the whole step, where it stands if the step's own line is clear from there,
    /// else the nearest ground it is clear from. None when there is none.
    fn board(
        &mut self,
        view: &sim::walk::town::View<'_>,
        floor: Id,
        (slot, stand): (Vec3, Vec3),
        board: i64,
    ) -> Option<Vec3> {
        let (own, near) = step_solids(self.solids(view, slot), slot, board);
        let reached = |p: Vec3, room| reaches_thing(p, slot, (&own, &near), room);
        let fits = |p: Vec3| {
            let step = if reached(p, true) {
                Step::Roomy
            } else if reached(p, false) {
                Step::Narrow
            } else {
                return None;
            };
            (!view.in_passage(floor, p)).then_some(step)
        };
        let found = board_ring(view, floor, (slot, stand), board, &fits, &|_| true);
        // A narrow step from where it stands goes before a narrow one from elsewhere.
        let stands = found.is_none_or(|p| fits(p) == Some(Step::Narrow))
            && sim::spots::flat(stand, slot) <= board
            && fits(stand).is_some()
            && view.stand_near(floor, stand, 1, None).is_some()
            // #9525: nor back to where it stands when no walk reaches that and one reaches the ground found.
            && !found.is_some_and(|p| view.sealed(floor, stand) && !view.sealed(floor, p));
        if stands { Some(stand) } else { found }
    }

    /// The thing's own boxes, and the others near the place: on the open ground those within [`STEP_NEAR`] of the slot
    /// it is first asked for (every step and boarding point judged for a place lies within that of each of its slots),
    /// read once; off it, the floor's. Each judged step filters them again ([`board_solids`]).
    fn solids(&mut self, view: &sim::walk::town::View<'_>, slot: Vec3) -> (&[Solid], &[Solid]) {
        let (thing, top, on_ground) = (self.thing, self.top, self.on_ground);
        let own = self
            .own
            .get_or_insert_with(|| solids_in(view.tree, thing, top));
        let near = self.near.get_or_insert_with(|| match on_ground {
            Some(skip) => {
                let far = STEP_NEAR;
                let bb = [slot.x - far, slot.z - far, slot.x + far, slot.z + far];
                std::sync::Arc::new(view.ground_solids_near(bb, skip))
            }
            None => self.boxes.of(view.tree, top, &self.floors),
        });
        (own, near)
    }
}

/// The doorways round a place, and which side of each it is on (#8754): the side of the doorway's middle, along the way
/// through it, where its slot stands on the floor. Not where its thing's own middle is: a long thing (a pitch, a table
/// astride a doorway) has slots on both sides, each used from its own. Read from poses and links alone, never from a
/// name, a kind or a door.
struct OwnSide<'a> {
    tree: &'a replica::tree::Tree,
    place: &'a PlaceAt,
    /// The slot's point at the floor's height.
    slot: Vec3,
    doorways: Vec<Doorway<'a>>,
}

/// One doorway near a place, in the place's floor's frame.
struct Doorway<'a> {
    building: &'a sim::links::Building,
    /// The middle of its line, and the way through it, µm.
    middle: Vec3,
    through: [i64; 2],
    width: i64,
    /// Whether both its ends are on the place's floor: a door between two rooms of it, a gate on the ground. Only then
    /// is a point of that floor past it; beyond any other lies another floor, where no stand point of this one is.
    between: bool,
    /// The node whose frame its line and its building's boxes are read in: the open ground, or the building for one of
    /// its own floors, which lies above them in the tree and shares their frame, as its links' lines do.
    frame: Id,
    /// Its building's boxes, read once and only when asked.
    solids: std::cell::OnceCell<Vec<Solid>>,
    /// Those of them that can stand in a straight way past the doorway ([`Doorway::walls`]), picked once.
    walls: std::cell::OnceCell<Vec<Solid>>,
}

impl Doorway<'_> {
    /// How far `p` lies past the doorway's middle along the way through it: its sign is the side `p` is on.
    fn past(&self, p: Vec3) -> i128 {
        let [x, z] = self.through;
        i128::from(p.x - self.middle.x) * i128::from(x)
            + i128::from(p.z - self.middle.z) * i128::from(z)
    }

    fn solids(&self, tree: &replica::tree::Tree) -> &[Solid] {
        self.solids
            .get_or_init(|| solids_in(tree, self.building.thing, self.frame))
    }

    /// Its building's fixed boxes that stand between a step and a body's height above ground at height `y` and reach
    /// within `far` of the doorway's middle, grown by half a body: the only ones [`OwnSide::across`] can find a point
    /// within `far` of that middle in (#8943: it asked every box of the building at every point it tried). Picked at
    /// the first call and kept: its one caller asks with the same `y` and `far` for a doorway each time.
    fn walls(&self, tree: &replica::tree::Tree, y: i64, far: i64) -> &[Solid] {
        self.walls
            .get_or_init(|| walls_near(self.solids(tree), self.middle, y, far))
    }
}

/// Of `solids`, the fixed boxes that stand between a step and a body's height above ground at height `y` and reach
/// within `far` of `middle`, grown by half a body ([`Doorway::walls`]): at every point within `far` of `middle`, a
/// wall among them holds it ([`within_solid`]) exactly when one among all of `solids` that is fixed and spans `y` does.
fn walls_near(solids: &[Solid], middle: Vec3, y: i64, far: i64) -> Vec<Solid> {
    let near = |s: &&Solid| !s.loose && spans(s, y) && reaches(s, middle, far + body_half());
    solids.iter().filter(near).cloned().collect()
}

/// Whether solid `s`'s box, grown by `far` (and a millimetre for the rounding of a point between two others), holds
/// the point `at` across x and z by its outermost corners: when it does not, no point within `far` of the solid is
/// `at`, so [`within_solid`] is false for every point that near.
fn reaches(s: &Solid, at: Vec3, far: i64) -> bool {
    let far = far + 1_000;
    let (xs, zs) = (s.ring.map(|c| c[0]), s.ring.map(|c| c[1]));
    let within = |v: [i64; 4], p: i64| {
        v.iter().min().is_some_and(|lo| lo - far <= p)
            && v.iter().max().is_some_and(|hi| p <= hi + far)
    };
    within(xs, at.x) && within(zs, at.z)
}

/// The boxes of `thing` and all it holds, in the frame of `above`, itself or a node above it.
fn solids_in(tree: &replica::tree::Tree, thing: Id, above: Id) -> Vec<Solid> {
    tree.handle(thing)
        .zip(tree.handle(above))
        .and_then(|(h, f)| sim::ground::scene::solids_under(tree, h, f).ok())
        .unwrap_or_default()
}

impl<'a> OwnSide<'a> {
    fn new(
        view: &'a sim::walk::town::View<'_>,
        buildings: &'a [sim::links::Building],
        ground: Id,
        place: &'a PlaceAt,
        floor_y: i64,
    ) -> Self {
        let (floor, point) = (place.floor, place.point);
        let reach = skills::form_runner::REACH;
        let mut doorways = Vec::new();
        for b in buildings {
            // A link's line is in its building's frame: read on the open ground or the building's own floors.
            if floor != ground && !b.floors.contains_key(&floor) {
                continue;
            }
            let framed = |p: Vec3| {
                if floor == ground {
                    b.place.point(p).unwrap_or(p)
                } else {
                    p
                }
            };
            for l in &b.links {
                if l.kind != sim::links::Kind::Doorway
                    || !l.ends.iter().flatten().any(|e| e.floor == floor)
                {
                    continue;
                }
                let (Some(&a), Some(&c)) = (l.line.first(), l.line.last()) else {
                    continue;
                };
                let (a, c) = (framed(a), framed(c));
                let middle = Vec3::new((a.x + c.x) / 2, 0, (a.z + c.z) / 2);
                let through = [c.x - a.x, c.z - a.z];
                // A stand point and the place it moves to each lie within a reach of the slot or of each other.
                if through != [0, 0] && sim::spots::flat(middle, point) <= l.width / 2 + 3 * reach {
                    doorways.push(Doorway {
                        building: b,
                        middle,
                        through,
                        width: l.width,
                        between: l.ends.iter().flatten().filter(|e| e.floor == floor).count() == 2,
                        frame: if floor == ground { ground } else { b.thing },
                        solids: std::cell::OnceCell::new(),
                        walls: std::cell::OnceCell::new(),
                    });
                }
            }
        }
        OwnSide {
            tree: view.tree,
            place,
            slot: Vec3::new(point.x, floor_y, point.z),
            doorways,
        }
    }

    /// Whether a doorway is near and the stand point `stand` is within a form's reach of its slot: one authored farther
    /// out is no step from its seat, so ground round the seat does not stand in for it.
    fn reaches(&self, stand: Vec3) -> bool {
        !self.doorways.is_empty()
            && sim::spots::flat(stand, self.slot) <= skills::form_runner::REACH
    }

    /// Whether `p` lies past a doorway from the slot: the straight way between them goes through the doorway, or
    /// through the wall it is in within a form's reach of it. Round the end of that wall is no way past it.
    fn across(&self, p: Vec3) -> bool {
        self.doorways.iter().filter(|d| d.between).any(|d| {
            let from = self.slot;
            let (a, b) = (d.past(from), d.past(p));
            if a.signum() * b.signum() >= 0 {
                return false;
            }
            // Where the straight way meets the doorway's middle line.
            let part = |u: i64, v: i64| {
                u + i64::try_from(i128::from(v - u) * a.abs() / (a.abs() + b.abs())).unwrap_or(0)
            };
            let x = Vec3::new(part(from.x, p.x), self.slot.y, part(from.z, p.z));
            let off = sim::spots::flat(x, d.middle);
            let far = d.width / 2 + skills::form_runner::REACH;
            off <= d.width / 2
                || (off <= far
                    && d.walls(self.tree, self.slot.y, far)
                        .iter()
                        .any(|s| within_solid(s, x, body_half())))
        })
    }

    /// The clear ground nearest the slot within a form's reach of it on its own side, from which the straight
    /// step onto the slot crosses nothing but the thing ([`board_from`]), that a walk reaches, and no nearer the slot
    /// than `stand` is (#8794, as [`out_of_passage`]: a bed's mattress is not a solid, and nobody stands in it); `None`
    /// when none is.
    fn clear(
        &self,
        view: &sim::walk::town::View<'_>,
        stand: Vec3,
        passage: &dyn Fn(Vec3) -> bool,
    ) -> Option<Vec3> {
        let floor = self.place.floor;
        let own = solids_in(self.tree, self.place.thing, floor);
        let mut near = Vec::new();
        let mut read = std::collections::BTreeSet::new();
        for d in &self.doorways {
            if read.insert(d.building.thing) {
                near.extend_from_slice(d.solids(self.tree));
            }
        }
        let least = sim::spots::flat(stand, self.slot);
        let shut = |p: Vec3| {
            sim::spots::flat(p, self.slot) < least
                || passage(p)
                || self.across(p)
                || view.sealed(floor, p)
        };
        board_from(
            view,
            floor,
            (self.slot, stand),
            skills::form_runner::REACH,
            (&own, &near),
            &shut,
            &|_| true,
        )
    }
}

/// Whether solid `s` stands between a step and a body's height above ground at height `y`.
fn spans(s: &Solid, y: i64) -> bool {
    s.y1 > y + BODY_SPAN.0 && s.y0 < y + BODY_SPAN.1
}

/// Half a standard body's radius, µm, as today's sit slide grows a solid (`TRANSITION_BODY`).
fn body_half() -> i64 {
    replica::kinds::sizes::Size::Standard.radius_mm() * 1000 / 2
}

/// The runs of the registered seats `places` that move with their cabins (N14, `sim::courses::rides::seat_runs`): each
/// ride's seats, from its entry in `kinds` (the one the thing names), carried onto the floor its seats are on, over that
/// floor's height (its surface for the standard body), on the ride's own clock from world time 0. Each is the thing's id and its seat's run; a thing whose
/// entry has no ride of two stops has none.
pub fn runs(
    town: &Town,
    kinds: &[(String, Json)],
    places: &[PlaceAt],
) -> Vec<(Id, sim::courses::rides::SeatRun)> {
    use replica::pose::Frame;
    let mut by_thing: std::collections::BTreeMap<Id, std::collections::BTreeMap<u64, PlaceAt>> =
        Default::default();
    for p in places {
        by_thing
            .entry(p.thing)
            .or_default()
            .insert(p.place.slot, p.clone());
    }
    let mut out = Vec::new();
    for (thing, registered) in by_thing {
        let Some(node) = town.tree.handle(thing).and_then(|h| town.tree.node(h)) else {
            continue;
        };
        let name = import_eden::entry_name(node.kind().as_str(), node.fields());
        let Some((_, entry)) = kinds.iter().find(|(k, _)| k == name) else {
            continue;
        };
        if entry.get("ride").is_none() {
            continue;
        }
        let Some(floor) = registered.values().next().map(|p| p.floor) else {
            continue;
        };
        let surface = town.surfaces.get(&floor);
        let frame = Frame {
            node: floor,
            slot: None,
        };
        let ground = |x: i64, z: i64| {
            let b = surface?
                .place(floor, frame, Vec3::new(x, 0, z), Quat::IDENTITY)
                .ok()?;
            Some(b.pose.position.y)
        };
        let Some(x) = town
            .tree
            .handle(thing)
            .zip(town.tree.handle(floor))
            .and_then(|(h, f)| sim::ground::scene::xform_to(&town.tree, h, f).ok())
        else {
            continue;
        };
        let to_floor = |p: Vec3| x.point(p).ok();
        for r in sim::courses::rides::seat_runs(entry, &registered, &to_floor, &ground, 0) {
            out.push((thing, r));
        }
    }
    out
}

/// The rides on `town`'s ground that fly a loop from their stop (their entry in `kinds`, the one the thing names, has a
/// ride that [`sim::courses::rides::Ride::loops_aloft`]) and have no course in the tree: a world seeded before its
/// rides flew (soul.game's Eden, whose launch balloon then had neither seats nor a course). Each with the course
/// `worldd seed` would give it from where it stands, over the terrain beneath it, its lap starting at world time 0;
/// the world starts it at its first tick ([`sim::slots::Slots::give_course`]).
pub fn rides_given(town: &Town, kinds: &[(String, Json)]) -> Vec<(Id, sim::courses::Course)> {
    let tree = &town.tree;
    let Some(ground) = tree.handle(town.ground) else {
        return Vec::new();
    };
    let terrain = sim::ground::Terrain::of(tree, town.ground).ok().flatten();
    tree.children(ground)
        .unwrap_or(&[])
        .iter()
        .filter_map(|&h| {
            let n = tree.node(h)?;
            if n.fields().contains_key(&replica::schedule::F_COURSE) {
                return None;
            }
            let name = import_eden::entry_name(n.kind().as_str(), n.fields());
            let (_, entry) = kinds.iter().find(|(k, _)| k == name)?;
            let ride = sim::courses::rides::Ride::of(entry)?;
            let home = n.place()?.position;
            let c = sim::courses::rides::course(
                &ride,
                home,
                |x, z| terrain.as_ref().and_then(|g| g.height_at(x, z)),
                0,
            )?;
            Some((n.id(), c))
        })
        .collect()
}

/// What the trips of the rides that fly a loop from their stop set back when they end (a balloon's `under_way`,
/// `sim::courses::rides::trip_ends`): each thing of `places` on a course whose entry in `kinds` has a ride that
/// [`sim::courses::rides::Ride::loops_aloft`], with its ends. Its trip ends when it next stands at its home, so a balloon
/// set off once is boarded again.
pub fn ride_trips(
    town: &Town,
    kinds: &[(String, Json)],
    places: &[PlaceAt],
) -> Vec<(Id, Vec<(u64, replica::encode::Value)>)> {
    let things: std::collections::BTreeSet<Id> = places.iter().map(|p| p.thing).collect();
    things
        .into_iter()
        .filter_map(|thing| {
            let node = town.tree.handle(thing).and_then(|h| town.tree.node(h))?;
            node.fields().get(&replica::schedule::F_COURSE)?;
            let name = import_eden::entry_name(node.kind().as_str(), node.fields());
            let (_, entry) = kinds.iter().find(|(k, _)| k == name)?;
            sim::courses::rides::Ride::of(entry)?
                .loops_aloft()
                .then_some(())?;
            let ends = sim::courses::rides::trip_ends(entry);
            (!ends.is_empty()).then_some((thing, ends))
        })
        .collect()
}

/// The nearest place to `at` (µm, `floor`'s frame) within [`skills::form_runner::REACH`] where a body may stand and that
/// a walk from the main ground reaches ([`sim::walk::town::View::sealed`]): never a pocket sealed off between things
/// (a bench 950 mm from its table), where a seat's walk would end `no-way` and a body rising would be shut in. The
/// nearest place ([`sim::spots::within`]) when it is not sealed; else the nearest on a 50 mm grid round `at`.
pub(crate) fn clear_near(view: &sim::walk::town::View<'_>, floor: Id, at: Vec3) -> Option<Vec3> {
    let first = view.stand_near(floor, at, skills::form_runner::REACH, None)?;
    clear_near_from(view, floor, at, first)
}

/// [`clear_near`] with its first step already taken: `first`, the nearest place to `at` within the reach where a body
/// may stand (`View::stand_near`), so a caller that has asked for it does not ask again (#7618).
pub(crate) fn clear_near_from(
    view: &sim::walk::town::View<'_>,
    floor: Id,
    at: Vec3,
    first: Vec3,
) -> Option<Vec3> {
    const STEP: i64 = 50_000;
    let reach = skills::form_runner::REACH;
    if !view.sealed(floor, first) {
        return Some(first);
    }
    let n = reach / STEP;
    let mut grid: Vec<(i64, i64, i64)> = (-n..=n)
        .flat_map(|i| (-n..=n).map(move |j| (i * i + j * j, i, j)))
        .filter(|(d, ..)| *d * STEP * STEP <= reach * reach)
        .collect();
    grid.sort_unstable();
    grid.into_iter().find_map(|(_, i, j)| {
        let p = Vec3::new(at.x + i * STEP, at.y, at.z + j * STEP);
        view.stand_near(floor, p, 1, None)
            .filter(|q| !view.sealed(floor, *q))
    })
}

/// The nearest place to `at` (µm, `floor`'s frame) within [`skills::form_runner::REACH`] where a body may stand, that
/// is out of every doorway and stair (`passage`) and no nearer the slot's point `slot_at` than `at` is (so not into the
/// thing: a bed's mattress is not a solid), on [`sim::spots::within`]'s rings; `None` when none is.
fn out_of_passage(
    view: &sim::walk::town::View<'_>,
    floor: Id,
    at: Vec3,
    slot_at: Vec3,
    passage: &dyn Fn(Vec3) -> bool,
) -> Option<Vec3> {
    let pitch = sim::spots::REACH_PITCH;
    let mut best: Option<(i64, Vec3)> = None;
    for ring in 1..=skills::form_runner::REACH / pitch {
        let n = 6_283 * ring / 1_000;
        for k in 0..n {
            let Ok(off) = replica::pose::Quat::from_yaw_mdeg(k * 360_000 / n)
                .and_then(|q| q.rotate(Vec3::new(0, 0, ring * pitch)))
            else {
                continue;
            };
            let Some(p) =
                view.stand_near(floor, Vec3::new(at.x + off.x, at.y, at.z + off.z), 1, None)
            else {
                continue;
            };
            let gap = sim::spots::flat(p, at);
            let out = sim::spots::flat(p, slot_at) >= sim::spots::flat(at, slot_at);
            if out && !passage(p) && best.is_none_or(|b| gap < b.0) {
                best = Some((gap, p));
            }
        }
        if best.is_some() {
            break;
        }
    }
    best.map(|b| b.1)
}

/// Between the samples of a boarding step's straight line, µm.
const BOARD_STEP: i64 = 50_000;

/// How far past a seat's boarding reach a solid's corner may be and still be tested against a boarding step, µm: a
/// solid's half diagonal (a solid larger than this reaching across from afar is not one of a seat's neighbours).
const BOARD_NEAR: i64 = 10_000_000;

/// A standing body's span above its ground, µm (today's sit slide: its `STEP` and the standard height): a solid wholly
/// below the step or above the head is stepped over or passed under.
const BODY_SPAN: (i64, i64) = (220_000, 1_750_000);

/// Where a body gets onto a seat whose stand point `stand` no body can stand on or near (a boat's side afloat, #1960):
/// the nearest clear ground to the seat's slot `slot` (µm, `floor`'s frame, at the stand point's height) within the
/// slot's boarding reach `board`, on [`sim::spots::within`]'s rings round the slot; out of every doorway and stair
/// (`passage`); from which the straight step onto the slot crosses no solid of `near` (the floor's solids round it)
/// that is not the thing's own (`own`), each grown by half a standard body's radius, between a step and a body's height
/// above the stand point's ground, as today's sit slide does (`slotTransitionIssue`). On a ring, the place nearest the
/// entry's stand point wins, so a boat is boarded from the side its entry names; ties by place. A ring whose place
/// `takes` refuses is passed over for the next. `None` when none is.
fn board_from(
    view: &sim::walk::town::View<'_>,
    floor: Id,
    (slot, stand): (Vec3, Vec3),
    board: i64,
    (own, near): (&[Solid], &[Solid]),
    passage: &dyn Fn(Vec3) -> bool,
    takes: &dyn Fn(Vec3) -> bool,
) -> Option<Vec3> {
    let (own, near) = board_solids((own, near), slot, board);
    let fits =
        |p: Vec3| (step_clear(p, slot, (&own, &near)) && !passage(p)).then_some(Step::Roomy);
    board_ring(view, floor, (slot, stand), board, &fits, takes)
}

/// How ground suits a step onto a place: with room for half a body beside it, or by its own line alone.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Roomy,
    Narrow,
}

/// The ground within `board` of `slot`, ring by ring out from it, nearest `stand` in the first ring that has any whose
/// step `fits` finds roomy, else in the first with any narrow ([`board_from`]). `fits` is asked before the walk map: a
/// lookup costs far more than the few boxes near a place, and beside a wall most steps are crossed.
///
/// #9525: ground a walk from the world's entry does not reach ([`sim::walk::town::View::sealed`]: a pocket between a
/// wardrobe's side, a wall and a bed) is passed over while other ground fits, as [`clear_near`] passes over it: a walk
/// sent there ends `no-way`. With none but such ground (a room sealed off whole), that ground, as before.
fn board_ring(
    view: &sim::walk::town::View<'_>,
    floor: Id,
    ends: (Vec3, Vec3),
    board: i64,
    fits: &dyn Fn(Vec3) -> Option<Step>,
    takes: &dyn Fn(Vec3) -> bool,
) -> Option<Vec3> {
    let ground = |p: Vec3| view.stand_near(floor, p, 1, None);
    let sealed = |p: Vec3| view.sealed(floor, p);
    board_ring_of(ends, board, fits, takes, &ground, &sealed)
}

/// [`board_ring`] over any ground: `ground` gives where a body stands at a point (none: nobody does), `sealed` whether
/// no walk from the world's entry reaches it. First over the ground one reaches, then over any.
fn board_ring_of(
    ends: (Vec3, Vec3),
    board: i64,
    fits: &dyn Fn(Vec3) -> Option<Step>,
    takes: &dyn Fn(Vec3) -> bool,
    ground: &dyn Fn(Vec3) -> Option<Vec3>,
    sealed: &dyn Fn(Vec3) -> bool,
) -> Option<Vec3> {
    let shut = std::cell::Cell::new(false);
    let open = |p: Vec3| {
        ground(p).filter(|q| {
            let sealed = sealed(*q);
            shut.set(shut.get() || sealed);
            !sealed
        })
    };
    // With no sealed ground met, the first pass looked at every point the second would (#10384).
    board_ring_on(ends, board, fits, takes, &open).or_else(|| {
        let all = || board_ring_on(ends, board, fits, takes, ground);
        shut.get().then(all).flatten()
    })
}

/// [`board_ring`]'s one pass, over the ground `ground` gives.
fn board_ring_on(
    (slot, stand): (Vec3, Vec3),
    board: i64,
    fits: &dyn Fn(Vec3) -> Option<Step>,
    takes: &dyn Fn(Vec3) -> bool,
    ground: &dyn Fn(Vec3) -> Option<Vec3>,
) -> Option<Vec3> {
    let pitch = sim::spots::REACH_PITCH;
    let mut narrow = None;
    for ring in 1..=board / pitch {
        let n = 6_283 * ring / 1_000;
        // The nearest roomy one, and the nearest narrow one while no ring had any.
        let mut best: [Option<(i64, Vec3)>; 2] = [None; 2];
        for k in 0..n {
            let Ok(off) = Quat::from_yaw_mdeg(k * 360_000 / n)
                .and_then(|q| q.rotate(Vec3::new(0, 0, ring * pitch)))
            else {
                continue;
            };
            let p = Vec3::new(slot.x + off.x, slot.y, slot.z + off.z);
            let gap = sim::spots::flat(p, stand);
            let nearer = |b: Option<(i64, Vec3)>| b.is_none_or(|b| gap < b.0);
            if sim::spots::flat(p, slot) > board || !nearer(best[0]) {
                continue;
            }
            let Some(step) = fits(p) else { continue };
            if step == Step::Narrow && (narrow.is_some() || !nearer(best[1])) {
                continue;
            }
            // With no reach, the point itself or none ([`sim::spots::within`]).
            if let Some(p) = ground(p) {
                best[usize::from(step == Step::Narrow)] = Some((gap, p));
            }
        }
        // Asked last, and of a ring's own place alone: it costs far more than the rest.
        if let Some((_, p)) = best[0].filter(|(_, p)| takes(*p)) {
            return Some(p);
        }
        narrow = narrow.or(best[1].map(|b| b.1));
    }
    narrow
}

/// Of a floor's solids round a slot (`near`) and its thing's own (`own`), those that can lie across a boarding step
/// from a place within `board` of `slot` ([`board_from`]). A step is tried only from such a place, and each point of it
/// lies between the two: only a solid that reaches that near the slot can lie across one (#8943: every solid of the
/// floor was asked at every point of every step). Of `near`, only those between a step and a body's height above the
/// slot's ground count at all. [`step_clear`] gives the same answer from these as from all of them.
fn board_solids<'s>(
    (own, near): (&'s [Solid], &'s [Solid]),
    slot: Vec3,
    board: i64,
) -> (Vec<&'s Solid>, Vec<&'s Solid>) {
    let far = board + body_half();
    let own = own.iter().filter(|s| reaches(s, slot, far)).collect();
    let near = near
        .iter()
        .filter(|s| spans(s, slot.y) && reaches(s, slot, far));
    (own, near.collect())
}

/// [`board_solids`] for a step onto a place of its own thing ([`StepBoxes`]): a building's boxes hold the thing's own
/// among them, and none of those is in the way of a step onto it (a stool's legs, before its seat).
fn step_solids<'s>(
    (own, near): (&'s [Solid], &'s [Solid]),
    slot: Vec3,
    reach: i64,
) -> (Vec<&'s Solid>, Vec<&'s Solid>) {
    let (own, mut near) = board_solids((own, near), slot, reach);
    let same = |a: &Solid, b: &Solid| (a.ring, a.y0, a.y1) == (b.ring, b.y0, b.y1);
    near.retain(|s| !own.iter().any(|o| same(o, s)));
    (own, near)
}

/// #8852: whether a body standing at `p` reaches its thing on the straight step towards `slot` before it meets a solid
/// of `near`, each grown by half a standard body, tried every [`BOARD_STEP`]: what lies past the thing's own boxes (a
/// piano's keys over its bench's seat) is the thing's, and a wall between is met first. A box the slot itself lies in
/// (a bench's seat in the box under its piano, a rug's under a table) is not between. One the slot lies nearer than
/// half a body (a sofa's arm by a side wall) would hold the end of every step grown so, so it is in the way only where
/// the step crosses the box itself ([`crosses`]). With no `room` for that half a body, the step's own line is what no
/// box may lie across: a body edges past a box beside it, and goes through none.
fn reaches_thing(p: Vec3, slot: Vec3, (own, near): (&[&Solid], &[&Solid]), room: bool) -> bool {
    // The steps below are [`BOARD_STEP`] apart, and the thing is reached half a body short of its box: a sheet of wood
    // against it is thinner than either and would be stepped over, so with room the step's own line is asked first.
    if room && !reaches_thing(p, slot, (own, near), false) {
        return false;
    }
    let grow = body_half();
    let (by, near): (Vec<&Solid>, Vec<&Solid>) =
        near.iter().partition(|s| within_solid(s, slot, grow));
    if by
        .iter()
        .any(|s| !within_solid(s, slot, 0) && crosses(s, p, slot))
    {
        return false;
    }
    let n = (sim::spots::flat(p, slot) / BOARD_STEP).max(1);
    for k in 0..=n {
        let at = Vec3::new(
            p.x + (slot.x - p.x) * k / n,
            p.y,
            p.z + (slot.z - p.z) * k / n,
        );
        // With no room, up to the thing itself: half a body short of it may be the far side of a panel beside it.
        let reached = if room { grow } else { 0 };
        if own.iter().any(|s| within_solid(s, at, reached)) {
            return room || !near.iter().any(|s| crosses(s, p, at));
        }
        if room && near.iter().any(|s| within_solid(s, at, grow)) {
            return false;
        }
    }
    room || !near.iter().any(|s| crosses(s, p, slot))
}

/// Whether the straight line from `a` to `b`, both outside the solid `s`'s box, meets it: any of its four sides.
fn crosses(s: &Solid, a: Vec3, b: Vec3) -> bool {
    let (a, b) = ([a.x, a.z], [b.x, b.z]);
    // Which side of the line from `u` to `v` the point `w` is on; 0 on it.
    let side = |u: [i64; 2], v: [i64; 2], w: [i64; 2]| {
        (i128::from(v[0] - u[0]) * i128::from(w[1] - u[1])
            - i128::from(v[1] - u[1]) * i128::from(w[0] - u[0]))
        .signum()
    };
    (0..4).any(|i| {
        let (c, d) = (s.ring[i], s.ring[(i + 1) % 4]);
        side(a, b, c) != side(a, b, d) && side(c, d, a) != side(c, d, b)
    })
}

/// Whether the straight step from `p` onto `slot` crosses no solid of `near` but where one of `own` (the thing's own)
/// is, each grown by half a standard body ([`board_from`]): tried every [`BOARD_STEP`] along it.
fn step_clear(p: Vec3, slot: Vec3, (own, near): (&[&Solid], &[&Solid])) -> bool {
    let grow = body_half();
    let n = (sim::spots::flat(p, slot) / BOARD_STEP).max(1);
    (0..=n).all(|k| {
        let at = Vec3::new(
            p.x + (slot.x - p.x) * k / n,
            p.y,
            p.z + (slot.z - p.z) * k / n,
        );
        !near.iter().any(|s| within_solid(s, at, grow))
            || own.iter().any(|s| within_solid(s, at, grow))
    })
}

/// Whether `at` (x and z, µm) lies within `grow` of the solid `s`'s box, its four corners in order round it. A box with
/// no area (a line or a point: a kind's row may have a half size of 0) has no inside, so it holds only what is within
/// `grow` of its own segment or point (#9060: the sides test alone held every point of its line, or every point).
fn within_solid(s: &Solid, at: Vec3, grow: i64) -> bool {
    let p = [at.x, at.z];
    let area = signed_area(s);
    let mut inside = area != 0;
    let mut gap = i64::MAX;
    let turns = area < 0;
    for i in 0..4 {
        let (a, b) = (s.ring[i], s.ring[(i + 1) % 4]);
        let cross = i128::from(b[0] - a[0]) * i128::from(p[1] - a[1])
            - i128::from(b[1] - a[1]) * i128::from(p[0] - a[0]);
        if (cross < 0) != turns && cross != 0 {
            inside = false;
        }
        gap = gap.min(sim::spots::to_segment(
            Vec3::new(p[0], 0, p[1]),
            Vec3::new(a[0], 0, a[1]),
            Vec3::new(b[0], 0, b[1]),
        ));
    }
    inside || gap <= grow
}

/// Twice the signed area of the solid's ring: its winding.
fn signed_area(s: &Solid) -> i128 {
    (0..4)
        .map(|i| {
            let (a, b) = (s.ring[i], s.ring[(i + 1) % 4]);
            i128::from(a[0]) * i128::from(b[1]) - i128::from(b[0]) * i128::from(a[1])
        })
        .sum()
}

#[cfg(test)]
mod tests {
    //! #9024: the solid prefilters #8943 put in front of the boarding step's test ([`board_solids`]) and the doorway's
    //! wall test ([`walls_near`]) drop only solids that could not have held a point either test asks about. Each is
    //! compared with the test as it stood before them, on seeded solids of every shape a solid's box can take: boxes
    //! turned any way and wound either way, boxes sheared as a stretched thing's are, and boxes with no area (a line,
    //! a point), which [`within_solid`] holds only near their own segment or point (#9060).
    use super::*;

    /// #9525: ground with a clear step onto a place is passed over when no walk reaches it and other ground fits; with
    /// none but such ground it is picked as before. A place at the origin, its stand point 800 mm before it, every
    /// point ground with a roomy step; a pocket no walk reaches lies round the place out to 250 mm.
    #[test]
    fn i9525_ground_no_walk_reaches_is_passed_over_while_other_ground_fits() {
        let (slot, stand) = (Vec3::ZERO, Vec3::new(0, 0, 800_000));
        let fits = |_: Vec3| Some(Step::Roomy);
        let ground = |p: Vec3| Some(p);
        let pocket = |p: Vec3| sim::spots::flat(p, slot) < 250_000;
        let at = |sealed: &dyn Fn(Vec3) -> bool| {
            board_ring_of((slot, stand), 1_000_000, &fits, &|_| true, &ground, sealed)
                .expect("ground")
        };
        // The pocket is nearer the place; the ground beyond it is reached: the first ring out of the pocket.
        let reached = at(&pocket);
        assert!(!pocket(reached), "{reached:?}");
        let gap = sim::spots::flat(reached, slot);
        assert!((295_000..=305_000).contains(&gap), "{reached:?}");
        // Nothing but ground no walk reaches: the nearest ring, as with no pocket at all.
        let (shut, plain) = (at(&|_| true), at(&|_| false));
        assert_eq!(shut, plain);
        assert!(sim::spots::flat(shut, slot) <= 105_000, "{shut:?}");
    }

    /// #11283: ground a body is then refused the place from is passed over while other ground in reach would do, asked of
    /// one place a ring at most; with none that would do, there is none, and `board` keeps the nearest.
    #[test]
    fn i11283_ground_the_place_is_refused_from_is_passed_over() {
        let (slot, stand) = (Vec3::ZERO, Vec3::new(0, 0, 800_000));
        let fits = |_: Vec3| Some(Step::Roomy);
        let ground = |p: Vec3| Some(p);
        let asked = std::cell::Cell::new(0);
        let at = |takes: &dyn Fn(Vec3) -> bool| {
            asked.set(0);
            let takes = |p: Vec3| {
                asked.set(asked.get() + 1);
                takes(p)
            };
            board_ring_of((slot, stand), 1_000_000, &fits, &takes, &ground, &|_| false)
        };
        let first = at(&|_| true).expect("the nearest");
        assert!(sim::spots::flat(first, slot) <= 105_000, "{first:?}");
        let next = at(&|p| sim::spots::flat(p, slot) > 250_000).expect("ground farther out");
        let gap = sim::spots::flat(next, slot);
        assert!((295_000..=305_000).contains(&gap), "{next:?}");
        assert_eq!(asked.get(), 3, "one place a ring");
        assert_eq!(at(&|_| false), None);
        assert_eq!(asked.get(), 10, "one place a ring");
    }

    /// SplitMix64: the same cases on every run.
    struct Mix(u64);

    impl Mix {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }

        /// A whole number from `lo` to `hi`, both included.
        fn int(&mut self, lo: i64, hi: i64) -> i64 {
            let span = u64::try_from(hi - lo + 1).unwrap();
            lo + i64::try_from(self.next() % span).unwrap()
        }

        /// A point within `far` of `at` across x and z, at `at`'s height: on the edge of that disc one time in two.
        fn within(&mut self, at: Vec3, far: i64) -> Vec3 {
            if self.int(0, 1) == 0 {
                let q = Quat::from_yaw_mdeg(self.int(0, 359_999)).unwrap();
                let off = q.rotate(Vec3::new(0, 0, far)).unwrap();
                return Vec3::new(at.x + off.x, at.y, at.z + off.z);
            }
            loop {
                let p = Vec3::new(at.x + self.int(-far, far), at.y, at.z + self.int(-far, far));
                if sim::spots::flat(p, at) <= far {
                    return p;
                }
            }
        }

        /// A solid round a point within `spread` of `at` across x and z, its sides up to twice `size` long: a box turned
        /// any way (wound either way, sometimes no wider than a line), a sheared box, a line (two ways round) or a
        /// point; its height span anywhere from 1 m below to 3 m above.
        fn solid(&mut self, at: Vec3, spread: i64, size: i64) -> Solid {
            const M: i64 = 1_000_000;
            let c = [
                at.x + self.int(-spread, spread),
                at.z + self.int(-spread, spread),
            ];
            let mut u = [self.int(-size, size), self.int(-size, size)];
            let v = match self.int(0, 4) {
                0 => {
                    let k = self.int(-2_000, 2_000);
                    [-u[1] * k / 1_000, u[0] * k / 1_000]
                }
                1 => [self.int(-size, size), self.int(-size, size)],
                2 => [0, 0],
                3 => [-u[0], -u[1]],
                _ => {
                    u = [0, 0];
                    [0, 0]
                }
            };
            let corner = |a: i64, b: i64| [c[0] + a * u[0] + b * v[0], c[1] + a * u[1] + b * v[1]];
            let (y0, y1) = (self.int(-M, 3 * M), self.int(-M, 3 * M));
            Solid {
                ring: [corner(-1, -1), corner(1, -1), corner(1, 1), corner(-1, 1)],
                y0: y0.min(y1),
                y1: y0.max(y1),
                loose: self.int(0, 3) == 0,
                lying: false,
            }
        }

        /// Up to `most` of [`Mix::solid`].
        fn solids(&mut self, most: i64, at: Vec3, spread: i64, size: i64) -> Vec<Solid> {
            (0..self.int(0, most))
                .map(|_| self.solid(at, spread, size))
                .collect()
        }
    }

    #[test]
    fn i9024_the_solid_prefilters_change_no_boarding_or_doorway_answer() {
        let mut mix = Mix(9024);
        let grow = body_half();
        // Boarding: a step from a place within the boarding reach onto the slot (`board_from`).
        let (mut crossed, mut clear, mut dropped) = (0, 0, 0);
        for case in 0..20_000 {
            let slot = Vec3::new(
                mix.int(-2_000_000, 2_000_000),
                mix.int(-500_000, 1_000_000),
                mix.int(-2_000_000, 2_000_000),
            );
            let board = mix.int(100_000, 3_000_000);
            let spread = board + mix.int(0, 1_500_000);
            let own = mix.solids(1, slot, spread, 1_000_000);
            let near = mix.solids(2, slot, spread, 1_000_000);
            let p = mix.within(slot, board);
            // As it was before #8943: every solid of the floor, at every point of the step.
            let n = (sim::spots::flat(p, slot) / BOARD_STEP).max(1);
            let before = (0..=n).all(|k| {
                let at = Vec3::new(
                    p.x + (slot.x - p.x) * k / n,
                    p.y,
                    p.z + (slot.z - p.z) * k / n,
                );
                !near
                    .iter()
                    .filter(|s| spans(s, slot.y))
                    .any(|s| within_solid(s, at, grow))
                    || own.iter().any(|s| within_solid(s, at, grow))
            });
            let (kept_own, kept_near) = board_solids((&own, &near), slot, board);
            let now = step_clear(p, slot, (&kept_own, &kept_near));
            assert_eq!(
                now, before,
                "case {case}: the step from {p:?} onto {slot:?} (board {board}) past {near:?}, own {own:?}"
            );
            let spanning = near.iter().filter(|s| spans(s, slot.y)).count();
            dropped += usize::from(kept_near.len() < spanning || kept_own.len() < own.len());
            if before {
                clear += 1;
            } else {
                crossed += 1;
            }
        }
        assert!(
            crossed > 2_000 && clear > 2_000 && dropped > 500,
            "the cases try both answers and drop solids: {crossed} crossed, {clear} clear, {dropped} dropped some"
        );
        // A doorway's wall: where the straight way past a doorway meets its middle line, within a reach and half its
        // width of its middle (`OwnSide::across`).
        let (mut walled, mut open, mut dropped) = (0, 0, 0);
        for case in 0..20_000 {
            let middle = Vec3::new(
                mix.int(-2_000_000, 2_000_000),
                0,
                mix.int(-2_000_000, 2_000_000),
            );
            let far = mix.int(300_000, 1_200_000) + skills::form_runner::REACH;
            let y = mix.int(-500_000, 1_000_000);
            let spread = far + mix.int(0, 3_000_000);
            // Up to eight: a line no longer walls its whole line off (#9060), so fewer would wall too few cases.
            let solids = mix.solids(8, middle, spread, 1_500_000);
            let x = mix.within(Vec3::new(middle.x, y, middle.z), far);
            let before = solids
                .iter()
                .any(|s| !s.loose && spans(s, y) && within_solid(s, x, grow));
            let walls = walls_near(&solids, middle, y, far);
            let now = walls.iter().any(|s| within_solid(s, x, grow));
            assert_eq!(
                now, before,
                "case {case}: {x:?} within {far} of the doorway's middle {middle:?} among {solids:?}"
            );
            let fixed = solids.iter().filter(|s| !s.loose && spans(s, y)).count();
            dropped += usize::from(walls.len() < fixed);
            if before {
                walled += 1;
            } else {
                open += 1;
            }
        }
        assert!(
            walled > 2_000 && open > 2_000 && dropped > 1_000,
            "the cases try both answers and drop solids: {walled} walled, {open} open, {dropped} dropped some"
        );
    }
    /// #9060: a box with no area (a kind's row with a half size of 0, as its reader turns it) holds what is within
    /// half a body of its own segment or point, never the rest of its line or every point of the floor; and the
    /// prefilter keeps it only for a test asked near it.
    #[test]
    fn i9060_a_box_with_no_area_holds_only_its_own_segment_or_point() {
        use replica::encode::Value;
        const M: i64 = 1_000_000;
        let grow = body_half();
        // A 2 m line along x (no depth) and a point, as field 12 rows read at the origin: `[cx, cz, hx, hz, yaw, y0,
        // y1]`, mm.
        let read = |hx: u64, hz: u64| {
            let row = [0, 0, hx, hz, 0, 0, 2_000].map(Value::Uint).to_vec();
            let fields = std::collections::BTreeMap::from([(
                replica::kinds::solid::F_SOLIDS,
                Value::Array(vec![Value::Array(row)]),
            )]);
            let [b] = <[_; 1]>::try_from(
                replica::kinds::solid::now(&fields, Vec3::ZERO, Quat::IDENTITY).unwrap(),
            )
            .unwrap();
            Solid {
                ring: b.ring,
                y0: b.y0,
                y1: b.y1,
                loose: false,
                lying: false,
            }
        };
        let (line, point) = (read(1_000, 0), read(0, 0));
        assert_eq!(signed_area(&line), 0);
        assert_eq!(signed_area(&point), 0);
        let at = |x: i64, z: i64| Vec3::new(x, 0, z);
        assert!(within_solid(&line, at(M / 2, 0), grow));
        assert!(within_solid(&line, at(M / 2, grow), grow));
        assert!(!within_solid(&line, at(M / 2, grow + 1_000), grow));
        assert!(within_solid(&line, at(M + grow, 0), grow), "round its end");
        assert!(
            !within_solid(&line, at(10 * M, 0), grow),
            "its line past its end"
        );
        assert!(
            !within_solid(&line, at(-40 * M, 0), grow),
            "its line past its other end"
        );
        assert!(within_solid(&point, at(0, grow), grow));
        assert!(
            !within_solid(&point, at(5 * M, -7 * M), grow),
            "a point far off"
        );
        assert!(reaches(&line, at(M / 2, M), M));
        assert!(!reaches(&line, at(10 * M, 0), M));
        assert!(!reaches(&point, at(5 * M, -7 * M), M));
    }

    /// #8852: what the place lies in or right beside is not between a body and it unless the step goes through it. A
    /// piano's bench is a thing of its own with no box, its seat inside the box under the piano; a sofa's arm is a seat
    /// 100 mm from a side wall. Both are reached from the room, and neither through what stands behind it, however thin.
    #[test]
    fn i8852_the_box_a_seat_is_in_and_the_wall_beside_it_are_not_between() {
        // A box from `lo` to `hi` (mm, x and z), a body's height.
        let block = |lo: [i64; 2], hi: [i64; 2]| Solid {
            ring: [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]].map(|c| c.map(|v| v * 1_000)),
            y0: 0,
            y1: 1_000_000,
            loose: false,
            lying: false,
        };
        let at = |x: i64, z: i64| Vec3::new(x * 1_000, 0, z * 1_000);

        let (under, keys) = (
            block([-710, -295], [710, 775]),
            block([-710, -295], [710, -5]),
        );
        let near = [&under, &keys];
        let bench = at(0, 650);
        for room in [true, false] {
            assert!(
                reaches_thing(at(0, 1_150), bench, (&[], &near), room),
                "the bench from the room"
            );
            assert!(
                reaches_thing(at(600, 1_200), bench, (&[], &near), room),
                "and from beside it"
            );
            assert!(
                !reaches_thing(at(0, -650), bench, (&[], &near), room),
                "never through the piano"
            );
        }
        // A stool half a body's radius less than that from the step: no room beside it, and the line is clear.
        let stool = block([80, 900], [300, 1_100]);
        let past = |room| reaches_thing(at(0, 1_350), bench, (&[], &[&under, &keys, &stool]), room);
        assert!(!past(true) && past(false), "past the stool");

        // A stool's own legs, read among its building's boxes too, are not between; the same post of another thing is.
        let (whole, leg) = (block([-150, -150], [150, 150]), block([71, 71], [129, 129]));
        let (own, others) = ([whole.clone(), leg.clone()], [whole.clone(), leg]);
        for room in [true, false] {
            let from = |own: &[Solid]| {
                let (own, near) = step_solids((own, &others), at(0, 0), 1_300_000);
                reaches_thing(at(900, 900), at(0, 0), (&own, &near), room)
            };
            assert!(from(&own), "its own legs");
            assert!(!from(std::slice::from_ref(&whole)), "another thing's post");
        }

        for (thick, room) in [(40, true), (200, true), (40, false), (200, false)] {
            let wall = block([-4_000, -100 - thick], [4_000, -100]);
            let sofa = block([-900, -100], [-60, 1_800]);
            for own in [&[][..], &[&sofa][..]] {
                let arm = at(0, 0);
                assert!(
                    reaches_thing(at(500, 400), arm, (own, &[&wall]), room),
                    "{thick}, {room}: the arm"
                );
                for x in [-600, 0, 700] {
                    let beyond = at(x, -100 - thick - 341);
                    assert!(
                        !reaches_thing(beyond, arm, (own, &[&wall]), room),
                        "{thick}, {room}, {x}: beyond"
                    );
                }
            }
        }
    }
}
