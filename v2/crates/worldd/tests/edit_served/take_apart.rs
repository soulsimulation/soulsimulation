//! #7793: the shipped single bay, its two frames and four beams put in by four joins from the rack battery's yard, is
//! taken down again by four joins: what four Souls with real clients do, on the test clock. In that yard two of the
//! beams lay inside the bay and two beyond its east side.
use super::member_bay::{pinned, place, slot_kind, staging};
use super::*;
use replica::world_model::{plain, show};
use std::collections::BTreeSet;

/// The served bay with its beams in, its take-apart proposed and joined by the four members west of it.
struct Yard {
    w: Seeded,
    _s: Served,
    hands: Vec<Hand>,
    /// Each beam, and where it lay before the build.
    beams: Vec<(String, Id, Vec3)>,
    bodies: Vec<Id>,
    apart: Id,
}

fn at(dx: i64, dz: i64) -> Vec3 {
    v3(
        (testworld::SITE_X + dx) * 1000,
        0,
        (testworld::YARD_Z + dz) * 1000,
    )
}

fn walk_all(hands: &mut [Hand], ground: Id, to: &[(usize, Vec3)], what: &str) {
    for (k, p) in to {
        hands[*k].crew = None;
        hands[*k].walk_to(ground, *p);
    }
    for (k, _) in to {
        let got = socket_end(&mut hands[*k].s);
        assert_eq!(got.kind, 1, "{what}: Soul {}: {got:?}", k + 1);
    }
}

/// Every node of the world on `ground`, under whatever it is in.
fn nodes(t: &replica::tree::Tree, ground: Id) -> Vec<Id> {
    let mut out = vec![ground];
    let mut k = 0;
    while k < out.len() {
        let kids = t.children(t.handle(out[k]).unwrap()).unwrap_or(&[]);
        out.extend(kids.iter().filter_map(|h| Some(t.node(*h)?.id())));
        k += 1;
    }
    out
}

/// Soul 5 opens activity `kind` on `site`, and the four join it.
fn open(w: &Seeded, hands: &mut [Hand], site: Id, kind: &str) -> Id {
    let propose = BTreeMap::from([(1, pinned_activity(w, kind))]);
    let got = hands[4].act("activity:propose", site, propose);
    assert_eq!(got.kind, 1, "{kind}: {got:?}");
    let made = created_by(w, &got.entries, &format!("{kind}@"));
    for (k, h) in hands.iter_mut().take(4).enumerate() {
        let got = h.act("activity:join", made, BTreeMap::new());
        assert_eq!(got.kind, 1, "{kind}: Soul {} joins: {got:?}", k + 1);
    }
    made
}

impl Yard {
    fn built(tag: &str) -> Yard {
        let d = scratch(tag);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let kinds = root.join("content/kinds");
        let plan = kinds.join("construction/deck_single.json");
        let hash = replica::encode::to_hex(&replica::ids::sha256(&std::fs::read(&plan).unwrap()));
        let plan = pinned(&plan, &hash);
        let slots = plan.get("slots").unwrap().obj().unwrap();
        let entries = d.join("entries");
        std::fs::create_dir(&entries).unwrap();
        for f in std::fs::read_dir(kinds.join("construction")).unwrap() {
            let f = f.unwrap().path();
            if f.extension().is_some_and(|x| x == "json") {
                std::fs::copy(&f, entries.join(f.file_name().unwrap())).unwrap();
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
        let author = creator(0xe3);
        static_creator(&w, author.0);
        let socket = d.join("s");
        let s = serve_clocked(&w, &socket);
        s.line("listening ", 120);
        let (_, rules) = served_copy(&w);
        let bay = on_ground(&w, &rules, "mars:deck_single", (x * 1000, z * 1000));
        let mut ops = vec![bay];
        let mut rows = staging(slots, &root, true);
        for r in &mut rows {
            // Clear of where the four stand before they take the bay down.
            if r.0 == "sheet_1_1" {
                (r.1, r.2) = (-2_500, 5_500);
            }
        }
        for (label, dx, dz, yaw) in &rows {
            let kind = slot_kind(&slots.iter().find(|s| s.0 == *label).unwrap().1);
            let mut op = on_ground(&w, &rules, kind, ((x + dx) * 1000, (z + dz) * 1000));
            let Op::Place { name, at, .. } = &mut op else {
                unreachable!()
            };
            *name = ops.len() as u64 + 1;
            at.orientation = Quat::from_yaw_mdeg(*yaw).unwrap();
            ops.push(op);
        }
        let ids = place(&w, &socket, author, &ops);
        let site = ids[&1];
        let named = |start: &str| -> Vec<(String, Id, Vec3)> {
            let of = rows.iter().enumerate();
            of.filter(|(_, r)| r.0.starts_with(start))
                .map(|(i, r)| (r.0.clone(), ids[&(i as u64 + 2)], at(r.1, r.2)))
                .collect()
        };
        let (frames, beams) = (named("frame"), named("beam"));
        let mut hands: Vec<Hand> = w
            .souls
            .iter()
            .map(|soul| Hand::new(&socket, &w, *soul))
            .collect();
        walk_all(
            &mut hands,
            w.ground,
            &[(4, at(-10_000, -7_500))],
            "the opener",
        );
        let build = open(&w, &mut hands, site, "mars:carry_activity");
        let from = world_tick(&w);
        while frames
            .iter()
            .chain(&beams)
            .any(|(_, id, _)| where_is(&w, *id).0 != Some(site))
        {
            assert!(
                world_since(&w, from) < Duration::from_secs(300),
                "the frames and the beams in their places"
            );
            pass(&w, Duration::from_secs(1));
        }
        for (k, h) in hands.iter_mut().take(4).enumerate() {
            let got = h.act("activity:leave", build, BTreeMap::new());
            assert_eq!(got.kind, 1, "Soul {} leaves the build: {got:?}", k + 1);
        }
        walk_all(
            &mut hands,
            w.ground,
            &[(4, at(-9_000, -6_000))],
            "the opener",
        );
        let four: Vec<_> = [-1_200, -400, 400, 1_200]
            .into_iter()
            .enumerate()
            .map(|(k, dz)| (k, at(-3_000, dz)))
            .collect();
        walk_all(&mut hands, w.ground, &four, "the four west of the bay");
        let bodies = w.souls.iter().map(|s| body_of(&w, *s)).collect();
        let apart = open(&w, &mut hands, site, "mars:take_apart_activity");
        Yard {
            w,
            _s: s,
            hands,
            beams,
            bodies,
            apart,
        }
    }

    /// The beams that lie on the ground in no crew's hands.
    fn down(&self) -> BTreeSet<String> {
        let (copy, _) = served_copy(&self.w);
        let on = |id: &Id| {
            place_in(copy.tree(), self.w.ground, *id).0 == Some(self.w.ground)
                && crews_on(&self.w, *id).0 == 0
        };
        let down = self.beams.iter().filter(|(_, id, _)| on(id));
        down.map(|(k, ..)| k.clone()).collect()
    }

    /// Where everybody and every beam is, and what the take-apart and its crews say they wait for.
    fn seen(&self) -> String {
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        let mm = |p: Vec3| {
            let o = at(0, 0);
            [(p.x - o.x) / 1000, p.y / 1000, (p.z - o.z) / 1000]
        };
        let all = nodes(t, self.w.ground);
        let mut out = String::new();
        for (k, b) in self.bodies.iter().enumerate() {
            let p = mm(body_at(&self.w, *b));
            out += &format!("\n  Soul {} {} at {p:?}", k + 1, show(*b));
            for a in &all {
                let n = t.node(t.handle(*a).unwrap()).unwrap();
                if replica::activity::Node::from_fields(n.fields())
                    .is_ok_and(|x| x.members.iter().any(|m| m.body == *b))
                {
                    out += &format!(", in {} on {:?}", show(*a), n.parent().map(show));
                }
            }
        }
        for (k, id, _) in &self.beams {
            let (on, slot, p) = place_in(t, self.w.ground, *id);
            out += &format!("\n  {k} in {:?} place {slot:?} {:?}", on.map(show), mm(p));
        }
        for a in &all {
            let n = t.node(t.handle(*a).unwrap()).unwrap();
            if let Some(Value::Map(f)) = n.fields().get(&sim::activity::F_MEMBER_WAIT)
                && let (Some(Value::Bytes(a)), Some(Value::Bytes(b))) = (f.get(&2), f.get(&3))
            {
                let (a, b) = (String::from_utf8_lossy(a), String::from_utf8_lossy(b));
                let k = plain(n.kind().as_str());
                out += &format!("\n  {k} {} says {a}: {b}", show(n.id()));
            }
        }
        out
    }
}

/// What the world said of walks that ended and of waits, from its `from`th part on.
fn said(w: &Seeded, from: usize) -> (usize, String) {
    let parts = logged(w);
    let mut out = String::new();
    for e in parts.iter().skip(from).flat_map(|p| p.effects.iter()) {
        for ev in e.events.iter().flatten() {
            let name = ev.name.as_str();
            if ["move-ended", "waiting", "wait", "set-down", "partner"]
                .iter()
                .any(|k| name.contains(k))
            {
                let f: Vec<String> = ev
                    .fields
                    .iter()
                    .map(|(k, v)| match v {
                        Value::Bytes(b) => format!("{k}={}", String::from_utf8_lossy(b)),
                        v => format!("{k}={v:?}"),
                    })
                    .collect();
                out += &format!("\n    {name} by {:?}: {}", e.envelope.cause, f.join("; "));
            }
        }
    }
    (parts.len(), out)
}

/// The four beams come down by the four joins, each to where it lay.
#[test]
fn i7793_four_joins_take_the_shipped_bays_beams_down_in_the_batterys_yard() {
    let mut y = Yard::built("take-apart-yard");
    let from = world_tick(&y.w);
    let mut seen = BTreeSet::new();
    let mut last = from;
    let (mut read, _) = said(&y.w, 0);
    let (copy, _) = served_copy(&y.w);
    for id in nodes(copy.tree(), y.w.ground) {
        let (on, slot, p) = place_in(copy.tree(), y.w.ground, id);
        if on == Some(y.w.ground) {
            let o = at(0, 0);
            let k = copy
                .tree()
                .node(copy.tree().handle(id).unwrap())
                .unwrap()
                .kind()
                .to_owned();
            println!(
                "  {} {} {slot:?} at {} {}",
                show(id),
                k.as_str(),
                (p.x - o.x) / 1000,
                (p.z - o.z) / 1000
            );
        }
    }
    while seen.len() < y.beams.len() {
        pass(&y.w, Duration::from_secs(1));
        if world_since(&y.w, last) < Duration::from_secs(60) {
            let (n, words) = said(&y.w, read);
            read = n;
            println!("{:?}:{}{words}", world_since(&y.w, from), y.seen());
        }
        for k in y.down() {
            if seen.insert(k.clone()) {
                println!("{k} down after {:?}", world_since(&y.w, from));
                last = world_tick(&y.w);
            }
        }
        if world_since(&y.w, last) > Duration::from_secs(60) {
            println!("still for a minute:{}", y.seen());
            pass(&y.w, Duration::from_secs(60));
            println!("a minute on:{}", y.seen());
            for h in y.hands.iter_mut().take(4) {
                h.send("activity:leave", y.apart, BTreeMap::new());
            }
            for _ in 0..6 {
                pass(&y.w, Duration::from_secs(15));
                let (n, words) = said(&y.w, read);
                read = n;
                println!("after the leaves:{}{words}", y.seen());
            }
            panic!("{} of the four beams down", seen.len());
        }
    }
    for (k, id, lay) in &y.beams {
        let (_, _, p) = where_is(&y.w, *id);
        let off = (i128::from(p.x - lay.x).pow(2) + i128::from(p.z - lay.z).pow(2)).isqrt() / 1000;
        println!("{k} lies {off} mm from where it lay");
        assert!(off <= 1_000, "{k} {off} mm from where it lay");
    }
}

/// Who is in `activity`, by body.
fn who(w: &Seeded, activity: Id) -> Vec<Id> {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    let node = t.handle(activity).and_then(|h| t.node(h));
    node.and_then(|n| replica::activity::Node::from_fields(n.fields()).ok())
        .map(|n| n.members.iter().map(|m| m.body).collect())
        .unwrap_or_default()
}

/// The two who carry a beam out leave as it hangs between a frame's post and the frame's holder: each is told at once
/// that its leave is accepted and under way, the beam goes down once it is clear of the holder, and both are out. A
/// leave that waits is said to be under way again before the gateway would take the world for stopped (30 s).
#[test]
fn i7793_two_who_carry_a_beam_out_leave_and_one_who_holds_is_told_its_leave_goes_on() {
    let mut y = Yard::built("take-apart-leaves");
    let from = world_tick(&y.w);
    // The second beam in its crew's hands, on the far side of the holders from where it lay.
    let (beam, crew) = loop {
        assert!(
            world_since(&y.w, from) < Duration::from_secs(180),
            "a second beam in its crew's hands:{}",
            y.seen()
        );
        pass(&y.w, Duration::from_millis(500));
        let down = y.down();
        let (copy, _) = served_copy(&y.w);
        let held = y.beams.iter().find_map(|(_, id, _)| {
            let on = place_in(copy.tree(), y.w.ground, *id).0?;
            (on != y.w.ground && !who(&y.w, on).is_empty()).then_some((*id, on))
        });
        if let Some(h) = held.filter(|_| down.len() == 1) {
            break h;
        }
    };
    let carriers = who(&y.w, crew);
    let hand = |b: &Id| y.bodies.iter().position(|x| x == b).unwrap();
    let ks: Vec<usize> = carriers.iter().map(hand).collect();
    assert_eq!(ks.len(), 2, "two carry it");
    println!("the leaves of {ks:?}:{}", y.seen());
    for k in &ks {
        y.hands[*k].send("activity:leave", y.apart, BTreeMap::new());
    }
    let asked = world_tick(&y.w);
    while who(&y.w, y.apart).iter().any(|b| carriers.contains(b)) {
        assert!(
            world_since(&y.w, asked) < Duration::from_secs(60),
            "both out of the take-down:{}",
            y.seen()
        );
        pass(&y.w, Duration::from_secs(1));
    }
    println!("both out after {:?}", world_since(&y.w, asked));
    for k in &ks {
        let got = socket_end(&mut y.hands[*k].s);
        assert_eq!(got.kind, 1, "Soul {} left: {got:?}", k + 1);
    }
    pass(&y.w, Duration::from_secs(3));
    let (on, _, p) = where_is(&y.w, beam);
    println!("the beam under {:?} at {p:?}:{}", on.map(show), y.seen());
    assert_eq!(on, Some(y.w.ground), "the beam is down");

    // One who holds a frame with beams still in it: its leave waits, and it is told so at once and every ten seconds.
    let k = (0..4).find(|k| !ks.contains(k)).unwrap();
    y.hands[k].send("activity:leave", y.apart, BTreeMap::new());
    pass(&y.w, Duration::from_secs(35));
    for n in 0..4 {
        let got = socket_read(&mut y.hands[k].s);
        assert_eq!(
            got.kind, 3,
            "told {n} times that its leave goes on: {got:?}"
        );
    }
}
