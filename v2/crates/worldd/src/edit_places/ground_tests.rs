//! #8794: a place nobody can stand at to take it is not offered, not counted free and not chosen; asked for by name it
//! is refused at once, with the way out; it is offered again as soon as its thing, or what stood in the way, has moved.
//! Before, it was offered and the Soul was refused `souls:no-way` after it had chosen it.
//!
//! Flat ground with walls on it and one of the library's things among them (`content/kinds`, as they are): a card table
//! (four places, one on each side) and a bench (two places, both on its front). Moves are parts as an ordinary act or a
//! creator's edit commits them, cut and installed as the running world does (`Town::rebuild_on`, `Town::install`), then
//! followed and judged by the functions the clock calls (`edit_places::follow`, `edit_places::judge_ground`).

use std::collections::{BTreeMap, BTreeSet};

use super::{ASKED_LOOKS, GROUND_LOOKS, GroundDue, follow, judge_ground};
use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Part, Rest};
use replica::encode::{Value, encode};
use replica::ids::{Id, Scope};
use replica::pose::{Frame, Pose, Quat, Vec3};
use replica::rules::json::{self, Value as Json};
use replica::world_model::Audience;
use sim::controller::Controller;
use sim::slots::{PLACE_JUDGING, PLACE_NO_GROUND, PlaceAt, Slots};
use sim::walk::town::Town;

/// One thing of the world: its name, its kind (`wall`, or a file of `content/kinds`), its place on the ground, mm, its
/// turn, millidegrees, and its boxes.
#[derive(Clone)]
struct Thing(&'static str, &'static str, [i64; 2], i64, String);

/// A wall `w` by `d` mm (halves) and 2 m high.
fn wall(name: &'static str, at: [i64; 2], [w, d]: [i64; 2]) -> Thing {
    Thing(name, "wall", at, 0, format!("[0,0,{w},{d},0,0,2000]"))
}

/// The card table and its chairs, as one box.
fn table(at: [i64; 2], yaw: i64) -> Thing {
    table_named("it", at, yaw)
}

fn table_named(name: &'static str, at: [i64; 2], yaw: i64) -> Thing {
    Thing(
        name,
        "games/card_table",
        at,
        yaw,
        "[0,0,840,840,0,0,940]".into(),
    )
}

fn bench(at: [i64; 2], yaw: i64) -> Thing {
    let solids = "[-720,0,20,235,0,15,425],[720,0,20,235,0,15,425],[0,-240,772,52,0,369,871]";
    Thing("it", "seating/bench", at, yaw, solids.into())
}

/// The world as the clock holds it.
struct World {
    town: Town,
    slots: Slots,
    c: Controller,
    entries: Json,
    kinds: Vec<(String, Json)>,
    ids: BTreeMap<String, Id>,
    /// The places still to be judged, and the clock's tick.
    due: GroundDue,
    /// #8933: the things this tick's intents name.
    asked: BTreeSet<Id>,
    tick: i64,
}

fn facts(things: &[Thing]) -> (import_eden::Import, Vec<(String, Json)>) {
    let zeros = |n: usize| "A".repeat(n / 3 * 4) + ["", "AA==", "AAA="][n % 3];
    let mut tiles = Vec::new();
    for (x, z) in [(-1, -1), (0, -1), (-1, 0), (0, 0)] {
        tiles.push(format!(
            r#"{{"tx":{x},"tz":{z},"heights":"{}","classes":"{}"}}"#,
            zeros(17 * 17 * 4),
            zeros(256)
        ));
    }
    let named = |kind: &str| kind.rsplit('/').next().unwrap().to_owned();
    let mut defs = BTreeMap::new();
    let mut kinds = Vec::new();
    let mut out = Vec::new();
    for Thing(id, kind, [x, z], yaw, solids) in things {
        let name = named(kind);
        if defs.insert(name.clone(), ()).is_none() && *kind != "wall" {
            let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds");
            let text = std::fs::read_to_string(format!("{root}/{kind}.json")).unwrap();
            kinds.push((format!("eden:{name}"), json::parse(&text).unwrap()));
        }
        out.push(format!(
            r#"{{"id":"{id}","def":"core-{name}@1","ref":"core-{name}@1","parent":null,"pose":[{x},0,{z},{yaw}],
                "world":[{x},0,{z},{yaw}],"scale_ppm":1000000,"name":"{id}","entry":"eden:{name}","solids":[{solids}]}}"#
        ));
    }
    let defs: Vec<_> = defs
        .keys()
        .enumerate()
        .map(|(k, name)| {
            format!(
                r#"{{"ref":"core-{name}@1","hash":"{}","name":"eden:{name}","form":"point"}}"#,
                format!("{:02x}", 0x10 + k).repeat(32)
            )
        })
        .collect();
    let text = format!(
        r#"{{"format":"souls/import-eden/1","kinds":[{}],"things":[{}],"doors":[],
            "places":[{{"id":"park","of":"area","kind":"park","name":"park","polygon":[[-16000,-16000],[15999,-16000],[15999,15999],[-16000,15999]]}}],
            "bake":{{}},"byRef":{{}},"ground":{{"tileM":16,"tiles":[{}]}}}}"#,
        defs.join(","),
        out.join(","),
        tiles.join(",")
    );
    let im = import_eden::load(&text).expect("the world loads");
    // The entry's stand points clear of its own boxes, as a world is seeded.
    import_eden::clear_stand_points(&im, &mut kinds);
    (im, kinds)
}

impl World {
    fn new(things: &[Thing]) -> World {
        let (im, kinds) = facts(things);
        let ids = im.nodes.iter().map(|(n, i)| (n.clone(), *i)).collect();
        let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
        let next = im.tree.to_state().next;
        let doors = sim::links::Doors::new(header, im.rules, next);
        let town = Town::new(im.tree, im.nodes["ground"], doors).unwrap();
        World::open(town, kinds, ids)
    }

    /// The world opened on `town`'s tree: its places registered as a start does, and judged as its first tick does.
    fn open(mut town: Town, kinds: Vec<(String, Json)>, ids: BTreeMap<String, Id>) -> World {
        town.set_entry(Vec3::new(-14_000_000, 0, -14_000_000));
        let mut slots = Slots::new();
        for p in crate::places::register(&mut town, &kinds).0 {
            slots.add(p).unwrap();
        }
        let mut w = World {
            town,
            slots,
            c: Controller::new(),
            entries: Json::Obj(kinds.clone()),
            kinds,
            ids,
            due: GroundDue::default(),
            asked: BTreeSet::new(),
            tick: 0,
        };
        w.judge(&BTreeSet::new(), true);
        w
    }

    /// The same world opened again from its tree, as after a restart or a replay of its log.
    fn opened_again(&self) -> World {
        let d = &self.town.doors;
        let doors = sim::links::Doors::new(d.header.clone(), d.rules.clone(), d.next);
        let town = Town::new(self.town.tree.frozen(), self.town.ground, doors).unwrap();
        World::open(town, self.kinds.clone(), self.ids.clone())
    }

    fn id(&self, name: &str) -> Id {
        self.ids[name]
    }

    /// Judged as the clock judges, tick after tick until no place waits.
    fn judge(&mut self, things: &BTreeSet<Id>, every: bool) -> BTreeSet<Id> {
        let mut out = self.judge_tick(things, every, GROUND_LOOKS);
        while !self.due.is_empty() {
            out.extend(self.judge_tick(&BTreeSet::new(), false, GROUND_LOOKS));
        }
        out
    }

    /// One tick's judging, with `looks` walk map lookups.
    fn judge_tick(&mut self, things: &BTreeSet<Id>, every: bool, looks: u32) -> BTreeSet<Id> {
        self.judge_timed(things, every, looks).0
    }

    /// [`World::judge_tick`], with the time judging took (#8943): the tree is copied first and not timed, as the
    /// clock lends its own tree to judging and copies none.
    #[allow(clippy::disallowed_methods)]
    fn judge_timed(
        &mut self,
        things: &BTreeSet<Id>,
        every: bool,
        looks: u32,
    ) -> (BTreeSet<Id>, std::time::Duration) {
        let tree = self.town.tree.frozen();
        let started = std::time::Instant::now();
        self.tick += 1;
        self.due.at_tick(self.tick, looks);
        let out = judge_ground(
            &mut self.slots,
            &mut self.town,
            &self.c,
            &tree,
            &self.entries,
            things,
            every,
            &self.asked,
            &mut self.due,
        );
        (out, started.elapsed())
    }

    /// Thing `name` put at `to` on the ground, mm, by one part; then what the clock does in that tick.
    fn put(&mut self, name: &str, to: [i64; 2]) -> BTreeSet<Id> {
        self.install(name, to);
        self.follow(name)
    }

    /// The part alone: committed and its ground installed.
    fn install(&mut self, name: &str, [x, z]: [i64; 2]) {
        let thing = self.id(name);
        self.install_at(thing, |p| Vec3::new(x * 1000, p.y, z * 1000))
            .unwrap_or_else(|e| panic!("{e}"));
    }

    /// The part alone for `thing`, put where `to` says from where it stands; `Err` when the town refuses it.
    fn install_at(&mut self, thing: Id, to: impl Fn(Vec3) -> Vec3) -> Result<(), String> {
        let t = &mut self.town;
        let n = t
            .tree
            .node(t.tree.handle(thing).ok_or("no node")?)
            .ok_or("no node")?;
        let place = n.place().ok_or("not placed")?;
        let from = Frame {
            node: n.parent().unwrap(),
            slot: n.slot(),
        };
        let pose = Pose {
            frame: from,
            position: to(place.position),
            orientation: place.orientation,
            support: place.support,
        };
        let id = |n: u64| Id::new(Scope([0x7a; 16]), n).unwrap();
        let effect = Effect {
            envelope: Envelope {
                sequence: t.doors.next,
                at: 0,
                cause: Cause::Intent(id(1)),
                actor: Actor::Creator(id(2)),
                audience: Audience::Everyone,
                node: thing,
            },
            body: Body::Changes(vec![ChangeRec {
                change: Change::Reparent {
                    node: thing,
                    from,
                    pose,
                },
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        };
        let bytes = encode(&Value::Map(BTreeMap::from([
            (1, Value::Bytes(t.doors.header.hash().to_bytes())),
            (2, Value::Array(vec![effect.to_value()])),
        ])))
        .unwrap();
        let part = Part::read(&bytes).unwrap();
        let mut base = t.tree.frozen();
        let (header, versions, basis) = (t.doors.header.clone(), t.versions.clone(), t.basis());
        let cut = Town::rebuild_on(&mut base, &header, t.ground, &versions, &basis, &part)
            .map_err(|e| format!("{e:?}"))?;
        t.install(cut, &part)
            .map_err(|e| format!("{}: {}", e.name, e.detail))
    }

    /// What the clock does after a tick that moved `name`, and the things it files again: those registered again and
    /// those whose places are judged otherwise.
    fn follow(&mut self, name: &str) -> BTreeSet<Id> {
        self.follow_id(self.id(name))
    }

    fn follow_id(&mut self, thing: Id) -> BTreeSet<Id> {
        let moved = BTreeSet::from([thing]);
        let tree = self.town.tree.frozen();
        let mut again = follow(
            &mut self.slots,
            &mut self.town,
            &self.c,
            &tree,
            &self.entries,
            &moved,
        );
        let judged = self.judge(&again, false);
        again.extend(judged);
        again
    }

    /// `it`'s slots that are offered: those with a free place.
    fn offered(&self) -> Vec<u64> {
        let it = self.id("it");
        let of = self.slots.places_of(it).map(|p| p.place.slot);
        of.filter(|s| !self.slots.free_places(it, *s).is_empty())
            .collect()
    }
}

/// #8794, from the read of #8787: a creator sets a seat by a door between two rooms of one floor, its stand point just
/// past the door. The edit is accepted, and the place it installs is taken from the seat's own side of the door, out of
/// its passage, where somebody can stand and no nearer the seat than its own stand point was; from either side of the
/// door.
#[test]
fn a_creators_seat_by_a_door_between_two_rooms_is_taken_from_its_own_side() {
    use replica::edit::Ref;
    let im = import_eden::load(&testworld::generate(1, 0).unwrap().text).unwrap();
    let (ground, floor) = (im.nodes["ground"], im.nodes["building/floor-0"]);
    let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
    let next = im.tree.to_state().next;
    let doors = sim::links::Doors::new(header, im.rules, next);
    let mut town = Town::new(im.tree, ground, doors).unwrap();
    town.set_entry(Vec3::ZERO);
    let buildings = town.buildings.clone();
    let between = |l: &&sim::links::Link| {
        l.kind == sim::links::Kind::Doorway
            && l.ends.iter().flatten().filter(|e| e.floor == floor).count() == 2
    };
    let links = buildings.iter().flat_map(|b| &b.links);
    let doorways: Vec<_> = links.filter(between).cloned().collect();
    assert!(!doorways.is_empty(), "a door between two rooms");
    let reach = super::seat_reach(&[]).min(skills::form_runner::SIT_REACH);
    for l in &doorways {
        for turned in [false, true] {
            let (mut a, mut b) = (l.line[0], *l.line.last().unwrap());
            if turned {
                std::mem::swap(&mut a, &mut b);
            }
            let middle = Vec3::new((a.x + b.x) / 2, a.y, (a.z + b.z) / 2);
            let long = sim::spots::flat(a, b);
            // `mm` from the door's middle toward `a`'s side, along the way through it.
            let off = |mm: i64| {
                let along = |u: i64, v: i64| (u - v) * mm * 1000 / long;
                Vec3::new(middle.x + along(a.x, b.x), a.y, middle.z + along(a.z, b.z))
            };
            let (slot, stand) = (off(800), off(-200));
            let thing = Id::new(Scope([0x79; 16]), 1).unwrap();
            let at = PlaceAt {
                thing,
                place: replica::moves::Place {
                    slot: 1,
                    height: 0,
                    stand: [stand.x - slot.x, stand.z - slot.z],
                },
                point: slot,
                facing: Quat::IDENTITY,
                floor,
                more: Vec::new(),
                turns: Vec::new(),
            };
            let mut edit = super::Projection(
                vec![(
                    Ref::Node(thing),
                    vec![(at, Ref::Node(floor))],
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                )],
                Vec::new(),
                None,
            );
            edit.passages(&town.view(), reach)
                .unwrap_or_else(|r| panic!("accepted: {}: {}", r.name, r.detail));
            let mut slots = Slots::new();
            edit.install(&mut slots, &BTreeMap::new(), Some(&mut town))
                .unwrap();
            let now = slots.place(thing).expect("installed");
            let end = now.walk_end().unwrap();
            let side = |p: Vec3| {
                i128::from(p.x - middle.x) * i128::from(a.x - b.x)
                    + i128::from(p.z - middle.z) * i128::from(a.z - b.z)
            };
            assert!(side(end) > 0, "past the door: {end:?} from {slot:?}");
            // No nearer the slot than its own stand point: nobody stands in what the body lies or sits on.
            assert!(
                sim::spots::flat(end, slot) >= sim::spots::flat(stand, slot),
                "{end:?} from {slot:?}, before {stand:?}"
            );
            let view = town.view();
            assert!(view.stand_near(floor, end, 1, None).is_some() && !view.sealed(floor, end));
            assert!(
                !sim::walk::town::in_passage(&buildings, &[], ground, floor, end),
                "in the doorway: {end:?}"
            );
            let found = crate::places::ground_at(&mut town, now);
            assert_eq!(found, crate::places::Ground::Found);
        }
    }
}

/// #8794, from the read of #8787: no slot of the library with a boarding reach has its stand point within the reach in
/// which a doorway's own side is looked at (`places::stand_clear`), so boarding from clear ground is tried for each as
/// it was before #8754.
#[test]
fn no_boarded_slot_of_the_library_is_moved_to_a_doorways_own_side() {
    fn read(dir: &std::path::Path, out: &mut Vec<(String, Json)>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                read(&p, out);
            } else if p.extension().is_some_and(|e| e == "json") {
                let v = json::parse(&std::fs::read_to_string(&p).unwrap()).unwrap();
                if let Some(kind) = v.get("kind").and_then(Json::str) {
                    out.push((kind.to_owned(), v.clone()));
                }
            }
        }
    }
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds");
    let mut kinds = Vec::new();
    read(std::path::Path::new(root), &mut kinds);
    let thing = Id::new(Scope([0x79; 16]), 1).unwrap();
    let mut boarded = 0;
    for (kind, entry) in &kinds {
        let of = [(kind.clone(), entry.clone())];
        for s in import_eden::body_slots_of(thing, kind, &BTreeMap::new(), &of) {
            if s.board > 0 {
                boarded += 1;
                let far = sim::spots::flat(s.stand, s.at);
                let reach = skills::form_runner::REACH;
                assert!(far > reach, "{kind} slot {}: {far} um", s.slot);
            }
        }
    }
    assert!(boarded > 0, "the library has boarded slots");
}

/// An alcove in front of the origin, `half` mm to each side of its middle line and 4 m deep, in a block so thick that
/// the ground past it is no step from a place in the alcove.
fn alcove(half: i64) -> Vec<Thing> {
    vec![
        wall("behind", [0, -1_400], [6_000, 1_500]),
        wall("left", [-half - 1_500, 2_000], [1_500, 2_000]),
        wall("right", [half + 1_500, 2_000], [1_500, 2_000]),
    ]
}

/// Where the `i`th of 20 tables stands on the open ground away from the alcove: in two rows of ten, 3 m apart, so
/// that no table's box overlaps another's (#8852: a seat inside a neighbour's box has no ground to be taken from).
fn apart(i: i64) -> [i64; 2] {
    [-13_500 + i % 10 * 3_000, -9_000 - i / 10 * 3_000]
}

/// A body that holds no place.
fn nobody() -> Id {
    Id::new(Scope([1; 16]), 1).unwrap()
}

/// The place of `it` in `slot` is refused by name with the way out.
fn refused(w: &World, slot: u64) {
    let why = w.slots.ground_refused(nobody(), w.id("it"), Some(slot));
    let why = why.expect("nobody can stand there");
    assert_eq!(why.name, PLACE_NO_GROUND);
    assert!(
        why.detail.contains(&format!("slot {slot} of")) && why.detail.contains("next: move the"),
        "{}",
        why.detail
    );
}

/// Every place of `it` stands where a start would register it, and is offered as a start would offer it.
fn as_a_start_reads(w: &World) {
    let (it, again) = (w.id("it"), w.opened_again());
    assert_eq!(w.offered(), again.offered(), "offered the same");
    let of = |w: &World| w.slots.places_of(it).cloned().collect::<Vec<_>>();
    assert_eq!(of(w), of(&again), "taken from the same ground");
}

/// #8852: a card table with a side against a wall 100 or 200 mm thick on the open ground, touching it or 100 or 200 mm
/// off it. That side's stand point had no clear ground on the table's side of the wall, and was moved to the wall's far
/// side, where a body stands and the place was offered from. Now it is never taken from beyond the wall: it is taken
/// from beside the table, where the step onto the seat crosses only the table, as the sit boards it, or, with no such
/// ground, not offered and refused by name. The table's three other sides are offered; pulled 1 m off the wall, all
/// four are. Opened again at each step, the world offers the same.
#[test]
fn i8852_a_tables_side_against_a_thin_wall_is_not_offered_from_beyond_it() {
    for thick in [100, 200] {
        for gap in [0, 100, 200] {
            let things = [
                wall("thin", [0, -thick / 2], [4_000, thick / 2]),
                table([0, 840 + gap], 0),
            ];
            let mut w = World::new(&things);
            let it = w.id("it");
            let said = format!("a wall {thick} mm thick, the table {gap} mm off it");
            let offered = w.offered();
            assert!(offered.ends_with(&[2, 3, 4]), "{said}: {offered:?}");
            let side = w.slots.places_of(it).find(|p| p.place.slot == 1).cloned();
            let stand = side
                .expect("the wall's side")
                .stand()
                .expect("its stand point");
            if offered.contains(&1) {
                assert!(stand.z > 0, "{said}: taken from {stand:?}, beyond the wall");
            } else {
                refused(&w, 1);
            }
            as_a_start_reads(&w);
            assert!(w.put("it", [0, 1_840 + gap]).contains(&it));
            assert_eq!(w.offered(), [1, 2, 3, 4], "{said}, then 1 m off it");
            as_a_start_reads(&w);
        }
    }
}

/// #8852: a carpet under a table with a panel across each end. The ground its end places name is clear, and the step
/// from there onto the carpet crosses the panel. Each is taken from beside the table instead, 1 m or so from the place,
/// and stays offered. Walled in along both sides as well, neither is.
#[test]
fn i8852_a_place_whose_own_ground_is_past_a_panel_is_taken_from_beside_it() {
    let table = Thing(
        "table",
        "wall",
        [0, 0],
        0,
        "[0,0,1225,335,0,25,760],[-1200,0,25,335,0,25,695],[1200,0,25,335,0,25,695]".into(),
    );
    let carpet = Thing("it", "floors/round_carpet", [0, 0], 0, String::new());
    let w = World::new(&[carpet.clone(), table.clone()]);
    for slot in [1, 2] {
        assert!(w.offered().contains(&slot), "{slot} of {:?}", w.offered());
        let mut places = w.slots.places_of(w.id("it"));
        let stand = places.find(|p| p.place.slot == slot).unwrap().stand();
        let stand = stand.expect("its stand point");
        assert!(stand.z.abs() > 335_000, "{slot}: past the end, {stand:?}");
    }
    as_a_start_reads(&w);
    let side = |name, z| wall(name, [0, z], [3_000, 50]);
    let w = World::new(&[carpet, table, side("north", -500), side("south", 500)]);
    assert!(!w.offered().iter().any(|s| *s < 3), "{:?}", w.offered());
}

/// #8852: a wall built between a standing table and the ground its near seat is taken from. The table never moves. From
/// then on the seat is taken from the table's side of the wall or not offered, exactly as a world opened again reads it,
/// and never from beyond the wall while other ground in reach is clear of it.
#[test]
fn i8852_a_wall_built_later_leaves_no_seat_taken_from_beyond_it() {
    for thick in [100, 200] {
        for gap in [0, 100, 200] {
            let things = [
                wall("thin", [0, -9_000], [4_000, thick / 2]),
                table([0, 840 + gap], 0),
            ];
            let mut w = World::new(&things);
            let it = w.id("it");
            let said = format!("a wall {thick} mm thick built {gap} mm off the table");
            assert_eq!(w.offered(), [1, 2, 3, 4], "{said}: before it");
            w.put("thin", [0, -thick / 2]);
            let side = w.slots.places_of(it).find(|p| p.place.slot == 1).cloned();
            let stand = side.unwrap().stand().unwrap();
            if w.offered().contains(&1) {
                assert!(stand.z > 0, "{said}: taken from {stand:?}, beyond the wall");
            } else {
                refused(&w, 1);
            }
            assert!(w.offered().ends_with(&[2, 3, 4]), "{said}");
            as_a_start_reads(&w);
        }
    }
}

/// #8852: a body that sits in a place when it stops being offered still gets up: a pew with the next row pushed up
/// behind and before it has no clear step within reach, and its stand point stays where a rise finds it.
#[test]
fn i8852_a_body_in_a_place_no_longer_offered_still_gets_up() {
    use replica::kinds::sizes::Build;
    use sim::controller::Stance;
    let row = "[0,-250,1230,60,0,0,1111],[0,50,1230,240,0,0,470],[-1200,30,30,350,0,0,900],[1200,30,30,350,0,0,900]";
    let pew = |name, z| Thing(name, "seating/pew", [0, z], 0, row.into());
    let mut w = World::new(&[pew("it", 0), pew("front", 4_000), pew("behind", -4_000)]);
    assert_eq!(w.offered(), [1, 2, 3], "the rows apart");
    w.put("front", [0, 800]);
    w.put("behind", [0, -800]);
    assert!(!w.offered().contains(&2), "{:?}", w.offered());
    refused(&w, 2);
    let it = w.id("it");
    for p in w.slots.places_of(it).cloned().collect::<Vec<_>>() {
        let out = w
            .slots
            .lets_out(&w.town, &p, 0, Stance::Sit, nobody(), Build::STANDARD);
        assert_eq!(out.unwrap(), Some(true), "place {} is left", p.place.slot);
    }
    as_a_start_reads(&w);
}

/// #8852: a building's boxes are read from its tree once for all the places in it, and again once a thing in it moves:
/// a screen put across a table's side indoors is judged as a world opened again judges it, not by the boxes read before.
#[test]
fn i8852_a_buildings_boxes_are_read_once_until_a_thing_in_it_moves() {
    let mut f = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let Json::Obj(top) = &mut f else {
        panic!("facts")
    };
    for (k, v) in top.iter_mut() {
        let Json::Arr(a) = v else { continue };
        let rows: Vec<String> = match k.as_str() {
            "kinds" => [("card_table", "87"), ("screen", "86")]
                .map(|(n, h)| {
                    format!(
                        r#"{{"ref":"core-{n}@1","hash":"{}","name":"eden:{n}","form":"point"}}"#,
                        h.repeat(32)
                    )
                })
                .into(),
            "things" => [
                ("it", "card_table", [0, 0], "[0,0,840,840,0,0,940]"),
                ("other", "card_table", [0, 5_000], "[0,0,840,840,0,0,940]"),
                ("thin", "screen", [0, -6_000], "[0,0,2000,50,0,0,2000]"),
            ]
            .map(|(id, n, [x, z], solids)| {
                format!(
                    r#"{{"id":"{id}","def":"core-{n}@1","ref":"core-{n}@1","parent":"hall","slot":{{"room":"hall"}},
                        "pose":[{x},0,{z},0],"scale_ppm":1000000,"name":"{id}","entry":"eden:{n}","solids":[{solids}]}}"#
                )
            })
            .into(),
            _ => continue,
        };
        a.extend(rows.iter().map(|r| json::parse(r).unwrap()));
    }
    let im = import_eden::load(&f.to_json()).unwrap();
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds");
    let entry = std::fs::read_to_string(format!("{root}/games/card_table.json")).unwrap();
    let mut kinds = vec![("eden:card_table".to_owned(), json::parse(&entry).unwrap())];
    import_eden::clear_stand_points(&im, &mut kinds);
    let ids = im.nodes.iter().map(|(n, i)| (n.clone(), *i)).collect();
    let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
    let next = im.tree.to_state().next;
    let doors = sim::links::Doors::new(header, im.rules, next);
    let mut w = World::open(
        Town::new(im.tree, im.nodes["ground"], doors).unwrap(),
        kinds,
        ids,
    );
    assert_eq!(w.slots.every_place().count(), 8);
    assert_eq!(w.offered(), [1, 2, 3, 4]);
    assert_eq!(w.due.boxes.read, 1, "eight places in one building");
    let (thin, at) = (w.id("thin"), |z: i64| move |p: Vec3| Vec3::new(p.x, p.y, z));
    let middle = w
        .town
        .tree
        .node(w.town.tree.handle(w.id("it")).unwrap())
        .unwrap();
    let z = middle.place().unwrap().position.z - 990_000;
    w.install_at(thin, at(z)).unwrap();
    w.follow_id(thin);
    assert_eq!(w.due.boxes.read, 2, "read again for the screen");
    as_a_start_reads(&w);
    let it = w.id("it");
    let side = w.slots.places_of(it).find(|p| p.place.slot == 1).cloned();
    assert!(!w.offered().contains(&1) || side.unwrap().stand().unwrap().z > z);
}

/// A card table pushed against the back of an alcove: its place on the wall's side is not offered, not counted and not
/// chosen; its three others stay. Out on the open ground it offers all four; pushed back, three again. Opened again at
/// each step, the world offers the same.
#[test]
fn a_tables_side_against_a_wall_is_not_offered_until_it_is_moved_away() {
    let mut things = alcove(940);
    things.push(table([0, 990], 0));
    let mut w = World::new(&things);
    let it = w.id("it");
    assert_eq!(w.offered(), [2, 3, 4], "the wall's side is not");
    assert!(w.slots.full(it, 1) && w.slots.holders(it).is_empty());
    refused(&w, 1);
    assert!(w.slots.ground_refused(nobody(), it, Some(2)).is_none());
    // A body nearest the wall's side is given another.
    assert_ne!(
        w.slots.free(&w.c, Id::new(Scope([1; 16]), 1).unwrap(), it),
        Some(1)
    );
    as_a_start_reads(&w);

    assert!(w.put("it", [0, 8_000]).contains(&it));
    assert_eq!(w.offered(), [1, 2, 3, 4], "moved away");
    assert!(w.slots.ground_refused(nobody(), it, None).is_none());
    as_a_start_reads(&w);

    w.put("it", [0, 990]);
    assert_eq!(w.offered(), [2, 3, 4], "pushed back");
    as_a_start_reads(&w);
}

/// The same for a bench, which nobody moves: something wide set down close before it takes the ground both its places
/// are taken from; taken away, both are offered again. What is set down out of the way changes nothing, and the one
/// place left when only the other's ground is taken stays.
#[test]
fn a_bench_shut_in_by_another_thing_is_offered_again_when_that_moves() {
    let mut things = alcove(900);
    things.push(bench([0, 450], 0));
    things.push(wall("crate", [0, 9_000], [800, 900]));
    let mut w = World::new(&things);
    let it = w.id("it");
    assert_eq!(w.offered(), [1, 2]);
    assert!(
        w.put("crate", [0, 12_000]).is_empty(),
        "far: nothing changed"
    );

    assert_eq!(w.put("crate", [0, 1_700]), BTreeSet::from([it]));
    assert_eq!(w.offered(), [0_u64; 0], "nobody can stand before it");
    refused(&w, 1);
    refused(&w, 2);
    as_a_start_reads(&w);

    assert_eq!(w.put("crate", [0, 9_000]), BTreeSet::from([it]));
    assert_eq!(w.offered(), [1, 2], "what stood in the way has moved");
    as_a_start_reads(&w);
}

/// A look that fails never takes a place back: with no walk map for its floor, it is not known to have no ground, and it
/// stays offered.
#[test]
fn a_place_that_could_not_be_looked_at_stays_offered() {
    use crate::places::{Ground, ground_at};
    let mut things = alcove(940);
    things.push(table([0, 990], 0));
    let mut w = World::new(&things);
    let it = w.id("it");
    let at = w.slots.place_in(it, 1).unwrap().clone();
    assert_eq!(ground_at(&mut w.town, &at), Ground::Nothing);
    let off = PlaceAt {
        floor: w.id("behind"),
        ..at
    };
    assert_eq!(ground_at(&mut w.town, &off), Ground::Unknown);
    let mut slots = Slots::new();
    slots.add(off).unwrap();
    w.slots = slots;
    w.judge(&BTreeSet::new(), true);
    assert_eq!(w.offered(), [1]);
}

/// What it costs on the clock's thread, with every place of the world counted: a tick that cut no ground asks one
/// question; a move looks only at the thing moved and the places taken from the ground it changed.
#[test]
fn only_the_places_by_changed_ground_are_looked_at() {
    let mut things = vec![table([-10_000, -10_000], 0)];
    things.push(wall("crate", [10_000, 10_000], [400, 400]));
    let mut w = World::new(&things);
    assert!(!w.town.was_recut());
    w.install("crate", [10_000, 12_000]);
    let cut = w.town.take_recut();
    assert!(!cut.whole && !cut.squares.is_empty(), "{cut:?}");
    let ground = w.town.ground;
    assert!(w.slots.on_ground(ground, &cut).is_empty(), "{cut:?}");
    w.install("crate", [-10_000, -7_000]);
    let cut = w.town.take_recut();
    assert_eq!(w.slots.on_ground(ground, &cut).len(), 4, "{cut:?}");
}

/// Fifty card tables packed close in a walled pen: 200 places nobody can stand at, registered as a start does and not
/// yet judged.
fn pen() -> World {
    let (pitch, half) = (1_740, 840);
    let mut things = Vec::new();
    for j in 0..5_i64 {
        for i in 0..10_i64 {
            let name: &'static str = Box::leak(format!("t{j}{i}").into_boxed_str());
            let at = [-7_830 + i * pitch, -3_480 + j * pitch];
            things.push(table_named(name, at, 0));
        }
    }
    let (x, z) = (7_830 + half, 3_480 + half);
    things.push(wall("left", [-x - 1_500, 0], [1_500, z + 3_000]));
    things.push(wall("right", [x + 1_500, 0], [1_500, z + 3_000]));
    things.push(wall("behind", [0, -z - 1_500], [x + 3_000, 1_500]));
    things.push(wall("front", [0, z + 1_500], [x + 3_000, 1_500]));
    let (im, kinds) = facts(&things);
    let ids: BTreeMap<String, Id> = im.nodes.iter().map(|(n, i)| (n.clone(), *i)).collect();
    let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
    let doors = sim::links::Doors::new(header, im.rules, im.tree.to_state().next);
    let mut town = Town::new(im.tree, im.nodes["ground"], doors).unwrap();
    town.set_entry(Vec3::new(-14_000_000, 0, -14_000_000));
    let mut slots = Slots::new();
    for p in crate::places::register(&mut town, &kinds).0 {
        slots.add(p).unwrap();
    }
    World {
        town,
        slots,
        c: Controller::new(),
        entries: Json::Obj(kinds.clone()),
        kinds,
        ids,
        due: GroundDue::default(),
        asked: BTreeSet::new(),
        tick: 0,
    }
}

/// The places nobody can stand at, as judged so far.
fn none(w: &World) -> BTreeSet<(Id, u64)> {
    let all = w.slots.every_place().map(|p| (p.thing, p.place.slot));
    all.filter(|(t, s)| w.slots.no_ground(*t, *s)).collect()
}

/// A floor with 200 places nobody can stand at (#8871): the pen. Judged as on main, all in one tick, it makes a lookup
/// for each place and each body size; judged as the clock now does, no tick makes more than [`GROUND_LOOKS`] and one
/// place's own, the answers come within twenty ticks (a second), and they are the same: the same places not offered, as
/// a world opened again works out.
#[test]
// The test times its own ticks to print what they cost; nothing it asserts reads the time.
#[allow(clippy::disallowed_methods)]
fn two_hundred_places_without_ground_are_judged_a_bounded_number_a_tick() {
    let mut w = pen();
    let places = w.slots.every_place().count();
    assert_eq!(places, 200);

    // As on main: every place in the first tick.
    let started = std::time::Instant::now();
    w.judge_tick(&BTreeSet::new(), true, u32::MAX);
    let unbounded = (w.due.spent(), started.elapsed());
    assert!(w.due.is_empty());
    let all_at_once = none(&w);
    assert_eq!(all_at_once.len(), 200, "nobody can stand at any");
    // One lookup for each size the world has a walk map for, at each place.
    assert!(unbounded.0 >= 200, "{unbounded:?}");

    // Bounded: the same answers, at most a second later.
    for p in w.slots.every_place().cloned().collect::<Vec<_>>() {
        w.slots.set_ground(p.thing, p.place.slot, true);
    }
    let (mut ticks, mut most, mut slowest) = (0, 0, std::time::Duration::ZERO);
    let mut every = true;
    while every || !w.due.is_empty() {
        let started = std::time::Instant::now();
        w.judge_tick(&BTreeSet::new(), std::mem::take(&mut every), GROUND_LOOKS);
        slowest = slowest.max(started.elapsed());
        most = most.max(w.due.spent());
        ticks += 1;
    }
    eprintln!(
        "200 places without ground: all in one tick {} looks, {:?}; bounded {ticks} ticks, at most {most} looks, \
         slowest {slowest:?}",
        unbounded.0, unbounded.1
    );
    let sizes = replica::kinds::sizes::Size::ALL.len() as u32;
    assert!(most <= GROUND_LOOKS + sizes, "{most}");
    assert!(ticks <= 20, "{ticks} ticks");
    assert_eq!(none(&w), all_at_once, "the same answers");
    assert_eq!(none(&w.opened_again()), all_at_once, "as a start works out");
}

/// A thing that moves on a course is offered as its course offers it, and its places are never looked at (#8871): before,
/// each was looked at and the answer thrown away.
#[test]
fn a_thing_on_a_course_is_not_looked_at() {
    use sim::courses::punts::moorings;
    let mut things = alcove(940);
    things.push(table([0, 990], 0));
    let mut w = World::new(&things);
    assert_eq!(w.offered(), [2, 3, 4]);
    let m = 1_000_000;
    let pond = sim::ground::Water {
        place: Id::new(Scope([0x36; 16]), 1).unwrap(),
        ring: vec![[0, 0], [40 * m, 0], [40 * m, 12 * m], [0, 12 * m]],
        line: Vec::new(),
        width: 0,
        level: m,
    };
    let course = moorings(&[pond], None, |_| true).remove(0).course;
    let home = course.stations[0].at;
    let it = w.id("it");
    w.slots.moving(it, &course, home).unwrap();
    assert_eq!(
        w.judge_tick(&BTreeSet::new(), true, GROUND_LOOKS),
        BTreeSet::from([it])
    );
    assert_eq!(w.due.spent(), 0, "no look");
    assert_eq!(w.offered(), [1, 2, 3, 4]);
}

/// No place waits for good (#8871): a place keeps its turn however often it, or others, are put in again, so each is
/// answered within the ticks its turn takes, at least one place a tick. Here ten tables are moved every tick, their 40
/// places put in again each time, more than a tick judges, while the other 160 wait their turn behind the first judging
/// of all 200: every place is still answered within the ticks the 200 took with nothing moving, and then holds its
/// answer.
#[test]
fn a_place_keeps_its_turn_while_others_come_and_go() {
    let mut quiet = pen();
    quiet.judge_tick(&BTreeSet::new(), true, GROUND_LOOKS);
    let mut ticks = 1;
    while !quiet.due.is_empty() {
        quiet.judge_tick(&BTreeSet::new(), false, GROUND_LOOKS);
        ticks += 1;
    }
    let answered = none(&quiet);
    assert_eq!(answered.len(), 200);

    let mut w = pen();
    // More places put in again each tick than a tick judges: a place that lost its turn when put in again would wait for
    // good behind them.
    let busy: BTreeSet<Id> = (0..10).map(|i| w.id(&format!("t0{i}"))).collect();
    w.judge_tick(&BTreeSet::new(), true, GROUND_LOOKS);
    for _ in 1..ticks {
        w.judge_tick(&busy, false, GROUND_LOOKS);
    }
    assert_eq!(
        none(&w),
        answered,
        "every place answered within {ticks} ticks"
    );
    for _ in 0..ticks {
        w.judge_tick(&busy, false, GROUND_LOOKS);
        assert_eq!(none(&w), answered);
    }
}

/// Every `souls-entry/1` file under `dir`: its kind, its text and the text read.
fn entries_in(dir: &std::path::Path, out: &mut Vec<(String, String, Json)>) {
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            entries_in(&p, out);
        } else if p.extension().is_some_and(|x| x == "json") {
            let text = std::fs::read_to_string(&p).unwrap();
            let Ok(v) = json::parse(&text) else { continue };
            if v.get("format").and_then(Json::str) == Some("souls-entry/1")
                && let Some(k) = v.get("kind").and_then(Json::str)
            {
                out.push((k.to_owned(), text, v.clone()));
            }
        }
    }
}

/// The cost on the clock's thread in Eden 2026 (#8871), as a served world starts it: its facts through the courses
/// step with the library's entries (`content/kinds`), a walk map for every body size, its places registered and the
/// things on a course set moving. Two measures, release build, one thread:
///
/// - **The first tick.** As on main: every place looked at in one tick, a thing on a course too. Now: tick after tick
///   until none waits, each tick's time and lookups.
/// - **Moves.** 25 things with places and 25 without, each moved 100 mm and back by one part, followed and judged as
///   the clock does: the time of each tick until none waits, and how many ticks that took.
///
/// Rides that run their seats with a cabin are not set running here (a served world reads them from its seed): their
/// places are looked at as any, so this counts more than a served world would.
///
/// `EDEN_FACTS=<file> cargo test -p worldd --release --lib eden_judging -- --ignored --nocapture` from `v2/`; the file
/// is Eden's export with its map (`node v2/tools/import-eden/export/export.ts --map content/worlds/eden/map.json`).
#[test]
#[ignore = "a measure: needs the generated Eden 2026 facts file"]
#[allow(clippy::disallowed_methods)]
fn eden_judging_cost_a_tick() {
    use crate::places::ground_at;
    use std::time::{Duration, Instant};
    let path = std::env::var("EDEN_FACTS").unwrap_or_else(|_| {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../.local/import-eden/eden-2026.facts.json"
        )
        .into()
    });
    let text = std::fs::read_to_string(&path).expect("Eden's facts");
    let mut found = Vec::new();
    entries_in(
        std::path::Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../content/kinds"
        )),
        &mut found,
    );
    let kinds: Vec<(String, Json)> = found
        .iter()
        .map(|(k, _, v)| (k.clone(), v.clone()))
        .collect();
    let texts: Vec<(String, String)> = found
        .iter()
        .map(|(k, t, _)| (k.clone(), t.clone()))
        .collect();
    let prepared = crate::courses::facts(&text, &kinds, |_| {}).expect("the courses step");
    let im = import_eden::load_with(&prepared, &texts).expect("Eden loads");
    let ids: BTreeMap<String, Id> = im.nodes.iter().map(|(n, i)| (n.clone(), *i)).collect();
    let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
    let doors = sim::links::Doors::new(header, im.rules, im.tree.to_state().next);
    let mut town = Town::new(im.tree, im.nodes["ground"], doors).unwrap();
    let standard = replica::kinds::sizes::Size::Standard;
    let others = replica::kinds::sizes::Size::ALL
        .into_iter()
        .filter(|s| *s != standard);
    town.prepare_classes(others).unwrap();
    town.set_entry(Vec3::ZERO);
    let mut slots = Slots::new();
    for p in crate::places::register(&mut town, &kinds).0 {
        slots.add(p).unwrap();
    }
    let ground = town.ground;
    let mut on_ground = Vec::new();
    for &c in town
        .tree
        .children(town.tree.handle(ground).unwrap())
        .unwrap_or(&[])
    {
        let n = town.tree.node(c).unwrap();
        on_ground.push(n.id());
        let course = n.fields().get(&replica::schedule::F_COURSE);
        if let Some(course) = course.and_then(replica::schedule::course::Course::read) {
            let home = course.stations.first().map_or(Vec3::ZERO, |s| s.at);
            slots.moving(n.id(), &course, home).unwrap();
        }
    }
    let mut w = World {
        town,
        slots,
        c: Controller::new(),
        entries: Json::Obj(kinds.clone()),
        kinds,
        ids,
        due: GroundDue::default(),
        asked: BTreeSet::new(),
        tick: 0,
    };
    // Every place as it is registered and offered, in one sum: the same world judged the same way gives the same sum,
    // so a change to what judging costs can be shown to change none of its answers (#8943).
    let sum = |w: &World| {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for p in w.slots.every_place() {
            format!("{p:?} {}", w.slots.no_ground(p.thing, p.place.slot)).hash(&mut h);
        }
        h.finish()
    };
    eprintln!("eden places as registered: sum {:016x}", sum(&w));
    let every: Vec<PlaceAt> = w.slots.every_place().cloned().collect();
    let on_course = every.iter().filter(|p| w.slots.moves(p.thing)).count();
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;

    // The first tick as on main: every place looked at, those on a course too.
    let started = Instant::now();
    let nothing = every
        .iter()
        .filter(|p| ground_at(&mut w.town, p) == crate::places::Ground::Nothing)
        .count();
    let main_first = started.elapsed();

    // Now: tick after tick until none waits.
    let (mut ticks, mut slowest, mut most, mut all) = (0, Duration::ZERO, 0, Duration::ZERO);
    let mut first = true;
    while first || !w.due.is_empty() {
        let (_, took) = w.judge_timed(&BTreeSet::new(), std::mem::take(&mut first), GROUND_LOOKS);
        (slowest, all, most, ticks) = (
            slowest.max(took),
            all + took,
            most.max(w.due.spent()),
            ticks + 1,
        );
    }
    eprintln!(
        "eden first tick: {} places ({on_course} on a course, {nothing} without ground for any size); as on main \
         {:.1} ms in one tick; now {ticks} ticks ({:.2} s of world time), at most {most} lookups and {:.2} ms in a \
         tick, {:.1} ms in all",
        every.len(),
        ms(main_first),
        f64::from(ticks) * 0.05,
        ms(slowest),
        ms(all)
    );
    eprintln!("eden places after the first judging: sum {:016x}", sum(&w));
    // No tick past its bound but by the last place's own lookups, one for each size.
    let sizes = replica::kinds::sizes::Size::ALL.len() as u32;
    assert!(most <= GROUND_LOOKS + sizes, "{most}");

    // Moves: 25 things with places and 25 without, spread over the ground's children, 100 mm and back.
    let with: BTreeSet<Id> = w.slots.every_place().map(|p| p.thing).collect();
    let pick = |has: bool| -> Vec<Id> {
        let of: Vec<Id> = on_ground
            .iter()
            .copied()
            .filter(|t| with.contains(t) == has && !w.slots.moves(*t))
            .collect();
        let step = (of.len() / 25).max(1);
        of.into_iter().step_by(step).take(25).collect()
    };
    for (label, things) in [("with places", pick(true)), ("without places", pick(false))] {
        let (mut firsts, mut slowest, mut most_ticks, mut most) =
            (Vec::new(), Duration::ZERO, 0, 0);
        for thing in &things {
            for dx in [100_000, -100_000] {
                if w.install_at(*thing, |p| Vec3::new(p.x + dx, p.y, p.z))
                    .is_err()
                {
                    continue;
                }
                let moved = BTreeSet::from([*thing]);
                let tree = w.town.tree.frozen();
                let again = follow(&mut w.slots, &mut w.town, &w.c, &tree, &w.entries, &moved);
                // Following it is as on main; judging is what this bounds, timed alone.
                let (_, took) = w.judge_timed(&again, false, GROUND_LOOKS);
                firsts.push(took);
                (slowest, most) = (slowest.max(took), most.max(w.due.spent()));
                let mut n = 1;
                while !w.due.is_empty() {
                    let (_, took) = w.judge_timed(&BTreeSet::new(), false, GROUND_LOOKS);
                    (slowest, most, n) = (slowest.max(took), most.max(w.due.spent()), n + 1);
                }
                most_ticks = most_ticks.max(n);
            }
        }
        firsts.sort();
        let median = firsts.get(firsts.len() / 2).copied().unwrap_or_default();
        eprintln!(
            "eden moves, {label}: {} moves; judging in the move's tick median {:.3} ms; judging in any tick at most \
             {:.2} ms and {most} lookups; at most {most_ticks} ticks until none waits",
            firsts.len(),
            ms(median),
            ms(slowest)
        );
        eprintln!("eden places after the moves {label}: sum {:016x}", sum(&w));
    }
}

/// A thing read again whole never holds the front (#8871, from the read of PR 8894): a bench shut in by a crate, with
/// ground cut beside it every tick (the crate moved a little and back), has its places read again each time a cut puts
/// it due; the places its read again puts at the front are judged as they are, and a cut while they wait there puts them
/// at the back once judged. Before, each such cut read the bench again from the front every tick, and with few lookups a
/// tick the places behind it waited for good. Here 80 places of 20 tables out in the open wait behind it, each wrongly
/// marked as having no ground, with 4 lookups a tick: every one is answered within 80 ticks, at least one a tick.
#[test]
fn a_thing_read_again_every_tick_does_not_hold_the_front() {
    let mut things = alcove(900);
    things.push(bench([0, 450], 0));
    things.push(wall("crate", [0, 1_700], [800, 900]));
    for i in 0..20_i64 {
        let name: &'static str = Box::leak(format!("b{i:02}").into_boxed_str());
        things.push(table_named(name, apart(i), 0));
    }
    let mut w = World::new(&things);
    let it = w.id("it");
    assert_eq!(w.offered(), [0_u64; 0], "shut in");
    let open: Vec<(Id, u64)> = w
        .slots
        .every_place()
        .filter(|p| p.thing != it)
        .map(|p| (p.thing, p.place.slot))
        .collect();
    assert_eq!(open.len(), 80);
    for (t, s) in &open {
        w.slots.set_ground(*t, *s, false);
    }
    let wrong = |w: &World| {
        open.iter()
            .filter(|(t, s)| w.slots.no_ground(*t, *s))
            .count()
    };
    // The bench due first, by a cut beside it; all of them behind it.
    w.install("crate", [0, 1_650]);
    w.judge_tick(&BTreeSet::new(), false, 0);
    assert!(!w.due.is_empty());
    for (t, _) in &open {
        let keys: Vec<u64> = w.slots.places_of(*t).map(|p| p.place.slot).collect();
        for s in keys {
            w.due.add((*t, s), false, false);
        }
    }
    let mut ticks = 0;
    while wrong(&w) > 0 {
        assert!(ticks < 80, "{} still wrong after {ticks} ticks", wrong(&w));
        let z = if ticks % 2 == 0 { 1_700 } else { 1_650 };
        w.install("crate", [0, z]);
        w.judge_tick(&BTreeSet::new(), false, 4);
        ticks += 1;
    }
    assert_eq!(w.offered(), [0_u64; 0], "still shut in");
}

/// #8933: a place of a thing asked for does not wait its turn. A bench shut in by a crate is judged so; 80 places of 20
/// tables out in the open are due before it, as at a start, with 4 lookups a tick. Then the crate is taken away: the
/// ground before the bench is cut again and the bench is due at the back. While it waits it still says nobody can stand
/// there, with a way out that is no longer true. Once an intent names the bench, the same tick reads its places again
/// and judges them, as their turn would have: both are offered, from where a start reads them. And the other way: the
/// crate is set down before it again, the bench waits behind the tables once more still offered, and asked for it is
/// told that nobody can stand there.
#[test]
fn a_place_of_a_thing_asked_for_does_not_wait_its_turn() {
    let mut things = alcove(900);
    things.push(bench([0, 450], 0));
    things.push(wall("crate", [0, 1_700], [800, 900]));
    for i in 0..20_i64 {
        let name: &'static str = Box::leak(format!("b{i:02}").into_boxed_str());
        things.push(table_named(name, apart(i), 0));
    }
    let mut w = World::new(&things);
    let it = w.id("it");
    assert_eq!(w.offered(), [0_u64; 0], "shut in");
    let open: Vec<(Id, u64)> = w
        .slots
        .every_place()
        .filter(|p| p.thing != it)
        .map(|p| (p.thing, p.place.slot))
        .collect();
    assert_eq!(open.len(), 80);
    let none = BTreeSet::new();
    for (case, to, stale, truly) in [
        ("the crate taken away", [0, 9_000], vec![], vec![1, 2]),
        (
            "the crate set down before it",
            [0, 1_700],
            vec![1, 2],
            vec![],
        ),
    ] {
        // The tables' places are due first, as at a start; then the ground by the bench changes.
        for (t, s) in &open {
            w.due.add((*t, *s), false, true);
        }
        w.install("crate", to);
        w.judge_tick(&none, false, 4);
        assert!(w.due.waits(it), "{case}: the bench waits its turn");
        assert_eq!(w.offered(), stale, "{case}: while it waits, its old answer");
        // Nobody asks for it: it goes on waiting.
        w.judge_tick(&none, false, 4);
        assert!(w.due.waits(it) && w.offered() == stale, "{case}: not asked");
        // An intent names it: judged in that tick, whatever the tick has left.
        w.asked = BTreeSet::from([it]);
        let again = w.judge_tick(&none, false, 4);
        w.asked.clear();
        println!(
            "#8933: {case}: asked for, the bench offers {:?} (it waited with {stale:?}); {} lookups that tick",
            w.offered(),
            w.due.spent()
        );
        assert_eq!(again, BTreeSet::from([it]), "{case}: its answer changed");
        assert!(!w.due.waits(it), "{case}: it waits no more");
        assert_eq!(w.offered(), truly, "{case}: the true answer");
        assert_eq!(
            w.slots.ground_refused(nobody(), it, None).is_some(),
            truly.is_empty(),
            "{case}: refused only where nobody can stand"
        );
        assert!(
            !w.due.is_empty(),
            "{case}: the others still wait their turn"
        );
        // The rest are judged in their turn, and the world is as a start reads it.
        w.judge(&none, false);
        as_a_start_reads(&w);
    }
}

/// #9009: a burst of intents asks for 82 places at once, as at a world's start, every one waiting its turn: a bench shut
/// in by a crate and 20 tables out in the open. The tick gives the tick's own share of lookups to none of them (0) and
/// judges what is asked up to [`ASKED_LOOKS`] (the last judged going past it by its own looks), never all at once. Each
/// place asked for past that is neither offered nor refused on its old answer: it is refused `place-judging`, with the
/// way on. Asked again tick after tick, each is judged within a few ticks, and the world is then as a start reads it.
#[test]
fn a_burst_of_places_asked_for_is_judged_a_share_a_tick_and_the_rest_told_to_ask_again() {
    let mut things = alcove(900);
    things.push(bench([0, 450], 0));
    things.push(wall("crate", [0, 1_700], [800, 900]));
    for i in 0..20_i64 {
        let name: &'static str = Box::leak(format!("b{i:02}").into_boxed_str());
        things.push(table_named(name, apart(i), 0));
    }
    let mut w = World::new(&things);
    let keys: Vec<(Id, u64)> = w
        .slots
        .every_place()
        .map(|p| (p.thing, p.place.slot))
        .collect();
    assert_eq!(keys.len(), 82, "80 tables' places and the bench's two");
    let asked: BTreeSet<Id> = keys.iter().map(|k| k.0).collect();
    // As at a start: every place waits its turn.
    for k in &keys {
        w.due.add(*k, false, true);
    }
    let sizes = replica::kinds::sizes::Size::ALL.len() as u32;
    let none = BTreeSet::new();
    let mut was_marked: BTreeSet<(Id, u64)> = BTreeSet::new();
    let mut ticks = 0;
    loop {
        w.asked = asked.clone();
        w.judge_tick(&none, false, 0);
        w.asked.clear();
        ticks += 1;
        let spent = w.due.spent();
        let waiting: Vec<&(Id, u64)> = keys.iter().filter(|(t, _)| w.due.waits(*t)).collect();
        let marked: Vec<&(Id, u64)> = keys
            .iter()
            .filter(|(t, s)| w.slots.judging(*t, *s))
            .collect();
        println!(
            "#9009: tick {ticks}: {spent} lookups for places asked for; {} things wait, {} places told to ask again",
            asked.iter().filter(|t| w.due.waits(**t)).count(),
            marked.len()
        );
        // Every place asked for that still waits is told to ask again, and past the share some do.
        let waits: Vec<(Id, u64)> = asked.iter().flat_map(|t| w.due.waiting_of(*t)).collect();
        assert!(
            waits.iter().all(|(t, s)| w.slots.judging(*t, *s)),
            "tick {ticks}: every place asked for that waits is marked"
        );
        if ticks <= 2 {
            assert!(!marked.is_empty(), "tick {ticks}: some wait past the share");
        }
        assert!(
            spent <= ASKED_LOOKS + sizes,
            "tick {ticks}: {spent} lookups"
        );
        assert!(spent > 0, "tick {ticks}: some judged");
        for (t, s) in &marked {
            assert!(
                w.due.waits(*t),
                "only a place that waits is told to ask again"
            );
            assert!(
                w.slots.free_places(*t, *s).is_empty(),
                "not offered while it waits"
            );
            let why = w
                .slots
                .ground_refused(nobody(), *t, Some(*s))
                .expect("refused");
            assert_eq!(why.name, PLACE_JUDGING);
            assert!(why.detail.contains("next: ask again"), "{}", why.detail);
        }
        // A mark set or lifted is a seat change: a queue for its thing is woken when it is judged.
        let now: BTreeSet<(Id, u64)> = marked.iter().map(|k| **k).collect();
        let woken: BTreeSet<Id> = w.slots.changes().into_iter().collect();
        for (t, _) in now.symmetric_difference(&was_marked) {
            assert!(
                woken.contains(t),
                "tick {ticks}: a mark changed, its thing woken"
            );
        }
        was_marked = now;
        if waiting.is_empty() {
            assert!(marked.is_empty(), "none told to ask again once judged");
            break;
        }
        assert!(ticks < 40, "each is judged within a few ticks");
    }
    assert!(ticks > 1, "a burst is spread over ticks: {ticks}");
    for (t, s) in &keys {
        let why = w.slots.ground_refused(nobody(), *t, Some(*s));
        assert!(
            why.as_ref().is_none_or(|r| r.name == PLACE_NO_GROUND),
            "{why:?}"
        );
    }
    assert_eq!(w.offered(), [0_u64; 0], "the bench still shut in");
    as_a_start_reads(&w);
}

/// #9046: places asked for every tick never hold the queue still. A bench shut in by a crate; the crate is taken away,
/// so the bench is due at the front of the queue to have its places read again whole (8 lookups and one for each of its
/// two places). Every tick four tables out in the open are asked for (their 16 places, 16 lookups: all the tick's), as
/// edits tick after tick ask: before, the read again was put back for the next tick each time (16 spent and 10 more
/// past the tick's 16), and with the tick's lookups all spent the queue was not turned at all; the bench waited for
/// good. Now the queue's first place of the tick is judged whatever was asked before it: the bench is read again in
/// the first tick, its places judged at the front of the next, and offered from where a start reads it.
#[test]
fn places_asked_for_every_tick_do_not_hold_a_read_again_at_the_front() {
    let mut things = alcove(900);
    things.push(bench([0, 450], 0));
    things.push(wall("crate", [0, 1_700], [800, 900]));
    for i in 0..20_i64 {
        let name: &'static str = Box::leak(format!("b{i:02}").into_boxed_str());
        things.push(table_named(name, apart(i), 0));
    }
    let mut w = World::new(&things);
    let it = w.id("it");
    assert_eq!(w.offered(), [0_u64; 0], "shut in");
    let tables: BTreeSet<Id> = ["b00", "b01", "b02", "b03"].map(|t| w.id(t)).into();
    let none = BTreeSet::new();
    w.install("crate", [0, 9_000]);
    let mut ticks = 0;
    loop {
        // The four tables moved again: their places due, and asked for.
        for t in &tables {
            let keys: Vec<u64> = w.slots.places_of(*t).map(|p| p.place.slot).collect();
            for s in keys {
                w.due.add((*t, s), false, false);
            }
        }
        w.asked = tables.clone();
        w.judge_tick(&none, false, GROUND_LOOKS);
        w.asked.clear();
        ticks += 1;
        println!(
            "#9046: tick {ticks}: {} lookups; the bench waits: {}",
            w.due.spent(),
            w.due.waits(it)
        );
        if !w.due.waits(it) {
            break;
        }
        assert!(
            ticks < 5,
            "the bench is judged though tables are asked for every tick"
        );
    }
    assert_eq!(
        ticks, 2,
        "read again in the first tick, its places judged in the next"
    );
    assert_eq!(w.offered(), [1, 2], "offered, as a start reads it");
    w.judge(&none, false);
    as_a_start_reads(&w);
}

/// R2's reading aids, never to be committed: a wall put between a standing table's side and the ground it is taken from.
#[test]
fn r2_a_wall_put_between_a_seat_and_its_ground() {
    for thick in [100, 200] {
        for gap in [0, 100, 200, 300, 400] {
            let things = [
                wall("thin", [0, -9_000], [4_000, thick / 2]),
                table([0, 840 + gap], 0),
            ];
            let mut w = World::new(&things);
            let it = w.id("it");
            let show = |w: &World, what: &str| {
                let p = w.slots.places_of(it).find(|p| p.place.slot == 1).cloned().unwrap();
                let s = p.stand().unwrap();
                eprintln!(
                    "R2W thick {thick} gap {gap} {what}: offered {:?}, side 1's seat z {} mm, stand ({}, {}) mm{}",
                    w.offered(), p.point.z / 1000, s.x / 1000, s.z / 1000,
                    if s.z < -thick * 500 - 1 { "  BEYOND A WALL AT 0" } else { "" }
                );
            };
            show(&w, "wall far off     ");
            w.put("thin", [0, -thick / 2]);
            show(&w, "wall put there   ");
            show(&w.opened_again(), "then opened again");
            w.put("thin", [0, -9_000]);
            show(&w, "wall away again  ");
        }
    }
}

#[test]
#[ignore = "R2's list"]
fn r2_eden_list() {
    use std::sync::Arc;
    let text = std::fs::read_to_string(std::env::var("EDEN_FACTS").unwrap()).unwrap();
    let mut found = Vec::new();
    entries_in(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds")), &mut found);
    let kinds: Vec<(String, Json)> = found.iter().map(|(k, _, v)| (k.clone(), v.clone())).collect();
    let texts: Vec<(String, String)> = found.iter().map(|(k, t, _)| (k.clone(), t.clone())).collect();
    let prepared = crate::courses::facts(&text, &kinds, |_| {}).expect("the courses step");
    let im = import_eden::load_with(&prepared, &texts).expect("Eden loads");
    let names: BTreeMap<Id, String> = im.nodes.iter().map(|(n, i)| (*i, n.clone())).collect();
    let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
    let doors = sim::links::Doors::new(header, im.rules, im.tree.to_state().next);
    let mut town = Town::new(im.tree, im.nodes["ground"], doors).unwrap();
    let standard = replica::kinds::sizes::Size::Standard;
    town.prepare_classes(replica::kinds::sizes::Size::ALL.into_iter().filter(|s| *s != standard)).unwrap();
    town.set_entry(Vec3::ZERO);
    let places = crate::places::register(&mut town, &kinds).0;
    let offered: Vec<bool> = places.iter()
        .map(|p| crate::places::ground_at(&mut town, p) != crate::places::Ground::Nothing).collect();
    let rises: Vec<bool> = {
        let split = town.split(1);
        let shared = split.shared;
        use sim::mover::Floors;
        let build = replica::kinds::sizes::Build::STANDARD;
        places.iter().map(|p| {
            let Some(floor) = shared.for_build(build).and_then(|f| f.get(&p.floor)) else { return true };
            let around = Arc::new(sim::slots::Around {
                own: crate::places::footprint(shared.tree, p.thing, p.floor),
                places: places.iter().filter(|o| o.thing == p.thing).cloned().collect(),
            });
            sim::slots::rises_out(&shared, floor, p, 0, sim::controller::Stance::Sit, p.thing, build, false, around)
                .unwrap_or(false)
        }).collect()
    };
    let view = town.view();
    let tree = view.tree;
    let under = |thing: Id, top: Id| tree.handle(thing).zip(tree.handle(top))
        .and_then(|(h, f)| sim::ground::scene::solids_under(tree, h, f).ok()).unwrap_or_default();
    // Raw boxes, never grown: does the step from `a` to `b` meet one (sampled every 10 mm), and is `b` in it.
    let within = |s: &sim::ground::scene::Solid, p: [i64; 2]| {
        let (mut l, mut r) = (true, true);
        for i in 0..4 {
            let (a, b) = (s.ring[i], s.ring[(i + 1) % 4]);
            let c = i128::from(b[0] - a[0]) * i128::from(p[1] - a[1]) - i128::from(b[1] - a[1]) * i128::from(p[0] - a[0]);
            l &= c >= 0;
            r &= c <= 0;
        }
        l || r
    };
    let mut cache: BTreeMap<Id, Vec<sim::ground::scene::Solid>> = BTreeMap::new();
    for (i, p) in places.iter().enumerate() {
        let top = view.buildings().iter().find(|b| b.floors.contains_key(&p.floor)).map_or(p.floor, |b| b.thing);
        let floor_y = p.point.y - p.place.height;
        let own = under(p.thing, top);
        let all = cache.entry(top).or_insert_with(|| under(top, top));
        let near: Vec<_> = all.iter().filter(|s| {
            s.y1 > floor_y + 220_000 && s.y0 < floor_y + 1_750_000
                && s.ring.iter().map(|c| c[0]).min().unwrap() < p.point.x + 2_500_000
                && s.ring.iter().map(|c| c[0]).max().unwrap() > p.point.x - 2_500_000
                && s.ring.iter().map(|c| c[1]).min().unwrap() < p.point.z + 2_500_000
                && s.ring.iter().map(|c| c[1]).max().unwrap() > p.point.z - 2_500_000
                && !own.iter().any(|o| o.ring == s.ring && o.y0 == s.y0 && o.y1 == s.y1)
        }).cloned().collect();
        let to = [p.point.x, p.point.z];
        // The first box met on the way from `a`, stopping at the thing's own; boxes the seat lies in are passed.
        let met = |a: [i64; 2]| {
            let n = ((((a[0] - to[0]) as f64).hypot((a[1] - to[1]) as f64)) / 10_000.0).ceil().max(1.0) as i64;
            for k in 0..=n {
                let at = [a[0] + (to[0] - a[0]) * k / n, a[1] + (to[1] - a[1]) * k / n];
                if own.iter().any(|s| within(s, at)) { return None; }
                if let Some(j) = near.iter().position(|s| within(s, at) && !within(s, to)) { return Some(j); }
            }
            None
        };
        let stand = p.stand().unwrap();
        let kind = tree.handle(p.thing).and_then(|h| tree.node(h)).map(|n| n.kind().as_str().split('@').next().unwrap().to_owned()).unwrap();
        let key = format!("{} {} {kind}", names.get(&p.thing).cloned().unwrap_or_default(), p.place.slot);
        eprintln!(
            "R2P|{key}|seat {},{}|stand {},{}|{} mm|offered {}|rises {}|met {}",
            to[0] / 1000, to[1] / 1000, stand.x / 1000, stand.z / 1000,
            sim::spots::flat(stand, p.point) / 1000, offered[i], rises[i],
            met([stand.x, stand.z]).map_or("nothing".into(), |j| format!("{:?} y {}..{}", near[j].ring.map(|c| c.map(|v| v / 1000)), (near[j].y0 - floor_y) / 1000, (near[j].y1 - floor_y) / 1000)),
        );
        if !offered[i] {
            // Every standable point round it on a 50 mm grid, with whether the raw step is clear.
            let (mut clear, mut stands) = (Vec::new(), 0);
            for a in -32..=32_i64 { for b in -32..=32_i64 {
                let q = Vec3::new(p.point.x + a * 50_000, floor_y, p.point.z + b * 50_000);
                let Some(q) = view.stand_near(p.floor, q, 1, None) else { continue };
                stands += 1;
                if met([q.x, q.z]).is_none() {
                    clear.push((sim::spots::flat(q, p.point) / 1000, view.in_passage(p.floor, q), view.sealed(p.floor, q), q.x / 1000, q.z / 1000));
                }
            } }
            clear.sort();
            eprintln!("R2N|{key}|{stands} standable within 1.6 m; raw step clear from {}: nearest {:?}; nearest out of a passage {:?}",
                clear.len(), clear.first(), clear.iter().find(|c| !c.1));
        }
    }
}
