//! #10384: what an undo or a creator's edit files for a thing's places is what a start would file: every shipped kind
//! that has places (`content/kinds`, as they are), on open ground, hard by a wall, on the water by the shore and far out.
//! Before, the place of a boat further from the shore than a walk's reach was filed with the stand point of its entry, on
//! the water, and nobody could board it until the world started again.

use super::super::Projection;
use super::*;
use replica::apply::Replica;
use replica::edit::Ref;
use replica::encode::Name;
use replica::pose::Support;
use sim::courses::rides::SeatRun;

/// Flat ground from -32 to 32 m, a pond 1.5 m deep from 8 to 28 m east, and a wall 4 m wide, its west face at -4 m.
fn flat(kinds: &[(String, Json)], things: &[String]) -> String {
    flat_over(kinds, things, [-2..2, -2..2])
}

/// [`flat`], the ground over these tiles of 16 m, x and z.
fn flat_over(
    kinds: &[(String, Json)],
    things: &[String],
    [xs, zs]: [std::ops::Range<i64>; 2],
) -> String {
    let zeros = |n: usize| "A".repeat(n / 3 * 4) + ["", "AA==", "AAA="][n % 3];
    let (heights, classes) = (zeros(17 * 17 * 4), zeros(256));
    let tiles: Vec<String> = zs
        .flat_map(|z| xs.clone().map(move |x| (x, z)))
        .map(|(x, z)| {
            format!(r#"{{"tx":{x},"tz":{z},"heights":"{heights}","classes":"{classes}"}}"#)
        })
        .collect();
    let mut rows = vec![
        r#"{"ref":"core-wall@1","hash":"HASH","name":"eden:wall","form":"point"}"#
            .replace("HASH", &"07".repeat(32)),
    ];
    rows.extend(kinds.iter().map(|(k, _)| kind_row(k)));
    let mut all = vec![thing_row(
        "wall",
        "eden:wall",
        -2_000,
        "[0,0,2000,8000,0,0,2000]",
    )];
    all.extend(things.iter().cloned());
    format!(
        r#"{{"format":"souls/import-eden/1","kinds":[{}],"things":[{}],"doors":[],"places":[{{"id":"w0.water",
        "of":"water","kind":"pond","name":"w0","level":1500,"polygon":[[8000,-20000],[28000,-20000],[28000,20000],
        [8000,20000]]}}],"bake":{{}},"byRef":{{}},"ground":{{"tileM":16,"tiles":[{}]}}}}"#,
        rows.join(","),
        all.join(","),
        tiles.join(",")
    )
}

fn plain_name(kind: &str) -> &str {
    kind.rsplit(':').next().unwrap()
}

pub(super) fn kind_row(kind: &str) -> String {
    let hash = replica::encode::to_hex(&replica::ids::sha256(kind.as_bytes()));
    let name = plain_name(kind);
    format!(r#"{{"ref":"core-{name}@1","hash":"{hash}","name":"{kind}","form":"point"}}"#)
}

fn thing_row(id: &str, kind: &str, x: i64, solids: &str) -> String {
    let name = plain_name(kind);
    format!(
        r#"{{"id":"{id}","def":"core-{name}@1","ref":"core-{name}@1","parent":null,"pose":[{x},0,0,0],
        "world":[{x},0,0,0],"scale_ppm":1000000,"name":"{id}","entry":"{kind}","solids":[{solids}]}}"#
    )
}

/// The shipped kinds that have places for a body.
fn with_places() -> Vec<(String, Json)> {
    let mut found = Vec::new();
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds");
    entries_in(std::path::Path::new(root), &mut found);
    let body = |v: &Json| v.get("admits").and_then(Json::str) == Some("body");
    let has = |v: &Json| {
        (v.get("slots").and_then(Json::obj)).is_some_and(|s| s.iter().any(|(_, v)| body(v)))
    };
    let of = found.into_iter().map(|(k, _, v)| (k, v));
    of.filter(|(_, v)| has(v)).collect()
}

/// How wide and long an entry's thing is, mm.
pub(super) fn size(entry: &Json) -> [i64; 3] {
    let of = entry.get("geometry").and_then(|g| g.get("bounds_mm"));
    let at = |i: usize| match of.and_then(Json::arr).and_then(|b| b.get(i)) {
        Some(Json::Int(n)) => i64::try_from(*n).unwrap(),
        _ => 1_000,
    };
    [at(0), at(1), at(2)]
}

/// A world, the replica its edits are written on, and a thing of each kind to place: its kind and its fields.
pub(super) struct Field {
    pub(super) w: World,
    copy: Replica,
    things: BTreeMap<String, (Name, BTreeMap<u64, Value>)>,
}

impl Field {
    /// The world of `text`, whose kinds are among `kinds`.
    pub(super) fn of(text: &str, kinds: Vec<(String, Json)>) -> Field {
        // Each kind's thing as the facts give it: one box, for those up to 6 m.
        let rows: Vec<String> = kinds
            .iter()
            .map(|(k, v)| {
                let [x, y, z] = size(v);
                let solids = format!("[0,0,{},{},0,0,{y}]", x / 2, z / 2);
                thing_row(k, k, 0, if x.max(z) > 6_000 { "" } else { &solids })
            })
            .collect();
        let all = import_eden::load(&flat(&kinds, &rows)).expect("the kinds' things load");
        let thing = |k: &String| {
            let n = all
                .tree
                .node(all.tree.handle(all.nodes[k.as_str()]).unwrap())
                .unwrap();
            (k.clone(), (n.kind().clone(), n.fields().clone()))
        };
        let things = kinds.iter().map(|(k, _)| thing(k)).collect();
        let im = import_eden::load(text).expect("the world loads");
        let ids = im.nodes.iter().map(|(n, i)| (n.clone(), *i)).collect();
        let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
        let next = im.tree.to_state().next;
        let copy = Replica::restored(header.clone(), im.tree.frozen(), next);
        let doors = sim::links::Doors::new(header, im.rules, next);
        let town = Town::new(im.tree, im.nodes["ground"], doors).unwrap();
        Field {
            w: World::open(town, kinds, ids),
            copy,
            things,
        }
    }

    pub(super) fn create(&self, node: Id, kind: &str, on: Id, [x, z]: [i64; 2]) -> (Id, Change) {
        let (kind, fields) = self.things[kind].clone();
        let change = Change::Create {
            node,
            kind,
            pose: pose(on, [x, z]),
            audience: Audience::Everyone,
            fields,
        };
        (on, change)
    }

    /// The part an undo that writes `changes` is, and the ground it leaves.
    pub(super) fn part(&self, changes: Vec<(Id, Change)>) -> (Part, sim::walk::town::Rebuilt) {
        let id = |n: u64| Id::new(Scope([0x7b; 16]), n).unwrap();
        let effect = |(node, change)| Effect {
            envelope: Envelope {
                sequence: 0,
                at: 0,
                cause: Cause::Intent(id(1)),
                actor: Actor::Creator(id(2)),
                audience: Audience::Everyone,
                node,
            },
            body: Body::Changes(vec![ChangeRec {
                change,
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        };
        let effects = changes.into_iter().map(effect).collect();
        let part = crate::undo::part_on(&self.copy, effects).expect("a part");
        let t = &self.w.town;
        let mut base = t.tree.frozen();
        let (header, versions, basis) = (t.doors.header.clone(), t.versions.clone(), t.basis());
        let cut = Town::rebuild_on(&mut base, &header, t.ground, &versions, &basis, &part);
        (part, cut.unwrap_or_else(|e| panic!("{e:?}")))
    }

    /// The part is written.
    pub(super) fn commits(&mut self, cut: sim::walk::town::Rebuilt, part: &Part) {
        self.copy.apply(part).unwrap();
        self.w.town.install(cut, part).unwrap();
    }

    /// The undo that writes `change`: checked, committed, installed, and what the clock does in that tick. What it
    /// filed for `thing` beside the book.
    fn writes(&mut self, thing: Id, change: (Id, Change)) -> Beside {
        let moved = matches!(change.1, Change::Reparent { .. });
        let (part, cut) = self.part(vec![change]);
        let mut read = Projection::of_undo(&self.copy, &part, &self.w.entries).unwrap();
        let entry = self.w.town.entry();
        read.stands_after(&self.w.town, &part, Some(&cut), entry, None, &|| true)
            .unwrap();
        self.commits(cut, &part);
        let mine = read.0.iter().find(|d| d.0 == Ref::Node(thing));
        let mine = mine.expect("the thing's own places");
        let (own, runs, trips) = (mine.2.clone(), show(mine.3.iter()), mine.4.clone());
        let w = &mut self.w;
        read.install(&mut w.slots, &BTreeMap::new(), Some(&mut w.town))
            .unwrap();
        let beside = (own, runs, trips, given(w.slots.courses_given(), thing));
        let mut judged = BTreeSet::from([thing]);
        if moved {
            let tree = w.town.tree.frozen();
            let (slots, town) = (&mut w.slots, &mut w.town);
            judged.extend(follow(
                slots,
                town,
                &w.c,
                &tree,
                &w.entries,
                (&BTreeSet::from([thing]), &BTreeSet::from([thing])),
            ));
        }
        w.judge(&judged, false);
        beside
    }

    /// The book of a start on the ground as it is now, judged as its first tick does, and what it files for `thing`
    /// beside it.
    fn started(&mut self, thing: Id) -> (Slots, Beside) {
        let w = &mut self.w;
        let places = crate::places::register(&mut w.town, &w.kinds).0;
        let runs = crate::places::runs(&w.town, &w.kinds, &places);
        let to_go = crate::places::rides_given(&w.town, &w.kinds);
        let trips = crate::places::ride_trips(&w.town, &w.kinds, &places, &to_go);
        let own = places.iter().find(|p| p.thing == thing);
        let own = own.map(|p| crate::places::footprint(&w.town.tree, thing, p.floor));
        let mut slots = Slots::new();
        for p in places {
            slots.add(p).unwrap();
        }
        for (t, slot, line, grips) in crate::places::holds(&w.town, &w.kinds) {
            slots.set_holds(t, slot, line);
            slots.set_grips(t, slot, grips);
        }
        for (t, r) in &runs {
            slots
                .run(*t, r.slot, &r.course, r.stops.clone(), &r.own)
                .unwrap();
        }
        let ends = trips.into_iter().filter(|(t, _)| *t == thing);
        let beside = (
            own.unwrap_or_default(),
            show(runs.iter().filter(|(t, _)| *t == thing).map(|(_, r)| r)),
            ends.flat_map(|(_, e)| e).collect(),
            given(to_go, thing),
        );
        let live = std::mem::replace(&mut w.slots, slots);
        let due = std::mem::take(&mut w.due);
        w.judge(&BTreeSet::new(), true);
        w.due = due;
        (std::mem::replace(&mut w.slots, live), beside)
    }

    /// What is otherwise in the book than a start files, for `thing`; nothing when all is the same.
    fn differs(&mut self, thing: Id, filed: Beside) -> Vec<String> {
        let (start, beside) = self.started(thing);
        let mut out = Vec::new();
        let mut same = |what: &str, a: String, b: String| {
            if a != b {
                out.push(format!("{what}: {a}, a start's {b}"));
            }
        };
        let read = |s: &Slots, of: &dyn Fn(&PlaceAt) -> String| {
            s.places_of(thing).map(of).collect::<Vec<_>>().join("; ")
        };
        let book = &self.w.slots;
        let place = |p: &PlaceAt| format!("{p:?}");
        same("places", read(book, &place), read(&start, &place));
        type Line<'a> = &'a dyn Fn(&Slots, u64) -> String;
        let lines: [(&str, Line<'_>); 4] = [
            ("holds", &|s, n| format!("{:?}", s.holds_of(thing, n))),
            ("grips", &|s, n| format!("{:?}", s.grips_of(thing, n))),
            ("runs", &|s, n| s.runs(thing, n).to_string()),
            ("no ground", &|s, n| s.no_ground(thing, n).to_string()),
        ];
        for (what, of) in lines {
            let line = |s: &Slots| read(s, &|p| of(s, p.place.slot));
            same(what, line(book), line(&start));
        }
        same(
            "footprint",
            format!("{:?}", filed.0),
            format!("{:?}", beside.0),
        );
        same("each run", filed.1, beside.1);
        same("trips", format!("{:?}", filed.2), format!("{:?}", beside.2));
        same("course", filed.3, beside.3);
        out
    }
}

/// A thing's own boxes, its places' runs, what its trips' ends set back, and the course of its own it is given (#11169).
type Beside = (sim::slots::Footprint, String, Vec<(u64, Value)>, String);

/// The course `thing` is given among `all`; one that goes on none is given none.
fn given(all: Vec<(Id, Option<sim::courses::Course>)>, thing: Id) -> String {
    let of = all.into_iter().rfind(|(t, _)| *t == thing);
    of.and_then(|(_, c)| c)
        .map_or_else(String::new, |c| format!("{c:?}"))
}

fn show<'a>(runs: impl Iterator<Item = &'a SeatRun>) -> String {
    let mut all: Vec<_> = runs.collect();
    all.sort_by_key(|r| r.slot);
    format!("{all:?}")
}

/// At (`x`, `z`) mm on `node`.
pub(super) fn pose(node: Id, [x, z]: [i64; 2]) -> Pose {
    Pose {
        frame: Frame { node, slot: None },
        position: Vec3::new(x * 1000, 0, z * 1000),
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: node,
            height: 0,
        },
    }
}

/// On the water, how far from the bank: near enough to board from it, and out of any boarding reach.
const BY_THE_SHORE: [i64; 2] = [11_000, 0];
const FAR_OUT: [i64; 2] = [18_000, 0];

#[test]
fn i10384_an_undo_files_every_shipped_kinds_places_as_a_start_does() {
    let kinds = with_places();
    assert!(kinds.len() > 80, "the library's: {}", kinds.len());
    let mut f = Field::of(&flat(&kinds, &[]), kinds.clone());
    let ground = f.w.town.ground;
    let (mut wrong, mut boats) = (Vec::new(), 0);
    for (i, (kind, entry)) in kinds.iter().enumerate() {
        let thing = Id::new(Scope([0x7d; 16]), i as u64 + 1).unwrap();
        let hard_by = [-4_100 - size(entry)[0] / 2, 0];
        let at = [
            ("in the open", [-14_000, 6_000]),
            ("hard by a wall", hard_by),
            ("by the shore", BY_THE_SHORE),
            ("far out", FAR_OUT),
        ];
        let reach = |f: &Field| {
            let tree = &f.w.town.tree;
            let slots = import_eden::body_slots(tree, &f.w.kinds).0;
            let boarded = slots
                .into_iter()
                .filter(|s| s.thing == thing && s.board > 0);
            boarded.map(|s| s.slot).collect::<Vec<_>>()
        };
        let mut was = None;
        for (what, to) in at {
            let change = match was.replace(to) {
                None => f.create(thing, kind, ground, to),
                Some(_) => {
                    let from = Frame {
                        node: ground,
                        slot: None,
                    };
                    let pose = pose(ground, to);
                    (
                        thing,
                        Change::Reparent {
                            node: thing,
                            from,
                            pose,
                        },
                    )
                }
            };
            let filed = f.writes(thing, change);
            let places = f.w.slots.places_of(thing).count();
            if places == 0 {
                wrong.push(format!("{kind} {what}: it has no places"));
            }
            for d in f.differs(thing, filed) {
                wrong.push(format!("{kind} {what}: {d}"));
            }
            let slots = &f.w.slots;
            for slot in reach(&f) {
                let end = slots.place_in(thing, slot).unwrap().walk_end().unwrap();
                // Within a centimetre of the bank, where the water is that shallow.
                let dry = end.x <= 8_010_000;
                match what {
                    "by the shore" if slots.no_ground(thing, slot) || !dry => {
                        wrong.push(format!("{kind} {what}: slot {slot} is taken from {end:?}"));
                    }
                    "by the shore" => boats += 1,
                    "far out" if !slots.no_ground(thing, slot) => {
                        wrong.push(format!("{kind} {what}: slot {slot} is offered"));
                    }
                    _ => {}
                }
            }
        }
        // Taken away and brought back.
        let filed = f.writes(thing, (thing, Change::Remove { node: thing }));
        assert!(
            f.w.slots.places_of(thing).next().is_none(),
            "{kind} is gone"
        );
        let gone = f.differs(thing, filed);
        wrong.extend(gone.iter().map(|d| format!("{kind} taken away: {d}")));
        let back = f.create(thing, kind, ground, BY_THE_SHORE);
        let filed = f.writes(thing, back);
        let again = f.differs(thing, filed);
        wrong.extend(again.iter().map(|d| format!("{kind} brought back: {d}")));
        f.writes(thing, (thing, Change::Remove { node: thing }));
    }
    println!(
        "{} kinds, {boats} places of boats boarded from the shore",
        kinds.len()
    );
    let first: Vec<_> = wrong
        .iter()
        .take(40)
        .map(|w| w.chars().take(900).collect::<String>())
        .collect();
    assert!(
        wrong.is_empty(),
        "{} differ:\n{}",
        wrong.len(),
        first.join("\n")
    );
    assert!(boats >= 4, "{boats} places of boats");
}

/// #11183: a thing a creator puts down has the boxes its entry gives it, the whole of its bounds where it gives none, not
/// those of its drawn model as one the world was laid out with. In the open each place of every shipped kind can be taken
/// all the same; and where a ride or a vehicle is got on or off, on the ground, is never inside its own boxes.
#[test]
fn a_placed_thing_of_every_shipped_kind_can_be_got_on() {
    let kinds = with_places();
    let text = flat_over(&kinds, &[], [-7..2, -5..5]);
    let mut f = Field::of(&text, kinds.clone());
    let ground = f.w.town.ground;
    let (mut wrong, mut rides) = (Vec::new(), 0);
    for (i, (kind, entry)) in kinds.iter().enumerate() {
        let thing = Id::new(Scope([0x7e; 16]), i as u64 + 1).unwrap();
        let own = replica::kinds::defined::solids_of(entry);
        let fields = &mut f.things.get_mut(kind).unwrap().1;
        match own.clone() {
            Some(v) => fields.insert(import_eden::F_SOLIDS, v),
            None => fields.remove(&import_eden::F_SOLIDS),
        };
        // A boat by the shore, anything else in the open.
        let boat = crate::courses::boat_speed(entry).is_some();
        let at = if boat { BY_THE_SHORE } else { [-60_000, 0] };
        let change = f.create(thing, kind, ground, at);
        f.writes(thing, change);
        let at: Vec<PlaceAt> = f.w.slots.places_of(thing).cloned().collect();
        let judged = crate::place_classes::PlaceClasses::of(&mut f.w.town, &f.w.kinds, &at);
        for p in &at {
            let (slot, size) = (p.place.slot, replica::kinds::sizes::Size::Standard);
            if f.w.slots.no_ground(thing, slot) || judged.cannot(thing, slot, size) {
                wrong.push(format!("{kind}: nobody can take its place {slot}"));
            }
        }
        if entry.get("ride").is_some() || entry.get("vehicle").is_some() {
            rides += 1;
            for (point, by) in within(entry, own.as_ref()) {
                wrong.push(format!("{kind}: {point} is {by} mm inside its own boxes"));
            }
        }
        f.writes(thing, (thing, Change::Remove { node: thing }));
    }
    println!("{} kinds, {rides} to ride", kinds.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(rides >= 13, "{rides} to ride");
}

/// #11183: and each walk of every shipped kind's acts to a point of the thing's own ends where a body may stand.
#[test]
fn the_walks_of_every_shipped_kind_put_down_in_the_open_are_reached() {
    let mut found = Vec::new();
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds");
    entries_in(std::path::Path::new(root), &mut found);
    let of = found.into_iter().map(|(k, _, v)| (k, v));
    let placed = |v: &Json| {
        v.get("owner").and_then(Json::str) == Some("thing") && v.get("geometry").is_some()
    };
    let kinds: Vec<_> = of.filter(|(_, v)| placed(v)).collect();
    assert!(kinds.len() > 400, "the library's: {}", kinds.len());
    let text = flat_over(&kinds, &[], [-7..2, -5..5]);
    let mut f = Field::of(&text, kinds.clone());
    let ground = f.w.town.ground;
    let mut wrong = Vec::new();
    for (i, (kind, entry)) in kinds.iter().enumerate() {
        let thing = Id::new(Scope([0x7f; 16]), i as u64 + 1).unwrap();
        let fields = &mut f.things.get_mut(kind).unwrap().1;
        match replica::kinds::defined::solids_of(entry) {
            Some(v) => fields.insert(import_eden::F_SOLIDS, v),
            None => fields.remove(&import_eden::F_SOLIDS),
        };
        let create = f.create(thing, kind, ground, [-60_000, 0]);
        for change in [create, (thing, Change::Remove { node: thing })] {
            let (part, cut) = f.part(vec![change]);
            f.commits(cut, &part);
            let no = crate::no_reach::NoReach::of_on(&mut f.w.town, &f.w.kinds, 1).to_json();
            for u in no.get("uses").and_then(Json::arr).unwrap_or(&[]) {
                wrong.push(format!("{kind}: {}", u.to_json()));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} walks:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// #11169: a boat has its course while there is water under it: a water taken away takes it, one laid gives it. Of one that
/// had it until then it is told that it lies dry.
#[test]
fn a_water_taken_away_or_laid_changes_the_course_of_the_boat_on_it() {
    let mut kinds = with_places();
    kinds.retain(|(k, _)| k == "eden:canoe");
    let mut f = Field::of(&flat(&kinds, &[]), kinds);
    let ground = f.w.town.ground;
    let boat = Id::new(Scope([0x7c; 16]), 1).unwrap();
    // On a course already, as the world writes it once a boat is there.
    let home = Vec3::new(BY_THE_SHORE[0] * 1_000, 0, BY_THE_SHORE[1] * 1_000);
    let course = sim::courses::punts::once_through(home, &[], 0, 1_500_000).unwrap();
    let fields = &mut f.things.get_mut("eden:canoe").unwrap().1;
    fields.insert(replica::schedule::F_COURSE, course.to_value());
    let put_down = f.create(boat, "eden:canoe", ground, BY_THE_SHORE);
    let filed = f.writes(boat, put_down);
    assert!(!filed.3.is_empty(), "it lies on the pond");
    let t = &f.w.town.tree;
    let on = t.children(t.handle(ground).unwrap()).unwrap().iter();
    let mut on = on.filter_map(|&h| t.node(h));
    let pond = on
        .find(|n| sim::courses::punts::is_water(n.fields()))
        .expect("the pond");
    let (node, fields) = (pond.id(), pond.fields().clone());
    let back = Change::Create {
        node,
        kind: pond.kind().clone(),
        pose: pose(ground, [0, 0]),
        audience: Audience::Everyone,
        fields,
    };
    for (change, lies) in [
        ((node, Change::Remove { node }), false),
        ((ground, back), true),
    ] {
        let (part, cut) = f.part(vec![change]);
        let mut read = Projection::of_undo(&f.copy, &part, &f.w.entries).unwrap();
        let entry = f.w.town.entry();
        read.stands_after(&f.w.town, &part, Some(&cut), entry, None, &|| true)
            .unwrap();
        let said = read.no_water(&|_| false);
        assert_eq!(said.is_none(), lies, "{said:?}");
        f.commits(cut, &part);
        let w = &mut f.w;
        read.install(&mut w.slots, &BTreeMap::new(), Some(&mut w.town))
            .unwrap();
        let filed = w.slots.courses_given();
        assert!(filed.iter().any(|(t, _)| *t == boat), "{lies}: {filed:?}");
        assert_eq!(!given(filed, boat).is_empty(), lies);
    }
}

/// #11183: a boat that an edit took off the open ground, onto a floor or into a stand, goes on the course it had there no more.
#[test]
fn a_boat_taken_off_the_ground_leaves_its_course_behind() {
    let mut kinds = with_places();
    kinds.retain(|(k, _)| k == "eden:canoe");
    let mut f = Field::of(&flat(&kinds, &[]), kinds);
    let ground = f.w.town.ground;
    let boat = Id::new(Scope([0x7b; 16]), 1).unwrap();
    let course = sim::courses::punts::once_through(Vec3::ZERO, &[], 0, 1_500_000).unwrap();
    let fields = &mut f.things.get_mut("eden:canoe").unwrap().1;
    fields.insert(replica::schedule::F_COURSE, course.to_value());
    let put_down = f.create(boat, "eden:canoe", ground, BY_THE_SHORE);
    let (part, cut) = f.part(vec![put_down]);
    f.commits(cut, &part);
    let given = |on: Id| super::super::courses(&f.w.town.tree, on, &f.w.entries, [boat]);
    assert!(matches!(&given(ground).0[..], [(b, Some(_))] if *b == boat));
    // It stands on none but that one.
    assert!(matches!(&given(boat).0[..], [(b, None)] if *b == boat));
}

/// The points on the ground where a body stands to get on or off a thing of `entry` that are nearer to one of its own
/// boxes (`own`) than the body's middle can be, and by how much, mm.
fn within(entry: &Json, own: Option<&Value>) -> Vec<(String, i64)> {
    let row = |v: &Value| -> Vec<i64> {
        let Value::Array(a) = v else {
            return Vec::new();
        };
        a.iter().map(|v| replica::sky::as_int(v).unwrap()).collect()
    };
    let boxes: Vec<Vec<i64>> = match own {
        Some(Value::Array(rows)) => rows.iter().map(row).collect(),
        _ => Vec::new(),
    };
    let radius = replica::kinds::sizes::Size::Standard.radius_mm();
    let mut out = Vec::new();
    for (name, p) in entry.get("points").and_then(Json::obj).unwrap_or(&[]) {
        if p.get("role").and_then(Json::str) != Some("stand") {
            continue;
        }
        let at: Vec<i64> = (p.get("at_mm").and_then(Json::arr).unwrap().iter())
            .map(|v| match v {
                Json::Int(n) => i64::try_from(*n).unwrap(),
                _ => panic!("a whole mm"),
            })
            .collect();
        for b in &boxes {
            // Its boxes are square to it (yaw 0), and one a step high or less is stepped onto.
            let gap = ((at[0] - b[0]).abs() - b[2]).max((at[2] - b[1]).abs() - b[3]);
            let beside = at[1] < b[6] && at[1] + 1_750 > b[5] && b[6] - at[1] > 220;
            if beside && gap < radius {
                assert_eq!(b[4], 0, "{name}: a turned box");
                out.push((name.clone(), radius - gap));
            }
        }
    }
    out
}

/// #10384: ground too far off to board a boat from is told by its distance, without a look at each point in reach:
/// never where there is a point to stand on, and far out always.
#[test]
fn i10384_no_ground_in_reach_is_told_without_looking_for_it() {
    let mut f = Field::of(&flat(&[], &[]), Vec::new());
    let ground = f.w.town.ground;
    let view = f.w.town.view();
    let mut seen = [0, 0];
    for reach in [600_000, 2_000_000, 3_500_000] {
        for x in (-6_000..34_000).step_by(730) {
            for z in [-19_900, -260, 7_000, 20_500] {
                let at = Vec3::new(x * 1000, 0, z * 1000);
                let some = (-7..=7).any(|i| {
                    (-7..=7).any(|j| {
                        let p = Vec3::new(at.x + i * reach / 7, 0, at.z + j * reach / 7);
                        i * i + j * j <= 49 && view.stand_near(ground, p, 1, None).is_some()
                    })
                });
                let near = view.dry_near(ground, at, reach);
                assert!(near || !some, "{at:?} within {reach}");
                seen[usize::from(near)] += 1;
            }
        }
        let far = Vec3::new(18_000_000, 0, 0);
        assert!(!view.dry_near(ground, far, reach), "10 m from any ground");
    }
    println!("{} with ground in reach, {} without", seen[1], seen[0]);
    assert!(seen.iter().all(|n| *n > 50), "both are met: {seen:?}");
}

/// #10418: an edit that was answered while its places are looked at is looked at no further: the next place is not begun.
/// Twenty boats far out, each with places whose ground is searched for.
#[test]
fn i10418_a_look_ends_at_the_next_place_once_its_asker_was_answered() {
    use std::cell::Cell;
    let kinds = with_places();
    let pond = Field::of(&flat(&kinds, &[]), kinds);
    let ground = pond.w.town.ground;
    let boats = (0..20)
        .map(|n: i64| {
            let id = Id::new(Scope([0x7e; 16]), n as u64 + 1).unwrap();
            let at = [18_000 - n % 4 * 1_500, (n / 4 - 2) * 5_000];
            pond.create(id, "eden:canoe", ground, at)
        })
        .collect();
    let (part, cut) = pond.part(boats);
    let entry = pond.w.town.entry();
    let look = |until: usize| {
        let asked = Cell::new(0);
        let awaited = || {
            asked.set(asked.get() + 1);
            asked.get() <= until
        };
        let mut read = Projection::of_undo(&pond.copy, &part, &pond.w.entries).unwrap();
        let said = read.stands_after(&pond.w.town, &part, Some(&cut), entry, None, &awaited);
        (said.map_err(|r| r.name), asked.get())
    };
    let (whole, places) = look(usize::MAX);
    assert_eq!(whole, Ok(()));
    assert!(places >= 20, "each boat has a place: {places}");
    assert_eq!(look(3), (Err(crate::answers::TIMED_OUT), 4));
}

/// What filing the places of an edit costs on the clock's thread, what follows a move with it (`follow`), their stand
/// points found there (as before) or off the clock, and what finding them off it takes: a building's floor given 200
/// chairs, close together so that nobody can stand by most of them, and with room between them; the same chairs all
/// moved; and one boat, and twenty, 10 m from any ground.
///
/// `cargo test -p worldd --release --lib i10384_what -- --ignored --nocapture` from `v2/`.
#[test]
#[ignore = "prints what filing places costs on the clock"]
#[allow(clippy::disallowed_methods)]
fn i10384_what_filing_an_edits_places_costs_on_the_clock() {
    use std::time::Instant;
    let kinds = with_places();
    let mut facts = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let Json::Obj(top) = &mut facts else {
        panic!("facts")
    };
    let rows = top.iter_mut().find(|(k, _)| k == "kinds");
    let Some((_, Json::Arr(rows))) = rows else {
        panic!("kinds")
    };
    let named = |k: &str, rows: &[Json]| {
        rows.iter()
            .any(|r| r.get("name").and_then(Json::str) == Some(k))
    };
    for (k, _) in &kinds {
        if !named(k, rows) {
            rows.push(json::parse(&kind_row(k)).unwrap());
        }
    }
    let facts = facts.to_json();
    let mut house = Field::of(&facts, kinds.clone());
    let mut other = Field::of(&facts, kinds.clone());
    let floor = house.w.id("building/floor-0");
    let pond = Field::of(&flat(&kinds, &[]), kinds.clone());
    let ground = pond.w.town.ground;
    let id = |n: i64| Id::new(Scope([0x7e; 16]), n as u64 + 1).unwrap();
    let grid = |f: &Field, pitch: i64| -> Vec<(Id, Change)> {
        let at = |n: i64| [(n % 20 - 10) * pitch, (n / 20 - 5) * pitch];
        (0..200)
            .map(|n| f.create(id(n), "eden:chair", floor, at(n)))
            .collect()
    };
    // The same chairs 10 cm further on, all in one edit.
    let on = |pitch: i64| -> Vec<(Id, Change)> {
        let at = |n: i64| [(n % 20 - 10) * pitch + 100, (n / 20 - 5) * pitch];
        let from = Frame {
            node: floor,
            slot: None,
        };
        (0..200)
            .map(|n| {
                let (node, pose) = (id(n), pose(floor, at(n)));
                (node, Change::Reparent { node, from, pose })
            })
            .collect()
    };
    let (close, apart) = (grid(&house, 500), grid(&house, 1_300));
    let boats = |n: i64| -> Vec<(Id, Change)> {
        (0..n)
            .map(|n| {
                let at = [18_000 - n % 4 * 1_500, (n / 4 - 2) * 5_000];
                pond.create(id(n), "eden:canoe", ground, at)
            })
            .collect()
    };
    let stood = [(&mut house, close.clone()), (&mut other, apart.clone())];
    let fresh = Field::of(&facts, kinds);
    for (f, chairs) in stood {
        let (part, cut) = f.part(chairs);
        f.commits(cut, &part);
    }
    for (what, f, changes) in [
        ("200 chairs close together", &fresh, close),
        ("200 chairs with room", &fresh, apart),
        ("200 chairs close together, moved", &house, on(500)),
        ("200 chairs with room, moved", &other, on(1_300)),
        ("a boat far out", &pond, boats(1)),
        ("twenty boats far out", &pond, boats(20)),
    ] {
        let moved: BTreeSet<Id> = changes
            .iter()
            .filter(|c| matches!(c.1, Change::Reparent { .. }))
            .map(|c| c.0)
            .collect();
        let (part, cut) = f.part(changes);
        let entry = f.w.town.entry();
        // The town as the commit leaves it.
        let mut town = f.w.town.duplicate();
        town.enter(entry);
        town.install(cut.copy(), &part).unwrap();
        let tree = town.tree.frozen();
        for _ in 0..5 {
            let read = || Projection::of_undo(&f.copy, &part, &f.w.entries).unwrap();
            let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
            let (on_the_clock, mut off) = (read(), read());
            let (c, entries) = (&f.w.c, &f.w.entries);
            // What the clock does with an edit's places: files them, and reads again what has moved.
            let filed = |slots: &mut Slots, town: &mut Town, kept: &BTreeSet<Id>| {
                if !moved.is_empty() {
                    follow(slots, town, c, &tree, entries, (&moved, kept));
                }
            };
            let mut slots = Slots::new();
            let started = Instant::now();
            on_the_clock
                .install(&mut slots, &BTreeMap::new(), Some(&mut town))
                .unwrap();
            filed(&mut slots, &mut town, &BTreeSet::new());
            let before = ms(started);
            let book = |s: &Slots| {
                let line = |p: &PlaceAt| format!("{p:?} {}", s.no_ground(p.thing, p.place.slot));
                s.every_place().map(line).collect::<Vec<_>>()
            };
            let was = book(&slots);
            let started = Instant::now();
            off.stands_after(&f.w.town, &part, Some(&cut), entry, None, &|| true)
                .unwrap();
            let search = ms(started);
            let mut slots = Slots::new();
            let started = Instant::now();
            off.install(&mut slots, &BTreeMap::new(), Some(&mut town))
                .unwrap();
            filed(&mut slots, &mut town, &moved);
            let after = ms(started);
            // The chairs have no boarding reach: what is filed is the same, whoever found it.
            if !moved.is_empty() {
                assert_eq!(book(&slots), was, "{what}");
            }
            let none = slots
                .every_place()
                .filter(|p| slots.no_ground(p.thing, p.place.slot));
            println!(
                "{what}: {} places ({} with no ground to board from): {before:.3} ms on the clock, now {after:.3} ms; \
                 {search:.1} ms off it",
                slots.places(),
                none.count()
            );
        }
    }
}
