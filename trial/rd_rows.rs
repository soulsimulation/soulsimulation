
// ---- TRIAL, never merged: crews of any bodies that change, are called away, or are started again as a sheet goes up. ----

pub(super) fn rd_roster() -> Vec<String> {
    let given = std::env::var("RD_ROSTER").unwrap_or_default();
    given.split(',').filter(|s| !s.is_empty()).map(str::to_owned).collect()
}

fn rd_env(name: &str, or: i64) -> i64 {
    std::env::var(name).ok().map_or(or, |v| v.parse().unwrap())
}

/// Name, size class, height and hover, mm.
const RD_BODIES: &[(&str, &str, i64, i64)] = &[
    ("h1570", "standard", 1570, 0),
    ("h1500", "standard", 1500, 0),
    ("monster", "giant", 1911, 0),
    ("centaur", "giant", 1826, 0),
    ("pip", "medium", 1737, 0),
    ("ghost", "medium", 784, 1100),
    ("kalama", "large", 495, 1245),
    ("ada", "medium", 572, 1200),
    ("nyx", "medium", 512, 1232),
    ("kweku", "medium", 516, 1234),
    ("verdelis", "medium", 559, 1191),
    ("h1630", "standard", 1630, 0),
    ("h1730", "standard", 1730, 0),
    ("medium", "medium", 2000, 0),
    ("large", "large", 2500, 0),
    ("floater", "large", 1450, 1450),
    ("tall", "standard", 2000, 0),
    ("wide", "medium", 1750, 0),
    ("wide-floater", "medium", 559, 1191),
    ("tall-floater", "standard", 900, 1100),
    ("small", "small", 1200, 0),
    ("h1690", "standard", 1690, 0),
    ("h1760", "standard", 1760, 0),
    ("h1810", "standard", 1810, 0),
    ("h1900", "standard", 1900, 0),
    ("h1950", "standard", 1950, 0),
    ("h2050", "standard", 2050, 0),
    ("h2100", "standard", 2100, 0),
];

pub(super) fn rd_presets(w: &Seeded, roster: &[String]) {
    let rows: Vec<String> = (RD_BODIES.iter().enumerate())
        .map(|(k, (name, size, height, hover))| {
            let hash = format!("{:02x}", 0x61 + k).repeat(32);
            format!(r#"{{"preset":"{name}","hash":"{hash}","size":"{size}","height":{height},"hover":{hover}}}"#)
        })
        .collect();
    let text = format!(r#"{{"format":"souls/bodies/1","bodies":[{}]}}"#, rows.join(","));
    std::fs::write(w.dir.join("bodies.json"), text).unwrap();
    let path = w.dir.join("world.json");
    let mut world = json::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let mut rows = world.get("souls").unwrap().arr().unwrap().to_vec();
    assert!(rows.len() >= roster.len());
    for (row, preset) in rows.iter_mut().zip(roster) {
        let J::Arr(row) = row else { panic!("Soul row") };
        if preset != "usual" {
            assert!(RD_BODIES.iter().any(|b| b.0 == preset), "{preset}");
            row.push(J::s(preset));
        }
    }
    super::member_steps::set(&mut world, "souls", J::Arr(rows));
    std::fs::write(path, world.to_json()).unwrap();
}

fn rd_sizes(roster: &[String]) -> Vec<[i64; 3]> {
    let of = |name: &String| {
        let Some((_, size, height, hover)) = RD_BODIES.iter().find(|b| b.0 == name) else {
            return [280_000, 1_750_000, 2_060_000];
        };
        let radius = match *size {
            "small" => 200,
            "medium" => 390,
            "large" => 500,
            "giant" => 800,
            _ => 280,
        };
        let reach = if *hover > 0 { 2_060_000 } else { 2_060_000 * height / 1_750 };
        [radius * 1000, (height + hover) * 1000, reach]
    };
    roster.iter().map(of).collect()
}

/// How much farther than most each of them reaches on the plan, µm.
fn rd_more(roster: &[String]) -> Vec<i64> {
    rd_sizes(roster).iter().map(|s| (s[0] - 280_000).max(0)).collect()
}

fn rd_open(tag: &str) -> Floor {
    let n = rd_roster().len().max(5) as u64;
    open_from(rd_env("RD_PLACE", FIRST as i64) as usize, tag, n, rd_env("RD_SHEETS", 1) as usize)
}

fn rd_said(one: &Floor, what: &str) {
    let told = one.told();
    println!("SAID {what}: {}", told.last().map_or("nothing", |t| t));
}

/// The one sheet lies within `most` s, and how it went.
fn rd_end(one: &Floor, most: u64) {
    let mut n = 0;
    while !one.in_place() && n < most {
        pass(&one.row.w, Duration::from_secs(1));
        n += 1;
    }
    let feet: Vec<_> = one.row.bodies.iter().map(|b| one.row.mm(*b)).collect();
    println!("END in place {} after {n} s more; they stand at {feet:?}", one.in_place());
    println!("TOLD:\n{}", one.told().join("\n"));
    if !one.in_place() {
        println!("LIES at {:?}, held by {:?}", one.row.lies(one.sheets[0]), tree_members(&one.row.w, one.build));
    }
    assert!(one.in_place(), "it does not lie");
    let (start, had) = one.set_off(one.sheets[0]);
    let copy = served_copy(&one.row.w).0;
    let place = (one.first as u64..)
        .take(one.names.len())
        .find(|k| in_slot(copy.tree(), one.row.row, *k) == Some(one.sheets[0]))
        .unwrap();
    let name = &one.names[place as usize - one.first];
    one.row.judge(start, had, one.sheets[0], name, true);
    one.row.nobody_jumped();
}

fn rd_joins(one: &mut Floor, k: usize) {
    let build = one.build;
    let got = one.row.hands[k].act("activity:join", build, BTreeMap::new());
    println!("JOINS Soul {k}: {} {} {}", got.kind, got.reason, got.detail);
    assert_eq!(got.kind, 1);
}

#[test]
fn rd_lays() {
    let one = rd_open("rd-lays");
    rd_end(&one, rd_env("RD_MOST", 300) as u64);
}

#[test]
fn rd_four() {
    let one = open_from(FIRST, "rd-four", rd_roster().len().max(5) as u64, 4);
    one.lay(4, Duration::from_secs(1_500));
    println!("END four lie after {:?}", world_since(&one.row.w, one.from));
    println!("TOLD:\n{}", one.told().join("\n"));
}

/// Those after the first `RD_JOIN` join one after another, `RD_GAP` s apart; one leaves first if `RD_OUT` is given.
#[test]
fn rd_late() {
    let mut one = rd_open("rd-late");
    let gap = Duration::from_secs(rd_env("RD_GAP", 15) as u64);
    let (from, all) = (rd_env("RD_JOIN", 99) as usize, one.row.hands.len());
    pass(&one.row.w, gap);
    rd_said(&one, &format!("with {from}"));
    let out = rd_env("RD_OUT", -1);
    if out >= 0 {
        let build = one.build;
        let got = one.row.hands[out as usize].act("activity:leave", build, BTreeMap::new());
        println!("LEAVES Soul {out}: {} {} {}", got.kind, got.reason, got.detail);
        pass(&one.row.w, gap);
        rd_said(&one, "with one fewer");
    }
    for k in from..all {
        rd_joins(&mut one, k);
        if k + 1 < all {
            pass(&one.row.w, gap);
            rd_said(&one, &format!("with Soul {k} too"));
        }
    }
    rd_end(&one, 300);
}

/// Its owner sends Soul `RD_WHO` elsewhere `RD_AFTER` ms after the last join.
#[test]
fn rd_called() {
    let mut one = rd_open("rd-called");
    let who = rd_env("RD_WHO", 2) as usize;
    pass(&one.row.w, Duration::from_millis(rd_env("RD_AFTER", 3_000) as u64));
    let (g, body) = (one.row.w.ground, one.row.bodies[who]);
    println!("CALLED Soul {who} at {:?}", one.row.mm(body));
    let to = v3((testworld::SITE_X - 14_000) * 1000, 0, (testworld::YARD_Z + 6_000) * 1000);
    one.row.hands[who].walk_to(g, to);
    let got = socket_end(&mut one.row.hands[who].s);
    println!("CAME Soul {who}: {} {} {}, it stands at {:?}", got.kind, got.reason, got.detail, one.row.mm(body));
    assert_eq!(got.kind, 1);
    rd_end(&one, 300);
}

/// Soul `RD_WHO` sits on a stool before it joins, and is not got up.
#[test]
fn rd_sits() {
    let mut one = rd_open("rd-sits");
    let who = rd_env("RD_JOIN", 2) as usize;
    let copy = served_copy(&one.row.w).0;
    let t = copy.tree();
    let body = one.row.bodies[who];
    let me = super::deck::body_on(&one.row.w, body).1;
    let stool = (t.children(t.handle(one.row.w.ground).unwrap()).unwrap().iter())
        .map(|h| t.node(*h).unwrap())
        .filter(|n| replica::world_model::plain(n.kind().as_str()) == "eden:stool")
        .min_by_key(|n| {
            let p = n.place().unwrap().position;
            (p.x - me.x).abs().max((p.z - me.z).abs())
        })
        .unwrap()
        .id();
    let got = one.row.hands[who].act("eden:sit", stool, BTreeMap::new());
    println!("SITS Soul {who}: {} {} {}", got.kind, got.reason, got.detail);
    assert_eq!(got.kind, 1);
    let at = super::deck::body_on(&one.row.w, body);
    for k in who..one.row.hands.len() {
        rd_joins(&mut one, k);
    }
    rd_end(&one, 300);
    let still = super::deck::body_on(&one.row.w, body);
    println!("SAT {at:?}, sits {still:?}");
    assert_eq!(at, still);
}

/// One of the two who raise the sheet leaves the build as it goes up; then a later Soul joins if there is one.
#[test]
fn rd_leaves() {
    let mut one = rd_open("rd-leaves");
    let crew = one.rises(rd_env("RD_HIGH", 2_000));
    let hold = one.holders(crew);
    let ground = one.row.w.ground;
    let below = |k: &&usize| super::deck::body_on(&one.row.w, one.row.bodies[**k]).0 == ground;
    let who = *hold.iter().find(below).unwrap_or(&hold[0]);
    let build = one.build;
    println!("LEAVES Soul {who} of {hold:?}");
    one.row.hands[who].send("activity:leave", build, BTreeMap::new());
    let got = socket_end(&mut one.row.hands[who].s);
    println!("LEFT: {} {} {}, {:?} in it, in place {}", got.kind, got.reason, got.detail, tree_members(&one.row.w, build), one.in_place());
    assert_eq!(got.kind, 1);
    for k in (rd_env("RD_JOIN", 99) as usize)..one.row.hands.len() {
        pass(&one.row.w, Duration::from_secs(40));
        rd_said(&one, "with one fewer");
        rd_joins(&mut one, k);
    }
    rd_end(&one, 600);
}

/// One who holds it is gone from the world.
#[test]
fn rd_gone() {
    let x = testworld::SITE_X * 1000 - 4_000_000;
    let mut one = rd_open("rd-gone");
    let crew = one.goes(|p| p.y > rd_env("RD_UP", 1_000) * 1000 && p.x > x);
    let hold = one.holders(crew);
    let who = hold[rd_env("RD_WHO", 0) as usize];
    println!("GONE Soul {who} of {hold:?}");
    let hand = &mut one.row.hands[who];
    hand.send_to(answers::LEAVE, None, BTreeMap::new());
    let got = socket_end(&mut hand.s);
    assert_eq!(got.kind, 1, "{got:?}");
    let mut last = None;
    for _ in 0..60 {
        let now = one.row.lies(one.sheets[0]);
        if last != Some(now) {
            println!("PART {now:?}, they stand at {:?}", one.row.bodies.iter().map(|b| one.row.mm(*b)).collect::<Vec<_>>());
        }
        last = Some(now);
        pass(&one.row.w, Duration::from_millis(500));
    }
    rd_end(&one, 300);
}

/// Started again `RD_AFTER` ms after the last join, whatever it does then: by the build under test.
#[test]
fn rd_again_at() {
    let mut one = rd_open("rd-again-at");
    pass(&one.row.w, Duration::from_millis(rd_env("RD_AFTER", 3_000) as u64));
    rd_said(&one, "before");
    let feet: Vec<_> = one.row.bodies.iter().map(|b| one.row.mm(*b)).collect();
    println!("AGAIN after {:?}: they stand at {feet:?}, the part at {:?}", world_since(&one.row.w, one.from), one.row.lies(one.sheets[0]));
    rd_restart(&mut one);
    let mut last = None;
    for _ in 0..rd_env("RD_LOOK", 40) {
        let now = one.row.lies(one.sheets[0]);
        if last != Some(now) {
            println!("PART {now:?}, they stand at {:?}", one.row.bodies.iter().map(|b| one.row.mm(*b)).collect::<Vec<_>>());
        }
        last = Some(now);
        pass(&one.row.w, Duration::from_millis(500));
    }
    rd_end(&one, rd_env("RD_MOST", 300) as u64);
}

/// Started again as the part has come up past `RD_UP` mm, by the build under test.
#[test]
fn rd_again_up() {
    let mut one = rd_open("rd-again-up");
    let (up, x) = (rd_env("RD_UP", 2_000) * 1000, testworld::SITE_X * 1000 - rd_env("RD_X", 9_000) * 1000);
    let crew = one.goes(|p| p.y > up && p.x > x);
    println!("AGAIN held by {:?} at {:?}", one.holders(crew), one.row.lies(one.sheets[0]));
    rd_restart(&mut one);
    let mut last = None;
    for _ in 0..rd_env("RD_LOOK", 40) {
        let now = one.row.lies(one.sheets[0]);
        if last != Some(now) {
            println!("PART {now:?}, they stand at {:?}", one.row.bodies.iter().map(|b| one.row.mm(*b)).collect::<Vec<_>>());
        }
        last = Some(now);
        pass(&one.row.w, Duration::from_millis(500));
    }
    rd_end(&one, rd_env("RD_MOST", 300) as u64);
}

fn rd_restart(one: &mut Floor) {
    let w = &one.row.w;
    let tick = world_tick(w);
    one.row.hands.clear();
    let _ = one.row.server.child.kill();
    let _ = one.row.server.child.wait();
    CLOCKS.lock().unwrap().remove(&w.dir);
    RD_NEW.store(true, std::sync::atomic::Ordering::Relaxed);
    one.row.server = super::deck_kinds::member_part::restart_on_time(w, tick);
    one.row.server.line("listening ", 120);
}

/// Two rows in one world, five at each, both at once. The first five of ten are the first row's.
#[test]
fn rd_two() {
    let mut one = rd_open("rd-two");
    assert_eq!(one.row.hands.len(), 10);
    let (socket, author) = one.row.creator();
    let (socket, w) = (socket.to_owned(), &one.row.w);
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let plan = json::parse(&std::fs::read_to_string(kinds.join(PLAN)).unwrap()).unwrap();
    let (stand, open) = (plan.get("slots").and_then(J::obj).unwrap()).split_at(FIRST - 1);
    let (_, rules) = served_copy(w);
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let mut made = None;
    for (n, dz) in [-26_000, 24_000, -30_000].into_iter().enumerate() {
        let mut lay = vec![(field(&plan, "kind"), (0, 0)), (slot_kind(&open[0].1), LIE[0])];
        for dx in [-12_500, 0, 12_500] {
            lay.extend([-13_000, 11_000].map(|d| ("eden:stool", (dx, d))));
        }
        let ops: Vec<Op> = (1..)
            .zip(&lay)
            .map(|(k, (kind, (dx, d)))| {
                let mut op = on_ground(w, &rules, kind, ((x + dx) * 1000, (z + dz + d) * 1000));
                let Op::Place { name, .. } = &mut op else {
                    unreachable!()
                };
                *name = k;
                op
            })
            .collect();
        let got = super::member_bay::try_edit_from(w, &socket, author, 3_000_000 + 1_000 * n as u64, &ops, true);
        println!("SECOND row at {dz}: {} {} {}", got.kind, got.reason, got.detail);
        if got.kind == 1 {
            made = Some(got.names);
            break;
        }
    }
    let ids = made.unwrap();
    let (site, sheet) = (ids[&1], ids[&2]);
    let ops: Vec<Op> = (1..)
        .zip(stand)
        .map(|(k, (_, slot))| {
            let mut op = on_ground(w, &rules, slot_kind(slot), (x * 1000, z * 1000));
            let Op::Place { name, parent, at, .. } = &mut op else {
                unreachable!()
            };
            *name = k;
            *parent = Ref::Node(site);
            *at = Spot {
                slot: Some(k),
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::Slot,
            };
            op
        })
        .collect();
    super::member_bay::edit_from(w, &socket, author, 4_000_000, &ops, true);
    let pin = pinned_activity(w, "mars:carry_activity");
    let got = one.row.hands[5].act("activity:propose", site, BTreeMap::from([(1, pin)]));
    assert_eq!(got.kind, 1, "{got:?}");
    let build = created_by(&one.row.w, &got.entries, "mars:carry_activity@");
    for k in 5..10 {
        let got = one.row.hands[k].act("activity:join", build, BTreeMap::new());
        assert_eq!(got.kind, 1, "Soul {k}: {got:?}");
    }
    let from = world_tick(&one.row.w);
    println!("TWO: the first row's five have had {:?}, its sheet {:?}", world_since(&one.row.w, one.from), one.row.lies(one.sheets[0]));
    let (mut a, mut b) = (None, None);
    while (a.is_none() || b.is_none()) && world_since(&one.row.w, from) < Duration::from_secs(400) {
        if a.is_none() && one.in_place() {
            a = Some(world_since(&one.row.w, from));
        }
        if b.is_none() && one.row.lies(sheet).0 == Some(site) {
            b = Some(world_since(&one.row.w, from));
        }
        pass(&one.row.w, Duration::from_secs(1));
    }
    println!("END two: the first lies after {a:?}, the second after {b:?}");
    println!("TOLD first:\n{}", one.told().join("\n"));
    let first = one.build;
    one.build = build;
    println!("TOLD second:\n{}", one.told().join("\n"));
    one.build = first;
    assert!(a.is_some() && b.is_some());
    rd_end(&one, 1);
    (one.build, one.row.row, one.sheets) = (build, site, vec![sheet]);
    rd_end(&one, 1);
}

/// Two flights of steps stand on both sides of the stage, `z` mm along it, so nobody stands there.
fn rd_fences(one: &Floor, z: i64) -> Vec<Id> {
    let (w, (socket, author)) = (&one.row.w, one.row.creator());
    let (_, rules) = served_copy(w);
    let (sx, sz) = (testworld::SITE_X, testworld::YARD_Z);
    let ops: Vec<Op> = [-2_250, 2_250]
        .iter()
        .zip(1..)
        .map(|(x, k)| {
            let mut op = on_ground(w, &rules, "mars:stage_steps", ((sx + x) * 1000, (sz + z) * 1000));
            let Op::Place { name, .. } = &mut op else {
                unreachable!()
            };
            *name = k;
            op
        })
        .collect();
    let ids = super::member_bay::edit_from(w, socket, author, 1_000_000, &ops, true);
    vec![ids[&1], ids[&2]]
}

fn rd_cleared(one: &Floor, ids: &[Id]) {
    let (w, (socket, author)) = (&one.row.w, one.row.creator());
    let ops: Vec<Op> = ids.iter().map(|id| Op::Remove { node: Ref::Node(*id) }).collect();
    super::member_bay::edit_from(w, socket, author, 3_000_100, &ops, true);
    println!("CLEARED {:?} after the last join", world_since(w, one.from));
}

fn rd_stage_open(tag: &str, sheets: usize) -> Floor {
    let n = rd_roster().len().max(5) as u64;
    let kinds = stage(rd_env("RD_TOP", 2_010));
    open_plan(("stage_plan", &kinds[..]), 3, tag, (n, sheets), None, false)
}

/// The chest onto the stage by whoever is given; with `RD_FENCE`, after its place was shut for so many s.
#[test]
fn rd_stage() {
    let one = rd_stage_open("rd-stage", 1);
    let shut = rd_env("RD_FENCE", 0);
    if shut > 0 {
        let ids = rd_fences(&one, -1_500);
        pass(&one.row.w, Duration::from_secs(shut as u64));
        println!("TOLD so far:\n{}", one.told().join("\n"));
        rd_cleared(&one, &ids);
    }
    rd_end(&one, rd_env("RD_MOST", 300) as u64);
    println!("LIFTED {} times", one.lifted());
}

/// Those who hold the one part now, by number.
fn rd_holders(one: &Floor) -> Vec<usize> {
    let (copy, _) = served_copy(&one.row.w);
    let t = copy.tree();
    let crew = one.row.lies(one.sheets[0]).0;
    let node = crew.and_then(|c| t.handle(c)).and_then(|h| t.node(h));
    let held = node.and_then(|n| n.fields().get(&grips::F_GRIPS).and_then(Holds::read));
    let who = |b: Id| one.row.bodies.iter().position(|x| *x == b);
    held.map_or(Vec::new(), |g| g.holds.iter().filter_map(|h| who(h.body)).collect())
}

/// How many nodes of the world say that Soul `k` holds something.
fn rd_holds_any(one: &Floor, k: usize) -> usize {
    let (copy, _) = served_copy(&one.row.w);
    let t = copy.tree();
    let (mut todo, mut n) = (vec![t.root()], 0);
    while let Some(h) = todo.pop() {
        todo.extend(t.children(h).unwrap_or(&[]).iter().copied());
        let held = t.node(h).and_then(|n| n.fields().get(&grips::F_GRIPS).and_then(Holds::read));
        n += held.map_or(0, |g| g.holds.iter().filter(|x| x.body == one.row.bodies[k]).count());
    }
    n
}

/// The part lies on a floor of the build. `RD_HOW`: 1 the world is started again, 2 one is gone from it, 3 one leaves the
/// build, `RD_AFTER` ms after a crew has it (`RD_HELD` 0: after it was laid there).
#[test]
fn rd_above() {
    let staged = rd_env("RD_STAGE", 0) > 0;
    let mut one = if staged {
        rd_stage_open("rd-above", 0)
    } else {
        open_from(FIRST, "rd-above", rd_roster().len().max(5) as u64, 0)
    };
    let shut = rd_env("RD_FENCE", 0);
    let fences = if shut > 0 { rd_fences(&one, rd_env("RD_Z", 600)) } else { Vec::new() };
    let on = if staged {
        let on = rd_chest_above(&mut one);
        println!("it lies {:?}", one.row.lies(one.sheets[0]));
        on
    } else {
        one.lay_above(rd_env("RD_WHICH", 1) as usize, rd_env("RD_HUNG", 1) > 0);
        one.floors_below()[rd_env("RD_WHICH", 1) as usize]
    };
    let stand = rd_env("RD_STAND", -1);
    if stand >= 0 {
        let hand = &mut one.row.hands[stand as usize];
        hand.walk_to(on, v3(0, 0, rd_env("RD_Z", 0) * 1000));
        let got = socket_end(&mut hand.s);
        let body = one.row.bodies[stand as usize];
        println!("STANDS Soul {stand}: {} {} {}, at {:?}", got.kind, got.reason, got.detail, one.row.mm(body));
    }
    if shut > 0 {
        pass(&one.row.w, Duration::from_secs(shut as u64));
        println!("TOLD so far:\n{}", one.told().join("\n"));
        rd_cleared(&one, &fences);
    }
    let how = rd_env("RD_HOW", 0);
    if how > 0 {
        if rd_env("RD_HELD", 1) > 0 {
            for _ in 0..600 {
                if !rd_holders(&one).is_empty() {
                    break;
                }
                pass(&one.row.w, Duration::from_millis(200));
            }
        }
        pass(&one.row.w, Duration::from_millis(rd_env("RD_AFTER", 1_000) as u64));
        let hold = rd_holders(&one);
        let who = hold.get(rd_env("RD_WHO", 0) as usize).or(hold.first()).copied().unwrap_or(0);
        println!("THEN {:?} after it was laid there: held by {hold:?}, it is {:?}", world_since(&one.row.w, one.from), one.row.lies(one.sheets[0]));
        let build = one.build;
        match how {
            1 => rd_restart(&mut one),
            2 => {
                one.row.hands[who].send_to(answers::LEAVE, None, BTreeMap::new());
                let got = socket_end(&mut one.row.hands[who].s);
                println!("GONE Soul {who}: {} {} {}", got.kind, got.reason, got.detail);
            }
            _ => {
                one.row.hands[who].send("activity:leave", build, BTreeMap::new());
                let got = socket_end(&mut one.row.hands[who].s);
                let left = tree_members(&one.row.w, build);
                println!("LEFT Soul {who}: {} {} {}, {left:?} in it, it holds {} things", got.kind, got.reason, got.detail, rd_holds_any(&one, who));
            }
        }
        let mut last = None;
        for _ in 0..80 {
            let now = one.row.lies(one.sheets[0]);
            if last != Some(now) {
                println!("PART {now:?}, they stand at {:?}", one.row.bodies.iter().map(|b| one.row.mm(*b)).collect::<Vec<_>>());
            }
            last = Some(now);
            pass(&one.row.w, Duration::from_millis(500));
        }
        if how == 3 {
            println!("LATER Soul {who} holds {} things", rd_holds_any(&one, who));
        }
    }
    rd_end(&one, rd_env("RD_MOST", 240) as u64);
}

/// A creator lays the chest on the stage's floor, off its place. That floor.
fn rd_chest_above(one: &mut Floor) -> Id {
    let (w, (socket, author)) = (&one.row.w, one.row.creator());
    let (copy, rules) = served_copy(w);
    let t = copy.tree();
    let block = in_slot(t, one.row.row, 1).unwrap();
    let on = (t.children(t.handle(block).unwrap()).unwrap().iter())
        .map(|h| t.node(*h).unwrap())
        .find(|n| n.kind().as_str().starts_with(replica::kinds::ways::FLOOR))
        .unwrap()
        .id();
    let mut op = on_ground(w, &rules, "mars:long_chest", (0, 0));
    let Op::Place { parent, at, .. } = &mut op else {
        unreachable!()
    };
    (*parent, at.position) = (Ref::Node(on), v3(0, 2_010_000, rd_env("RD_Z", 600) * 1000));
    at.support = Support::Surface {
        surface: on,
        height: 2_010_000,
    };
    let ids = super::member_bay::edit_from(w, socket, author, 2_000_000, &[op], true);
    let from = world_tick(w);
    one.sheets.extend(ids.values());
    one.from = from;
    on
}
