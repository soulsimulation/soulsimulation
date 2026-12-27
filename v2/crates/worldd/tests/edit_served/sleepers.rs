//! #11441: nobody moves a sleeper, so a joined build gives way: none begins where somebody sleeps, and nobody falls
//! asleep or lies down where one is open. On a timber shade, which is no rack. One sleeps by the world's own wind-down,
//! its clocks shortened, or in a mat, by its own act.
use super::member_bay::{pinned, place, slot_kind};
use super::member_unloaded::flat;
use super::member_wait::edit_more;
use super::*;
use replica::rules::json::Value as J;
use replica::world_model::show;
use std::collections::BTreeSet;
use worldd::assembly::in_slot;

const BUILD: &str = "mars:carry_activity";
const APART: &str = "mars:take_apart_activity";
/// Where a bent of the shade goes, mm from its middle.
const A_BENTS_PLACE: (i64, i64) = (0, -1_500);
/// How far from a place of the plan the edge of a sleeper is, mm.
const CLEAR_MM: i64 = 1_500;

struct Yard {
    w: Seeded,
    server: Option<Served>,
    socket: PathBuf,
    author: (Id, Actor),
    slots: Vec<(String, J)>,
    site: Id,
    mat: Option<Id>,
}

/// The ground point `(dx, dz)` mm from where the shade's plan is put first, µm.
fn at((dx, dz): (i64, i64)) -> Vec3 {
    v3(
        (testworld::SITE_X + dx) * 1000,
        0,
        (testworld::YARD_Z + dz) * 1000,
    )
}

/// The point `(dx, dz)` mm from `p`.
fn by(p: Vec3, (dx, dz): (i64, i64)) -> Vec3 {
    v3(p.x + dx * 1000, 0, p.z + dz * 1000)
}

/// Where a plan stands that has the place of a bent at `p`.
fn plan_over(p: Vec3) -> Vec3 {
    by(p, (-A_BENTS_PLACE.0, -A_BENTS_PLACE.1))
}

fn put(w: &Seeded, kind: &str, at: Vec3, yaw: i64, n: usize) -> Op {
    let (_, rules) = served_copy(w);
    let mut op = on_ground(w, &rules, kind, (at.x, at.z));
    let Op::Place { name, at, .. } = &mut op else {
        unreachable!()
    };
    *name = n as u64;
    at.orientation = Quat::from_yaw_mdeg(yaw).unwrap();
    op
}

/// A shade's plan and `souls` Souls 9 m from it, the wind-down on the clocks `winds`, with a mat at `mat`.
fn yard(tag: &str, souls: u64, winds: &str, mat: Option<(i64, i64)>) -> Yard {
    let d = scratch(tag);
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entries = d.join("entries");
    std::fs::create_dir(&entries).unwrap();
    for group in ["construction", "carpentry"] {
        for f in std::fs::read_dir(kinds.join(group)).unwrap() {
            let f = f.unwrap();
            if f.path().extension().is_some_and(|x| x == "json") {
                std::fs::copy(f.path(), entries.join(f.file_name())).unwrap();
            }
        }
    }
    for (group, name) in [
        ("body", "humanoid.json"),
        ("seating", "stool.json"),
        ("rest", "sleeping_mat.json"),
    ] {
        std::fs::copy(kinds.join(group).join(name), entries.join(name)).unwrap();
    }
    let plan = pinned(
        &kinds.join("carpentry/shade_site.json"),
        "0ce3c7fc5d626e057225dfc611ae974be32f98092a1d3c855c226ca6ea032444",
    );
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let w = seed_entries(
        &d,
        &testworld::generate(1, 10_000).unwrap().text,
        souls,
        (x / 1000 - 9, z / 1000),
        Some(&entries),
    );
    let author = creator(0xe7);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_clocked_env(&w, &socket, &[("WORLDD_WIND_DOWN", winds)]);
    server.line("listening ", 120);
    let mut ops = vec![put(&w, "mars:shade_site", at((0, 0)), 0, 1)];
    // Stools far out keep the ground open all round, as in the other yards.
    for dx in [-12_500, 0, 12_500] {
        for dz in [-13_000, 11_000] {
            ops.push(put(&w, "eden:stool", at((dx, dz)), 0, ops.len() + 1));
        }
    }
    if let Some(mat) = mat {
        ops.push(put(&w, "eden:sleeping_mat", at(mat), 90_000, ops.len() + 1));
    }
    let ids = place(&w, &socket, author, &ops);
    Yard {
        site: ids[&1],
        mat: mat.map(|_| ids[&(ops.len() as u64)]),
        slots: plan.get("slots").unwrap().obj().unwrap().to_vec(),
        w,
        server: Some(server),
        socket,
        author,
    }
}

impl Yard {
    fn hand(&self, k: usize) -> Hand {
        Hand::new(&self.socket, &self.w, self.w.souls[k])
    }

    fn goes(&self, h: &mut Hand, to: Vec3) {
        h.walk_to(self.w.ground, to);
        let got = socket_end(&mut h.s);
        assert_eq!(got.kind, 1, "walks: {got:?}");
    }

    fn proposes(&self, h: &mut Hand, kind: &str) -> Got {
        let pin = pinned_activity(&self.w, kind);
        h.act("activity:propose", self.site, BTreeMap::from([(1, pin)]))
    }

    /// The shade's five parts, loose round a plan at `mid`, none near a place of it.
    fn parts_lie(&self, mid: Vec3) {
        let ops: Vec<Op> = (self.slots.iter().zip(1..))
            .map(|((label, slot), n)| {
                let (dx, dz, yaw) = match label.as_str() {
                    "bent_a" => (-5_500, -3_000, 0),
                    "bent_b" => (-5_500, 3_000, 0),
                    "rail_l" => (-7_500, 0, 0),
                    "rail_r" => (-8_500, 0, 0),
                    _ => (-5_500, 7_000, 0),
                };
                put(&self.w, slot_kind(slot), by(mid, (dx, dz)), yaw, n)
            })
            .collect();
        edit_more(&self.w, &self.socket, self.author, &ops);
    }

    /// The plan stands at `to`.
    fn plan_moves(&self, to: Vec3) {
        let Op::Place { at, .. } = put(&self.w, "mars:shade_site", to, 0, 1) else {
            unreachable!()
        };
        let node = Ref::Node(self.site);
        edit_more(&self.w, &self.socket, self.author, &[Op::Move { node, at }]);
    }

    /// The word the world last wrote of each body's wind-down.
    fn word(&self, body: Id) -> Option<String> {
        let effects = logged(&self.w).into_iter().flat_map(|p| p.effects);
        let of = effects.filter(|e| e.envelope.node == body);
        let events = of.flat_map(|e| e.events.unwrap_or_default());
        let words = events.map(|v| v.name.as_str().to_owned());
        words
            .filter(|n| skills::wind_down::EVENTS.contains(&n.as_str()))
            .next_back()
    }

    /// What the world said its builds wait for, each once.
    fn waits(&self) -> BTreeSet<String> {
        let effects = logged(&self.w).into_iter().flat_map(|p| p.effects);
        let events = effects.flat_map(|e| e.events.unwrap_or_default());
        let waits = events.filter(|v| v.name.as_str() == "souls:member-waiting");
        let words = |v: &Value| match v {
            Value::Bytes(b) => String::from_utf8_lossy(b).into_owned(),
            other => format!("{other:?}"),
        };
        waits
            .map(|v| format!("{} {}", words(&v.fields[&2]), words(&v.fields[&3])))
            .collect()
    }

    /// `body`'s rows as the world logged them: the tick, where, and whether it lies.
    fn rows(&self, body: Id) -> Vec<(i64, Id, Vec3, bool)> {
        let mut out = Vec::new();
        for p in logged_all(&self.w) {
            let Some(Value::Uint(tick)) = p.rest.get(&answers::TICK) else {
                continue;
            };
            let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) else {
                continue;
            };
            let of = rows.iter().filter_map(worldd::bodies::read_row);
            for (_, pose, stance) in of.filter(|(b, ..)| *b == body) {
                let lies = stance == Some(sim::controller::Stance::Lie);
                out.push((*tick as i64, pose.frame.node, pose.position, lies));
            }
        }
        out
    }

    /// `body` sleeps by the world's wind-down within `most`: where.
    fn falls_asleep(&self, body: Id, most: u64) -> Vec3 {
        for _ in 0..most {
            if self.word(body).as_deref() == Some("souls:asleep") {
                pass(&self.w, Duration::from_secs(1));
                let last = *self.rows(body).last().unwrap();
                assert!(last.3, "it lies: {last:?}");
                return last.2;
            }
            pass(&self.w, Duration::from_secs(1));
        }
        panic!("not asleep: {:?}", self.word(body));
    }

    /// The four after the first Soul join one build of the plan and all of it is up; `sleeper` never stirs.
    fn is_built(&self, hands: &mut [Hand], build: Id, sleeper: Id) {
        let lay = self.rows(sleeper).len();
        for (k, h) in hands.iter_mut().enumerate() {
            let got = h.act("activity:join", build, BTreeMap::new());
            assert_eq!(got.kind, 1, "Soul {k}: {got:?}");
        }
        let from = world_tick(&self.w);
        let up = || {
            let (copy, _) = served_copy(&self.w);
            let n = self.slots.len() as u64;
            (1..=n)
                .filter(|k| in_slot(copy.tree(), self.site, *k).is_some())
                .count()
        };
        while up() < self.slots.len() {
            let spent = world_since(&self.w, from);
            assert!(
                spent < Duration::from_secs(1_500),
                "{} of {} are up after {spent:?}: {:?}",
                up(),
                self.slots.len(),
                self.waits()
            );
            pass(&self.w, Duration::from_secs(5));
        }
        println!("ROW built in {:?}", world_since(&self.w, from));
        assert_eq!(self.word(sleeper).as_deref(), Some("souls:asleep"));
        assert_eq!(self.rows(sleeper).len(), lay, "nothing moved the sleeper");
    }

    /// How far `p` is from the nearest place of the plan, on the ground, mm.
    fn off_places(&self, p: Vec3) -> i64 {
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        let (site, ground) = (
            t.handle(self.site).unwrap(),
            t.handle(self.w.ground).unwrap(),
        );
        let places = sim::ground::scene::slot_points(t, site, ground).unwrap();
        places.iter().map(|(_, q)| flat(*q, p)).min().unwrap() / 1000
    }
}

/// The point the refusal's words name after `before`, µm.
fn point_after(words: &str, before: &str) -> Vec3 {
    let from = words.find(before).unwrap_or_else(|| panic!("{words}")) + before.len();
    let end = words[from..].find(" m").unwrap() + from;
    let um = |s: &str| (s.trim().parse::<f64>().unwrap() * 1e6).round() as i64;
    let (x, z) = words[from..end].split_once(", ").unwrap();
    v3(um(x), 0, um(z))
}

/// Somebody asleep where a bent goes: no build begins, the refusal says who and names a place, and there all of it is
/// built, while the sleeper lies where it lay.
#[test]
fn i11441_no_build_begins_over_a_sleeper_and_the_place_it_names_is_free() {
    let y = yard("11441-over", 5, "1500,2,4,8,60", None);
    y.goes(&mut y.hand(0), at(A_BENTS_PLACE));
    let sleeper = body_of(&y.w, y.w.souls[0]);
    pass(&y.w, Duration::from_secs(1_400));
    let mut hands: Vec<Hand> = (1..5).map(|k| y.hand(k)).collect();
    for (h, k) in hands.iter_mut().zip(-2..) {
        y.goes(h, at((-10_000, k * 1_000)));
    }
    let lies = y.falls_asleep(sleeper, 200);
    y.plan_moves(plan_over(lies));
    assert!(y.off_places(lies) < 100, "it sleeps where a bent goes");
    y.parts_lie(plan_over(lies));
    let no = y.proposes(&mut hands[0], BUILD);
    println!("ROW {}: {}", no.reason, no.detail);
    assert_eq!((no.kind, no.reason.as_str()), (2, "site.somebody-sleeps"));
    assert!(no.detail.contains(&show(sleeper)), "{}", no.detail);
    assert!(
        no.detail.contains("nobody moves a sleeper"),
        "{}",
        no.detail
    );
    y.plan_moves(point_after(&no.detail, "have the plan put at "));
    let got = y.proposes(&mut hands[0], BUILD);
    assert_eq!(got.kind, 1, "the place it named is free: {got:?}");
    let build = created_by(&y.w, &got.entries, &format!("{BUILD}@"));
    y.is_built(&mut hands, build, sleeper);
}

/// A sleeper just outside the ground a build works on stops nothing: the plan is moved off it by 10 cm at a time, and
/// from the first place at which the build may begin all of it is built beside the sleeper.
#[test]
fn i11441_a_sleeper_just_outside_the_site_stops_nothing() {
    let y = yard("11441-beside", 5, "1500,2,4,8,60", None);
    y.goes(&mut y.hand(0), at(A_BENTS_PLACE));
    let sleeper = body_of(&y.w, y.w.souls[0]);
    pass(&y.w, Duration::from_secs(1_400));
    let mut hands: Vec<Hand> = (1..5).map(|k| y.hand(k)).collect();
    for (h, k) in hands.iter_mut().zip(-2..) {
        y.goes(h, at((-10_000, k * 1_000)));
    }
    let mid = plan_over(y.falls_asleep(sleeper, 200));
    y.parts_lie(mid);
    let mut begun = None;
    for off in (1_300..5_000).step_by(100) {
        y.plan_moves(by(mid, (0, off)));
        let got = y.proposes(&mut hands[0], BUILD);
        if got.kind == 1 {
            begun = Some((off, got));
            break;
        }
        assert_eq!(got.reason, "site.somebody-sleeps", "{got:?}");
    }
    let (off, got) = begun.expect("a build beside the sleeper");
    println!("ROW a build begins with its nearest place {off} mm from the sleeper");
    assert!(off > CLEAR_MM, "never nearer than its crew walks");
    let build = created_by(&y.w, &got.entries, &format!("{BUILD}@"));
    y.is_built(&mut hands, build, sleeper);
}

/// Somebody whose agent is silent stands where a bent goes when a build is proposed. As its time to sleep comes it walks
/// off that ground first, by itself, and lies down beside it, though the world is stopped and started while it walks.
#[test]
fn i11441_one_who_falls_asleep_on_an_open_site_walks_off_it_first_over_a_restart_too() {
    let winds = "100,2,4,8,60";
    let mut y = yard("11441-walks", 2, winds, None);
    y.goes(&mut y.hand(0), at(A_BENTS_PLACE));
    let body = body_of(&y.w, y.w.souls[0]);
    pass(&y.w, Duration::from_secs(60));
    let mut other = y.hand(1);
    y.goes(&mut other, at((-10_000, 0)));
    let got = y.proposes(&mut other, BUILD);
    assert_eq!(got.kind, 1, "one who stands there is asked aside: {got:?}");
    let word = |y: &Yard, is: &str| y.word(body).is_some_and(|w| w == is);
    let mut spent = 0;
    while !word(&y, "souls:zombie") && !word(&y, "souls:asleep") {
        spent += 1;
        assert!(spent < 400, "{:?}", y.word(body));
        pass(&y.w, Duration::from_millis(250));
    }
    pass(&y.w, Duration::from_millis(500));
    let before = *y.rows(body).last().unwrap();
    assert!(!before.3 && y.off_places(before.2) < CLEAR_MM, "{before:?}");
    // Stopped on its way off, and started again.
    let tick = world_tick(&y.w);
    drop(y.server.take());
    let env = [("WORLDD_WIND_DOWN", winds)];
    let again = super::deck_kinds::member_part::restart_on_time_as(&y.w, tick, &env);
    again.line("listening ", 120);
    y.server = Some(again);
    let end = Instant::now() + Duration::from_secs(180);
    while !word(&y, "souls:asleep") {
        assert!(Instant::now() < end, "{:?}", y.word(body));
        std::thread::sleep(Duration::from_millis(500));
    }
    std::thread::sleep(Duration::from_secs(1));
    let rows = y.rows(body);
    let last = *rows.last().unwrap();
    println!(
        "ROW lies {} mm from the nearest place",
        y.off_places(last.2)
    );
    assert!(last.3, "it lies: {last:?}");
    assert!(y.off_places(last.2) > CLEAR_MM, "{last:?}");
    // It walked: nowhere further on than a walk comes in that time.
    for p in rows.windows(2) {
        let (ticks, far) = ((p[1].0 - p[0].0).max(1), flat(p[0].2, p[1].2));
        assert!(
            p[0].1 != p[1].1 || far <= 100_000 + ticks * 150_000,
            "{p:?}"
        );
    }
}

/// A mat where a bent goes. While a build is open nobody lies down in it, and it is told why; once the build is over
/// somebody may, and then none begins until they are up.
#[test]
fn i11441_a_mat_on_an_open_site_takes_nobody_until_the_build_is_over() {
    let y = yard("11441-mat", 2, "9000,2,4,8,60", Some(A_BENTS_PLACE));
    let mat = y.mat.unwrap();
    let (mut one, mut two) = (y.hand(0), y.hand(1));
    let got = y.proposes(&mut two, BUILD);
    assert_eq!(got.kind, 1, "{got:?}");
    let build = created_by(&y.w, &got.entries, &format!("{BUILD}@"));
    pass(&y.w, Duration::from_secs(2));
    let no = one.act("eden:lie", mat, BTreeMap::new());
    println!("ROW {}: {}", no.reason, no.detail);
    assert_eq!((no.kind, no.reason.as_str()), (2, "place-worked-on"));
    for verb in ["activity:join", "activity:leave"] {
        let got = two.act(verb, build, BTreeMap::new());
        assert_eq!(got.kind, 1, "{verb}: {got:?}");
    }
    pass(&y.w, Duration::from_secs(2));
    let got = one.act("eden:lie", mat, BTreeMap::new());
    assert_eq!(got.kind, 1, "the build is over: {got:?}");
    let no = y.proposes(&mut two, BUILD);
    println!("ROW {}: {}", no.reason, no.detail);
    assert_eq!((no.kind, no.reason.as_str()), (2, "site.somebody-sleeps"));
    let got = one.act("eden:get_up", mat, BTreeMap::new());
    assert_eq!(got.kind, 1, "{got:?}");
    let got = y.proposes(&mut two, BUILD);
    assert_eq!(got.kind, 1, "they are up: {got:?}");
}

/// A shade that stands, somebody asleep in a mat under its cloth. Nobody takes it down over them, and the refusal names
/// no other place for it. Its creator may still remove it by hand, and the sleeper lies on.
#[test]
fn i11441_a_shade_is_not_taken_down_over_a_sleeper_and_its_creator_may_remove_it() {
    let y = yard("11441-down", 2, "9000,2,4,8,60", Some((0, 0)));
    let mat = y.mat.unwrap();
    let ops: Vec<Op> = (y.slots.iter().zip(1..))
        .map(|((_, slot), k)| {
            let mut op = put(&y.w, slot_kind(slot), at((0, 0)), 0, k);
            let Op::Place { parent, at, .. } = &mut op else {
                unreachable!()
            };
            *parent = Ref::Node(y.site);
            *at = Spot {
                slot: Some(k as u64),
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::Slot,
            };
            op
        })
        .collect();
    edit_more(&y.w, &y.socket, y.author, &ops);
    let (mut one, mut two) = (y.hand(0), y.hand(1));
    let got = one.act("eden:lie", mat, BTreeMap::new());
    assert_eq!(got.kind, 1, "{got:?}");
    let sleeper = body_of(&y.w, one.soul);
    let no = y.proposes(&mut two, APART);
    println!("ROW {}: {}", no.reason, no.detail);
    assert_eq!((no.kind, no.reason.as_str()), (2, "site.somebody-sleeps"));
    assert!(!no.detail.contains("have the plan put"), "{}", no.detail);
    let lay = y.rows(sleeper).len();
    let node = Ref::Node(y.site);
    edit_more(&y.w, &y.socket, y.author, &[Op::Remove { node }]);
    pass(&y.w, Duration::from_secs(5));
    let (copy, _) = served_copy(&y.w);
    assert!(copy.tree().handle(y.site).is_none(), "it is gone");
    assert_eq!(y.rows(sleeper).len(), lay, "and nothing moved the sleeper");
}

#[test]
fn timing_of_the_rack_plan() {
    let y = yard("11441-time", 2, "9000,2,4,8,60", Some((0, 0)));
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let plan = json::parse(&std::fs::read_to_string(kinds.join("construction/deck_row_2_storey_2.json")).unwrap()).unwrap();
    let mut ops = Vec::new();
    for (label, slot) in plan.get("slots").unwrap().obj().unwrap() {
        let (dx, dz, yaw) = super::member_storeys::lies(label);
        ops.push(put(&y.w, slot_kind(slot), at((dx, dz)), yaw, ops.len() + 1));
    }
    let node = Ref::Node(y.site);
    edit_more(&y.w, &y.socket, y.author, &[Op::Remove { node }]);
    let op = put(&y.w, super::member_bay::field(&plan, "kind"), at((0, 0)), 0, 1);
    edit_more(&y.w, &y.socket, y.author, &[op]);
    let (copy, _) = served_copy(&y.w);
    let t = copy.tree();
    let site = t.children(t.handle(y.w.ground).unwrap()).unwrap().iter().filter_map(|h| t.node(*h))
        .find(|n| n.kind().as_str().contains("deck_row_2_storey_2")).unwrap().id();
    println!("ROW children {}", t.children(t.handle(y.w.ground).unwrap()).unwrap().len());
    edit_more(&y.w, &y.socket, y.author, &ops);
    let (mut one, mut two) = (y.hand(0), y.hand(1));
    let pin = pinned_activity(&y.w, BUILD);
    let mut ask = |h: &mut Hand| h.act("activity:propose", site, BTreeMap::from([(1, pin.clone())]));
    let got = ask(&mut two);
    println!("ROW open {got:?}");
    pass(&y.w, Duration::from_secs(20));
    let build = created_by(&y.w, &got.entries, &format!("{BUILD}@"));
    for verb in ["activity:join", "activity:leave"] {
        two.act(verb, build, BTreeMap::new());
    }
    pass(&y.w, Duration::from_secs(2));
    let lie = one.act("eden:lie", y.mat.unwrap(), BTreeMap::new());
    println!("ROW lies {} {}", lie.kind, lie.detail);
    for _ in 0..5 {
        let got = ask(&mut two);
        println!("ROW {} {}: {}", got.kind, got.reason, got.detail);
        pass(&y.w, Duration::from_secs(2));
    }
}
