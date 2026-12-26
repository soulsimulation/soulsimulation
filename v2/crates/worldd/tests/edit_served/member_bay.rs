//! A single proposal and four joins. Advance the served clock, checking each new effect in order.
use super::member_unloaded::flat;
use super::*;
use replica::effects::{Body, Cause, Change, Effect, Part, read_id};
use replica::rules::json::Value as J;
use replica::world_model::{plain, show};
use sim::activity::carry::{F_GOAL, F_LOAD, Load, grips};
use skills::wear::{BODY, Catalogue};
use std::collections::BTreeSet;
use worldd::assembly::in_slot;

#[test]
fn a1_v1_thirteen_places_with_east_final_sheet_preparation_after_four_joins() {
    build(
        "a1",
        "construction/deck_single",
        "596e1bda4d284630bdd601c8316e34f8e07d9bcae03a4181c71802b742229887",
        13,
        24,
    );
}

/// The first lifter keeps the seated frame steady while two other workers
/// take their next assignment close to the lifter's old pickup.
#[test]
fn a_retained_holder_does_not_keep_its_old_pickup() {
    run_build(
        "held-pickup",
        "construction/deck_single",
        "596e1bda4d284630bdd601c8316e34f8e07d9bcae03a4181c71802b742229887",
        13,
        24,
        true,
    );
}

/// #8145: four as visitors come: the usual body, two that float and one that walks, those three of the class nearly
/// all the released bodies are of, as high as the released ones are. Nobody is refused and no part turns back.
#[test]
#[ignore = "nightly: a whole joined build (#8145)"]
fn a_crew_of_the_bodies_visitors_wear_fills_every_place() {
    run_build_as(
        "visitors",
        "construction/deck_single",
        "596e1bda4d284630bdd601c8316e34f8e07d9bcae03a4181c71802b742229887",
        (13, 24),
        Some(["usual", "wide-floater", "wide", "wide-floater"]),
        false,
        Duration::ZERO,
    );
}

/// #8145: four of the class nearly all the released bodies are of. Two of them stop each other where their ways to a
/// part meet: one goes on and the other after it, and nobody is told to wait. The bay, and a build that is no rack.
#[test]
#[ignore = "nightly: two whole joined builds (#8145)"]
fn four_bodies_of_the_class_visitors_mostly_wear_fill_every_place() {
    for (tag, file, hash, size) in [
        (
            "four-wide",
            "construction/deck_single",
            "596e1bda4d284630bdd601c8316e34f8e07d9bcae03a4181c71802b742229887",
            (13, 24),
        ),
        (
            "four-wide-shade",
            "carpentry/shade_site",
            "0ce3c7fc5d626e057225dfc611ae974be32f98092a1d3c855c226ca6ea032444",
            (5, 6),
        ),
    ] {
        run_build_as(
            tag,
            file,
            hash,
            size,
            Some(["wide"; 4]),
            false,
            Duration::ZERO,
        );
    }
}

/// #8145: four who are 2.00 m tall, of the usual width: the high beams, the joists and the sheets hang lower than their
/// heads, so each works from outside the bay, and nobody is left under them. The bay, and a build that is no rack.
#[test]
#[ignore = "nightly: a whole joined build (#8145)"]
fn four_bodies_two_metres_tall_fill_every_place_of_a_bay() {
    tall("four-tall", BAY, ["tall"; 4]);
}

#[test]
#[ignore = "nightly: a whole joined build (#8145)"]
fn four_bodies_two_metres_tall_fill_every_place_of_a_shade() {
    tall("four-tall-shade", ROOF, ["tall"; 4]);
}

/// #8145: two of them with two of the usual height, who walk and stand under what the others go round: each is judged by
/// its own head, in whichever order they joined.
#[test]
#[ignore = "nightly: three whole joined builds (#8145)"]
fn two_tall_and_two_usual_bodies_fill_every_place_of_a_bay() {
    tall("mixed-bay", BAY, ["tall", "usual", "tall", "usual"]);
    tall(
        "mixed-bay-tall-last",
        BAY,
        ["usual", "usual", "tall", "tall"],
    );
    tall(
        "mixed-bay-tall-first",
        BAY,
        ["tall", "tall", "usual", "usual"],
    );
}

#[test]
#[ignore = "nightly: three whole joined builds (#8145)"]
fn two_tall_and_two_usual_bodies_fill_every_place_of_a_shade() {
    tall("mixed-shade", ROOF, ["tall", "usual", "tall", "usual"]);
    tall(
        "mixed-shade-tall-last",
        ROOF,
        ["usual", "usual", "tall", "tall"],
    );
    // The two tall ones set out for the cloth from its two ends and meet between the rails.
    tall(
        "mixed-shade-tall-first",
        ROOF,
        ["tall", "tall", "usual", "usual"],
    );
}

/// The same, as wide as the bodies visitors mostly wear.
#[test]
#[ignore = "gap: #8145"]
fn four_wide_bodies_two_metres_tall_fill_every_place_of_a_bay() {
    tall("four-tall-wide", BAY, ["medium"; 4]);
}

#[test]
#[ignore = "gap: #8145"]
fn four_wide_bodies_two_metres_tall_fill_every_place_of_a_shade() {
    tall("four-tall-wide-shade", ROOF, ["medium"; 4]);
}

type Whole = (&'static str, &'static str, (usize, usize));
const BAY: Whole = (
    "construction/deck_single",
    "596e1bda4d284630bdd601c8316e34f8e07d9bcae03a4181c71802b742229887",
    (13, 24),
);
const ROOF: Whole = (
    "carpentry/shade_site",
    "0ce3c7fc5d626e057225dfc611ae974be32f98092a1d3c855c226ca6ea032444",
    (5, 6),
);

fn tall(tag: &str, (file, hash, size): Whole, crew: [&'static str; 4]) {
    run_build_as(tag, file, hash, size, Some(crew), false, Duration::ZERO);
}

pub(super) fn install_presets<const N: usize>(w: &Seeded, roster: [&str; N]) -> Catalogue {
    let text = format!(
        r#"{{"format":"souls/bodies/1","bodies":[
          {{"preset":"medium","hash":"{}","size":"medium","height":2000,"hover":0}},
          {{"preset":"large","hash":"{}","size":"large","height":2500,"hover":0}},
          {{"preset":"floater","hash":"{}","size":"large","height":1450,"hover":1450}},
          {{"preset":"tall","hash":"{}","size":"standard","height":2000,"hover":0}},
          {{"preset":"wide","hash":"{}","size":"medium","height":1750,"hover":0}},
          {{"preset":"wide-floater","hash":"{}","size":"medium","height":559,"hover":1191}},
          {{"preset":"short","hash":"{}","size":"standard","height":1690,"hover":0}},
          {{"preset":"shorter","hash":"{}","size":"standard","height":1570,"hover":0}},
          {{"preset":"shortest","hash":"{}","size":"standard","height":1500,"hover":0}},
          {{"preset":"taller","hash":"{}","size":"standard","height":2100,"hover":0}}
        ]}}"#,
        "61".repeat(32),
        "62".repeat(32),
        "63".repeat(32),
        "64".repeat(32),
        "65".repeat(32),
        "66".repeat(32),
        "67".repeat(32),
        "68".repeat(32),
        "69".repeat(32),
        "6a".repeat(32)
    );
    let catalogue = Catalogue::read(&text).unwrap();
    std::fs::write(w.dir.join("bodies.json"), text).unwrap();
    let path = w.dir.join("world.json");
    let mut world = json::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let mut rows = world.get("souls").unwrap().arr().unwrap().to_vec();
    assert!(rows.len() >= 5);
    assert_eq!(rows[4].arr().unwrap().len(), 3);
    for (i, (row, preset)) in rows[..N].iter_mut().zip(roster).enumerate() {
        let J::Arr(row) = row else { panic!("Soul row") };
        assert_eq!(row.len(), 3);
        assert_eq!(num(&row[0]) as u64, w.souls[i].counter());
        if preset != "usual" {
            row.push(J::s(preset));
        }
    }
    super::member_steps::set(&mut world, "souls", J::Arr(rows));
    std::fs::write(path, world.to_json()).unwrap();
    catalogue
}

pub(super) fn pinned(file: &Path, expected: &str) -> J {
    let bytes = std::fs::read(file).unwrap();
    assert_eq!(
        replica::encode::to_hex(&replica::ids::sha256(&bytes)),
        expected
    );
    json::parse(std::str::from_utf8(&bytes).unwrap()).unwrap()
}

pub(super) fn field<'a>(v: &'a J, k: &str) -> &'a str {
    v.get(k).unwrap().str().unwrap()
}
fn num(v: &J) -> i64 {
    let J::Int(i) = v else {
        panic!("expected integer")
    };
    i64::try_from(*i).unwrap()
}
fn mm(v: &J) -> i64 {
    (v.to_json().parse::<f64>().unwrap() * 1000.).round() as i64
}
pub(super) fn slot_kind(v: &J) -> &str {
    let [k] = v.get("kinds").unwrap().arr().unwrap() else {
        panic!("one admitted kind")
    };
    k.str().unwrap()
}
type Slots = [(String, J)];
pub(super) fn number(slots: &Slots, k: &str) -> u64 {
    1 + slots.iter().position(|v| v.0 == k).unwrap() as u64
}

// Ground offsets in mm, in the creator's order. Row labels describe staging, not assignment.
pub(super) fn staging(slots: &Slots, root: &Path, deck: bool) -> Vec<(String, i64, i64, i64)> {
    if !deck {
        return slots
            .iter()
            .map(|(s, v)| {
                let at = v.get("at_mm").unwrap().arr().unwrap();
                let x = num(&at[0]);
                (s.clone(), x + x.signum() * 500, num(&at[2]), 0)
            })
            .collect();
    }
    let fixture = pinned(
        &root.join("tools/playtest/rack-bay/fixtures/single-bay-east-final-sheet.json"),
        "e819b101f1643f745b58410aba02897f6fb96dfcf716209a58e871d4430df66e",
    );
    fixture
        .arr()
        .unwrap()
        .iter()
        .map(|r| {
            let s = field(r, "place");
            let op = r.get("op").unwrap();
            let admit = &slots[number(slots, s) as usize - 1].1;
            assert_eq!(field(op, "kind"), slot_kind(admit));
            let [x, y, z] = op.get("at").unwrap().arr().unwrap() else {
                panic!()
            };
            assert_eq!(num(y), 0);
            (
                s.to_owned(),
                mm(x) - 4000,
                mm(z) - 8500,
                op.get("yaw").map_or(0, num),
            )
        })
        .collect()
}

pub(super) fn place(
    w: &Seeded,
    socket: &Path,
    author: (Id, Actor),
    ops: &[Op],
) -> BTreeMap<u64, Id> {
    edit_from(w, socket, author, 1, ops, false)
}

/// [`place`] by a creator who has edited before, its first number `first`.
pub(super) fn edit_from(
    w: &Seeded,
    socket: &Path,
    author: (Id, Actor),
    first: u64,
    ops: &[Op],
    while_moving: bool,
) -> BTreeMap<u64, Id> {
    let got = try_edit_from(w, socket, author, first, ops, while_moving);
    assert_eq!(got.kind, 1, "staging {got:?}");
    got.names
}

/// The same request where refusal is under test.
pub(super) fn try_edit_from(
    w: &Seeded,
    socket: &Path,
    author: (Id, Actor),
    first: u64,
    ops: &[Op],
    while_moving: bool,
) -> Got {
    let mut maker = connect_socket(socket);
    maker
        .set_read_timeout(Some(Duration::from_secs(60)))
        .unwrap();
    let mut basis = 0;
    for seq in first..first + 20 {
        let bytes = edit_batch_intent(w, author.1, seq, basis, ops.to_vec());
        maker
            .write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
            .unwrap();
        maker.write_all(&bytes).unwrap();
        clock_sent(&maker, clock_of(&w.dir).as_ref(), author.0, seq);
        let got = socket_end(&mut maker);
        // The test stages its obstruction with a crew already moving. A stale check
        // changed no part of the yard. Submit the same edit against the current world.
        if got.reason == "edit.stale" || (while_moving && got.reason == "edit.body-stale") {
            basis = got.version;
            continue;
        }
        return got;
    }
    panic!("stale setup")
}

/// The creator takes back what they did last, asked from intent `first` on.
pub(super) fn undo_from(w: &Seeded, socket: &Path, author: (Id, Actor), first: u64) -> Got {
    asks_from(w, socket, author, first, &Asked::Undo)
}

/// The creator's undo or redo, asked from intent `first` on.
pub(super) fn asks_from(
    w: &Seeded,
    socket: &Path,
    author: (Id, Actor),
    first: u64,
    asked: &Asked,
) -> Got {
    let mut maker = connect_socket(socket);
    maker
        .set_read_timeout(Some(Duration::from_secs(60)))
        .unwrap();
    let mut basis = 0;
    for seq in first..first + 20 {
        let bytes = asked_intent(w, author.1, seq, basis, asked);
        maker
            .write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
            .unwrap();
        maker.write_all(&bytes).unwrap();
        clock_sent(&maker, clock_of(&w.dir).as_ref(), author.0, seq);
        let got = socket_end(&mut maker);
        if got.reason == "edit.stale" || got.reason == "edit.body-stale" {
            basis = got.version;
            continue;
        }
        return got;
    }
    panic!("the world went on at each")
}

// A proposal names its place. Its Create change names the activity that must start.
pub(super) fn proposal(
    e: &Effect,
    expected: &Name,
    (site, parent, ground): (Id, Id, Id),
    (opener, receipt): (Id, &[u64]),
    members: &[replica::activity::Member],
) -> Option<(Id, Id)> {
    let env = e.envelope;
    let (Actor::Soul(soul), Cause::Intent(intent)) = (env.actor, env.cause) else {
        return None;
    };
    let Body::Changes(changes) = &e.body else {
        return None;
    };
    let [c] = changes.as_slice() else { return None };
    let Change::Create {
        node, kind, pose, ..
    } = &c.change
    else {
        return None;
    };
    if kind != expected || pose.frame.node != env.node || pose.frame.slot.is_some() {
        return None;
    }
    let valid = if *node == parent {
        env.node == site && soul == opener && receipt.contains(&env.sequence)
    } else {
        env.node == ground && members.iter().any(|m| (m.soul, m.intent) == (soul, intent))
    };
    valid.then_some((*node, intent))
}

pub(super) fn build(tag: &str, file: &str, hash: &str, n: usize, joints: usize) {
    run_build(tag, file, hash, n, joints, false);
}

/// #6499: once the frames are braced all four are free, and the crews take turns: nobody who brought one of the last
/// seven parts brings the next.
fn crews_took_turns(w: &Seeded) {
    let mut crews: Vec<(Id, BTreeSet<Id>)> = Vec::new();
    for e in logged(w).iter().flat_map(|p| &p.effects) {
        for v in e.events.iter().flatten() {
            if v.name.as_str() != grips::GRIPS {
                continue;
            }
            let h = grips::Holds::read(&Value::Map(v.fields.clone())).unwrap();
            if h.phase == grips::LIFT && crews.last().is_none_or(|(load, _)| *load != h.load) {
                crews.push((h.load, h.holds.iter().map(|g| g.body).collect()));
            }
        }
    }
    let last = &crews[crews.len() - 7..];
    assert!(
        last.windows(2).all(|two| two[0].1.is_disjoint(&two[1].1)),
        "the same ones again: {last:?}"
    );
}

fn run_build(tag: &str, file: &str, hash: &str, n: usize, joints: usize, handoff: bool) {
    run_build_joined(tag, file, hash, (n, joints), handoff, Duration::ZERO);
}

/// [`run_build`], the others joining `late` after the first (#10038).
pub(super) fn run_build_joined(
    tag: &str,
    file: &str,
    hash: &str,
    (n, joints): (usize, usize),
    handoff: bool,
    late: Duration,
) {
    let crew = handoff.then_some(["floater", "medium", "large", "medium"]);
    run_build_as(tag, file, hash, (n, joints), crew, handoff, late);
}

/// [`run_build_joined`] by a `crew` of these bodies: one of the presets each, or "usual" for the usual one.
fn run_build_as(
    tag: &str,
    file: &str,
    hash: &str,
    (n, joints): (usize, usize),
    crew: Option<[&'static str; 4]>,
    handoff: bool,
    late: Duration,
) {
    let d = scratch(tag);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let kinds = root.join("content/kinds");
    let plan = pinned(&kinds.join(format!("{file}.json")), hash);
    let slots = plan.get("slots").unwrap().obj().unwrap();
    let rows = staging(slots, &root, n == 13);
    assert_eq!((slots.len(), rows.len()), (n, n));
    assert_eq!(rows.iter().map(|r| &r.0).collect::<BTreeSet<_>>().len(), n);
    let entries = d.join("entries");
    std::fs::create_dir(&entries).unwrap();
    for group in ["construction", "carpentry"] {
        for f in std::fs::read_dir(kinds.join(group)).unwrap() {
            let f = f.unwrap();
            if f.path().extension().is_some_and(|x| x == "json") {
                let dst = entries.join(f.file_name());
                assert!(!dst.exists());
                std::fs::copy(f.path(), &dst).unwrap();
                assert_eq!(
                    std::fs::read(f.path()).unwrap(),
                    std::fs::read(dst).unwrap()
                );
            }
        }
    }
    std::fs::copy(
        kinds.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .unwrap();
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        5,
        (x / 1000 - 4, z / 1000 - 5),
        Some(&entries),
    );
    let presets = crew.map(|roster| (roster, install_presets(&w, roster)));
    let content = seeded_entries(&w);
    let activity = worldd::activity_kinds::activity_kinds(&content)
        .unwrap()
        .into_iter()
        .find(|a| plain(a.name.as_str()) == "mars:carry_activity")
        .unwrap();
    for (k, entry) in &content {
        let actual = w
            .dir
            .join("entries")
            .join(format!("{}.json", k.replace(':', ".")));
        assert_eq!(
            &json::parse(&std::fs::read_to_string(actual).unwrap()).unwrap(),
            entry
        );
    }
    let content = J::Obj(content);
    let structure = sim::structure::Structure::from_entries(&content);
    let author = creator(0xe3);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_clocked(&w, &socket);
    server.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let ground = |k: &str, dx, dz| on_ground(&w, &rules, k, ((x + dx) * 1000, (z + dz) * 1000));
    let mut ops = vec![ground(field(&plan, "kind"), 0, 0)];
    for (label, dx, dz, yaw) in rows {
        let mut op = ground(
            slot_kind(&slots[number(slots, &label) as usize - 1].1),
            dx,
            dz,
        );
        let Op::Place { name, at, .. } = &mut op else {
            unreachable!()
        };
        *name = ops.len() as u64 + 1;
        at.orientation = Quat::from_yaw_mdeg(yaw).unwrap();
        ops.push(op);
    }
    let ids = place(&w, &socket, author, &ops);
    let site = ids[&1];
    let (mut copy, _) = served_copy(&w);
    let t = copy.tree();
    let mut stock = BTreeSet::new();
    for op in ops {
        let Op::Place { name, kind, at, .. } = op else {
            unreachable!()
        };
        let id = ids[&name];
        let node = t.node(t.handle(id).unwrap()).unwrap();
        assert_eq!(node.kind(), &kind);
        assert_eq!((node.parent(), node.slot()), (Some(w.ground), None));
        let p = node.place().unwrap();
        assert_eq!(p.support, at.support);
        let mut expected = (at.position, at.orientation);
        if plain(kind.as_str()) == "mars:rack_upright_12ft" {
            expected = Load::of(content.get(plain(kind.as_str())).unwrap())
                .unwrap()
                .resting(at.position, at.orientation)
                .unwrap();
        }
        assert_eq!((p.position, p.orientation), expected);
        assert!(
            !t.links_at(id)
                .iter()
                .any(|e| structure.joint(t.ty(e).as_str()))
        );
        if id != site {
            assert!(stock.insert(id))
        }
    }
    assert_eq!(stock.len(), n);
    for i in 1..=n as u64 {
        assert_eq!(in_slot(t, site, i), None)
    }
    let compatible = t
        .children(t.handle(w.ground).unwrap())
        .unwrap()
        .iter()
        .filter_map(|h| t.node(*h))
        .filter(|node| {
            node.slot().is_none()
                && slots
                    .iter()
                    .any(|(_, s)| slot_kind(s) == plain(node.kind().as_str()))
        })
        .map(|node| node.id())
        .collect::<BTreeSet<_>>();
    assert_eq!(compatible, stock);

    let points =
        sim::ground::scene::slot_points(t, t.handle(site).unwrap(), t.handle(w.ground).unwrap())
            .unwrap();
    assert_eq!(points.len(), slots.len());
    for (k, at) in points {
        let xyz = slots[k as usize - 1].1.get("at_mm").unwrap().arr().unwrap();
        assert_eq!(
            at,
            v3(
                (x + num(&xyz[0])) * 1000,
                num(&xyz[1]) * 1000,
                (z + num(&xyz[2])) * 1000
            )
        );
    }
    // Save the log cursor before the setup walk. Only the served world authors the build.
    let mut log = std::fs::File::open(w.dir.join("log")).unwrap();
    let mut base = Vec::new();
    log.read_to_end(&mut base).unwrap();
    let initial = sim::log::recover(&base).unwrap();
    assert!(initial.torn.is_none());
    let mut cursor = sim::log::At {
        record: initial.first + initial.records.len() as u64,
        offset: initial.end as u64,
        crc: initial.last_crc,
    };
    let mut opener = Hand::new(&socket, &w, w.souls[4]);
    let point = |dx: i64, dz: i64| v3((x + dx) * 1000, 0, (z + dz) * 1000);
    // In this test world the rehearsal point is off-map. The served walker names this nearest legal point.
    let clear = point(-10000, -7500);
    opener.walk_to(w.ground, clear);
    let walked = socket_end(&mut opener.s);
    assert_eq!(walked.kind, 1, "opener positioning {walked:?}");
    let foreman = body_at(&w, body_of(&w, opener.soul));
    assert!(flat(foreman, clear) <= sim::orders::ARRIVED);
    let pin = pinned_activity(&w, "mars:carry_activity");
    let got = opener.act("activity:propose", site, BTreeMap::from([(1, pin)]));
    assert_eq!(got.kind, 1, "{got:?}");
    let parent = created_by(&w, &got.entries, "mars:carry_activity@");
    let mut hands = [0, 1, 2, 3].map(|i| Hand::new(&socket, &w, w.souls[i]));
    for (i, h) in hands.iter_mut().enumerate() {
        if i == 1 && !late.is_zero() {
            pass(&w, late);
        }
        h.send("activity:join", parent, BTreeMap::new());
    }
    let mut receipts = BTreeMap::new();
    for h in &mut hands {
        let g = socket_end(&mut h.s);
        assert_eq!(g.kind, 1, "{g:?}");
        assert!(receipts.insert(h.soul, g.entries).is_none());
    }
    assert_eq!(opener.sequence, 2);
    assert!(hands.iter().all(|h| h.sequence == 1));
    let (joined, _) = served_copy(&w);
    let t = joined.tree();
    let node = t.node(t.handle(parent).unwrap()).unwrap();
    assert_eq!(node.kind(), &activity.name);
    assert_eq!(node.parent(), Some(site));
    let ms = replica::activity::Node::from_fields(node.fields())
        .unwrap()
        .members;
    assert_eq!(ms.len(), 4);
    assert_eq!(
        ms.iter().map(|m| m.intent).collect::<BTreeSet<_>>().len(),
        4
    );
    let mut hover = [0; 4];
    if let Some((roster, catalogue)) = presets {
        for (((m, h), preset), hover) in ms.iter().zip(&hands).zip(roster).zip(&mut hover) {
            assert_eq!(m.soul, h.soul);
            if preset == "usual" {
                continue;
            }
            let n = t.node(t.handle(m.body).unwrap()).unwrap();
            let actual = n.fields().get(&BODY);
            let expected = catalogue.find(preset).unwrap();
            assert_eq!(actual, Some(&Value::Bytes(expected.hash.to_vec())));
            assert_eq!(catalogue.build_of(actual).unwrap(), expected.build);
            let support = expected.build.support(w.ground);
            assert_eq!(n.place().unwrap().support, support);
            let Support::Surface { height, .. } = support else {
                panic!("{support:?}")
            };
            *hover = height;
        }
    }
    if handoff {
        return check_handoff(&w, &mut log, &base, cursor, &mut copy, (parent, site), &ms);
    }
    let mut proposals = BTreeMap::new();
    let mut leads = BTreeMap::new();
    let mut feet = vec![foreman];
    let stations = [
        (-3000, -5000),
        (-3500, -4134),
        (-4500, -4134),
        (-5000, -5000),
    ];
    for (((h, m), (dx, dz)), hover) in hands.iter().zip(&ms).zip(stations).zip(hover) {
        assert_eq!(h.soul, m.soul);
        assert!(
            t.links_at(m.soul)
                .iter()
                .any(|e| t.ty(e).as_str() == "souls:body-of"
                    && t.link(e.link).unwrap().1[0] == m.body)
        );
        let body = t.node(t.handle(m.body).unwrap()).unwrap();
        assert_eq!((body.parent(), body.slot()), (Some(w.ground), None));
        let p = point(dx, dz);
        assert_eq!(body.place().unwrap().position, Vec3 { y: hover, ..p });
        let diameter = 2 * sim::ground::HUMAN_RADIUS * 1000;
        assert!(feet.iter().all(|q| flat(*q, p) > diameter));
        feet.push(p);
    }
    for &p in &feet {
        for id in &stock {
            let at = t.node(t.handle(*id).unwrap()).unwrap().place().unwrap();
            assert!(
                !sim::ground::scene::cut_at(
                    t,
                    w.ground,
                    *id,
                    replica::pose::Frame {
                        node: w.ground,
                        slot: None
                    },
                    at.position,
                    at.orientation,
                    sim::ground::HUMAN_RADIUS,
                    p
                )
                .unwrap()
            );
        }
    }
    eprintln!("admitted feet {feet:?}");
    // A frame can use one child for the lay and another for the raise.
    let mut joined_ids = BTreeSet::new();
    let mut steps = BTreeSet::new();
    let mut children = BTreeMap::new();
    let mut pending = String::new();
    let mut release = super::member_steps::SupportRelease::default();
    let mut saw_release_wait = false;
    let mut placed = BTreeMap::new();
    let mut assigned = BTreeMap::new();
    let mut phases = BTreeMap::<Id, Vec<String>>::new();
    let mut held = BTreeSet::new();
    let mut lifted = BTreeSet::new();
    let mut finished = BTreeSet::new();
    let mut last = format!("join before {}", slots[0].0);
    let mut progress = world_tick(&w);
    let mut remaining = slots[0].0.as_str();
    let mut root_starts = 0;
    loop {
        let mut tail = Vec::new();
        log.read_to_end(&mut tail).unwrap();
        let chunk = sim::log::recover_from(&base, &tail, cursor)
            .unwrap()
            .unwrap();
        assert!(chunk.torn.is_none());
        cursor = sim::log::At {
            record: chunk.first + chunk.records.len() as u64,
            offset: chunk.end as u64,
            crc: chunk.last_crc,
        };
        for bytes in chunk.records {
            if sim::recorder::is_input(&bytes) {
                continue;
            }
            let part = Part::read(&bytes).unwrap();
            if part.effects.is_empty() {
                continue;
            }
            structure
                .check(copy.tree(), &part.effects)
                .unwrap_or_else(|r| panic!("{last} {placed:?} {r:?}"));
            copy.apply(&part).unwrap();
            let t = copy.tree();
            for e in &part.effects {
                let env = e.envelope;
                let temporary = release
                    .observe(e, parent, &ms)
                    .unwrap_or_else(|why| panic!("{} us before {remaining} {last} {why}", env.at));
                saw_release_wait |= temporary;
                assert!(!matches!(env.actor, Actor::Creator(_)));
                for v in e.events.iter().flatten() {
                    let f = &v.fields;
                    let event = v.name.as_str();
                    let actor = || {
                        ms.iter()
                            .find(|m| {
                                env.actor == Actor::Soul(m.soul)
                                    && env.cause == Cause::Intent(m.intent)
                            })
                            .expect("original member join")
                    };
                    match event {
                        "souls:activity-joined" if env.node == parent => {
                            let m = actor();
                            assert!(receipts[&m.soul].contains(&env.sequence));
                            assert!(joined_ids.insert(m.intent));
                        }
                        "souls:activity-proposed" => {
                            let (id, intent) = proposal(
                                e,
                                &activity.name,
                                (site, parent, w.ground),
                                (opener.soul, &got.entries),
                                &ms,
                            )
                            .expect("opener receipt or worker join");
                            assert!(proposals.insert(id, intent).is_none());
                        }
                        "souls:activity-joined" | "souls:activity-left" => {
                            actor();
                        }
                        "souls:activity-started" if env.node == parent => {
                            actor();
                            assert!(proposals.remove(&parent).is_some());
                            root_starts += 1;
                        }
                        "souls:activity-started" => {
                            let node = t.node(t.handle(env.node).unwrap()).unwrap();
                            let fields = node.fields();
                            assert_eq!(
                                fields[&worldd::engine::steps::F_MEMBER_ACTIVITY],
                                parent.to_value()
                            );
                            let Value::Array(goal) = &fields[&F_GOAL] else {
                                panic!()
                            };
                            let Value::Array(load) = &fields[&F_LOAD] else {
                                panic!()
                            };
                            let [plan, Value::Uint(slot)] = goal.as_slice() else {
                                panic!()
                            };
                            let id = read_id(&load[0]).unwrap();
                            assert_eq!(plan, &site.to_value());
                            assert!(stock.contains(&id));
                            if let Some(goal) = assigned.insert(id, *slot) {
                                assert_eq!(goal, *slot);
                                assert_eq!(phases[&id], ["souls:lift", "souls:set-down"]);
                            }
                            let crew = replica::activity::Node::from_fields(fields).unwrap();
                            assert_eq!(actor().intent, crew.members[0].intent);
                            assert_eq!(proposals.remove(&env.node), Some(actor().intent));
                            leads.insert(env.node, actor().intent);
                            for m in crew.members {
                                assert!(
                                    ms.iter().any(|p| (p.body, p.intent, p.soul)
                                        == (m.body, m.intent, m.soul))
                                );
                            }
                            assert!(children.insert(env.node, (id, *slot)).is_none());
                            last = format!("take {} {id:?}", slots[*slot as usize - 1].0);
                        }
                        "souls:member-step" => {
                            let m = actor();
                            assert_eq!(f[&2], m.body.to_value());
                            steps.insert(m.intent);
                            last = format!("{:?} {:?} by {:?}", f[&3], f[&4], m.body);
                        }
                        "souls:member-waiting" => {
                            let text = |k| match &f[&k] {
                                Value::Bytes(b) => String::from_utf8(b.clone()).unwrap(),
                                _ => panic!(),
                            };
                            assert_eq!((env.actor, env.cause), (Actor::World, Cause::World));
                            pending = text(2);
                            let joining = pending == "member.crew-missing" && joined_ids.len() < 4;
                            let releasing =
                                temporary && n == 13 && pending == "member.crew-missing";
                            // #8145: a tall one shut in between low parts and its mates changes places with one of them.
                            let instead = pending == "member.place-unreachable"
                                && text(3)
                                    .contains("little room beside something too low for its head");
                            if !pending.is_empty() && !joining && !releasing && !instead {
                                panic!(
                                    "{} us before {remaining} {last} {pending} {} goals={children:?} seated={placed:?}",
                                    env.at,
                                    text(3)
                                )
                            }
                        }
                        "souls:carry-track" => {
                            let child = read_id(&f[&1]).unwrap();
                            let (id, slot) = children[&child];
                            assert_eq!(id.to_value(), f[&2]);
                            let Value::Text(phase) = &f[&3] else { panic!() };
                            let phase = phase.as_str();
                            last = format!("{} {id:?} {phase}", slots[slot as usize - 1].0);
                            let done = matches!(phase, "souls:raised" | "souls:fitted");
                            if done
                                || matches!(
                                    phase,
                                    "souls:lift" | "souls:raise" | "souls:fit" | "souls:set-down"
                                )
                            {
                                assert_eq!(actor().intent, leads[&child]);
                                phases.entry(id).or_default().push(phase.to_owned());
                            }
                            if done {
                                assert_eq!(in_slot(t, site, slot), Some(id));
                                assert!(finished.insert(id));
                            }
                        }
                        grips::GRIPS => {
                            let h = grips::Holds::read(&Value::Map(f.clone())).unwrap();
                            assert!(stock.contains(&h.load));
                            let bodies = h.holds.iter().map(|g| g.body).collect::<BTreeSet<_>>();
                            assert_eq!(bodies.len(), h.holds.len());
                            assert!(bodies.iter().all(|b| ms.iter().any(|m| m.body == *b)));
                            match h.phase.as_str() {
                                grips::LIFT => {
                                    let node = t.node(t.handle(h.load).unwrap()).unwrap();
                                    let load =
                                        Load::of(content.get(plain(node.kind().as_str())).unwrap())
                                            .unwrap();
                                    assert_eq!(load.crew, h.holds.len() as u64);
                                    lifted.insert(h.load);
                                }
                                grips::HELD if h.holds.len() == 1 => {
                                    let slot =
                                        t.node(t.handle(h.load).unwrap()).unwrap().slot().unwrap();
                                    if !structure.braced(t, site).unwrap().contains(&slot) {
                                        held.insert(h.load);
                                    }
                                }
                                grips::RETURN => {
                                    panic!("{} us {last} reversed, {placed:?}", env.at)
                                }
                                _ => {}
                            }
                        }
                        _ => {}
                    }
                }
            }
            for (idx, (label, s)) in slots.iter().enumerate() {
                let k = idx as u64 + 1;
                let id = in_slot(t, site, k);
                if let Some(old) = placed.get(&k) {
                    assert_eq!(id, Some(*old), "{label}");
                    continue;
                }
                if let Some(id) = id {
                    assert!(stock.contains(&id));
                    let p = t.node(t.handle(id).unwrap()).unwrap();
                    assert_eq!(plain(p.kind().as_str()), slot_kind(s));
                    assert_eq!(p.place().unwrap().support, Support::Slot);
                    placed.insert(k, id);
                    remaining = slots
                        .iter()
                        .enumerate()
                        .find(|(k, _)| !placed.contains_key(&(*k as u64 + 1)))
                        .map_or("release", |(_, s)| s.0.as_str());
                    progress = world_tick(&w);
                    eprintln!("{} {label} {id:?} {last}", part.effects[0].envelope.at);
                }
            }
        }
        if placed.len() == n && children.keys().all(|id| copy.tree().handle(*id).is_none()) {
            break;
        }
        assert!(
            world_since(&w, progress) < Duration::from_secs(90),
            "stalled before {remaining} {last} {pending} goals={children:?} seated={placed:?}"
        );
        pass(&w, Duration::from_millis(250));
    }
    assert_eq!((root_starts, joined_ids.len(), assigned.len()), (1, 4, n));
    assert!(proposals.is_empty());
    assert!(pending.is_empty());
    assert!(!saw_release_wait || release.cleared());
    assert_eq!(steps, joined_ids);
    assert_eq!(lifted, stock);
    assert_eq!(finished, stock);
    let t = copy.tree();
    assert!(structure.waits(t, site).unwrap().is_empty());
    for (id, slot) in assigned {
        assert_eq!(placed[&slot], id);
        if slot_kind(&slots[slot as usize - 1].1) == "mars:rack_upright_12ft" {
            assert_eq!(
                phases[&id],
                [
                    "souls:lift",
                    "souls:set-down",
                    "souls:raise",
                    "souls:raised"
                ]
            );
        } else {
            assert_eq!(phases[&id], ["souls:lift", "souls:fit", "souls:fitted"]);
        }
    }
    let braced = structure.braced(t, site).unwrap();
    assert_eq!(braced.len(), 2);
    assert_eq!(held, braced.iter().map(|k| placed[k]).collect());
    let inverse = placed
        .iter()
        .map(|(k, id)| (*id, *k))
        .collect::<BTreeMap<_, _>>();
    assert_eq!(inverse.keys().copied().collect::<BTreeSet<_>>(), stock);
    // Compare the undirected slot pairs, counting each native joint once.
    let mut expected = Vec::new();
    let mut actual = Vec::new();
    let pair = |a: u64, b: u64| (a.min(b), a.max(b));
    for (k, id) in placed {
        let slot = &slots[k as usize - 1].1;
        for j in slot.get("joins").and_then(J::arr).unwrap_or_default() {
            expected.push(pair(k, number(slots, field(j, "to"))));
        }
        for e in t.links_at(id) {
            let (ty, [a, b], ..) = t.link(e.link).unwrap();
            if structure.joint(ty.as_str()) {
                let edge = pair(inverse[&a], inverse[&b]);
                if id == a {
                    actual.push(edge)
                }
            }
        }
    }
    expected.sort();
    actual.sort();
    assert_eq!(expected.len(), joints);
    expected.dedup();
    assert_eq!(expected.len(), joints);
    assert_eq!(expected, actual);
    let root = t.node(t.handle(parent).unwrap()).unwrap();
    assert_eq!(
        replica::activity::Node::from_fields(root.fields())
            .unwrap()
            .members,
        ms
    );
    holders_were_there(&w);
    if n == 13 {
        crews_took_turns(&w);
    }
    let (replay, _) = served_copy(&w);
    assert_eq!(copy.version(), replay.version());
    assert_eq!(
        t.state_hashes_whole().unwrap(),
        replay.tree().state_hashes_whole().unwrap()
    );
    let low = lowered_over_their_places(&w);
    assert_eq!(low, if n == 13 { 2 } else { 0 });
    pass(&w, Duration::from_secs(10));
    stood_back(&w, site, &ms.iter().map(|m| m.body).collect::<Vec<_>>());
}

/// #6499: each part set in from half a metre off or farther to a place lower than it was held is walked in at the height
/// it was held at and lowered over its place, so nobody walks bent over it. How many there were.
fn lowered_over_their_places(w: &Seeded) -> usize {
    let mut ways = BTreeMap::<Id, Vec<Vec3>>::new();
    let mut low = 0;
    for e in logged(w).iter().flat_map(|p| &p.effects) {
        if let Body::Changes(changes) = &e.body {
            for c in changes {
                if let Change::Motion(h) = &c.change
                    && let Some(way) = ways.get_mut(&h.node)
                {
                    way.push(h.pose.position);
                }
            }
        }
        for v in e.events.iter().flatten() {
            if v.name.as_str() != "souls:carry-track" {
                continue;
            }
            let crew = read_id(&v.fields[&1]).unwrap();
            match &v.fields[&3] {
                Value::Text(t) if t.as_str() == "souls:fit" => {
                    ways.insert(crew, Vec::new());
                }
                Value::Text(t) if t.as_str() == "souls:fitted" => {
                    let way = ways.remove(&crew).unwrap();
                    let (held, end) = (way[0], way[way.len() - 1]);
                    if end.y + 100_000 > held.y || flat(held, end) < 500_000 {
                        continue;
                    }
                    low += 1;
                    let mut far = way.iter().filter(|p| flat(**p, end) >= 500_000);
                    assert!(
                        far.all(|p| p.y >= held.y - 50_000),
                        "walked in low: {way:?}"
                    );
                }
                _ => {}
            }
        }
    }
    low
}

/// #6499: `bodies`, who built `site`, stand clear of it and of each other, turned to it: the middles of any two at least
/// 1.2 m apart, each a metre or more from every solid of it.
pub(super) fn stood_back(w: &Seeded, site: Id, bodies: &[Id]) {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    let (h, ground) = (t.handle(site).unwrap(), t.handle(w.ground).unwrap());
    let solids = sim::ground::scene::solids_under(t, h, ground).unwrap();
    assert!(!solids.is_empty());
    let points = sim::ground::scene::slot_points(t, h, ground).unwrap();
    let mean = |of: fn(&Vec3) -> i64| {
        points.iter().map(|(_, p)| of(p)).sum::<i64>() / i64::try_from(points.len()).unwrap()
    };
    let middle = Vec3::new(mean(|p| p.x), 0, mean(|p| p.z));
    let mut poses = BTreeMap::new();
    for part in logged_all(w) {
        if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
            let rows = rows.iter().filter_map(worldd::bodies::read_row);
            poses.extend(rows.map(|(id, pose, _)| (id, pose)));
        }
    }
    let feet: Vec<Vec3> = bodies.iter().map(|b| poses[b].position).collect();
    println!("#6499 stood back: {feet:?} round {middle:?}");
    for (i, (b, p)) in bodies.iter().zip(&feet).enumerate() {
        for q in &feet[..i] {
            assert!(flat(*p, *q) >= 1_200_000, "too near: {feet:?}");
        }
        let near =
            |s: &sim::ground::scene::Solid| sim::ground::cut_round(&s.ring, [p.x, p.z], 1_000);
        assert!(!solids.iter().any(near), "{p:?} is not clear of it");
        let ahead = poses[b].orientation.rotate(Vec3::new(M, 0, 0)).unwrap();
        let (dx, dz) = ((middle.x - p.x) as f64, (middle.z - p.z) as f64);
        let toward = (ahead.x as f64 * dx + ahead.z as f64 * dz) / (M as f64 * dx.hypot(dz));
        assert!(toward > 0.99, "{p:?} looks away from it: {toward}");
    }
}

fn check_handoff(
    w: &Seeded,
    log: &mut std::fs::File,
    base: &[u8],
    mut cursor: sim::log::At,
    copy: &mut replica::apply::Replica,
    (parent, site): (Id, Id),
    members: &[replica::activity::Member],
) {
    let mut holder = None;
    let mut poses = BTreeMap::new();
    let mut first = None;
    let start = world_tick(w);
    loop {
        let mut tail = Vec::new();
        log.read_to_end(&mut tail).unwrap();
        let chunk = sim::log::recover_from(base, &tail, cursor)
            .unwrap()
            .unwrap();
        assert!(chunk.torn.is_none());
        cursor = sim::log::At {
            record: chunk.first + chunk.records.len() as u64,
            offset: chunk.end as u64,
            crc: chunk.last_crc,
        };
        for bytes in chunk.records {
            if sim::recorder::is_input(&bytes) {
                continue;
            }
            let part = Part::read(&bytes).unwrap();
            if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
                for (id, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    // The raise begins while its frame is still held above the ground: nobody climbs beside it.
                    if members.iter().any(|m| m.body == id) {
                        let stood = poses.get(&id).map_or(pose.position.y, |p: &Vec3| p.y);
                        assert_eq!(
                            pose.position.y,
                            stood,
                            "{} leaves the ground",
                            replica::world_model::show(id)
                        );
                    }
                    poses.insert(id, pose.position);
                }
            }
            if part.effects.is_empty() {
                continue;
            }
            copy.apply(&part).unwrap();
            let t = copy.tree();
            let node = |id| t.node(t.handle(id).unwrap()).unwrap();
            assert!(in_slot(t, site, 2).is_none());
            for e in &part.effects {
                let env = e.envelope;
                assert!(!matches!(env.actor, Actor::Creator(_)));
                for v in e.events.iter().flatten() {
                    let f = &v.fields;
                    if v.name.as_str() == "souls:member-waiting"
                        && let Some(Value::Bytes(reason)) = f.get(&2)
                    {
                        assert!(reason.is_empty(), "{}", String::from_utf8_lossy(reason));
                    }
                    if v.name.as_str() != "souls:activity-started" || env.node == parent {
                        continue;
                    }
                    let fields = node(env.node).fields();
                    assert_eq!(
                        fields[&worldd::engine::steps::F_MEMBER_ACTIVITY],
                        parent.to_value()
                    );
                    let Value::Array(load) = &fields[&F_LOAD] else {
                        panic!()
                    };
                    let stock = read_id(&load[0]).unwrap();
                    let crew = replica::activity::Node::from_fields(fields).unwrap();
                    let who = |m: &replica::activity::Member| (m.soul, m.body, m.intent);
                    let Some(seated) = in_slot(t, site, 1) else {
                        assert_eq!(
                            fields[&F_GOAL],
                            Value::Array(vec![site.to_value(), Value::Uint(1)])
                        );
                        assert_eq!(*first.get_or_insert(stock), stock);
                        holder = Some(env.node);
                        continue;
                    };
                    assert_eq!(first, Some(seated));
                    assert_ne!(stock, seated);
                    assert_eq!(
                        fields[&F_GOAL],
                        Value::Array(vec![site.to_value(), Value::Uint(2)])
                    );
                    let h = worldd::engine::holds_on(t, holder.unwrap()).unwrap();
                    assert_eq!((h.load, h.phase.as_str()), (seated, grips::HELD));
                    assert_eq!(h.holds.len(), 1);
                    assert_eq!(h.holds[0].body, members[0].body);
                    assert!(
                        crew.members
                            .iter()
                            .map(who)
                            .eq(members[1..3].iter().map(who))
                    );
                    let joined =
                        replica::activity::Node::from_fields(node(parent).fields()).unwrap();
                    assert!(joined.members.iter().map(who).eq(members.iter().map(who)));
                    let pickup = v3(67_000_000, 0, -26_081_000);
                    assert!(flat(poses[&members[2].body], pickup) <= worldd::bodies::ON_PLACE);
                    assert!(flat(poses[&members[0].body], pickup) > 3 * M);
                    return;
                }
            }
        }
        assert!(
            world_since(w, start) < Duration::from_secs(60),
            "second pickup stalled"
        );
        pass(w, Duration::from_millis(250));
    }
}

#[test]
fn joist_idle_clearance_walks_a_joined_worker_clear() {
    joist_idle_clearance(ClearanceTrial::Joined);
}

#[test]
fn joist_idle_clearance_leaves_a_departed_worker_in_control() {
    joist_idle_clearance(ClearanceTrial::Departed);
}

#[test]
fn joist_idle_clearance_leaves_a_worker_with_an_occupied_hand_in_control() {
    joist_idle_clearance(ClearanceTrial::Occupied);
}

#[test]
fn joist_idle_clearance_uses_a_small_workers_surface_and_spacing() {
    joist_idle_clearance(ClearanceTrial::Small);
}

#[test]
fn joist_idle_clearance_recovers_from_a_displaced_grant_on_the_same_join() {
    joist_idle_clearance(ClearanceTrial::Reserved);
}

#[test]
fn joist_idle_clearance_waits_when_all_exits_are_occupied() {
    joist_idle_clearance(ClearanceTrial::Boxed);
}

#[test]
fn joist_idle_clearance_allows_leave_while_exits_are_occupied() {
    joist_idle_clearance(ClearanceTrial::BoxedLeave);
}

/// #9239: a crew far off is sent to the place its joist is fed from. Once that is picked another Soul walks onto the
/// lead's place there, and stands on it for four seconds: the put is judged as the world is then, so the crew keeps
/// clear of that body, the joist is not set in through it, and it is seated when the body is gone.
#[test]
fn joist_way_taken_by_another_on_the_way_is_never_gone_through() {
    joist_idle_clearance(ClearanceTrial::Taken(true));
}

/// #9185: the same for longer than the crew's walk to its place is tried: it is refused by name, and tried again as soon
/// as the body has moved. Meanwhile the crew has set its joist down and the build says who is in the way (#9201).
#[test]
fn joist_way_taken_past_the_last_try_is_walked_once_it_is_free() {
    joist_idle_clearance(ClearanceTrial::Taken(false));
}

#[derive(PartialEq, Eq)]
enum ClearanceTrial {
    /// For four seconds, or until the build says that the place could not be reached.
    Taken(bool),
    Joined,
    Departed,
    Occupied,
    Small,
    Reserved,
    Boxed,
    BoxedLeave,
}

/// The ground point of a `souls:member-step`.
fn step_to(v: &Value) -> Vec3 {
    let Value::Array(p) = v else {
        panic!("ground point")
    };
    let n = |i: usize| match p[i] {
        Value::Uint(n) => i64::try_from(n).unwrap(),
        Value::Nint(n) => -1 - i64::try_from(n).unwrap(),
        _ => panic!("ground coordinate"),
    };
    Vec3::new(n(0), n(1), n(2))
}

fn joist_idle_clearance(trial: ClearanceTrial) {
    use std::fs;
    let depart = trial == ClearanceTrial::Departed;
    let occupied = trial == ClearanceTrial::Occupied;
    let small = trial == ClearanceTrial::Small;
    let boxed = matches!(trial, ClearanceTrial::Boxed | ClearanceTrial::BoxedLeave);
    let reserved = trial == ClearanceTrial::Reserved;
    let taken = matches!(trial, ClearanceTrial::Taken(_));
    let d = scratch(match trial {
        ClearanceTrial::Taken(true) => "joist-way-taken",
        ClearanceTrial::Taken(_) => "joist-way-taken-long",
        ClearanceTrial::BoxedLeave => "joist-idle-boxed-leave",
        ClearanceTrial::Boxed => "joist-idle-boxed",
        ClearanceTrial::Reserved => "joist-idle-reserved",
        ClearanceTrial::Joined => "joist-idle-joined",
        ClearanceTrial::Departed => "joist-idle-departed",
        ClearanceTrial::Occupied => "joist-idle-occupied",
        ClearanceTrial::Small => "joist-idle-small",
    });
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let kinds = root.join("content/kinds");
    let plan = pinned(
        &kinds.join("construction/deck_single.json"),
        "596e1bda4d284630bdd601c8316e34f8e07d9bcae03a4181c71802b742229887",
    );
    let slots = plan.get("slots").unwrap().obj().unwrap();
    let target = number(slots, "joist_1_1");
    assert_eq!(target, 7);
    let entries = d.join("entries");
    fs::create_dir(&entries).unwrap();
    for group in ["construction", "carpentry"] {
        for entry in fs::read_dir(kinds.join(group)).unwrap() {
            let entry = entry.unwrap();
            if entry.path().extension().is_some_and(|ext| ext == "json") {
                fs::copy(entry.path(), entries.join(entry.file_name())).unwrap();
            }
        }
    }
    fs::copy(
        kinds.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .unwrap();
    if occupied {
        fs::copy(kinds.join("food/apple.json"), entries.join("apple.json")).unwrap();
    }
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        if boxed { 8 } else { 5 },
        (x / 1000 - 4, z / 1000 - 5),
        Some(&entries),
    );
    if small {
        let catalogue = format!(
            r#"{{"format":"souls/bodies/1","bodies":[
                {{"preset":"small","hash":"{}","size":"small","height":1450,"hover":0}}
            ]}}"#,
            "61".repeat(32),
        );
        fs::write(w.dir.join("bodies.json"), catalogue).unwrap();
        let path = w.dir.join("world.json");
        let mut world = json::parse(&fs::read_to_string(&path).unwrap()).unwrap();
        let mut rows = world.get("souls").unwrap().arr().unwrap().to_vec();
        let J::Arr(row) = &mut rows[3] else {
            panic!("Soul row")
        };
        row.push(J::s("small"));
        super::member_steps::set(&mut world, "souls", J::Arr(rows));
        fs::write(path, world.to_json()).unwrap();
    }
    let author = creator(0xe3);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_clocked(&w, &socket);
    server.line("listening ", 120);

    let point = |dx, dz| Vec3::new(x * 1000 + dx, 0, z * 1000 + dz);
    let mut opener = Hand::new(&socket, &w, w.souls[4]);
    opener.walk_to(
        w.ground,
        match taken {
            // 2 m from where the lead will stand, clear of everybody's way.
            true => point(3_451_000, -3_200_000),
            false => point(-10_000_000, -7_500_000),
        },
    );
    assert_eq!(socket_end(&mut opener.s).kind, 1);
    let mut crew = [0, 1, 2, 3].map(|n| Hand::new(&socket, &w, w.souls[n]));
    let (_, rules) = served_copy(&w);
    let ground = |kind, dx, dz| on_ground(&w, &rules, kind, ((x + dx) * 1000, (z + dz) * 1000));
    let mut ops = vec![ground(field(&plan, "kind"), 0, 0)];
    for (i, (_, slot)) in slots.iter().take(6).enumerate() {
        let mut op = ground(slot_kind(slot), 0, 0);
        let Op::Place {
            name, parent, at, ..
        } = &mut op
        else {
            unreachable!()
        };
        *name = i as u64 + 2;
        *parent = Ref::New(1);
        at.slot = Some(i as u64 + 1);
        at.position = Vec3::ZERO;
        at.support = Support::Slot;
        ops.push(op);
    }
    let rows = staging(slots, &root, true);
    let (_, dx, _, yaw) = rows.iter().find(|row| row.0 == "joist_1_1").unwrap();
    let mut joist = ground("mars:two_by_four", *dx, 1178);
    let Op::Place { name, at, .. } = &mut joist else {
        unreachable!()
    };
    *name = target + 1;
    at.orientation = Quat::from_yaw_mdeg(*yaw).unwrap();
    ops.push(joist);
    if occupied {
        let mut apple = ground("eden:apple", 1_420, -850);
        let Op::Place { name, .. } = &mut apple else {
            unreachable!()
        };
        *name = target + 2;
        ops.push(apple);
    }
    let ids = place(&w, &socket, author, &ops);
    let site = ids[&1];
    let stock = ids[&(target + 1)];
    let (copy, _) = served_copy(&w);
    for index in 1..target {
        assert_eq!(in_slot(copy.tree(), site, index), Some(ids[&(index + 1)]));
    }
    assert_eq!(in_slot(copy.tree(), site, target), None);
    let structure = sim::structure::Structure::from_entries(&J::Obj(seeded_entries(&w)));
    assert!(structure.waits(copy.tree(), site).unwrap()[&target].is_empty());

    // Reach the starting stations by ordinary walking around the six seated supports.
    // The fourth worker stands in the next carrier's way.
    let stands = [
        point(959_500, 1_448_000),
        point(-959_500, -1_448_000),
        point(1_022_000, 850_000),
        point(1_020_000, -850_000),
    ];
    for (hand, at) in crew.iter_mut().zip(stands) {
        hand.walk_to(w.ground, at);
    }
    for hand in &mut crew {
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "ordinary starting walk: {got:?}");
    }
    let bodies = crew.each_ref().map(|hand| body_of(&w, hand.soul));
    for (body, target) in bodies.into_iter().zip(stands) {
        let actual = body_at(&w, body);
        assert!(
            flat(actual, target) <= sim::orders::ARRIVED,
            "{actual:?} to {target:?}"
        );
    }

    let apple = occupied.then(|| ids[&(target + 2)]);
    if let Some(apple) = apple {
        let answer = crew[3].act("eden:take", apple, BTreeMap::new());
        assert_eq!(answer.kind, 1, "{answer:?}");
        assert_eq!(where_is(&w, apple).0, Some(bodies[3]));
    }

    // A separate walker reserves the first point at lift time, from where it
    // stands 12 m off. The place planner offers the idle member a nearby spot
    // short of the request. The world picks the idle member's place once the
    // crew's first put is answered, up to 2.4 s after the lift ends (#9186:
    // 1,129 places at 24 a tick), and the walker is still on its way then.
    let contested = point(1_020_000, -2_950_000);
    let mut outside_crew = Vec::new();
    if boxed {
        for (i, at) in [
            point(-2_480_000, -850_000),
            point(2_420_000, -850_000),
            point(1_020_000, -2_250_000),
        ]
        .into_iter()
        .enumerate()
        {
            let mut walker = Hand::new(&socket, &w, w.souls[5 + i]);
            walker.walk_to(w.ground, at);
            let got = socket_end(&mut walker.s);
            assert_eq!(got.kind, 1, "outside worker {i}: {got:?}");
            let feet = body_at(&w, body_of(&w, walker.soul));
            assert!(
                flat(feet, at) <= sim::orders::ARRIVED,
                "outside {i}: {feet:?} to {at:?}"
            );
            outside_crew.push(walker);
        }
    }
    let mut waiting = false;
    let mut opened = false;
    let pin = pinned_activity(&w, "mars:carry_activity");
    let got = opener.act("activity:propose", site, BTreeMap::from([(1, pin)]));
    assert_eq!(got.kind, 1, "{got:?}");
    let parent = created_by(&w, &got.entries, "mars:carry_activity@");
    let mut cursor = logged_all(&w).len();
    for hand in &mut crew {
        hand.send("activity:join", parent, BTreeMap::new());
    }
    for hand in &mut crew {
        assert_eq!(socket_end(&mut hand.s).kind, 1);
    }
    let joined = |tree: &replica::tree::Tree| {
        let node = tree.node(tree.handle(parent).unwrap()).unwrap();
        replica::activity::Node::from_fields(node.fields())
            .unwrap()
            .members
    };
    let members = joined(served_copy(&w).0.tree());
    assert_eq!(members.len(), 4);
    let idle = members.iter().find(|m| m.body == bodies[3]).unwrap();
    let initial = body_at(&w, idle.body);
    let mut feet = bodies.map(|id| body_at(&w, id));
    let mut lift = false;
    let mut lifted = false;
    let mut fitted = false;
    let mut left = false;
    let mut parking = None;
    let mut sent = false;
    let mut retries = 0;
    let mut refused = false;
    let mut redirected = false;
    let mut approaches = 0;
    let mut closest = i64::MAX;
    let mut phase = String::new();
    let mut holders = vec![];
    use replica::kinds::sizes::Size;
    let idle_size = if small { Size::Small } else { Size::Standard };
    let room = 1000 * Size::Standard.apart_mm(idle_size);
    let controlled = depart || occupied;
    let mut near_since = None;
    let mut stopped_at: Option<[Vec3; 2]> = None;
    let mut personal_walk = false;

    // Where the lead stands to feed the joist in (`Taken`), and when the other Soul came to stand there and went.
    let lead_place = point(3_451_000, -1_172_000);
    let mut stood: Option<i64> = None;
    let mut build_said = false;
    let mut gone = None;
    let mut remaining = if taken { 60_000u64 } else { 45_000 };
    while remaining > 0 {
        let ms = if (reserved || taken) && !sent {
            50
        } else {
            250
        };
        pass(&w, Duration::from_millis(ms));
        remaining = remaining.saturating_sub(ms);
        let rows = logged_all(&w);
        for part in &rows[cursor..] {
            if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
                for (id, p, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    if let Some(i) = bodies.iter().position(|body| *body == id) {
                        feet[i] = p.position;
                    }
                }
            }
            if controlled && !personal_walk {
                assert_eq!(feet[3], initial, "no world-authored displacement");
            }
            if let Some(stopped) = stopped_at
                && !personal_walk
            {
                for (then, now) in stopped.into_iter().zip(feet[..2].iter().copied()) {
                    assert!(
                        flat(then, now) <= 50_000,
                        "crew remained stopped throughout the wait"
                    );
                }
            }
            if lifted {
                for (i, worker) in feet[..2].iter().enumerate() {
                    let gap = flat(*worker, feet[3]);
                    closest = closest.min(gap);
                    assert!(
                        gap >= room,
                        "unsafe approach or fitting retreat: {gap} µm, body {} feet {worker:?} idle {:?} phase {phase} holders {holders:?}, personal walk {personal_walk}",
                        bodies[i].counter(),
                        feet[3]
                    );
                    if stood.is_some() && gone.is_none() {
                        let on = body_at(&w, body_of(&w, opener.soul));
                        let gap = flat(*worker, on);
                        assert!(
                            gap >= room,
                            "through the other Soul: {gap} µm, {worker:?} and {on:?}"
                        );
                    }
                }
            }
            for e in &part.effects {
                for event in e.events.iter().flatten() {
                    let f = &event.fields;
                    if event.name.as_str() == grips::GRIPS
                        && let Some(h) = grips::Holds::read(&Value::Map(f.clone()))
                        && h.load == stock
                    {
                        holders = h.holds.iter().map(|hand| hand.body.counter()).collect();
                    }
                    if boxed
                        && event.name.as_str() == "souls:member-waiting"
                        && e.envelope.node == parent
                        && f.get(&2) == Some(&Value::Bytes(b"member.clearance-waiting".to_vec()))
                    {
                        assert_eq!(approaches, 0);
                        assert!(parking.is_none());
                        waiting = true;
                    }
                    match event.name.as_str() {
                        "souls:member-step" if read_id(&f[&2]).unwrap() == idle.body => {
                            assert!(!controlled, "the ineligible worker received a member order");
                            assert_eq!(e.envelope.node, parent);
                            assert_eq!(e.envelope.actor, Actor::Soul(idle.soul));
                            assert_eq!(e.envelope.cause, Cause::Intent(idle.intent));
                            let at = step_to(&f[&5]);
                            let old = parking.replace(at);
                            if !reserved {
                                assert!(old.is_none());
                            } else if !refused {
                                if old.is_none() {
                                    let on = body_at(&w, body_of(&w, opener.soul));
                                    assert!(
                                        flat(on, contested) > 2_000_000,
                                        "the walker is still on its way as the place is picked: {on:?}"
                                    );
                                }
                                assert_eq!(at, contested);
                                if old.is_some() {
                                    retries += 1;
                                    assert!(retries <= worldd::bodies::PLACES_AGAIN + 1);
                                }
                            } else {
                                assert_ne!(at, contested);
                                redirected = true;
                            }
                        }
                        "souls:member-waiting"
                            if (taken || (reserved && e.envelope.node == parent))
                                && f.get(&2)
                                    == Some(&Value::Bytes(
                                        b"member.place-unreachable".to_vec(),
                                    )) =>
                        {
                            if reserved {
                                assert_eq!(parking, Some(contested));
                                assert_eq!(approaches, 0);
                            }
                            if taken && e.envelope.node == parent {
                                // #9202: the build's words and its stated fact name the same body, the one on the
                                // lead's place.
                                let on = body_of(&w, opener.soul);
                                let Some(Value::Bytes(words)) = f.get(&3) else {
                                    panic!("the build's words: {f:?}")
                                };
                                let words = String::from_utf8_lossy(words).into_owned();
                                eprintln!("the build says {words:?}, tested {:?}", f.get(&5));
                                let named = format!("{} is in the way", show(on));
                                assert!(words.contains(&named), "{words}");
                                assert_eq!(f.get(&5), Some(&on.to_value()));
                                assert_eq!(f.get(&8), Some(&Value::Uint(target)));
                                build_said = true;
                            }
                            refused = true;
                        }
                        "souls:member-step" if lifted && read_id(&f[&2]).unwrap() == bodies[0] => {
                            if reserved {
                                assert!(redirected, "wait for clearance even between retries");
                            }
                            assert!(!boxed || opened, "lead before exit opened");
                            if taken {
                                let to = step_to(&f[&5]);
                                assert!(
                                    flat(to, lead_place) <= worldd::bodies::ON_PLACE,
                                    "the place the other Soul stands on is the lead's: {to:?}"
                                );
                            }
                            approaches += 1;
                            if !controlled {
                                let at = parking
                                    .expect("the joined worker clears before the loaded lead");
                                assert!(flat(feet[3], at) <= worldd::bodies::ON_PLACE);
                            }
                        }
                        "souls:carry-track" if read_id(&f[&2]).unwrap() == stock => {
                            let Value::Text(track_phase) = &f[&3] else {
                                panic!("carry phase")
                            };
                            phase = track_phase.as_str().to_string();
                            match phase.as_str() {
                                "souls:lift" => lift = true,
                                "souls:lifted" => lifted = true,
                                "souls:fitted" => fitted = true,
                                _ => {}
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        cursor = rows.len();
        if waiting && !opened {
            assert_eq!(feet[3], initial);
            if trial == ClearanceTrial::BoxedLeave {
                let got = crew[3].act("activity:leave", parent, BTreeMap::new());
                assert_eq!(got.kind, 1, "{got:?}");
                let live = served_copy(&w).0;
                assert!(!joined(live.tree()).iter().any(|m| m.body == idle.body));
                assert_eq!(body_at(&w, idle.body), initial);
                assert_eq!(in_slot(live.tree(), site, target), None);
                return;
            }
            for (hand, at) in outside_crew.iter_mut().zip([
                point(-5_000_000, -850_000),
                point(6_000_000, -850_000),
                point(1_020_000, -6_500_000),
            ]) {
                hand.walk_to(w.ground, at);
            }
            for hand in &mut outside_crew {
                assert_eq!(socket_end(&mut hand.s).kind, 1);
            }
            opened = true;
        }
        if taken && parking.is_some() {
            let on = body_at(&w, body_of(&w, opener.soul));
            if !sent {
                assert_eq!(approaches, 0, "the crew has not set off yet");
                opener.walk_to(w.ground, lead_place);
                sent = true;
            } else if stood.is_none() && flat(on, lead_place) <= sim::orders::ARRIVED {
                stood = Some(world_tick(&w));
            } else if let Some(at) = stood
                && gone.is_none()
                && match trial {
                    ClearanceTrial::Taken(false) => refused,
                    _ => world_since(&w, at) >= Duration::from_secs(4),
                }
            {
                assert!(approaches > 0, "the crew came while it stood there");
                assert!(!fitted, "set in with a body on the lead's place");
                opener.walk_to(w.ground, point(3_451_000, -7_000_000));
                gone = Some(world_tick(&w));
            }
        }
        if reserved && lift && !sent {
            opener.walk_to(w.ground, contested);
            sent = true;
        }
        if depart && lift && !left {
            let got = crew[3].act("activity:leave", parent, BTreeMap::new());
            assert_eq!(got.kind, 1, "{got:?}");
            assert!(
                !joined(served_copy(&w).0.tree())
                    .iter()
                    .any(|m| m.body == idle.body)
            );
            left = true;
        }
        if controlled && !personal_walk && lifted && approaches > 0 && closest < room + 50_000 {
            let since = *near_since.get_or_insert_with(|| world_tick(&w));
            let blocked_for = world_since(&w, since);
            if blocked_for >= Duration::from_secs(8) {
                stopped_at.get_or_insert([feet[0], feet[1]]);
                if blocked_for >= Duration::from_secs(10) {
                    assert!(!fitted, "the crew had to wait for actual clearance");
                    if !left {
                        let got = crew[3].act("activity:leave", parent, BTreeMap::new());
                        assert_eq!(got.kind, 1, "{got:?}");
                        assert!(
                            !joined(served_copy(&w).0.tree())
                                .iter()
                                .any(|m| m.body == idle.body)
                        );
                        left = true;
                    }
                    let own_point = point(1_020_000, 200_000);
                    crew[3].walk_to(w.ground, own_point);
                    assert_eq!(socket_end(&mut crew[3].s).kind, 1);
                    assert!(flat(body_at(&w, idle.body), own_point) <= sim::orders::ARRIVED);
                    personal_walk = true;
                }
            }
        }
        if fitted {
            break;
        }
    }
    assert!(!boxed || (waiting && opened));
    assert!(
        !taken || gone.is_some(),
        "the other Soul came to stand there: {stood:?}"
    );
    let live = served_copy(&w).0;
    eprintln!(
        "joist departure={depart} lifted={lifted} left={left} closest={closest} feet={feet:?}"
    );
    assert!(lifted, "ordinary crew lifted the original joist");
    assert!(approaches > 0, "loaded lead took the fitting approach");
    assert!(fitted, "the original joist seats after physical clearance");
    assert_eq!(in_slot(live.tree(), site, target), Some(stock));
    if let Some(gone) = gone {
        let after = world_since(&w, gone);
        eprintln!("seated {after:?} after the other Soul went, refused {refused}");
        // Its walk off the place, the crew's last metres and the set-in: far less than the minute a stalled put waits.
        assert!(
            after < Duration::from_secs(20),
            "{after:?} with the way free"
        );
        assert_eq!(refused, trial == ClearanceTrial::Taken(false));
        assert_eq!(build_said, refused, "the build says it too");
    }
    if controlled {
        assert!(left && parking.is_none() && personal_walk);
        assert!(
            closest < room + 50_000,
            "the worker physically blocked the crew"
        );
        if let Some(apple) = apple {
            assert_eq!(where_is(&w, apple).0, Some(bodies[3]));
        }
    } else {
        assert!(parking.is_some());
        if reserved || boxed {
            let members = joined(live.tree());
            assert!(
                members
                    .iter()
                    .any(|m| m.body == idle.body && m.intent == idle.intent)
            );
        }
        if reserved {
            assert!(sent && retries > 0 && refused && redirected);
            let members = joined(live.tree());
            assert!(
                members
                    .iter()
                    .any(|m| m.body == idle.body && m.intent == idle.intent)
            );
            let at = body_at(&w, body_of(&w, opener.soul));
            assert!(flat(at, contested) <= sim::orders::ARRIVED);
        }
    }
}

#[test]
fn eleventh_joist_directs_the_idle_worker_clear_on_its_original_join() {
    eleventh_joist("joist-last-blocked", 2_250_000, true);
}

#[test]
fn eleventh_joist_leaves_a_near_miss_in_control() {
    // The logged pass ends around +1.796 m. At +2.350 m the idle body
    // has about 613 mm separation from that endpoint, above 560 mm.
    eleventh_joist("joist-last-near", 2_350_000, false);
}

fn eleventh_joist(tag: &str, idle_z: i64, blocked: bool) {
    use replica::kinds::sizes::Size;
    let d = scratch(tag);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let plan = pinned(
        &root.join("content/kinds/construction/deck_single.json"),
        "596e1bda4d284630bdd601c8316e34f8e07d9bcae03a4181c71802b742229887",
    );
    let slots = plan.get("slots").unwrap().obj().unwrap();
    let target = number(slots, "joist_1_5");
    assert_eq!(target, 11);

    let _ = super::shade::shade_world(&d, false);
    let entries = d.join("entries");
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        5,
        (x / 1000 - 4, z / 1000 - 5),
        Some(&entries),
    );
    let author = creator(0xe3);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_clocked(&w, &socket);
    server.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let ground = |kind, dx, dz| on_ground(&w, &rules, kind, ((x + dx) * 1000, (z + dz) * 1000));
    let mut ops = vec![ground(field(&plan, "kind"), 0, 0)];
    for (i, (_, slot)) in slots.iter().take((target - 1) as usize).enumerate() {
        let mut op = ground(slot_kind(slot), 0, 0);
        let Op::Place {
            name, parent, at, ..
        } = &mut op
        else {
            unreachable!()
        };
        *name = i as u64 + 2;
        *parent = Ref::New(1);
        at.slot = Some(i as u64 + 1);
        at.position = Vec3::ZERO;
        at.support = Support::Slot;
        ops.push(op);
    }
    // The original build chose the piece from this stock point for slot 11.
    let (_, dx, dz, yaw) = staging(slots, &root, true)
        .into_iter()
        .find(|row| row.0 == "joist_1_2")
        .unwrap();
    let mut joist = ground(slot_kind(&slots[(target - 1) as usize].1), dx, dz);
    let Op::Place { name, at, .. } = &mut joist else {
        unreachable!()
    };
    *name = target + 1;
    at.orientation = Quat::from_yaw_mdeg(yaw).unwrap();
    ops.push(joist);
    let ids = place(&w, &socket, author, &ops);
    let (site, stock) = (ids[&1], ids[&(target + 1)]);
    let supports = |t: &replica::tree::Tree| {
        for n in 1..target {
            assert_eq!(
                in_slot(t, site, n),
                Some(ids[&(n + 1)]),
                "support {n} remains seated"
            );
        }
        for n in target + 1..=slots.len() as u64 {
            assert_eq!(
                in_slot(t, site, n),
                None,
                "nothing beyond the final joist is fitted"
            );
        }
    };
    let (copy, _) = served_copy(&w);
    supports(copy.tree());
    assert_eq!(in_slot(copy.tree(), site, target), None);
    assert_eq!(place_in(copy.tree(), w.ground, stock).0, Some(w.ground));
    let structure = sim::structure::Structure::from_entries(&J::Obj(seeded_entries(&w)));
    assert!(structure.waits(copy.tree(), site).unwrap()[&target].is_empty());

    let point = |dx, dz| v3(x * 1000 + dx, 0, z * 1000 + dz);
    let mut opener = Hand::new(&socket, &w, w.souls[4]);
    opener.walk_to(w.ground, point(-10_000_000, -7_500_000));
    assert_eq!(socket_end(&mut opener.s).kind, 1);
    let mut crew = [0, 1, 2, 3].map(|i| Hand::new(&socket, &w, w.souls[i]));
    // Full-build feet after joist_1_4, with worker four at its last recorded station.
    let stations = [
        point(1_082_000, 578_000),
        point(1_287_000, 1_179_000),
        point(1_022_000, idle_z),
        point(1_022_000, -2_950_000),
    ];
    for (hand, at) in crew.iter_mut().zip(stations) {
        hand.walk_to(w.ground, at);
    }
    for (hand, at) in crew.iter_mut().zip(stations) {
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "ordinary walk to {at:?}: {got:?}");
        let feet = body_at(&w, body_of(&w, hand.soul));
        assert!(
            flat(feet, at) <= sim::orders::ARRIVED,
            "station {at:?}, reached {feet:?}"
        );
    }
    let got = opener.act(
        "activity:propose",
        site,
        BTreeMap::from([(1, pinned_activity(&w, "mars:carry_activity"))]),
    );
    assert_eq!(got.kind, 1, "propose the final fit: {got:?}");
    let parent = created_by(&w, &got.entries, "mars:carry_activity@");
    let mut cursor = logged_all(&w).len();
    for hand in &mut crew {
        hand.send("activity:join", parent, BTreeMap::new());
    }
    for hand in &mut crew {
        assert_eq!(socket_end(&mut hand.s).kind, 1, "one original join");
    }
    let members = |tree: &replica::tree::Tree| {
        let node = tree.node(tree.handle(parent).unwrap()).unwrap();
        replica::activity::Node::from_fields(node.fields())
            .unwrap()
            .members
    };
    let original = members(served_copy(&w).0.tree());
    let bodies = crew.each_ref().map(|h| body_of(&w, h.soul));
    assert_eq!(original.iter().map(|m| m.body).collect::<Vec<_>>(), bodies);
    let [lead, back, idle, other] = original.as_slice() else {
        panic!("four original joins")
    };
    let authored = |e: &Effect, m: &replica::activity::Member| {
        assert_eq!(
            (e.envelope.actor, e.envelope.cause),
            (Actor::Soul(m.soul), Cause::Intent(m.intent))
        );
    };
    let mut feet = bodies.map(|body| body_at(&w, body));
    let initial_idle = feet[2];
    let initial_other = feet[3];
    let mut closest = i64::MAX;
    let mut samples = 0;
    let mut lifted = false;
    let mut fitted = false;
    let mut fitting = false;
    let mut clear_to = None;
    let mut last_wait = None;
    let room = 1000 * Size::Standard.apart_mm(Size::Standard);
    let start = world_tick(&w);
    while world_since(&w, start) < Duration::from_secs(35) && !fitted {
        pass(&w, Duration::from_millis(250));
        let rows = logged_all(&w);
        for row in &rows[cursor..] {
            if let Some(Value::Array(poses)) = row.rest.get(&answers::BODIES) {
                for (body, pose, _) in poses.iter().filter_map(worldd::bodies::read_row) {
                    if let Some(i) = bodies.iter().position(|b| *b == body) {
                        assert_eq!((pose.frame.node, pose.frame.slot), (w.ground, None));
                        feet[i] = pose.position;
                    }
                }
                if lifted {
                    let gap = feet[..2].iter().map(|p| flat(*p, feet[2])).min().unwrap();
                    closest = closest.min(gap);
                    samples += 1;
                    assert!(
                        gap >= room,
                        "tick {:?}: {gap} µm between a carrier and the idle worker",
                        row.rest.get(&answers::TICK)
                    );
                    assert_eq!(
                        feet[3], initial_other,
                        "the opposite idle worker did not need to move"
                    );
                    if !blocked {
                        assert_eq!(
                            feet[2], initial_idle,
                            "a near miss needs no clearance movement"
                        );
                    }
                }
            }
            for effect in &row.effects {
                for event in effect.events.iter().flatten() {
                    let fields = &event.fields;
                    match event.name.as_str() {
                        "souls:member-waiting" if effect.envelope.node == parent => {
                            last_wait = fields.get(&3).and_then(|v| match v {
                                Value::Bytes(b) => Some(String::from_utf8_lossy(b).into_owned()),
                                _ => None,
                            });
                        }
                        "souls:member-step" if lifted && effect.envelope.node == parent => {
                            if fields.get(&2) == Some(&idle.body.to_value()) {
                                assert!(blocked, "a near miss must not be ordered clear");
                                authored(effect, idle);
                                let Some(Value::Array(p)) = fields.get(&5) else {
                                    panic!("clearance destination")
                                };
                                let coord = |i| match p[i] {
                                    Value::Uint(n) => i64::try_from(n).unwrap(),
                                    Value::Nint(n) => -1 - i64::try_from(n).unwrap(),
                                    _ => panic!("clearance coordinate"),
                                };
                                clear_to = Some(v3(coord(0), coord(1), coord(2)));
                            }
                            assert_ne!(
                                fields.get(&2),
                                Some(&other.body.to_value()),
                                "no order for the other idle body"
                            );
                        }
                        grips::GRIPS if fields.get(&2) == Some(&stock.to_value()) => {
                            let holds = grips::Holds::read(&Value::Map(fields.clone())).unwrap();
                            if holds.phase == grips::LIFT {
                                let pair =
                                    holds.holds.iter().map(|h| h.body).collect::<BTreeSet<_>>();
                                assert_eq!(pair, BTreeSet::from([lead.body, back.body]));
                                lifted = true;
                            }
                        }
                        "souls:carry-track" if fields.get(&2) == Some(&stock.to_value()) => {
                            match fields.get(&3) {
                                Some(Value::Text(n)) if n.as_str() == "souls:lift" => {
                                    authored(effect, lead)
                                }
                                Some(Value::Text(n)) if n.as_str() == "souls:fit" && blocked => {
                                    fitting = true;
                                    let destination = clear_to.expect(
                                        "the blocking idle worker has a clearance order before fit",
                                    );
                                    assert!(
                                        flat(feet[2], destination) <= worldd::bodies::ON_PLACE,
                                        "fit waits for physical clearance"
                                    );
                                    assert_ne!(feet[2], initial_idle, "the blocker had to move");
                                }
                                Some(Value::Text(n)) if n.as_str() == "souls:fitted" => {
                                    assert!(
                                        !blocked || fitting,
                                        "fit must start before completion"
                                    );
                                    authored(effect, lead);
                                    fitted = true;
                                }
                                _ => {}
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        cursor = rows.len();
    }
    let (copy, _) = served_copy(&w);
    supports(copy.tree());
    assert_eq!(
        members(copy.tree()),
        original,
        "no changed join, role or membership"
    );
    assert!(
        crew.iter().all(|h| h.sequence == 2),
        "only a setup walk and one join each"
    );
    assert!(
        fitted,
        "final joist never fitted; last wait: {last_wait:?}, clearance {clear_to:?}, nearest {closest} µm ({samples} rows)"
    );
    assert!(
        lifted && samples > 0,
        "the fit ran with recorded physical body positions"
    );
    assert_eq!(clear_to.is_some(), blocked);
    assert_eq!(in_slot(copy.tree(), site, target), Some(stock));
}
