//! #7793: the shipped single bay, its two frames and four beams put in by four joins from the rack battery's yard, is
//! taken down again by four joins: what four Souls with real clients do, on the test clock. In that yard two of the
//! beams lay inside the bay and two beyond its east side.
use super::member_bay::{edit_from, pinned, place, slot_kind, staging};
use super::*;
use replica::world_model::{plain, show};
use std::collections::BTreeSet;

/// The served bay with its beams in, its take-apart proposed and joined by the four members west of it.
struct Yard {
    w: Seeded,
    socket: PathBuf,
    _s: Served,
    hands: Vec<Hand>,
    /// Each beam, and where it lay before the build.
    beams: Vec<(String, Id, Vec3)>,
    bodies: Vec<Id>,
    apart: Id,
    /// The creator of the yard, and the number of its next edit.
    author: (Id, Actor),
    edits: u64,
    obstruction: Option<(Id, Id)>,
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

enum BeforeJoining {
    Clear,
    CoveredPile,
    PrivateFrames,
}

impl Yard {
    fn built(tag: &str) -> Yard {
        Self::prepare(tag, BeforeJoining::Clear)
    }

    fn prepare(tag: &str, before: BeforeJoining) -> Yard {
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
        // Stage the obstruction while the four stand still. An edit checked before a body moves and
        // committed after it moves must be refused, and would test the edit guard instead of the pile.
        if matches!(before, BeforeJoining::PrivateFrames) {
            let marks: Vec<_> = frames
                .iter()
                .map(|(_, frame, _)| Op::Set {
                    node: Ref::Node(*frame),
                    field: replica::who_may::F_ACCESS,
                    to: Value::Uint(2),
                })
                .collect();
            edit_from(&w, &socket, author, 100, &marks, false);
        }
        let obstruction = matches!(before, BeforeJoining::CoveredPile).then(|| {
            let (_, beam, lay) = beams.iter().find(|b| b.0 == "beam_1_high_r").unwrap();
            // A flat sheet is below the overlap rule's 50 mm threshold. A second beam laid
            // across the pile is solid and reaches beyond both outermost landing points.
            // Run between the two loose joists beside the pile, 578 mm apart.
            let mut block = on_ground(&w, &rules, "mars:deck_beam", (lay.x, lay.z + 280_000));
            let Op::Place { at, .. } = &mut block else {
                unreachable!()
            };
            at.orientation = Quat::from_yaw_mdeg(90_000).unwrap();
            (
                *beam,
                edit_from(&w, &socket, author, 100, &[block], false)[&1],
            )
        });
        let apart = open(&w, &mut hands, site, "mars:take_apart_activity");
        Yard {
            w,
            socket,
            _s: s,
            hands,
            beams,
            bodies,
            apart,
            author,
            edits: 200,
            obstruction,
        }
    }

    /// The creator's edit of the yard.
    fn edit(&mut self, op: Op) -> BTreeMap<u64, Id> {
        self.edits += 100;
        edit_from(&self.w, &self.socket, self.author, self.edits, &[op], true)
    }

    /// Waits until a crew has a beam in its hands with `down` of them on the ground: the beam, its crew and which of
    /// the four are in it.
    fn in_hands(&self, down: usize) -> (Id, Id, Vec<usize>) {
        let from = world_tick(&self.w);
        loop {
            assert!(
                world_since(&self.w, from) < Duration::from_secs(180),
                "a beam in its crew's hands:{}",
                self.seen()
            );
            pass(&self.w, Duration::from_millis(500));
            if self.down().len() != down {
                continue;
            }
            let (copy, _) = served_copy(&self.w);
            for (_, id, _) in &self.beams {
                let Some(on) = place_in(copy.tree(), self.w.ground, *id).0 else {
                    continue;
                };
                let crew = who(&self.w, on);
                if on != self.w.ground && crew.len() == 2 {
                    let hand = |b: &Id| self.bodies.iter().position(|x| x == b).unwrap();
                    return (*id, on, crew.iter().map(hand).collect());
                }
            }
        }
    }

    /// The Souls `ks` leave the take-down; both are out, and answered so, within a minute.
    fn leave(&mut self, ks: &[usize]) {
        for k in ks {
            self.hands[*k].send("activity:leave", self.apart, BTreeMap::new());
        }
        let asked = world_tick(&self.w);
        let out = |y: &Yard| {
            let there = who(&y.w, y.apart);
            ks.iter().all(|k| !there.contains(&y.bodies[*k]))
        };
        while !out(self) {
            assert!(
                world_since(&self.w, asked) < Duration::from_secs(60),
                "Souls {ks:?} (from 0) out of the take-down:{}",
                self.seen()
            );
            pass(&self.w, Duration::from_secs(1));
        }
        println!("{ks:?} out after {:?}", world_since(&self.w, asked));
        for k in ks {
            let got = socket_end(&mut self.hands[*k].s);
            assert_eq!(got.kind, 1, "Soul {} left: {got:?}", k + 1);
        }
    }

    /// Wait for the members to be told which beam cannot be laid, after all adjacent places were tried.
    fn covered(&self, beam: Id, crew: Id) -> Id {
        let (covered, block) = self.obstruction.expect("a block on the pile");
        assert_eq!(beam, covered, "the crew took the obstructed beam");
        let from = world_tick(&self.w);
        let leader = who(&self.w, crew)[0];
        let mut stood = (body_at(&self.w, leader), from);
        let mut said = false;
        loop {
            let reason = super::teardown::build_says(&self.w, self.apart);
            // A new route or another spot beside the pile must not buy another ten silent seconds.
            let feet = body_at(&self.w, leader);
            if (feet.x - stood.0.x).abs() + (feet.z - stood.0.z).abs() >= 100_000 {
                stood = (feet, world_tick(&self.w));
            }
            if world_since(&self.w, stood.1) >= Duration::from_secs(11) {
                let words = reason
                    .as_ref()
                    .unwrap_or_else(|| panic!("no word after ten seconds:{}", self.seen()));
                if !said {
                    println!(
                        "after {:?} standing still, the take-down says {words}",
                        world_since(&self.w, stood.1)
                    );
                    said = true;
                }
            }
            if reason
                .is_some_and(|s| s.starts_with("member.lay-blocked: ") && s.contains(&show(beam)))
            {
                assert_eq!(
                    where_is(&self.w, beam).0,
                    Some(crew),
                    "its crew still holds it"
                );
                break;
            }
            assert!(
                world_since(&self.w, from) < Duration::from_secs(240),
                "the crew says that its ground is taken:{}",
                self.seen()
            );
            pass(&self.w, Duration::from_secs(1));
        }
        println!(
            "blocked after {:?}:{}",
            world_since(&self.w, from),
            self.seen()
        );
        block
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

/// The four beams come down by the four joins, each to where it lay.
#[test]
fn i7793_four_joins_take_the_shipped_bays_beams_down_in_the_batterys_yard() {
    let y = Yard::built("take-apart-yard");
    let from = world_tick(&y.w);
    let mut seen = BTreeSet::new();
    let mut last = from;
    while seen.len() < y.beams.len() {
        pass(&y.w, Duration::from_secs(1));
        for k in y.down() {
            if seen.insert(k.clone()) {
                println!("{k} down after {:?}", world_since(&y.w, from));
                last = world_tick(&y.w);
            }
        }
        assert!(
            world_since(&y.w, last) <= Duration::from_secs(60),
            "{} of the four beams down, no progress for a minute:{}",
            seen.len(),
            y.seen()
        );
    }
    for (k, id, lay) in &y.beams {
        let (on, _, p) = where_is(&y.w, *id);
        assert_eq!(on, Some(y.w.ground), "{k} still on the ground");
        assert_eq!(joints_at(&y.w, *id), 0, "{k} detached");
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
    // The second beam in its crew's hands, on the far side of the holders from where it lay.
    let (beam, _, ks) = y.in_hands(1);
    println!("the leaves of {ks:?}:{}", y.seen());
    y.leave(&ks);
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

/// A block lies where a beam lay: its crew tries beside it, says that it cannot lay the beam down, and holds it. The
/// block gone, the beam comes down there with nobody asking. With the block left in place, the crew can leave.
#[test]
fn i7793_a_beam_whose_ground_is_taken_comes_down_once_it_is_clear_and_its_crew_can_leave() {
    let mut y = Yard::prepare("take-apart-taken", BeforeJoining::CoveredPile);
    let (beam, crew, _) = y.in_hands(0);
    let block = y.covered(beam, crew);
    y.edit(Op::Remove {
        node: Ref::Node(block),
    });
    let cleared = world_tick(&y.w);
    while y.down().is_empty() {
        assert!(
            world_since(&y.w, cleared) < Duration::from_secs(50),
            "the beam comes down once its ground is clear:{}",
            y.seen()
        );
        pass(&y.w, Duration::from_secs(1));
    }
    let lay = y.beams.iter().find(|b| b.1 == beam).unwrap().2;
    let (_, _, p) = where_is(&y.w, beam);
    let off = (i128::from(p.x - lay.x).pow(2) + i128::from(p.z - lay.z).pow(2)).isqrt() / 1000;
    println!(
        "down {:?} after its ground was clear, {off} mm from where it lay",
        world_since(&y.w, cleared)
    );
    assert!(off <= 1_000, "{off} mm from where it lay");

    assert_eq!(
        where_is(&y.w, beam).0,
        Some(y.w.ground),
        "the obstructed beam came down"
    );
    drop(y);

    let mut y = Yard::prepare("take-apart-still-taken", BeforeJoining::CoveredPile);
    let (beam, crew, ks) = y.in_hands(0);
    let block = y.covered(beam, crew);
    y.leave(&ks);
    pass(&y.w, Duration::from_secs(3));
    let on = where_is(&y.w, beam).0;
    assert_eq!(on, Some(y.w.ground), "the beam is down:{}", y.seen());
    assert_eq!(
        where_is(&y.w, block).0,
        Some(y.w.ground),
        "the block was never moved"
    );
    let (copy, _) = served_copy(&y.w);
    let [a, b] = [beam, block].map(|id| {
        let t = copy.tree();
        let n = t.node(t.handle(id).unwrap()).unwrap();
        let at = n.place().unwrap();
        let mut boxes =
            replica::kinds::solid::now(n.fields(), at.position, at.orientation).unwrap();
        assert_eq!(boxes.len(), 1);
        let shape = boxes.pop().unwrap();
        println!(
            "after leave {} at {:?} with outline {:?}, heights {}..{}",
            show(id),
            at.position,
            shape.ring,
            shape.y0,
            shape.y1
        );
        shape
    });
    assert!(
        a.y0 >= b.y1 || b.y0 >= a.y1 || !sim::activity::carry::overlap(&a.ring, &b.ring),
        "the released beam crosses the pile"
    );
}

/// A standing frame cannot be assigned to holders or named in a shared wait if it is private.
#[test]
fn i7793_private_frames_are_neither_named_nor_assigned_to_holders() {
    let y = Yard::prepare("take-apart-private", BeforeJoining::PrivateFrames);
    pass(&y.w, Duration::from_secs(12));
    assert_eq!(
        super::teardown::build_says(&y.w, y.apart).as_deref(),
        Some("object.private: "),
    );
    let (copy, _) = served_copy(&y.w);
    let t = copy.tree();
    for a in nodes(t, y.w.ground) {
        let n = t.node(t.handle(a).unwrap()).unwrap();
        assert_ne!(
            n.fields().get(&worldd::engine::steps::F_MEMBER_ACTIVITY),
            Some(&y.apart.to_value()),
            "no crew formed on a private frame",
        );
    }
}

#[test]
fn i7793_record_one_beam() {
    let y = Yard::built("beam-film");
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut recorder = std::process::Command::new("node")
        .arg("tools/playtest/beam.browser.mjs")
        .current_dir(repo)
        .env("SCENES", &y.w.dir)
        .spawn()
        .unwrap();
    for _ in 0..120 {
        if y.w.dir.join("ready").exists() || recorder.try_wait().unwrap().is_some() {
            break;
        }
        pass(&y.w, Duration::from_millis(100));
        std::thread::sleep(Duration::from_secs(1));
    }
    assert!(y.w.dir.join("ready").exists(), "the camera started");
    let (beam, crew, _) = y.in_hands(0);
    let start = world_tick(&y.w) - 35;
    while y.down().is_empty() {
        assert!(world_tick(&y.w) - start < 900, "first beam still up");
        pass(&y.w, Duration::from_millis(250));
        std::thread::sleep(Duration::from_millis(100));
    }
    let end = world_tick(&y.w) + 20;
    pass(&y.w, Duration::from_secs(4));
    let (_, _, lay) = y.beams.iter().find(|r| r.1 == beam).unwrap();
    let (parent, _, pos) = where_is(&y.w, beam);
    println!("beam from tick {start} through {end}, pile {lay:?} landed {pos:?}");
    assert_eq!(parent, Some(y.w.ground));
    assert_eq!(joints_at(&y.w, beam), 0);
    assert!(
        i128::from(pos.x - lay.x).pow(2) + i128::from(pos.z - lay.z).pow(2) <= 1_000_000_000_000
    );
    std::fs::write(y.w.dir.join("done"), format!("[{start},{end}]")).unwrap();
    use replica::effects::{Body, Change, TransferRec};
    use sim::activity::carry::grips::{GRIPS, Holds};
    let subjects = |node| node == beam || node == crew || y.bodies.contains(&node);
    println!(
        "film beam {} crew {} bodies {:?}",
        show(beam),
        show(crew),
        y.bodies.iter().copied().map(show).collect::<Vec<_>>()
    );
    for p in logged_all(&y.w) {
        if let (Some(Value::Uint(tick)), Some(Value::Array(rows))) =
            (p.rest.get(&answers::TICK), p.rest.get(&answers::BODIES))
        {
            if (start - 15..=end).contains(&(*tick as i64)) {
                for (id, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    if subjects(id) {
                        println!(
                            "restart {tick} {} {:?} {:?}",
                            show(id),
                            pose.position,
                            pose.orientation
                        );
                    }
                }
            }
        }
        for e in &p.effects {
            let us = e.envelope.at;
            let tick = us / 50_000;
            if !(start - 30..=end + 5).contains(&tick) {
                continue;
            }
            for ev in e
                .events
                .iter()
                .flatten()
                .filter(|ev| ev.name.as_str() == GRIPS)
            {
                if let Some(h) = Holds::read(&Value::Map(ev.fields.clone())) {
                    if h.load == beam {
                        println!("grips {tick} {us} {h:?}");
                    }
                }
            }
            match &e.body {
                Body::Changes(cs) => {
                    for c in cs {
                        match &c.change {
                            Change::Motion(m) if subjects(m.node) => println!(
                                "motion {tick} {} {} {:?} {:?}",
                                m.at,
                                show(m.node),
                                m.pose.position,
                                m.pose.orientation
                            ),
                            Change::Reparent { node, pose, .. } if subjects(*node) => {
                                println!("reparent {tick} {us} {} {pose:?}", show(*node))
                            }
                            _ => (),
                        }
                    }
                }
                Body::Transfer(TransferRec::Leave { node, pose, .. }) if subjects(*node) => {
                    println!("transfer {tick} {us} {} {pose:?}", show(*node))
                }
                Body::Transfer(TransferRec::Arrive { transfer, .. }) => {
                    println!("arrive {tick} {us} {}", show(*transfer))
                }
                _ => (),
            }
        }
    }
    assert!(recorder.wait().unwrap().success());
}
