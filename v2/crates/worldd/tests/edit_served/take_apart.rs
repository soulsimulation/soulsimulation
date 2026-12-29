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
    /// #7794: every place of the bay is filled, from the yard as the battery lays it out.
    Whole,
    /// #7794: the same, and the four join from where the build left them.
    WholeAsLeft,
    /// #7794, an assembly that is no rack: a timber shade's two bents, which nothing turns, and its two rails.
    Shade,
    /// #11474: the same, each rail lay a little askew, and a beam lies across its pile.
    CoveredShade,
    CoveredPile,
    PrivateFrames,
    AtEnd,
}

impl Yard {
    fn built(tag: &str) -> Yard {
        Self::prepare(tag, BeforeJoining::Clear)
    }

    fn prepare(tag: &str, before: BeforeJoining) -> Yard {
        let d = scratch(tag);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let kinds = root.join("content/kinds");
        let shade = matches!(before, BeforeJoining::Shade | BeforeJoining::CoveredShade);
        let plan = kinds.join(match shade {
            true => "carpentry/shade_site.json",
            false => "construction/deck_single.json",
        });
        let hash = replica::encode::to_hex(&replica::ids::sha256(&std::fs::read(&plan).unwrap()));
        let plan = pinned(&plan, &hash);
        let slots = plan.get("slots").unwrap().obj().unwrap();
        let entries = d.join("entries");
        std::fs::create_dir(&entries).unwrap();
        for group in ["construction", "carpentry"] {
            for f in std::fs::read_dir(kinds.join(group)).unwrap() {
                let f = f.unwrap().path();
                if f.extension().is_some_and(|x| x == "json") {
                    std::fs::copy(&f, entries.join(f.file_name().unwrap())).unwrap();
                }
            }
        }
        std::fs::copy(
            kinds.join("body/humanoid.json"),
            entries.join("humanoid.json"),
        )
        .unwrap();
        let panel = super::deck_kinds::hand_panel("panel", 40);
        std::fs::write(entries.join("panel.json"), panel).unwrap();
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
        // #11485: every step of the crew that has the first part out is refused, for as long as it holds it.
        let stops = [("WORLDD_TEST_STOPS", "0:1")];
        let stops: &[_] = if tag.starts_with("stopped-") {
            &stops
        } else {
            &[]
        };
        let s = serve_clocked_env(&w, &socket, stops);
        s.line("listening ", 120);
        let (_, rules) = served_copy(&w);
        let kind = plan.get("kind").unwrap().str().unwrap();
        let bay = on_ground(&w, &rules, kind, (x * 1000, z * 1000));
        let mut ops = vec![bay];
        let mut rows = staging(slots, &root, !shade);
        // The cloth takes four to carry: a take-apart's crews are of two.
        rows.retain(|r| r.0 != "cloth");
        let whole = shade || matches!(before, BeforeJoining::Whole | BeforeJoining::WholeAsLeft);
        for r in rows.iter_mut().filter(|_| !whole) {
            // Clear of where the four stand before they take the bay down.
            if r.0 == "sheet_1_1" {
                (r.1, r.2) = (-2_500, 5_500);
            }
        }
        for r in rows.iter_mut().filter(|r| r.0.starts_with("rail")) {
            if matches!(before, BeforeJoining::CoveredShade) {
                r.3 += ASKEW;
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
        // Where each part's node lies, not where it was asked for: what stands later has its foot there.
        let laid: Vec<(String, Id, Vec3)> = rows
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let id = ids[&(i as u64 + 2)];
                (r.0.clone(), id, where_is(&w, id).2)
            })
            .collect();
        let named = |start: &str| -> Vec<(String, Id, Vec3)> {
            let of = laid.iter().filter(|r| r.0.starts_with(start));
            of.cloned().collect()
        };
        let frames = named(if shade { "bent" } else { "frame" });
        let beams = named(if whole { "" } else { "beam" });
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
        let mut previous = None;
        while frames
            .iter()
            .chain(&beams)
            .any(|(_, id, _)| where_is(&w, *id).0 != Some(site))
        {
            let why = super::teardown::build_says(&w, build);
            if why != previous {
                println!(
                    "building before take-down at {:?}: {why:?}",
                    world_since(&w, from)
                );
                previous = why;
            }
            assert!(
                world_since(&w, from) < Duration::from_secs(if whole { 900 } else { 300 }),
                "the frames and the beams in their places, last wait {previous:?}, parts {:?}",
                frames
                    .iter()
                    .chain(&beams)
                    .map(|(label, id, _)| (label, where_is(&w, *id)))
                    .collect::<Vec<_>>()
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
        if !matches!(before, BeforeJoining::WholeAsLeft) {
            walk_all(&mut hands, w.ground, &four, "the four west of the bay");
        }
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
        if matches!(before, BeforeJoining::CoveredShade) {
            let rails = beams.iter().filter(|b| b.0.starts_with("rail"));
            let blocks: Vec<Op> = rails
                .zip(1..)
                .map(|((_, _, lay), n)| {
                    // Outwards from the shade, and between the two of the four who stand west of it.
                    let out = (lay.x - at(0, 0).x).signum();
                    let to = (lay.x + out * 400_000, lay.z + 800_000);
                    let mut block = on_ground(&w, &rules, "mars:deck_beam", to);
                    let Op::Place { name, at, .. } = &mut block else {
                        unreachable!()
                    };
                    *name = n;
                    at.orientation = Quat::from_yaw_mdeg(90_000).unwrap();
                    block
                })
                .collect();
            assert_eq!(blocks.len(), 2);
            edit_from(&w, &socket, author, 100, &blocks, false);
        }
        if matches!(before, BeforeJoining::AtEnd) {
            walk_all(
                &mut hands,
                w.ground,
                &[(4, at(672, 1885))],
                "the bystander at the end",
            );
        }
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

    /// #9353: replay the actual slot pose and the body samples published
    /// for each tick, including ticks when only the feet moved. These beams
    /// use the same default grip middle as the carry admission rule.
    fn check_pickups(&self, expected: usize) {
        use sim::activity::carry::{GRIP_REACH, grips};
        let (end, _) = served_copy(&self.w);
        let mut view = replica::apply::Replica::start(end.header().stored()).unwrap();
        let mut feet = BTreeMap::new();
        let mut first = BTreeSet::new();
        let mut carried = BTreeSet::new();
        let mut highest = 0;
        let mut samples = 0;
        let mut tick = 0;
        let mut joined = false;
        let log = logged_all(&self.w);
        for (i, row) in log.iter().enumerate() {
            if !row.effects.is_empty() {
                view.apply(row).unwrap();
            }
            if let Some(Value::Array(rows)) = row.rest.get(&answers::BODIES) {
                for (body, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    feet.insert(body, pose.position);
                }
            }
            if let Some(Value::Uint(t)) = row.rest.get(&answers::TICK) {
                tick = *t;
            }
            if log
                .get(i + 1)
                .is_some_and(|r| r.rest.get(&answers::TICK) == Some(&Value::Uint(tick)))
            {
                continue;
            }
            let tree = view.tree();
            joined |= tree.handle(self.apart).is_some();
            if !joined {
                continue;
            }
            for (_, load, _) in &self.beams {
                if carried.contains(load) {
                    continue;
                }
                let part = tree.node(tree.handle(*load).unwrap()).unwrap();
                let Some(crew) = part.parent() else {
                    continue;
                };
                let Some(held) = worldd::engine::holds_on(tree, crew) else {
                    continue;
                };
                if held.load != *load {
                    continue;
                }
                if held.phase == grips::LIFT {
                    first.insert(*load);
                } else if held.phase == grips::CARRY {
                    assert!(first.contains(load), "a lift before carry at {tick}");
                    carried.insert(*load);
                } else {
                    continue;
                }
                let slot = part.place().unwrap();
                let n = tree.node(tree.handle(crew).unwrap()).unwrap();
                let frame = n.place().unwrap();
                let members = replica::activity::Node::from_fields(n.fields())
                    .unwrap()
                    .members;
                assert_eq!(held.holds.len(), 2, "both grips at {tick}");
                for h in &held.holds {
                    assert!(members.iter().any(|m| m.body == h.body));
                    let grip = slot
                        .position
                        .plus(slot.orientation.rotate(h.middle()).unwrap())
                        .unwrap();
                    let target = frame
                        .position
                        .plus(frame.orientation.rotate(grip).unwrap())
                        .unwrap();
                    let at = feet[&h.body];
                    let d = target.minus(at).unwrap();
                    let squared = i128::from(d.x).pow(2) + i128::from(d.z).pow(2);
                    assert!(
                        squared <= i128::from(GRIP_REACH).pow(2),
                        "{} tick {tick} at {at:?} to {target:?} is {} µm",
                        show(h.body),
                        squared.isqrt()
                    );
                    highest = highest.max(squared.isqrt());
                    samples += 1;
                }
            }
        }
        assert_eq!(first.len(), expected);
        assert!(samples >= 2 * expected);
        println!("{samples} pickup samples, farthest grip {highest} µm");
    }

    /// How many lay-downs by one holder alone were judged since this was last asked, as the world says each.
    fn lay_downs(&self) -> usize {
        let said = self._s.lines.try_iter();
        said.filter(|l| l.contains("carry.check: lay-down "))
            .count()
    }

    /// Soul 5, far off, takes `panel` up and sets it down there: how long the world took to answer the set-down, which
    /// changes the walkers' ground.
    fn sets_down(&mut self, panel: Id) -> Duration {
        let thing = vec![Value::Bytes(b"thing".to_vec()), panel.to_value()];
        let named = Value::Array(vec![Value::Array(thing)]);
        let named = BTreeMap::from([(1, named)]);
        let got = self.hands[4].act("eden:pick_up", self.bodies[4], named);
        assert_eq!(got.kind, 1, "Soul 5 takes the panel up: {got:?}");
        let here = Value::Text(Name::new("place:here").unwrap());
        let asked = world_tick(&self.w);
        let got = self.hands[4].act("hands:set-down", panel, BTreeMap::from([(1, here)]));
        assert_eq!(got.kind, 1, "Soul 5 sets the panel down: {got:?}");
        world_since(&self.w, asked)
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

    /// The Souls `ks` ask to leave the take-down, and are out of it, however long the others take to let them go.
    fn are_out(&mut self, ks: &[usize]) {
        for k in ks {
            self.hands[*k].send("activity:leave", self.apart, BTreeMap::new());
        }
        let asked = world_tick(&self.w);
        loop {
            let there = who(&self.w, self.apart);
            if ks.iter().all(|k| !there.contains(&self.bodies[*k])) {
                break;
            }
            assert!(
                world_since(&self.w, asked) < Duration::from_secs(240),
                "Souls {ks:?} (from 0) out of the take-down:{}",
                self.seen()
            );
            pass(&self.w, Duration::from_secs(1));
        }
        println!("out after {:?}", world_since(&self.w, asked));
        for k in ks {
            let got = socket_end(&mut self.hands[*k].s);
            assert_eq!(got.kind, 1, "Soul {} left: {got:?}", k + 1);
        }
    }

    /// Soul `k`, which held at `from` and is out of the take-down, is at least a metre off, by itself.
    fn steps_clear(&self, k: usize, from: Vec3) {
        let out = world_tick(&self.w);
        loop {
            let p = body_at(&self.w, self.bodies[k]);
            let off = i128::from(p.x - from.x).pow(2) + i128::from(p.z - from.z).pow(2);
            if off >= 1_000_000_i128.pow(2) {
                println!("it is {} mm off", off.isqrt() / 1000);
                return;
            }
            assert!(
                world_since(&self.w, out) < Duration::from_secs(20),
                "Soul {} steps clear:{}",
                k + 1,
                self.seen()
            );
            pass(&self.w, Duration::from_millis(500));
        }
    }

    /// `parts`, which stood, lie on the ground in nobody's hands within three minutes.
    fn lies(&self, parts: &[Id]) {
        let from = world_tick(&self.w);
        let lies = |id: &Id| {
            where_is(&self.w, *id).0 == Some(self.w.ground) && crews_on(&self.w, *id).0 == 0
        };
        while !parts.iter().all(lies) {
            assert!(
                world_since(&self.w, from) < Duration::from_secs(180),
                "what stood is down:{}",
                self.seen()
            );
            pass(&self.w, Duration::from_secs(1));
        }
        println!("what stood is down {:?} later", world_since(&self.w, from));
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
    y.check_pickups(y.beams.len());
    for (k, id, lay) in &y.beams {
        let (on, _, p) = where_is(&y.w, *id);
        assert_eq!(on, Some(y.w.ground), "{k} still on the ground");
        assert_eq!(joints_at(&y.w, *id), 0, "{k} detached");
        let off = (i128::from(p.x - lay.x).pow(2) + i128::from(p.z - lay.z).pow(2)).isqrt() / 1000;
        println!("{k} lies {off} mm from where it lay");
        assert!(off <= 1_000, "{k} {off} mm from where it lay");
    }
}

/// Every part of what stands in `y` comes down by the four joins, each to where it lay.
fn all_down(y: &Yard) {
    rest_down(y, None);
}

/// The same from the middle on: `but`, set down on its way, may lie where that was.
fn rest_down(y: &Yard, but: Option<Id>) {
    let (from, began) = (world_tick(&y.w), std::time::Instant::now());
    // A world started again runs on the machine's clock.
    let now = || match world_tick(&y.w) {
        0 => began.elapsed(),
        _ => world_since(&y.w, from),
    };
    let (mut seen, mut last, mut said) = (BTreeSet::new(), now(), None);
    while seen.len() < y.beams.len() {
        pass(&y.w, Duration::from_secs(2));
        // One copy for each look: a copy reads the world's whole log.
        let (copy, _) = served_copy(&y.w);
        let t = copy.tree();
        let why = super::teardown::says_in(t, y.apart);
        if why != said {
            println!("{:?}: {why:?}", now());
            said = why;
        }
        for (k, id, lay) in &y.beams {
            // Down is out of its place, out of everybody's hands and at its pile: a standing part is laid down first.
            let (on, _, p) = place_in(t, y.w.ground, *id);
            let off = (i128::from(p.x - lay.x).pow(2) + i128::from(p.z - lay.z).pow(2)).isqrt();
            if on == Some(y.w.ground)
                && (off <= 1_000_000 || but == Some(*id))
                && crews_in(t, *id).0 == 0
                && seen.insert(k.clone())
            {
                last = now();
                println!("{k} down after {last:?}");
            }
        }
        assert!(
            now().saturating_sub(last) <= Duration::from_secs(120),
            "{} of the {} parts down, no progress for two minutes, last wait {said:?}:{}",
            seen.len(),
            y.beams.len(),
            y.seen()
        );
    }
    for (k, id, lay) in &y.beams {
        let (on, _, p) = where_is(&y.w, *id);
        assert_eq!(on, Some(y.w.ground), "{k} still on the ground");
        assert_eq!(joints_at(&y.w, *id), 0, "{k} detached");
        let off = (i128::from(p.x - lay.x).pow(2) + i128::from(p.z - lay.z).pow(2)).isqrt() / 1000;
        println!("{k} lies {off} mm from where it lay");
        let set_down = but == Some(*id);
        assert!(off <= 1_000 || set_down, "{k} {off} mm from where it lay");
    }
}

/// A whole bay whose sheets, joists and first beam lie on the ground, and the next beam in its crew's hands: that beam
/// and which of the four carry it.
fn second_beam_in_hand(tag: &str) -> (Yard, Id, Vec<usize>) {
    let y = Yard::prepare(tag, BeforeJoining::Whole);
    let from = world_tick(&y.w);
    while y.down().len() < 8 {
        assert!(
            world_since(&y.w, from) < Duration::from_secs(300),
            "the first beam comes down:{}",
            y.seen()
        );
        pass(&y.w, Duration::from_secs(1));
    }
    let (beam, _, ks) = y.in_hands(8);
    println!("{ks:?} carry {}:{}", show(beam), y.seen());
    (y, beam, ks)
}

/// #7794: the two who carry a beam leave in the middle. It is set down, and what stands is held by the other two. The
/// two join again, and the rest comes down.
#[test]
fn i7794_two_who_leave_with_a_beam_and_join_again_take_the_rest_down() {
    let (mut y, beam, ks) = second_beam_in_hand("take-down-back");
    y.leave(&ks);
    pass(&y.w, Duration::from_secs(20));
    println!("without them:{}", y.seen());
    assert_eq!(where_is(&y.w, beam).0, Some(y.w.ground), "it lies");
    for k in ks {
        let got = y.hands[k].act("activity:join", y.apart, BTreeMap::new());
        assert_eq!(got.kind, 1, "Soul {} is back: {got:?}", k + 1);
    }
    rest_down(&y, Some(beam));
}

/// #7794: one of the two leaves for good, and a fifth joins in its place.
#[test]
fn i7794_a_fifth_joins_for_one_who_leaves_and_the_rest_comes_down() {
    let (mut y, beam, ks) = second_beam_in_hand("take-down-fifth");
    y.leave(&ks[..1]);
    pass(&y.w, Duration::from_secs(20));
    println!("without it:{}", y.seen());
    // It stands farther off than a join is taken from, and is told where to stand.
    let got = y.hands[4].act("activity:join", y.apart, BTreeMap::new());
    assert_eq!((got.kind, got.reason.as_str()), (2, "together.too-far"));
    let [px, py, pz] = got.stand.expect("a place to stand").at;
    let ground = y.w.ground;
    walk_all(&mut y.hands, ground, &[(4, v3(px, py, pz))], "nearer");
    let got = y.hands[4].act("activity:join", y.apart, BTreeMap::new());
    assert_eq!(got.kind, 1, "Soul 5 joins: {got:?}");
    rest_down(&y, Some(beam));
}

/// #7794: the world is stopped and started again with a beam in its crew's hands. Nobody asks for anything, and the rest
/// comes down.
#[test]
fn i7794_a_restart_with_a_beam_in_hand_and_the_rest_comes_down() {
    let (mut y, beam, _) = second_beam_in_hand("take-down-again");
    let tick = world_tick(&y.w);
    y._s.child.kill().unwrap();
    y._s.child.wait().unwrap();
    // From here the world runs on the machine's clock.
    CLOCKS.lock().unwrap().remove(&y.w.dir);
    y._s = super::deck_kinds::member_part::restart_on_time(&y.w, tick);
    y._s.line("listening ", 120);
    let socket = y.w.dir.with_file_name("r");
    for h in &mut y.hands {
        let mut again = Hand::new(&socket, &y.w, h.soul);
        again.sequence = h.sequence;
        again.crew = h.crew;
        *h = again;
    }
    println!("started again:{}", y.seen());
    rest_down(&y, Some(beam));
}

/// #7794: one of the four with nothing to do stands where a frame comes down. It steps clear with nobody asking, and the
/// frame is laid.
#[test]
fn i7794_an_idle_member_where_a_frame_comes_down_steps_clear() {
    let mut y = Yard::prepare("take-down-arc", BeforeJoining::Clear);
    let from = world_tick(&y.w);
    // A frame out of its place, leaning: its crew, its foot and where its head is over the ground.
    let leaning = |y: &Yard| {
        let (copy, _) = served_copy(&y.w);
        let t = copy.tree();
        let g = t.handle(y.w.ground).unwrap();
        nodes(t, y.w.ground).into_iter().find_map(|id| {
            let h = t.handle(id)?;
            let n = t.node(h)?;
            if plain(n.kind().as_str()) != "mars:rack_upright_12ft" {
                return None;
            }
            let crew = n.parent().filter(|p| *p != y.w.ground)?;
            // While it turns, its crew's node has a motion and no place.
            let on = sim::ground::scene::xform_to(t, h, g)
                .or_else(|_| super::held_unstuck::carried_pose(t, id, y.w.ground))
                .ok()?;
            let [foot, head] = [0, 3_600_000].map(|h| on.point(v3(0, h, 0)).unwrap());
            let (dx, dz) = (head.x - foot.x, head.z - foot.z);
            let far = (i128::from(dx).pow(2) + i128::from(dz).pow(2)).isqrt() as i64;
            (far > 200_000).then_some((id, crew, foot, [dx, dz], far))
        })
    };
    let (frame, crew, foot, [dx, dz], far) = loop {
        if let Some(found) = leaning(&y) {
            break found;
        }
        assert!(
            world_since(&y.w, from) < Duration::from_secs(240),
            "a frame begins to come down:{}",
            y.seen()
        );
        pass(&y.w, Duration::from_millis(200));
    };
    // The one who holds nothing, and the place nearest to it that the frame comes down on.
    let crew = who(&y.w, crew);
    let holding: Vec<Id> = {
        let (copy, _) = served_copy(&y.w);
        let t = copy.tree();
        (nodes(t, y.w.ground).into_iter())
            .filter_map(|a| worldd::engine::holds_on(t, a))
            .flat_map(|h| h.holds.into_iter().map(|h| h.body))
            .collect()
    };
    let k = (0..4)
        .find(|k| !crew.contains(&y.bodies[*k]) && !holding.contains(&y.bodies[*k]))
        .expect("one with nothing to do");
    let at = body_at(&y.w, y.bodies[k]);
    let (u, far_mm) = ([dx / 1_000, dz / 1_000], far / 1_000);
    let from_foot = [(at.x - foot.x) / 1_000, (at.z - foot.z) / 1_000];
    let along = (from_foot[0] * u[0] + from_foot[1] * u[1]) / far_mm;
    let along = along.clamp(1_800, 3_200);
    let side = (from_foot[1] * u[0] - from_foot[0] * u[1]).signum() * 300;
    let to = v3(
        foot.x + (u[0] * along - u[1] * side) * 1_000 / far_mm,
        0,
        foot.z + (u[1] * along + u[0] * side) * 1_000 / far_mm,
    );
    println!(
        "{} leans {far} um after {:?}; Soul {} is sent to {to:?}:{}",
        show(frame),
        world_since(&y.w, from),
        k + 1,
        y.seen()
    );
    y.hands[k].walk_to(y.w.ground, to);
    let sent = world_tick(&y.w);
    let off = |p: Vec3| {
        (i128::from(p.x - to.x).pow(2) + i128::from(p.z - to.z).pow(2)).isqrt() as i64 / 1000
    };
    let (mut said, mut nearest) = (None, i64::MAX);
    let lies = loop {
        pass(&y.w, Duration::from_millis(200));
        let why = super::teardown::build_says(&y.w, y.apart);
        let p = body_at(&y.w, y.bodies[k]);
        nearest = nearest.min(off(p));
        if why != said {
            println!("{:?}: {why:?}, it stands at {p:?}", world_since(&y.w, sent));
            said = why;
        }
        let (on, _, _) = where_is(&y.w, frame);
        if on == Some(y.w.ground) {
            break world_since(&y.w, sent);
        }
        assert!(
            world_since(&y.w, sent) < Duration::from_secs(60),
            "the frame is laid:{}",
            y.seen()
        );
    };
    let got = socket_end(&mut y.hands[k].s);
    let now = off(body_at(&y.w, y.bodies[k]));
    println!(
        "its walk: {got:?}; it was {nearest} mm from there, now {now} mm; the frame lies after {lies:?}"
    );
    // It got there while the frame was up, and the frame lies there now: it waited, and the member stepped clear.
    assert!(got.kind == 1 && nearest <= 300, "it got there");
    assert!(now >= 700, "it stepped clear");
}

/// #7794: the four join from where the build left them, and one of them stands in the way the second sheet's crew walks
/// out. That crew asks to leave while the sheet is on its way: the idle one still steps clear, and the crew is out.
#[test]
fn i7794_a_crew_that_leaves_on_its_way_out_is_not_kept_by_an_idle_member() {
    let mut y = Yard::prepare("take-down-out", BeforeJoining::WholeAsLeft);
    let (sheet, _, ks) = y.in_hands(1);
    println!("{ks:?} carry {}:{}", show(sheet), y.seen());
    y.leave(&ks);
    pass(&y.w, Duration::from_secs(3));
    assert_eq!(where_is(&y.w, sheet).0, Some(y.w.ground), "it lies");
}

/// #7794: a whole bay comes down by the four joins.
#[test]
fn i7794_four_joins_take_the_whole_bay_down() {
    let y = Yard::prepare("take-down-whole", BeforeJoining::Whole);
    assert_eq!(y.beams.len(), 13);
    assert_eq!(inside_its_outline(&y), 2);
    all_down(&y);
}

/// #7794: the same by four who join from where the build left them, wherever that is.
#[test]
fn i7794_the_four_who_built_a_bay_take_it_down_from_where_they_stand() {
    let y = Yard::prepare("take-down-as-left", BeforeJoining::WholeAsLeft);
    assert_eq!(y.beams.len(), 13);
    println!("they join from:{}", y.seen());
    all_down(&y);
}

/// #7794, the same on what is no rack: a timber shade's rails, then its bents, which are carried standing.
#[test]
fn i7794_four_joins_take_a_shades_timbers_down() {
    let y = Yard::prepare("take-down-shade", BeforeJoining::Shade);
    assert_eq!(y.beams.len(), 4);
    all_down(&y);
}

/// How far a rail of [`BeforeJoining::CoveredShade`] lay turned, mdeg: what lay turned from its ground's own line is laid
/// as its crew holds it, and refused where it would tip.
const ASKEW: i64 = 3_000;

/// Four take a shade down. A beam lies across the pile of its first rail, and the rail would tip on it there and at each
/// place beside. What lies there doesn't move by itself, so its crew goes on from place to place, and the build soon says that
/// none is free. Before, they stood ten seconds at each.
#[test]
fn i11474_a_rail_that_would_tip_where_it_lay_is_tried_beside_it_at_once() {
    let y = Yard::prepare("take-down-over", BeforeJoining::CoveredShade);
    let (rail, crew, _) = y.in_hands(0);
    let from = world_tick(&y.w);
    let leader = who(&y.w, crew)[0];
    let blocked = format!("member.lay-blocked: {} ", show(rail));
    let (mut stood, mut longest) = ((body_at(&y.w, leader), from), Duration::ZERO);
    let says = loop {
        let says = super::teardown::build_says(&y.w, y.apart).unwrap_or_default();
        if says.starts_with(&blocked) {
            break says;
        }
        let feet = body_at(&y.w, leader);
        if (feet.x - stood.0.x).abs() + (feet.z - stood.0.z).abs() >= 100_000 {
            stood = (feet, world_tick(&y.w));
        }
        longest = longest.max(world_since(&y.w, stood.1));
        assert!(
            longest < Duration::from_secs(8),
            "they stand at one place for {longest:?}: {says}{}",
            y.seen()
        );
        let since = world_since(&y.w, from);
        assert!(since < Duration::from_secs(150), "after {since:?}: {says}");
        pass(&y.w, Duration::from_millis(500));
    };
    println!(
        "all tried after {:?}, at one place for {longest:?} at most: {says}",
        world_since(&y.w, from)
    );
    assert!(says.contains(sim::activity::carry::UNBALANCED), "{says}");
}

/// #11485: whatever stops those who have the first part out: they set it down elsewhere, and all the rest comes down.
#[test]
fn i11485_a_take_apart_stopped_for_good_sets_its_part_down_and_goes_on() {
    by_themselves();
    let y = Yard::prepare("stopped-shade", BeforeJoining::Shade);
    let from = world_tick(&y.w);
    let left = || y.beams.len() - y.down().len();
    while left() > 0 {
        assert!(
            world_since(&y.w, from) < Duration::from_secs(500),
            "{} of the parts still up:{}",
            left(),
            y.seen()
        );
        pass(&y.w, Duration::from_secs(1));
    }
    let said = ways_out(&y);
    assert!((1..=3).contains(&said.len()), "{said:?}");
    for words in said {
        // What the crew does, and that the part is done with. Nothing in it is for somebody else to do.
        let plain = words.contains("sets it down") && words.contains("goes on with the rest");
        assert!(plain && !words.contains("next:"), "{words}");
    }
}

/// What the record says each time a build found a way out.
fn ways_out(y: &Yard) -> Vec<String> {
    let backs_out = Value::Bytes(b"member.backs-out".to_vec());
    let log = logged_all(&y.w);
    let told = log.iter().flat_map(|part| &part.effects);
    let told = told.flat_map(|e| e.events.iter().flatten());
    told.filter(|ev| ev.fields.get(&2) == Some(&backs_out))
        .map(|ev| match &ev.fields[&3] {
            Value::Bytes(words) => String::from_utf8_lossy(words).into_owned(),
            other => panic!("no words: {other:?}"),
        })
        .collect()
}

/// #11485: the two who hold that part leave once they are on their way with it. Nobody keeps them, and it lies.
#[test]
fn i11485_two_who_leave_on_their_way_out_are_let_go() {
    by_themselves();
    let mut y = Yard::prepare("stopped-leave", BeforeJoining::Shade);
    let (part, _, ks) = y.in_hands(0);
    let from = world_tick(&y.w);
    while ways_out(&y).is_empty() {
        let since = world_since(&y.w, from);
        assert!(since < Duration::from_secs(120), "{}", y.seen());
        pass(&y.w, Duration::from_secs(1));
    }
    y.leave(&ks);
    assert_eq!(where_is(&y.w, part).0, Some(y.w.ground), "it lies");
}

/// How many of the parts lay inside the bay's own outline before it was built: while its frames stand no crew gets
/// there, so they are laid beside it (#7794).
fn inside_its_outline(y: &Yard) -> usize {
    let o = at(0, 0);
    let inside = |p: &Vec3| (p.x - o.x).abs() < 572_000 && (p.z - o.z).abs() < 1_448_000;
    y.beams.iter().filter(|(_, _, lay)| inside(lay)).count()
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
///
/// #7794: with nobody free to take out what still hangs in the part, its holder waits, and laying it down is not judged
/// again and again meanwhile: somebody else's set-down is answered as fast as before. The two join again, and it is out.
#[test]
fn i7793_two_who_carry_a_beam_out_leave_and_one_who_holds_is_told_its_leave_goes_on() {
    let mut y = Yard::built("take-apart-leaves");
    let (_, rules) = served_copy(&y.w);
    let p = at(-9_000, -4_000);
    let panel = y.edit(on_ground(&y.w, &rules, "atelier:panel", (p.x, p.z)))[&1];
    // The second beam in its crew's hands, on the far side of the holders from where it lay.
    let (beam, _, ks) = y.in_hands(1);
    println!("the leaves of {ks:?}:{}", y.seen());
    y.leave(&ks);
    pass(&y.w, Duration::from_secs(3));
    let (on, _, p) = where_is(&y.w, beam);
    println!("the beam under {:?} at {p:?}:{}", on.map(show), y.seen());
    assert_eq!(on, Some(y.w.ground), "the beam is down");

    y.check_pickups(2);
    // One who holds a frame with beams still in it: its leave waits, and it is told so at once and every ten seconds.
    let k = (0..4).find(|k| !ks.contains(k)).unwrap();
    let before = y.sets_down(panel);
    let stood: Vec<Id> = holders(&y.w).iter().map(|(_, h)| h.load).collect();
    y.lay_downs();
    y.hands[k].send("activity:leave", y.apart, BTreeMap::new());
    pass(&y.w, Duration::from_secs(5));
    let meanwhile = y.sets_down(panel);
    pass(&y.w, Duration::from_secs(30));
    let judged = y.lay_downs();
    println!(
        "{judged} lay-downs judged; a set-down took {before:?} before, {meanwhile:?} meanwhile"
    );
    println!("it waits:{}", y.seen());
    for n in 0..4 {
        let got = socket_read(&mut y.hands[k].s);
        assert_eq!(
            got.kind, 3,
            "told {n} times that its leave goes on: {got:?}"
        );
    }
    assert!(who(&y.w, y.apart).contains(&y.bodies[k]), "it holds on");
    assert!(judged <= 5, "{judged} lay-downs judged in 35 s");
    assert!(
        meanwhile <= before + Duration::from_millis(500),
        "a set-down took {before:?} before, {meanwhile:?} meanwhile"
    );

    for k in ks {
        let got = y.hands[k].act("activity:join", y.apart, BTreeMap::new());
        assert_eq!(got.kind, 1, "Soul {} joins again: {got:?}", k + 1);
    }
    let joined = world_tick(&y.w);
    while who(&y.w, y.apart).contains(&y.bodies[k]) {
        assert!(
            world_since(&y.w, joined) < Duration::from_secs(240),
            "Soul {} out of the take-down:{}",
            k + 1,
            y.seen()
        );
        pass(&y.w, Duration::from_secs(1));
    }
    println!("out {:?} after two joined", world_since(&y.w, joined));
    let got = socket_end(&mut y.hands[k].s);
    assert_eq!(got.kind, 1, "Soul {} left: {got:?}", k + 1);
    y.lies(&stood);
}

/// One who holds what still has parts hanging in it asks to leave, with a part in two others' hands (`in_hand`) or
/// between two parts: the others go on taking them out, it is told that and nothing of bringing any, and goes once the
/// last is out and one of them has hold of the standing part too. It steps clear, and the three who are left take down
/// what stands.
fn a_holder_leaves(mut y: Yard, down: usize, in_hand: bool) {
    let from = world_tick(&y.w);
    let ks = match in_hand {
        true => y.in_hands(down).2,
        false => {
            while y.down().len() < down {
                assert!(
                    world_since(&y.w, from) < Duration::from_secs(120),
                    "{down} down:{}",
                    y.seen()
                );
                pass(&y.w, Duration::from_millis(100));
            }
            Vec::new()
        }
    };
    let stood = holders(&y.w);
    let (crew, held) = stood[0].clone();
    let k = y.bodies.iter().position(|b| *b == held.holds[0].body);
    let k = k.unwrap();
    assert!(!ks.contains(&k));
    let since = logged_all(&y.w).len();
    println!("Soul {} asks to leave:{}", k + 1, y.seen());
    y.hands[k].send("activity:leave", y.apart, BTreeMap::new());
    let asked = world_tick(&y.w);
    let held_at = body_at(&y.w, y.bodies[k]);
    let stands = |k: &str| ["frame", "bent"].iter().any(|s| k.starts_with(s));
    let hang: Vec<_> = (y.beams.iter())
        .filter(|b| !stands(&b.0))
        .map(|b| b.0.clone())
        .collect();
    while who(&y.w, y.apart).contains(&y.bodies[k]) {
        assert!(
            world_since(&y.w, asked) < Duration::from_secs(240),
            "Soul {} out of the take-down, down {:?}:{}",
            k + 1,
            y.down(),
            y.seen()
        );
        pass(&y.w, Duration::from_secs(1));
    }
    println!(
        "Soul {} out after {:?}:{}",
        k + 1,
        world_since(&y.w, asked),
        y.seen()
    );
    let down = y.down();
    assert!(hang.iter().all(|b| down.contains(b)), "{hang:?}: {down:?}");
    let got = socket_end(&mut y.hands[k].s);
    assert_eq!(got.kind, 1, "Soul {} left: {got:?}", k + 1);
    let told = super::member_wait::reasons_since(&y.w, since, crew);
    println!("told {told:?}");
    assert!(told.iter().any(|n| n == "member.leave-unloading"));
    assert!(!told.iter().any(|n| n == "member.leave-bracing"));
    // Its last move for this work: clear of where the others go on.
    y.steps_clear(k, held_at);
    y.lies(&stood.iter().map(|(_, h)| h.load).collect::<Vec<_>>());
}

/// Those who stand and hold a part of the take-apart, by the crew's node.
fn holders(w: &Seeded) -> Vec<(Id, sim::activity::carry::grips::Holds)> {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    (nodes(t, w.ground).into_iter())
        .filter_map(|a| Some((a, worldd::engine::holds_on(t, a)?)))
        .filter(|(_, h)| h.phase == sim::activity::carry::grips::HELD)
        .collect()
}

/// Both who hold what stands ask to leave at once, a rail or a beam in the other two's hands; once they are out, the two
/// who stay leave as well, `at_once` or one after the other, the second then being all there is of the crew. Everybody
/// gets out, what stood lies on the ground after a few lay-downs judged, and all four can walk away from it.
fn everybody_leaves(mut y: Yard, at_once: bool) {
    y.in_hands(1);
    let stood = holders(&y.w);
    let hand = |b: Id| y.bodies.iter().position(|x| *x == b).unwrap();
    let first: Vec<usize> = stood.iter().map(|(_, h)| hand(h.holds[0].body)).collect();
    assert_eq!(first.len(), 2, "{first:?}:{}", y.seen());
    let last: Vec<usize> = (0..4).filter(|k| !first.contains(k)).collect();
    y.lay_downs();
    y.are_out(&first);
    println!("Souls {first:?} (from 0) out:{}", y.seen());
    for ks in last.chunks(if at_once { 2 } else { 1 }) {
        y.are_out(ks);
        println!("Souls {ks:?} (from 0) out:{}", y.seen());
    }
    y.lies(&stood.iter().map(|(_, h)| h.load).collect::<Vec<_>>());
    let judged = y.lay_downs();
    println!("{judged} lay-downs judged");
    assert!((1..=20).contains(&judged), "{judged} lay-downs judged");
    let away = [0, 1, 2, 3].map(|k| (k, at(-7_500, -6_000 + 1_500 * k as i64)));
    walk_all(&mut y.hands, y.w.ground, &away, "nobody is shut in");
}

#[test]
fn i7794_two_holders_of_a_bay_leave_at_once_and_the_two_who_stay_leave_one_by_one() {
    everybody_leaves(Yard::built("take-apart-all-leave"), false);
}

#[test]
fn i7794_two_holders_of_a_shade_leave_at_once_and_the_two_who_stay_as_well() {
    let y = Yard::prepare("take-apart-shade-leave", BeforeJoining::Shade);
    everybody_leaves(y, true);
}

#[test]
fn i7793_a_frames_holder_leaves_with_a_beam_in_hand_and_the_rest_come_out() {
    a_holder_leaves(Yard::built("take-apart-holder"), 1, true);
}

#[test]
fn i7793_a_frames_holder_leaves_between_two_beams_and_the_rest_come_out() {
    a_holder_leaves(Yard::built("take-apart-between"), 1, false);
}

/// The same on what is no rack: a shade's bent, with one rail down and the other in hand.
#[test]
fn i7793_a_bents_holder_leaves_with_a_rail_in_hand_and_it_comes_out() {
    let y = Yard::prepare("take-apart-bent", BeforeJoining::Shade);
    a_holder_leaves(y, 1, true);
}

/// A block lies where a beam lay: its crew tries beside it, says that it cannot lay the beam down, and holds it. The
/// block gone, the beam comes down there with nobody asking.
#[test]
fn i7793_a_beam_whose_ground_is_taken_comes_down_once_it_is_clear() {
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
}

/// #7794: a beam that finds no ground where it lay nor beside it is set down, a minute on, where its crew stands or
/// farther off (here they stand over what covers the pile, where it would tip), and the build says so before: nobody is
/// left holding it, and the next beam comes down.
#[test]
fn i7794_a_beam_with_no_ground_at_its_pile_is_set_down_farther_off() {
    let y = Yard::prepare("take-apart-nowhere", BeforeJoining::CoveredPile);
    let (beam, crew, _) = y.in_hands(0);
    y.covered(beam, crew);
    let says = super::teardown::build_says(&y.w, y.apart).unwrap_or_default();
    assert!(
        says.contains("a minute on sets it down where they stand or farther off"),
        "{says}"
    );
    let from = world_tick(&y.w);
    let within = |s: u64, what: &str| {
        assert!(
            world_since(&y.w, from) < Duration::from_secs(s),
            "{what}:{}",
            y.seen()
        );
        pass(&y.w, Duration::from_secs(1));
    };
    while where_is(&y.w, beam).0 != Some(y.w.ground) {
        within(150, "the beam is set down");
    }
    let lay = y.beams.iter().find(|b| b.1 == beam).unwrap().2;
    let p = where_is(&y.w, beam).2;
    let off = (i128::from(p.x - lay.x).pow(2) + i128::from(p.z - lay.z).pow(2)).isqrt() / 1000;
    println!(
        "set down {:?} after nothing was free, {off} mm from where it lay",
        world_since(&y.w, from)
    );
    while y.down().len() < 2 {
        within(300, "the next beam comes down");
    }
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

/// #9319: the crew still faces its holds on reaching the old pile. Follow the
/// load through the return, including the last motion before its release.
#[test]
fn i7793_both_carriers_face_their_holds_on_returning_a_beam() {
    let y = Yard::built("grips-9319");
    let (beam, crew, _) = y.in_hands(0);
    let start = world_tick(&y.w);
    while y.down().is_empty() {
        assert!(world_tick(&y.w) - start < 900, "first beam still up");
        pass(&y.w, Duration::from_millis(250));
    }
    let (_, _, lay) = y.beams.iter().find(|r| r.1 == beam).unwrap();
    let (parent, _, pos) = where_is(&y.w, beam);
    assert_eq!(parent, Some(y.w.ground));
    assert_eq!(pos, *lay);
    assert_eq!(joints_at(&y.w, beam), 0);
    super::member_variants::held_turn(&y.w, beam, crew);
}

#[test]
fn i9353_the_opening_end_must_be_clear_before_the_beam_can_move() {
    let mut y = Yard::prepare("opening-place", BeforeJoining::AtEnd);
    let (_, part, _) = *y.beams.iter().find(|b| b.0 == "beam_1_high_r").unwrap();
    let here = where_is(&y.w, part);
    let joined = joints_at(&y.w, part);
    assert!(joined > 0);
    let start = world_tick(&y.w);
    let by = y.bodies[4];
    let blocker = body_at(&y.w, by);

    // #11082: who stands where the crew has to work is asked aside. Until they go nobody takes this beam up, nor another
    // from where they don't reach it; and the build goes on by itself once they have gone.
    let out = |y: &Yard| {
        let there = |b: &&(String, Id, Vec3)| where_is(&y.w, b.1).0 != here.0;
        y.beams.iter().filter(there).count()
    };
    while world_since(&y.w, start) < Duration::from_secs(30) {
        assert_eq!(body_at(&y.w, by), blocker);
        assert_eq!(where_is(&y.w, part), here);
        assert_eq!(joints_at(&y.w, part), joined);
        let says = super::teardown::build_says(&y.w, y.apart).unwrap_or_default();
        assert!(!says.contains("grip-out-of-reach"), "{says}: {}", y.seen());
        pass(&y.w, Duration::from_millis(250));
    }
    walk_all(
        &mut y.hands,
        y.w.ground,
        &[(4, at(3_000, 5_000))],
        "the bystander clears the approach",
    );
    let gone = world_tick(&y.w);
    while where_is(&y.w, part).0 == here.0 {
        let waits = world_since(&y.w, gone);
        assert!(waits <= Duration::from_secs(90), "{}", y.seen());
        pass(&y.w, Duration::from_millis(500));
    }
    println!("out {:?} after they left", world_since(&y.w, gone));
    pass(&y.w, Duration::from_secs(2));
    y.check_pickups(out(&y));
}
