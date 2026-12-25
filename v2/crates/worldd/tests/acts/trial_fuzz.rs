//! TRIAL, never merged: acts of one moment that share counts, against what the same acts come to one after another; and
//! what a tick costs in which many act.
use super::*;
use std::time::Instant;

const LEFT: u64 = 29;
const FORMS: [(&str, i64, bool); 3] = [
    ("test:hang_for_one", 1, false),
    ("test:hang_and_give", 3, false),
    ("test:hang_if_three", 1, true),
];

fn trial_kinds() -> Json {
    let hang = r#"{ "who": "anyone", "starts": "act", "needs": [NEEDS], "steps": [],
          "takes": { "item": { "type": "thing", "select": { "of": "things", "kind": "test:cart", "in": "here",
              "anchor": "me", "order": "nearest", "rank": 1 } },
            "from": { "type": "thing", "select": { "of": "things", "kind": "test:trial_rack", "in": "here",
              "anchor": "me", "order": "nearest", "rank": 1 } } },
          "effects": [{ "change": "reparent", "what": { "arg": "item" }, "into": "hook_1", "event": "hung" }, MOVE] }"#;
    let form = |needs: &str, step: &str| hang.replace("NEEDS", needs).replace("MOVE", step);
    let one = r#"{ "change": "transfer", "field": "left", "from": { "arg": "from" }, "into": "this", "amount": 1, "event": "taken_over" }"#;
    let three = r#"{ "change": "transfer", "field": "left", "from": "this", "into": { "arg": "from" }, "amount": 3, "event": "given_back" }"#;
    let need = r#"{ "need": "state", "field": "left", "at_least": 3 }"#;
    let alone = r#"{ "who": "anyone", "starts": "act", "needs": [], "steps": [],
          "takes": { "item": { "type": "thing", "select": { "of": "things", "kind": "test:cart", "in": "here",
              "anchor": "me", "order": "nearest", "rank": 1 } } },
          "effects": [{ "change": "reparent", "what": { "arg": "item" }, "into": "hook_1", "event": "hung" }] }"#;
    let rack = format!(
        r#"{{ "format": "souls-entry/1", "kind": "test:trial_rack", "owner": "thing",
      "slots": {{ "hook_1": {{ "admits": "thing", "most": 1, "at_mm": [0, 1200, 0] }} }},
      "state": {{ "left": {{ "n": 29, "type": "int", "unit": "count", "default": 0, "min": 0, "max": 9,
        "audience": {{ "rule": "everyone" }} }} }},
      "geometry": {{ "bounds_mm": [200, 1400, 200] }},
      "forms": {{ "hang_for_one": {}, "hang_and_give": {}, "hang_if_three": {}, "hang_alone": {alone} }} }}"#,
        form("", one),
        form("", three),
        form(need, one)
    );
    let Json::Obj(mut all) = with_these() else {
        unreachable!("the entries")
    };
    all.push(("test:trial_rack".into(), parse(&rack).unwrap()));
    Json::Obj(all)
}

fn cart(thing: Id, p: Vec3) -> (Id, Change) {
    let (on, mut cart) = create(thing, CART, ground(), p);
    if let Change::Create { fields, .. } = &mut cart {
        let row = [0, 0, 300, 300, 0, 0, 400].map(Value::Uint).to_vec();
        fields.insert(sim::ground::scene::F_SOLIDS, Value::Array(vec![Value::Array(row)]));
    }
    (on, cart)
}
fn rack_at(thing: Id, p: Vec3, has: i64) -> (Id, Change) {
    let more = [(LEFT, Value::Uint(has as u64))];
    borrowing(create(thing, "test:borrower", ground(), p), "test:trial_rack", &more)
}
fn args(named: &[(&[u8], Id)]) -> BTreeMap<u64, Value> {
    let one = |(k, thing): &(&[u8], Id)| Value::Array(vec![Value::Bytes(k.to_vec()), thing.to_value()]);
    p(&[(1, Value::Array(named.iter().map(one).collect()))])
}

/// Walkers of ids `who` standing at `at`, in a world of its own.
fn world(who: Vec<Id>, at: Vec<Vec3>, more: Vec<(Id, Change)>, store: Mem) -> (Replica, answers::World) {
    let g = ground();
    let mut all = built();
    for (_, c) in &mut all {
        if let Change::Create { node, pose, .. } = c
            && let Some(k) = who.iter().position(|w| w == node)
        {
            pose.position = at[k];
        }
    }
    for (k, w) in who.iter().enumerate() {
        if ![w1(), w2()].contains(w) {
            all.push(create(*w, WALKER, g, at[k]));
        }
    }
    all.extend(more);
    let made = world_of(zone_place(), all);
    let mut cfg = Config::new(LINEAGE, 1);
    let mut rules = tree_rules();
    rules.souls.extend(who.iter().copied());
    cfg.engine = Some((rules, Vec::new()));
    cfg.lockstep = true;
    cfg.bodies = Some(Box::new(move |_: &worldd::bodies::Placed| {
        let (town, g) = town();
        let frame = Frame { node: g, slot: None };
        let mut rest = Vec::new();
        for (w, p) in who.iter().zip(&at).skip(2) {
            rest.push(town.surfaces[&g].place(*w, frame, *p, Quat::IDENTITY)?);
        }
        let mut b = bodies_on(town, g, [(g, at[0]), (g, at[1])])?;
        for p in rest {
            b.add_body(humanoid(), p)?;
        }
        Ok(b)
    }));
    let kinds = Rules { kinds: trial_kinds().into(), moves: Json::Obj(Vec::new()) };
    let world = answers::start(made.frozen(), kinds, store, cfg).expect("the world starts");
    (made, world)
}
fn laid(w: (Replica, answers::World), store: Mem) -> Laid {
    let run = Run { world: w.1, store, path: std::path::PathBuf::new() };
    Laid { run, made: w.0, sent: 0 }
}
fn left_of(r: &Replica, thing: Id, most: i64) -> i64 {
    let t = r.tree();
    let node = t.handle(thing).and_then(|h| t.node(h)).expect("it");
    node.fields().get(&LEFT).and_then(replica::sky::as_int).unwrap_or(most)
}

#[derive(Clone, Copy, Debug)]
struct Do { form: usize, on: usize, other: usize, tick: i64 }

/// What `acts` come to one after another, in `order`: each one's success, and every rack's count.
fn serial(acts: &[Do], order: &[usize], mut has: Vec<i64>) -> (Vec<bool>, Vec<i64>) {
    let mut ok = vec![false; acts.len()];
    let mut full = vec![false; has.len()];
    for &k in order {
        let Do { form, on, other, .. } = acts[k];
        let (_, n, need) = FORMS[form];
        let (from, into) = if form == 1 { (on, other) } else { (other, on) };
        if full[on] || has[from] < n || has[into] + n > 9 || need && has[on] < 3 {
            continue;
        }
        has[from] -= n;
        has[into] += n;
        full[on] = true;
        ok[k] = true;
    }
    (ok, has)
}
fn orders(n: usize) -> Vec<Vec<usize>> {
    let mut all = vec![vec![]];
    for k in 0..n {
        all = all.iter().flat_map(|o: &Vec<usize>| (0..=o.len()).map(move |i| { let mut o = o.clone(); o.insert(i, k); o })).collect();
    }
    all
}

type Came = (Vec<Result<(), (String, String)>>, Vec<i64>, Vec<bool>, Vec<u8>);

fn came(acts: &[Do], has: &[i64], again: bool) -> Came {
    let who = vec![w1(), w2(), id(180)];
    let at = vec![spot(-100_000, 2_200_000), spot(900_000, 2_200_000), spot(400_000, 3_900_000)];
    let racks: Vec<Id> = (0..4).map(|k| id(190 + k)).collect();
    let carts: Vec<Id> = (0..3).map(|k| id(200 + k)).collect();
    let places = [(150_000, 3_050_000), (400_000, 2_900_000), (650_000, 3_050_000), (400_000, 3_200_000)];
    let mut more: Vec<_> = (0..4).map(|k| rack_at(racks[k], spot(places[k].0, places[k].1), has[k])).collect();
    more.push(cart(carts[0], spot(-1_000_000, 3_000_000)));
    more.push(cart(carts[1], spot(1_900_000, 3_000_000)));
    more.push(cart(carts[2], spot(400_000, 5_000_000)));
    let store = Mem::with(Vec::new());
    let w = laid(world(who.clone(), at.clone(), more.clone(), store.clone()), store.clone());
    let asked: Vec<_> = acts.iter().enumerate().map(|(k, d)| {
        let a = args(&[(&b"from"[..], racks[d.other]), (&b"item"[..], carts[k])]);
        sent_at(&w, d.tick, intent_bytes(who[k], 1, FORMS[d.form].0, Some(racks[d.on]), a))
    }).collect();
    ran_to(&w, 70);
    let said: Vec<_> = asked.iter().map(last_word).collect();
    let r = w.now();
    let left = (0..4).map(|k| left_of(&r, racks[k], has[k])).collect();
    let hung = acts.iter().enumerate().map(|(k, d)| parent(&r, carts[k]).0 == Some(racks[d.on])).collect();
    w.run.stop();
    let log = store.0.lock().unwrap().bytes.clone();
    // What was written, but for the ids and times nothing here decides: each act's entries in the log's order.
    let mut wrote = String::new();
    for r in recover(&log).unwrap().records.iter().filter(|r| !sim::recorder::is_input(r)) {
        for e in Part::read(r).unwrap().effects.iter().filter(|e| e.envelope.at > 0) {
            wrote += &format!("{} {} {:?} {:?} {:?}\n", e.envelope.at, e.envelope.sequence, e.envelope.node, e.envelope.cause, e.body);
        }
    }
    if again {
        let kept = Mem::with(log);
        let w = laid(world(who, at, more, kept.clone()), kept);
        ran_to(&w, 90);
        let r = w.now();
        let after: Vec<i64> = (0..4).map(|k| left_of(&r, racks[k], has[k])).collect();
        assert_eq!(after, left, "after a restart");
        w.run.stop();
    }
    (said, left, hung, wrote.into_bytes())
}

#[test]
fn trial_fuzz_together_is_one_after_another() {
    let mut seed = 7u64;
    let mut rnd = |n: u64| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) % n };
    let (mut bad, mut unlike, mut names) = (Vec::new(), 0, BTreeMap::<String, usize>::new());
    let (mut done, mut shared) = (0, 0);
    for case in 0..240 {
        let has: Vec<i64> = (0..4).map(|_| [0, 1, 2, 3, 4, 7, 8][rnd(7) as usize]).collect();
        let same = case % 4 != 3;
        let acts: Vec<Do> = (0..3).map(|k| {
            let on = if rnd(5) == 0 { rnd(4) as usize } else { k };
            let other = if on != 3 && rnd(2) == 0 { 3 } else { (on + 1 + rnd(3) as usize) % 4 };
            Do { form: rnd(3) as usize, on, other, tick: if same { 20 } else { 19 + rnd(3) as i64 } }
        }).collect();
        let (said, left, hung, log) = came(&acts, &has, case % 8 == 0);
        println!("\nCASE {case} {} {has:?} {:?} said {said:?} left {left:?} hung {hung:?}", if same { 's' } else { 'd' }, acts.iter().map(|d| (d.form, d.on, d.other, d.tick)).collect::<Vec<_>>());
        let ok: Vec<bool> = said.iter().map(Result::is_ok).collect();
        done += ok.iter().filter(|o| **o).count();
        shared += usize::from(ok.iter().filter(|o| **o).count() > 1);
        for (n, d) in said.iter().filter_map(|s| s.as_ref().err()) {
            *names.entry(format!("{n}: {d}")).or_default() += 1;
        }
        let fits = orders(3).iter().any(|o| serial(&acts, o, has.clone()) == (ok.clone(), left.clone()));
        if !fits || ok != hung {
            println!("BAD case {case}: has {has:?} {acts:?} said {said:?} left {left:?} hung {hung:?}");
            bad.push(case);
        }
        if case % 4 == 0 {
            let again = came(&acts, &has, false);
            if again.3 != log { let (a, b) = (String::from_utf8_lossy(&log).into_owned(), String::from_utf8_lossy(&again.3).into_owned()); if let Some((x, y)) = a.lines().zip(b.lines()).find(|(x, y)| x != y) { println!("DIFF {x}\nDIFF {y}"); } unlike += 1; println!("UNLIKE case {case}, logs of {} and {} bytes", log.len(), again.3.len()); }
        }
    }
    for (n, k) in names { println!("SAID {k} x {n}"); }
    println!("\nFUZZ 240 cases, {done} acts done, {shared} cases with two or more done; bad {bad:?}; of 60 run twice {unlike} logs differ");
    assert!(unlike == 0);
}

/// `n` who each hang a cart of their own on their own rack, all asked in one tick.
#[test]
fn trial_cost_of_a_tick_in_which_many_act() {
    for (n, acting) in [(100, 1), (100, 25), (100, 100), (300, 100), (300, 300)] {
        let (town, g) = town();
        let frame = Frame { node: g, slot: None };
        let mut at = Vec::new();
        'all: for z in 0..60 {
            for x in 0..60 {
                let p = spot(-60_000_000 + x * 4_000_000, -60_000_000 + z * 4_000_000);
                let clear = [(0, 0), (-900_000, 800_000), (-300_000, 700_000)].iter().all(|(dx, dz)| {
                    let q = Vec3::new(p.x + dx, 0, p.z + dz);
                    town.surfaces[&g].place(w1(), frame, q, Quat::IDENTITY).is_ok()
                });
                if clear { at.push(p); }
                if at.len() == n { break 'all; }
            }
        }
        if at.len() < n { println!("\nCOST only {} places", at.len()); }
        let n = at.len();
        let who: Vec<Id> = (0..n as u64).map(|k| match k { 0 => w1(), 1 => w2(), k => id(1000 + k) }).collect();
        let (racks, carts): (Vec<Id>, Vec<Id>) = (0..n as u64).map(|k| (id(3000 + k), id(5000 + k))).unzip();
        let mut more = Vec::new();
        for k in 0..n {
            more.push(rack_at(racks[k], Vec3::new(at[k].x - 300_000, 0, at[k].z + 700_000), 0));
            more.push(cart(carts[k], Vec3::new(at[k].x - 900_000, 0, at[k].z + 800_000)));
        }
        let store = Mem::with(Vec::new());
        let w = laid(world(who.clone(), at, more, store.clone()), store);
        ran_to(&w, 15);
        let asked: Vec<_> = (0..acting.min(n)).map(|k| {
            sent_at(&w, 20, intent_bytes(who[k], 1, "test:hang_alone", Some(racks[k]), args(&[(&b"item"[..], carts[k])])))
        }).collect();
        let mut took = Vec::new();
        for t in 18..=26 {
            let began = Instant::now();
            ran_to(&w, t);
            took.push((t, (began.elapsed().as_micros() as f64 / 1000.0)));
        }
        ran_to(&w, 400);
        let said: Vec<_> = asked.iter().map(last_word).collect();
        let ok = said.iter().filter(|s| s.is_ok()).count();
        let why = said.iter().find_map(|s| s.as_ref().err());
        let log = w.run.store.0.lock().unwrap().bytes.clone();
        let mut at: BTreeMap<i64, usize> = BTreeMap::new();
        for r in recover(&log).unwrap().records.iter().filter(|r| !sim::recorder::is_input(r)) {
            for e in Part::read(r).unwrap().effects.iter().filter(|e| carts.contains(&e.envelope.node)) {
                *at.entry(e.envelope.at / 50_000).or_default() += 1;
            }
        }
        let mut shared = String::new();
        #[allow(unused)] { worldd::measures::SHARED_MAPS.json(&mut shared); }
        println!("\nCOST {n} Souls, {acting} act at tick 20: {ok} done ({why:?}); written at {at:?}; ms a tick {took:?}; {shared}");
        w.run.stop();
    }
}
