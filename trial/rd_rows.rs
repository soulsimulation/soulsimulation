
// ---- TRIAL, never merged: what a part does to those by it as it comes down in nobody's hands. ----

impl Floor {
    /// From the log's part `start` on, as long as `crew` has the part and 40 ticks after: who stands in it, how deep.
    /// The place it was at last.
    fn rd_way(&self, start: usize, crew: Id, what: &str) -> Vec3 {
        let w = &self.row.w;
        let entry = J::Obj(seeded_entries(w));
        let who = |b: Id| self.row.bodies.iter().position(|x| *x == b);
        let mut feet: BTreeMap<Id, Vec3> = BTreeMap::new();
        let mut phase = String::from("?");
        let mut names: Vec<usize> = Vec::new();
        let (mut n, mut ticks, mut loose, mut lain) = (0, 0, 0, 0);
        let mut last = Vec3::ZERO;
        let mut inside: BTreeMap<(usize, &str), (u32, i64, i64, i64)> = BTreeMap::new();
        let mut trace: Vec<String> = Vec::new();
        let mut said: Vec<String> = Vec::new();
        let mut taken = false;
        served_copy_by(w, &mut |copy, p| {
            let t = copy.tree();
            n += 1;
            let Some(ground) = t.handle(w.ground) else {
                return;
            };
            if n > start && !taken && let Some(h) = t.handle(self.sheets[0]) {
                let node = t.node(h).unwrap();
                let on = node.parent();
                let kind = replica::world_model::plain(node.kind().as_str()).to_owned();
                let pose = if on == Some(crew) {
                    ticks += 1;
                    loose += i32::from(phase == grips::RELEASED);
                    super::held_unstuck::carried_pose(t, self.sheets[0], w.ground).ok()
                } else if node.slot().is_none() && ticks > 0 && lain < 40 {
                    lain += 1;
                    sim::ground::scene::xform_to(t, h, ground).ok()
                } else {
                    taken = ticks > 0;
                    None
                };
                if let Some(pose) = pose {
                    let b: Vec<i64> = entry
                        .get(&kind)
                        .and_then(|e| e.get("geometry"))
                        .and_then(|g| g.get("bounds_mm"))
                        .and_then(J::arr)
                        .unwrap()
                        .iter()
                        .map(|v| v.to_json().parse::<i64>().unwrap() * 1000)
                        .collect();
                    if on == Some(crew) {
                        last = pose.pos;
                    }
                    let state = match on == Some(crew) {
                        false => "lying",
                        true if phase == grips::RELEASED => "let go",
                        true => "held",
                    };
                    let mut row = format!("{state} y {}", pose.pos.y / 1000);
                    for (id, f) in &feet {
                        let Some(k) = who(*id) else { continue };
                        let q = pose.back(*f).unwrap();
                        let out = |v: i64, h: i64| (v.abs() - h).max(0);
                        let gap = (out(q.x, b[0] / 2).pow(2) + out(q.z, b[2] / 2).pow(2)).isqrt();
                        let level = pose.pos.y < f.y + 1_750_000 && pose.pos.y + b[1] > f.y;
                        if gap < 1_000_000 {
                            row += &format!(" | {k}:{}{}", gap / 1000, if level { "*" } else { "" });
                        }
                        if gap < 280_000 && level {
                            let e = inside.entry((k, state)).or_insert((0, 0, i64::MAX, i64::MIN));
                            e.0 += 1;
                            e.1 = e.1.max((280_000 - gap) / 1000);
                            e.2 = e.2.min((pose.pos.y - f.y) / 1000);
                            e.3 = e.3.max((pose.pos.y - f.y) / 1000);
                        }
                    }
                    trace.push(row);
                }
            }
            if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
                for (b, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    if let Some(h) = t.handle(pose.frame.node)
                        && let Ok(x) = sim::ground::scene::xform_to(t, h, ground)
                    {
                        feet.insert(b, x.point(pose.position).unwrap());
                    }
                }
            }
            for ev in p.effects.iter().flat_map(|e| e.events.iter().flatten()) {
                let of = ev.fields.get(&1) == Some(&crew.to_value());
                if ev.name.as_str() == grips::GRIPS && of {
                    let h = Holds::read(&Value::Map(ev.fields.clone())).unwrap();
                    phase = h.phase.clone();
                    names = h.holds.iter().filter_map(|h| who(h.body)).collect();
                    if n >= start && !taken {
                        said.push(format!("{n}: grips {phase} {names:?}"));
                    }
                } else if of && n >= start && !taken && !ev.name.as_str().contains("sample") {
                    let texts: Vec<String> = ev
                        .fields
                        .values()
                        .filter_map(|v| match v {
                            Value::Bytes(b) => String::from_utf8(b.clone()).ok(),
                            Value::Text(t) => Some(t.as_str().to_owned()),
                            _ => None,
                        })
                        .collect();
                    said.push(format!("{n}: {} {texts:?}", ev.name.as_str()));
                }
            }
        });
        println!("WAY {what}: from {start}, {ticks} ticks with its crew, {loose} of them let go, last at {last:?}");
        for ((k, state), (t, deep, low, high)) in &inside {
            println!("IN {what}: Soul {k} in the part, {state}: {t} ticks, {deep} mm deep at most, the part {low} to {high} mm over the feet");
        }
        for s in &said {
            println!("SAID {what}: {s}");
        }
        let near: Vec<&String> = trace.iter().filter(|r| r.contains('|')).collect();
        for r in near.iter().take(90) {
            println!("TRACE {what}: {r}");
        }
        last
    }
}

/// A build of `joins` and one Soul more, who is out of it at once and is sent `from` there.
fn rd_open(tag: &str, joins: u64, from: Option<Vec3>) -> (Floor, usize) {
    let mut one = open_from(FIRST, tag, joins + 1, 1);
    let k = joins as usize;
    let got = one.row.hands[k].act("activity:leave", one.build, BTreeMap::new());
    println!("Soul {k} is out of the build: {} {}", got.kind, got.reason);
    if let Some(from) = from {
        let g = one.row.w.ground;
        one.row.hands[k].walk_to(g, from);
    }
    (one, k)
}

fn rd_lies(one: &Floor, crew: Id, real: bool, what: &str) -> bool {
    for _ in 0..240 {
        if one.row.lies(one.sheets[0]).0 != Some(crew) {
            return true;
        }
        match real {
            true => std::thread::sleep(Duration::from_millis(250)),
            false => pass(&one.row.w, Duration::from_millis(250)),
        }
    }
    println!("HANGS {what}: 60 s on it is with its crew still");
    false
}

/// One who holds it on the ground is gone from the world: on the test clock. `walk`: the stranger's way and how long he
/// has walked as the leave is sent.
fn rd_gone(tag: &str, which: usize, walk: Option<(Vec3, Vec3, u64)>) -> Vec3 {
    let x = testworld::SITE_X * 1000 - 4_000_000;
    let (mut one, k) = rd_open(tag, 5, walk.map(|w| w.0));
    let crew = one.goes(|p| p.y > 1_000_000 && p.x > x);
    let hold = one.holders(crew);
    if let Some((_, to, early)) = walk {
        println!("STRANGER {tag}: stands at {:?}", super::deck::body_on(&one.row.w, one.row.bodies[k]).1);
        let g = one.row.w.ground;
        one.row.hands[k].walk_to(g, to);
        pass(&one.row.w, Duration::from_millis(early.max(50)));
    }
    let start = logged_all(&one.row.w).len();
    println!("GONE {tag}: {hold:?}, {which}");
    let hand = &mut one.row.hands[hold[which]];
    hand.send_to(answers::LEAVE, None, BTreeMap::new());
    let got = socket_end(&mut hand.s);
    assert_eq!(got.kind, 1, "{got:?}");
    rd_lies(&one, crew, false, tag);
    pass(&one.row.w, Duration::from_secs(3));
    one.rd_way(start, crew, tag)
}

/// The world is started again as the part has come `past` a point.
fn rd_again(tag: &str, past: impl Fn(&Vec3) -> bool, walk: Option<(Vec3, Vec3, u64)>) -> Vec3 {
    let (mut one, k) = rd_open(tag, 5, walk.map(|w| w.0));
    let crew = one.goes(past);
    let start = logged_all(&one.row.w).len();
    println!("HELD {tag}: by {:?}", one.holders(crew));
    let sent = one.row.hands[k].sequence;
    let w = &one.row.w;
    let tick = world_tick(w);
    one.row.hands.clear();
    let _ = one.row.server.child.kill();
    let _ = one.row.server.child.wait();
    CLOCKS.lock().unwrap().remove(&w.dir);
    if walk.is_some() {
        println!("STRANGER {tag}: stands at {:?}", super::deck::body_on(w, one.row.bodies[k]).1);
    }
    one.row.server = super::deck_kinds::member_part::restart_on_time(w, tick);
    let mut hand = walk.map(|(_, to, late)| {
        let mut hand = Hand::new(&w.dir.with_file_name("r"), w, w.souls[k]);
        hand.sequence = sent;
        std::thread::sleep(Duration::from_millis(late));
        hand.walk_to(w.ground, to);
        hand
    });
    one.row.server.line("listening ", 120);
    rd_lies(&one, crew, true, tag);
    std::thread::sleep(Duration::from_secs(2));
    if let Some(hand) = hand.as_mut() {
        let got = socket_end(&mut hand.s);
        println!("WALKED {tag}: {} {} {}", got.kind, got.reason, got.detail);
    }
    one.rd_way(start, crew, tag)
}

fn rd_up(p: &Vec3) -> bool {
    p.y > 3_000_000
}
fn rd_alone(p: &Vec3) -> bool {
    p.y > 3_000_000 && p.x > testworld::SITE_X * 1000 - 700_000
}

#[test]
fn rd_nobody_near() {
    rd_gone("rd-front", 0, None);
    rd_gone("rd-back", 1, None);
    rd_again("rd-up", rd_up, None);
    rd_again("rd-alone", rd_alone, None);
}

/// Somebody crosses where it comes down: both ways over, begun at three moments.
fn rd_crossed(tag: &str, how: impl Fn(&str, Option<(Vec3, Vec3, u64)>) -> Vec3) {
    let at = how(&format!("{tag}-dry"), None);
    let mut n = 0;
    for off in [1_000_000, 1_200_000, 1_600_000] {
        for when in [0, 300, 600] {
            n += 1;
            let from = v3(at.x, 0, at.z + off);
            let to = v3(at.x, 0, at.z - off);
            let tag = format!("{tag}-{n}");
            let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                how(&tag, Some((from, to, when)));
            }));
            println!("WALKED {tag}: from {off} after {when}, ran {}", ran.is_ok());
        }
    }
}

#[test]
fn rd_crossed_front() {
    rd_crossed("rdx-front", |t, w| rd_gone(t, 0, w));
}
#[test]
fn rd_crossed_back() {
    rd_crossed("rdx-back", |t, w| rd_gone(t, 1, w));
}
#[test]
fn rd_crossed_up() {
    rd_crossed("rdx-up", |t, w| rd_again(t, rd_up, w));
}
#[test]
fn rd_crossed_alone() {
    rd_crossed("rdx-alone", |t, w| rd_again(t, rd_alone, w));
}

/// Started again on its way up by one build, and again as it comes down by another.
fn rd_twice(tag: &str, past: impl Fn(&Vec3) -> bool, second: &Path, third: &Path) {
    let mut one = open_from(FIRST, tag, 5, 1);
    let crew = one.goes(past);
    let start = logged_all(&one.row.w).len();
    let w = &one.row.w;
    let tick = world_tick(w);
    one.row.hands.clear();
    let _ = one.row.server.child.kill();
    let _ = one.row.server.child.wait();
    CLOCKS.lock().unwrap().remove(&w.dir);
    let step = w.dir.with_file_name("clock-step");
    let real = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
    let real = i64::try_from(real.as_micros()).unwrap();
    std::fs::write(&step, ((tick + 1) * TICK_US - real).to_string()).unwrap();
    let env = [("WORLDD_TEST_CLOCK_STEP", step.to_str().unwrap())];
    one.row.server = serve_by(second, w, &w.dir.with_file_name("r1"), None, &[], &env);
    one.row.server.line("listening ", 120);
    // Down for less than half its way.
    let from = Instant::now();
    let y = || super::deck::node_samples(w, crew).last().map(|p| p.y);
    let high = y().unwrap();
    while from.elapsed() < Duration::from_secs(20)
        && one.row.lies(one.sheets[0]).0 == Some(crew)
        && y().unwrap() > high - 700_000
    {
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = one.row.server.child.kill();
    let _ = one.row.server.child.wait();
    println!(
        "TWICE {tag}: killed again {:?} on, the part under {:?} at {:?}, of {high}",
        from.elapsed(),
        one.row.lies(one.sheets[0]).0 == Some(crew),
        y()
    );
    one.row.server = serve_by(third, w, &w.dir.with_file_name("r2"), None, &[], &env);
    one.row.server.line("listening ", 120);
    let from = Instant::now();
    let down = rd_lies(&one, crew, true, tag);
    println!("TWICE {tag}: down {down} after {:?}", from.elapsed());
    while !one.in_place() && from.elapsed() < Duration::from_secs(300) {
        std::thread::sleep(Duration::from_millis(500));
    }
    println!("TWICE {tag}: in its place {} after {:?}", one.in_place(), from.elapsed());
    one.rd_way(start, crew, tag);
    println!("TOLD {tag}:\n{}", one.told().join("\n"));
    assert!(down && one.in_place(), "{tag}");
}

fn rd_old() -> PathBuf {
    PathBuf::from(std::env::var("RD_OLD").unwrap())
}

#[test]
fn rd_twice_new_new() {
    rd_twice("rdt-nn-up", rd_up, this_build(), this_build());
    rd_twice("rdt-nn-alone", rd_alone, this_build(), this_build());
}
#[test]
fn rd_twice_new_old() {
    rd_twice("rdt-no-up", rd_up, this_build(), &rd_old());
    rd_twice("rdt-no-alone", rd_alone, this_build(), &rd_old());
}
#[test]
fn rd_twice_old_new() {
    rd_twice("rdt-on-up", rd_up, &rd_old(), this_build());
    rd_twice("rdt-on-alone", rd_alone, &rd_old(), this_build());
}
#[test]
fn rd_twice_old_old() {
    rd_twice("rdt-oo-up", rd_up, &rd_old(), &rd_old());
    rd_twice("rdt-oo-alone", rd_alone, &rd_old(), &rd_old());
}
