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
    joists: Vec<Id>,
    bodies: Vec<Id>,
    apart: Id,
    /// The creator of the yard, and the number of its next edit.
    author: (Id, Actor),
    edits: u64,
    obstruction: Option<(Id, Id)>,
    post: Option<Op>,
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
    Rails,
    OccupiedRail,
    Clear,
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
        let blocked = matches!(before, BeforeJoining::OccupiedRail);
        let rails = blocked || matches!(before, BeforeJoining::Rails);
        let plan = kinds.join(if rails {
            "carpentry/shade_site.json"
        } else {
            "construction/deck_single.json"
        });
        let hash = replica::encode::to_hex(&replica::ids::sha256(&std::fs::read(&plan).unwrap()));
        let plan = pinned(&plan, &hash);
        let slots = plan.get("slots").unwrap().obj().unwrap();
        let entries = d.join("entries");
        std::fs::create_dir(&entries).unwrap();
        for family in ["construction", "carpentry"]
            .into_iter()
            .take(if rails { 2 } else { 1 })
        {
            for f in std::fs::read_dir(kinds.join(family)).unwrap() {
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
        if blocked || matches!(before, BeforeJoining::CoveredPile) {
            std::fs::copy(kinds.join("seating/stool.json"), entries.join("stool.json")).unwrap();
        }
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
        let s = if std::env::var_os("LATE_CHECK").is_some() {
            serve_clocked_env(&w, &socket, &[("LATE_CHECK", "1")])
        } else {
            serve_clocked(&w, &socket)
        };
        s.line("listening ", 120);
        let (_, rules) = served_copy(&w);
        let bay = on_ground(
            &w,
            &rules,
            if rails {
                "mars:shade_site"
            } else {
                "mars:deck_single"
            },
            (x * 1000, z * 1000),
        );
        let mut ops = vec![bay];
        let mut rows = staging(slots, &root, !rails);
        // A partial shade, with just its two bents and rails.
        if rails {
            rows.retain(|r| r.0 != "cloth");
        }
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
        let (frames, beams) = if rails {
            (named("bent"), named("rail"))
        } else {
            (named("frame"), named("beam"))
        };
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
                world_since(&w, from) < Duration::from_secs(300),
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
        if matches!(before, BeforeJoining::AtEnd) {
            walk_all(
                &mut hands,
                w.ground,
                &[(4, at(672, 1885))],
                "the bystander at the end",
            );
        }

        let block = if blocked {
            let ops: Vec<_> = [-600, 600]
                .into_iter()
                .enumerate()
                .map(|(index, dx)| {
                    let mut op = on_ground(
                        &w,
                        &rules,
                        "eden:stool",
                        ((x + 850 + dx) * 1000, (z + 1890) * 1000),
                    );
                    let Op::Place { name, .. } = &mut op else {
                        unreachable!()
                    };
                    *name = index as u64 + 1;
                    op
                })
                .collect();
            Some(edit_from(&w, &socket, author, 100, &ops, false)[&2])
        } else {
            None
        };
        let apart = open(&w, &mut hands, site, "mars:take_apart_activity");
        if let Some(block) = block {
            let rail = beams.iter().find(|e| e.0 == "rail_r").unwrap().1;
            let keep = joints_at(&w, rail);
            let here = where_is(&w, rail);
            let joined = who(&w, apart);
            let now = world_tick(&w);
            let mut was = None;
            while world_tick(&w) - now < 600 {
                pass(&w, Duration::from_secs(1));
                let says = super::teardown::build_says(&w, apart);
                if says != was {
                    println!("both sides at {:?} {says:?}", world_since(&w, now));
                    was = says;
                }
                assert_eq!(joints_at(&w, rail), keep);
                assert_eq!(where_is(&w, rail), here);
            }
            assert!(was.is_some_and(|s| s.contains("part.way-blocked")));
            assert_eq!(who(&w, apart), joined);
            edit_from(
                &w,
                &socket,
                author,
                200,
                &[Op::Remove {
                    node: Ref::Node(block),
                }],
                false,
            );
        }
        let post = obstruction.map(|_| {
            on_ground(
                &w,
                &rules,
                "eden:stool",
                ((x + 4575) * 1000, (z + 1885) * 1000),
            )
        });
        Yard {
            post,
            w,
            socket,
            _s: s,
            hands,
            beams,
            joists: named("joist").into_iter().map(|(_, id, _)| id).collect(),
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
        self.check_pickup_phase(expected, sim::activity::carry::grips::LIFT)
    }

    fn check_pickup_phase(&self, expected: usize, opening: &str) {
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
                if held.phase == opening {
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
    fn leave(&mut self, ks: &[usize], crew: Id, beam: Id, restart: bool) {
        use worldd::engine::steps::pending_member_leave_answers;
        let (mut view, _) = served_copy(&self.w);
        let cursor = logged_all(&self.w).len();
        let mut feet: BTreeMap<_, _> = who(&self.w, crew)
            .into_iter()
            .map(|id| (id, body_at(&self.w, id)))
            .collect();
        assert_eq!(feet.len(), 2);
        for k in ks {
            self.hands[*k].send("activity:leave", self.apart, BTreeMap::new());
        }
        let asked = world_tick(&self.w);
        let out = |y: &Yard| {
            let there = who(&y.w, y.apart);
            ks.iter().all(|k| !there.contains(&y.bodies[*k]))
        };
        pass(&self.w, Duration::from_millis(100));
        let pending = pending_member_leave_answers(served_copy(&self.w).0.tree());
        for &k in ks {
            let ask = pending
                .iter()
                .find(|a| a.body == self.bodies[k])
                .expect("pending until supported");
            assert_eq!(ask.request.sequence, self.hands[k].sequence);
            assert_eq!(
                ask.request.actor,
                replica::effects::Actor::Soul(self.hands[k].soul)
            );
            assert_eq!(socket_read(&mut self.hands[k].s).kind, 3);
        }
        if let Some(post) = self.post.take() {
            let late = std::env::var_os("LATE_CHECK").is_some();
            self.edits += 100;
            let got = super::member_bay::try_edit_from(
                &self.w,
                &self.socket,
                self.author,
                self.edits,
                &[post],
                true,
            );
            let lead = who(&self.w, crew)[0];
            println!(
                "STOOL now={} {:?} body={} feet={:?}",
                world_tick(&self.w),
                got,
                show(lead),
                body_at(&self.w, lead)
            );
            if late {
                assert_eq!(got.kind, 1);
                let blocker = got.names[&1];
                pass(&self.w, Duration::from_secs(13));
                println!(
                    "STOOL waited {} {:?} pending {}",
                    world_tick(&self.w),
                    body_at(&self.w, lead),
                    pending_member_leave_answers(served_copy(&self.w).0.tree()).len()
                );
                assert_eq!(
                    pending_member_leave_answers(served_copy(&self.w).0.tree()).len(),
                    ks.len()
                );
                let after = logged_all(&self.w);
                let mut reasons = Vec::new();
                for part in &after[cursor..] {
                    for e in part.effects.iter().flat_map(|e| e.events.iter().flatten()) {
                        if e.name.as_str() == "souls:member-waiting"
                            && e.fields.get(&1) == Some(&crew.to_value())
                        {
                            let get = |n| match e.fields.get(&n) {
                                Some(Value::Bytes(b)) => String::from_utf8_lossy(b).to_string(),
                                _ => String::new(),
                            };
                            reasons.push(get(2));
                            println!(
                                "WHY {:?} {} {}",
                                part.rest.get(&answers::TICK),
                                get(2),
                                get(3)
                            );
                        }
                    }
                }
                assert!(reasons.iter().any(|r| r == "member.leave-held"));
                let mut n = 0;
                for part in &after[cursor..] {
                    if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
                        for (_, pose, _) in rows
                            .iter()
                            .filter_map(worldd::bodies::read_row)
                            .filter(|(id, _, _)| *id == lead)
                        {
                            n += 1;
                            assert!(
                                pose.position.x + 280000 <= 69575000 - 180000,
                                "body enters stool {:?}",
                                pose.position
                            );
                        }
                    }
                }
                println!("WHY body rows {n}");
                assert!(n > 0);
                self.edit(Op::Remove {
                    node: Ref::Node(blocker),
                });
                println!("WHY removed {}", world_tick(&self.w));
            } else {
                assert_eq!(got.reason, "edit.would-bury");
                assert!(got.names.is_empty());
            }
        }
        if restart {
            let tick = world_tick(&self.w);
            self._s.child.kill().unwrap();
            self._s.child.wait().unwrap();
            self._s = super::deck_kinds::member_part::restart_on_time(&self.w, tick);
            self._s.line("listening ", 120);
            let until = std::time::Instant::now() + Duration::from_secs(60);
            while !out(self) {
                assert!(
                    std::time::Instant::now() < until,
                    "departure after restart: {}",
                    self.seen()
                );
                std::thread::sleep(Duration::from_millis(200));
            }
            self._s.child.kill().unwrap();
            self._s.child.wait().unwrap();
        } else {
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
        assert!(pending_member_leave_answers(served_copy(&self.w).0.tree()).is_empty());
        let log = logged_all(&self.w);
        for leave in &pending {
            let finals: Vec<_> = log
                .iter()
                .flat_map(|row| match row.rest.get(&answers::ANSWERED) {
                    Some(Value::Array(v)) => v.as_slice(),
                    _ => &[],
                })
                .filter_map(|r| {
                    let Value::Map(fields) = r else { return None };
                    if fields.get(&3) != Some(&leave.intent.to_value()) {
                        return None;
                    }
                    let Value::Bytes(bytes) = &fields[&4] else {
                        panic!("answer bytes")
                    };
                    (!answers::is_progress(bytes))
                        .then(|| read_answer(&decode(bytes).unwrap().value).kind)
                })
                .collect();
            assert_eq!(finals, vec![1], "one final leave answer");
        }

        // #9340: check every sample while the load still needs its crew.
        // A command answer or the end of an animation alone cannot tell us
        // when those grips actually stopped bearing the part.
        let mut landed = false;
        let mut most = 0;
        let mut samples = 0;
        for row in &log[cursor..] {
            if !row.effects.is_empty() {
                view.apply(row).unwrap();
            }
            if let Some(Value::Array(rows)) = row.rest.get(&answers::BODIES) {
                for (body, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    if let Some(pos) = feet.get_mut(&body) {
                        *pos = pose.position;
                    }
                }
            }
            let tree = view.tree();
            let part = tree.node(tree.handle(beam).unwrap()).unwrap();
            if part.parent() == Some(self.w.ground) && part.slot().is_none() {
                landed = true;
                break;
            }
            let tick = row.rest.get(&answers::TICK);
            assert_eq!(part.parent(), Some(crew), "load lost at {tick:?}");
            let n = tree.node(tree.handle(crew).unwrap()).unwrap();
            let members = replica::activity::Node::from_fields(n.fields())
                .unwrap()
                .members;
            let held = worldd::engine::holds_on(tree, crew).expect("holds while carrying");
            assert_eq!(held.load, beam);
            let slot = part.place().unwrap();
            let frame = n.place().unwrap();
            for (&id, &at) in &feet {
                assert!(
                    members.iter().any(|m| m.body == id),
                    "{} left before rest at {tick:?}",
                    show(id)
                );
                let grip = held.of(id).expect("still holding").middle();
                let local = slot
                    .position
                    .plus(slot.orientation.rotate(grip).unwrap())
                    .unwrap();
                let target = frame
                    .position
                    .plus(frame.orientation.rotate(local).unwrap())
                    .unwrap();
                let d = target.minus(at).unwrap();
                let reach = (i128::from(d.x).pow(2) + i128::from(d.z).pow(2)).isqrt();
                assert!(
                    reach <= i128::from(sim::activity::carry::GRIP_REACH),
                    "{} {reach} µm to grip at {tick:?} feet {at:?} grip {target:?}, phase {}",
                    show(id),
                    held.phase
                );
                most = most.max(reach);
            }
            samples += 1;
        }
        assert!(landed && samples > 0, "crew held to actual rest");
        println!("departure {samples} records, farthest grip {most} µm");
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
    let (beam, crew, ks) = y.in_hands(1);
    println!("the leaves of {ks:?}:{}", y.seen());
    y.leave(&ks, crew, beam, false);
    pass(&y.w, Duration::from_secs(3));
    let (on, _, p) = where_is(&y.w, beam);
    println!("the beam under {:?} at {p:?}:{}", on.map(show), y.seen());
    assert_eq!(on, Some(y.w.ground), "the beam is down");

    y.check_pickups(2);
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
    y.leave(&ks, crew, beam, false);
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
    // #9306: above the crossing beam, end contact alone does not support the middle.
    let centred = |ring: &[[i64; 2]; 4]| {
        (0..2).all(|axis| {
            let middle = ring[0][axis].midpoint(ring[2][axis]);
            let extent = b.ring.map(|p| p[axis]);
            (*extent.iter().min().unwrap()..=*extent.iter().max().unwrap()).contains(&middle)
        })
    };
    // The original failed release. Its middle lay 255.332 mm outside the only
    // support at 102 mm even though the beam crossed that support.
    let old = [
        [68_701_855, -25_371_120],
        [68_751_854, -25_371_475],
        [68_771_331, -22_629_544],
        [68_721_332, -22_629_189],
    ];
    assert!(sim::activity::carry::overlap(&old, &b.ring));
    assert!(!centred(&old));
    if sim::activity::carry::overlap(&a.ring, &b.ring) {
        assert_eq!(a.y0, b.y1);
        assert!(centred(&a.ring), "centre beyond crossing beam");
    } else if a.y0 != 0 {
        // A sideways move clear of that beam can reach the joists. Require actual
        // contact rectangles on both sides of the centre, at least a metre out.
        let t = copy.tree();
        let x = a.ring[0][0].midpoint(a.ring[2][0]);
        let z = a.ring[0][1].midpoint(a.ring[2][1]);
        let mut supported = [false; 2];
        for id in &y.joists {
            let n = t.node(t.handle(*id).unwrap()).unwrap();
            assert_eq!(n.parent(), Some(y.w.ground));
            let at = n.place().unwrap();
            for j in replica::kinds::solid::now(n.fields(), at.position, at.orientation).unwrap() {
                if !sim::activity::carry::overlap(&a.ring, &j.ring) {
                    continue;
                }
                println!(
                    "after leave joist {} {:?} heights {}..{}",
                    show(*id),
                    j.ring,
                    j.y0,
                    j.y1
                );
                assert_eq!(j.y0, 0);
                assert_eq!(j.y1, a.y0);
                let centre = j.ring[0][1].midpoint(j.ring[2][1]);
                if (centre - z).abs() >= 1_000_000 {
                    for dx in [-5_000, 5_000] {
                        for dz in [-5_000, 5_000] {
                            let point = [x + dx, centre + dz];
                            assert!(sim::ground::scene::within(&a.ring, point, 0));
                            assert!(sim::ground::scene::within(&j.ring, point, 0));
                        }
                    }
                    supported[usize::from(centre > z)] = true;
                }
            }
        }
        assert_eq!(supported, [true; 2], "the joists bear both ends");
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

    // The four start west of the bay. Time the obstruction from the
    // first approach within a step of the occupied standing place.
    let named = format!("{} is in the way", show(by));
    let approach = loop {
        let elapsed = world_since(&y.w, start);
        assert!(
            elapsed < Duration::from_secs(30),
            "nobody approached: {}",
            y.seen()
        );
        assert_eq!(where_is(&y.w, part), here);
        assert_eq!(joints_at(&y.w, part), joined);
        if y.bodies[..4].iter().any(|&id| {
            let d = body_at(&y.w, id).minus(blocker).unwrap();
            i128::from(d.x).pow(2) + i128::from(d.z).pow(2) <= 1_000_000_i128.pow(2)
        }) {
            break world_tick(&y.w);
        }
        pass(&y.w, Duration::from_millis(250));
    };
    loop {
        let elapsed = world_since(&y.w, approach);
        assert!(
            elapsed <= Duration::from_secs(30),
            "no named wait: {}",
            y.seen()
        );
        assert_eq!(body_at(&y.w, by), blocker);
        assert_eq!(where_is(&y.w, part), here);
        assert_eq!(joints_at(&y.w, part), joined);
        if let Some(wait) = super::teardown::build_says(&y.w, y.apart)
            && wait.contains("member.place-unreachable")
            && wait.contains(&named)
        {
            println!(
                "blocked after {elapsed:?} from approach, {:?} from join: {wait}",
                world_since(&y.w, start)
            );
            break;
        }
        pass(&y.w, Duration::from_millis(250));
    }
    walk_all(
        &mut y.hands,
        y.w.ground,
        &[(4, at(3_000, 5_000))],
        "the bystander clears the approach",
    );
    let (beam, _, _) = y.in_hands(0);
    assert_eq!(beam, part);
    pass(&y.w, Duration::from_secs(2));
    assert!(world_since(&y.w, start) <= Duration::from_secs(240));
    y.check_pickups(1);
}

#[cfg(debug_assertions)]
#[test]
fn i9340_one_carrier_leaves_after_a_restart_while_the_original_pile_is_blocked() {
    let mut y = Yard::prepare("take-apart-pending-leave", BeforeJoining::CoveredPile);
    let (beam, crew, ks) = y.in_hands(0);
    let block = y.covered(beam, crew);
    y.leave(&ks[..1], crew, beam, true);
    y.check_pickups(1);
    assert_eq!(where_is(&y.w, block).0, Some(y.w.ground));
    assert_eq!(where_is(&y.w, beam).0, Some(y.w.ground));
    assert!(who(&y.w, y.apart).contains(&y.bodies[ks[1]]));
}

/// #9340: the same two grips on an unrelated structure.
#[test]
fn i9340_a_rail_is_supported_until_its_carrier_can_leave() {
    let mut y = Yard::prepare("leave-rail", BeforeJoining::Rails);
    assert_eq!(y.beams.len(), 2);
    let (rail, crew, ks) = y.in_hands(0);
    y.leave(&ks[..1], crew, rail, false);
    y.check_pickup_phase(1, sim::activity::carry::grips::RETURN);
    let (on, slot, p) = where_is(&y.w, rail);
    assert_eq!((on, slot, p.y), (Some(y.w.ground), None, 0));
    assert_eq!(joints_at(&y.w, rail), 0);
}

/// A clear exit on one side, or a wait with both sides occupied.
/// The second case opens only the other side after the wait. Check
/// the actual feet and grips all the way to release in each direction.
fn rail_trial(tag: &str, blocked: bool, restart: bool) {
    use sim::activity::carry::{self, Fixed, GRIP_REACH, Load};
    let mut y = Yard::prepare(
        tag,
        if blocked {
            BeforeJoining::OccupiedRail
        } else {
            BeforeJoining::Rails
        },
    );
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../content/kinds/carpentry/timber_rail.json");
    let key = replica::encode::to_hex(&replica::ids::sha256(&std::fs::read(&path).unwrap()));
    let load = Load::of(&pinned(&path, &key))
        .unwrap()
        .held_at(Vec3::ZERO, Quat::IDENTITY)
        .unwrap();
    let (_, rail, lay) = *y.beams.iter().find(|e| e.0 == "rail_r").unwrap();
    let start = world_tick(&y.w);
    let original = where_is(&y.w, rail);
    assert!(joints_at(&y.w, rail) > 0);
    let mut first = None;
    while world_tick(&y.w) - start < 1000 {
        pass(&y.w, Duration::from_millis(250));
        let (on, _, _) = where_is(&y.w, rail);
        if on != original.0 {
            let crew = on.unwrap();
            let hands = who(&y.w, crew);
            assert_eq!(hands.len(), 2);
            first = Some((crew, y.bodies.iter().position(|b| *b == hands[0]).unwrap()));
            break;
        }
        assert!(joints_at(&y.w, rail) > 0);
    }
    let (crew, hand) = first.expect("two hands admit rail");
    if restart {
        y.leave(&[hand], crew, rail, true);
    } else {
        let t = world_tick(&y.w);
        while !y.down().contains("rail_r") {
            assert!(world_tick(&y.w) - t < 1200, "{} {}", tag, y.seen());
            pass(&y.w, Duration::from_secs(1));
        }
    }
    let (end, _) = served_copy(&y.w);
    let mut view = replica::apply::Replica::start(end.header().stored()).unwrap();
    let mut feet = BTreeMap::new();
    let mut last_step = BTreeMap::new();
    let mut prev = None;
    let mut fixed = None;
    let mut tick = 0;
    let mut n = 0;
    let mut high = 0;
    let mut distance = BTreeMap::<Id, (i128, i64)>::new();
    let log = logged_all(&y.w);
    let mut landed = false;
    let mut opened = false;
    for (i, row) in log.iter().enumerate() {
        if !row.effects.is_empty() {
            view.apply(row).unwrap();
        }
        if let Some(Value::Uint(t)) = row.rest.get(&answers::TICK) {
            tick = *t;
        }
        if let Some(Value::Array(rows)) = row.rest.get(&answers::BODIES) {
            for (id, p, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                let at = p.position;
                let last = last_step.insert(id, tick).unwrap_or(tick);
                if let Some(v) = feet.insert(id, at)
                    && tick >= start as u64
                    && tick > last
                {
                    let delta = at.minus(v).unwrap();
                    let d = (i128::from(delta.x).pow(2) + i128::from(delta.z).pow(2)).isqrt();
                    let (far, speed) = distance.entry(id).or_default();
                    *far += d;
                    *speed = (*speed).max(d as i64 * 20 / (tick - last) as i64);
                }
            }
        }
        if tick < start as u64
            || log
                .get(i + 1)
                .is_some_and(|e| e.rest.get(&answers::TICK) == Some(&Value::Uint(tick)))
        {
            continue;
        }
        let tree = view.tree();
        let ph = tree.handle(rail).unwrap();
        let part = tree.node(ph).unwrap();
        let on = part.parent().unwrap();
        let pose = if on == crew {
            let slot = part.place().unwrap();
            let group = tree.node(tree.handle(crew).unwrap()).unwrap();
            let owner = replica::activity::Node::from_fields(group.fields()).unwrap();
            let f = group.place().unwrap();
            let t = (
                f.position
                    .plus(f.orientation.rotate(slot.position).unwrap())
                    .unwrap(),
                f.orientation.then(slot.orientation).unwrap(),
            );
            let held = worldd::engine::holds_on(tree, crew).expect("real grips");
            assert_eq!(held.load, rail);
            assert_eq!(held.holds.len(), 2);
            if fixed.is_none() {
                let mut fx = Fixed::of(tree, y.w.ground).unwrap();
                let other = y.beams.iter().find(|b| b.1 != rail).unwrap().1;
                let x = sim::ground::scene::xform_to(
                    tree,
                    tree.handle(other).unwrap(),
                    tree.handle(y.w.ground).unwrap(),
                )
                .unwrap();
                let (q, b) = carry::outline_at(&load, (x.pos, x.rot), 0).unwrap();
                fx = fx.with(&[q], &[b]);
                let posts = fx
                    .heights
                    .iter()
                    .zip(&fx.quads)
                    .filter(|(b, q)| {
                        b[1] == 1_800_000
                            && q[0][0].abs_diff(at(0, 0).x) < 1_000_000
                            && q[0][1].abs_diff(at(0, 0).z) < 1_650_000
                    })
                    .count();
                println!("{tag} {posts} posts, {} fixed", fx.quads.len());
                assert!(posts >= 4);
                fixed = Some(fx);
            }
            for h in &held.holds {
                assert!(owner.members.iter().any(|m| m.body == h.body));
                let at = feet[&h.body];
                if !opened {
                    assert_eq!(held.phase, carry::grips::RETURN);
                    let expected = if blocked { 1_150 } else { 550 };
                    assert!(
                        at.x.abs_diff(self::at(expected, 0).x) <= 10_000,
                        "{tag}: {at:?}"
                    );
                    let (travel, speed) = distance[&h.body];
                    assert!(
                        travel > 250_000 && speed <= 1_400_000,
                        "{tag}: {travel} µm, {speed} µm/s"
                    );
                }
                for point in h.hands {
                    let grip = t.0.plus(t.1.rotate(point).unwrap()).unwrap();
                    let d = grip.minus(at).unwrap();
                    let r = i128::from(d.x).pow(2) + i128::from(d.z).pow(2);
                    high = high.max(r.isqrt());
                    assert!(
                        r <= i128::from(GRIP_REACH).pow(2) && d.y <= 2_060_000 && d.y > -500_000,
                        "{tag} {tick} {d:?}"
                    );
                }
            }
            opened = true;
            t
        } else if on == y.w.ground {
            landed = true;
            let p = part.place().unwrap();
            let (q, b) = carry::outline_at(&load, (p.position, p.orientation), 0).unwrap();
            if restart {
                // Exactly on the two 100 mm post tops. Each end spans the
                // whole top and the centre is between them.
                let fx = fixed.as_ref().unwrap();
                assert_eq!(b[0], 1_800_000);
                assert!(carry::borne_at_top(fx, b[0], q));
                assert_eq!(p.position, Vec3::new(at(850, 0).x, 1_800_000, at(850, 0).z));
                for z in [-1500, 1500] {
                    let post = at(850, z);
                    assert!(
                        fx.quads
                            .iter()
                            .zip(&fx.heights)
                            .any(|(shape, band)| band[1] == b[0]
                                && shape.iter().all(|pt| pt[0].abs_diff(post.x) == 50_000
                                    && pt[1].abs_diff(post.z) == 50_000))
                    );
                }
            } else {
                assert_eq!(p.position, lay);
            }
            (p.position, p.orientation)
        } else {
            let x =
                sim::ground::scene::xform_to(tree, ph, tree.handle(y.w.ground).unwrap()).unwrap();
            prev = Some((x.pos, x.rot));
            continue;
        };
        if let Some(a) = prev {
            let hit =
                sim::assembly::meets(fixed.as_ref().unwrap(), &load, 0, a, pose, &mut Vec::new())
                    .unwrap();
            assert!(hit.is_none(), "{tag} {tick} {a:?} to {pose:?} hit {hit:?}");
            n += 1;
        }
        prev = Some(pose);
        if landed {
            break;
        }
    }
    println!("{tag} {n} swept segments farthest contact {high}");
    assert!(n > 1 && opened && landed);
    assert_eq!(joints_at(&y.w, rail), 0);
}

#[test]
fn i9379_a_pair_walks_to_a_clear_side_and_returns_the_rail_to_its_pile() {
    rail_trial("rail-clear", false, false)
}

#[test]
fn i9379_a_pair_waits_then_returns_the_rail_from_the_other_side() {
    rail_trial("rail-wait", true, false)
}

#[test]
fn i9379_a_restart_during_the_leave_lands_the_rail_on_both_posts() {
    rail_trial("rail-restart", true, true)
}

#[test]
fn i9340_route_probe() {
    let mut y = Yard::prepare("probe-taken", BeforeJoining::CoveredPile);
    let (beam, crew, ks) = y.in_hands(0);
    let block = y.covered(beam, crew);
    println!(
        "PROBE block {:?}, crew {:?} now {} {}",
        where_is(&y.w, block),
        where_is(&y.w, crew),
        world_tick(&y.w),
        y.seen()
    );
    y.leave(&ks, crew, beam, false);
    println!(
        "PROBE rest {:?} tick {}",
        where_is(&y.w, beam),
        world_tick(&y.w)
    );
}
