//! Things that begin something by themselves (`worldd::reacts`, #11548), on a served world (lockstep, 50 ms a tick): a
//! fountain that wakes as somebody comes near and sleeps after the last has gone, a gate that opens to three bells in
//! their order, a thing that answers the one it is tied to, a statue that answers a wave, a store that counts who is
//! there, one that draws, one that sees the last of its ties go, a clock, and a chain that ends; what is kept from people
//! begins nothing. And 770 lamps at
//! dusk, looked at alone.
//! `cargo test -p worldd --test acts reacts -- --nocapture`.
use super::*;

/// One second, in ticks.
const S: i64 = 20;
const N: u64 = 28;

/// A thing's entry of `kind` with `state` and `more` sections.
fn entry(kind: &str, state: &str, more: &str) -> (String, Json) {
    let e = format!(
        r#"{{ "format": "souls-entry/1", "kind": "{kind}", "owner": "thing",
      "points": {{ "front": {{ "role": "stand", "at_mm": [0, 0, 700], "yaw_mdeg": 180000 }},
        "by": {{ "role": "stand", "at_mm": [1500, 0, 600] }} }},
      "slots": {{ "hook_1": {{ "admits": "thing", "most": 1, "at_mm": [-300, 1200, 0], "stand": "front" }},
        "hook_2": {{ "admits": "thing", "most": 1, "at_mm": [300, 1200, 0], "stand": "front" }},
        "nook": {{ "admits": "body", "most": 1, "at_mm": [1500, 0, 0], "stand": "by" }} }},
      "geometry": {{ "bounds_mm": [1000, 1400, 100] }}, "state": {{ {state} }}, {more} }}"#
    );
    (kind.to_owned(), parse(&e).expect("an entry"))
}

fn flag(name: &str, n: u64) -> String {
    format!(
        r#""{name}": {{ "n": {n}, "type": "bool", "default": false, "audience": {{ "rule": "everyone" }} }}"#
    )
}

fn count(name: &str, n: u64) -> String {
    format!(
        r#""{name}": {{ "n": {n}, "type": "int", "unit": "count", "default": 0, "min": 0, "max": 99,
          "audience": {{ "rule": "everyone" }} }}"#
    )
}

/// [`with_these`], these kinds being `made`.
fn kinds_with(made: Vec<(String, Json)>) -> Json {
    let Json::Obj(mut all) = with_these() else {
        unreachable!("the entries")
    };
    for (kind, e) in made {
        all.iter_mut().find(|(k, _)| *k == kind).expect("a kind").1 = e;
    }
    Json::Obj(all)
}

fn served(made: &Replica, store: &Mem, kinds: &Json) -> Laid {
    Laid::of_kinds(made.frozen(), store.clone(), town, kinds.clone())
}

/// What `node` holds in its field `n`: a flag is 0 or 1; 0 when nothing was written.
fn value(w: &Laid, node: Id, n: u64) -> i64 {
    let r = w.now();
    let t = r.tree();
    let has = t.handle(node).and_then(|h| t.node(h)).expect("the thing");
    has.fields()
        .get(&n)
        .and_then(replica::sky::as_int)
        .unwrap_or(0)
}

/// Each value the log has written to field `n` of `node`, in order.
fn written(w: &Laid, node: Id, n: u64) -> Vec<i64> {
    let log = w.run.store.0.lock().unwrap().bytes.clone();
    let records = recover(&log).unwrap().records;
    let of = records.iter().filter(|r| !sim::recorder::is_input(r));
    of.flat_map(|r| Part::read(r).unwrap().effects)
        .flat_map(|e| match e.body {
            Body::Changes(all) => all,
            _ => Vec::new(),
        })
        .filter_map(|c| match c.change {
            Change::Set {
                node: x, field, to, ..
            } if x == node && field == n => replica::sky::as_int(&to),
            _ => None,
        })
        .collect()
}

/// `who` walks to `to` from tick `at`, and is there `s` seconds later.
fn walks(w: &mut Laid, who: Id, at: i64, s: i64, to: Vec3) {
    w.one(at, at + s * S, who, "eden:walk", ground(), point(to))
        .expect("walked");
}

/// A fountain that runs while somebody is within 2 m, and 8 s longer.
fn fountain() -> Json {
    let state = [flag("running", N), flag("visited", N + 1)].join(", ");
    let more = r#""forms": { "falls_silent": { "who": "world", "starts": "timer", "steps": [],
        "needs": [{ "need": "state", "field": "visited", "is": false }],
        "effects": [{ "change": "set", "field": "running", "to": false, "event": "fell_silent" }] } },
      "reactions": {
        "wakes": { "when": { "on": "body_entered", "within_mm": 2000 },
          "do": [{ "change": "set", "field": "running", "to": true, "event": "woke" },
            { "change": "set", "field": "visited", "to": true }] },
        "is_left": { "when": { "on": "body_left", "within_mm": 2000 },
          "do": [{ "change": "set", "field": "visited", "to": false },
            { "change": "timer", "form": "falls_silent", "after_us": 8000000 }] } }"#;
    kinds_with(vec![entry(PEGS, &state, more)])
}

/// The fountain wakes as somebody comes near and sleeps 8 s after the last one has gone, also when the world is started
/// again in between; one who comes back meanwhile keeps it awake; and it wakes once for two who come.
#[test]
fn i11548_a_fountain_wakes_as_somebody_comes_near_and_sleeps_after_the_last_has_gone() {
    let (made, store, kinds) = (
        laid_out(false, &[], Vec::new()),
        Mem::with(Vec::new()),
        fountain(),
    );
    let (near, off) = (spot(-100_000, 3_500_000), stands()[0]);
    let mut w = served(&made, &store, &kinds);
    ran_to(&w, 10);
    let (runs, visited) = (N, N + 1);
    let has = |w: &Laid| (value(w, pegs(), runs), value(w, pegs(), visited));
    assert_eq!(has(&w), (0, 0), "both stand 2.8 m off");
    walks(&mut w, w1(), 11, 5, near);
    assert_eq!(has(&w), (1, 1), "awake");
    walks(&mut w, w1(), 120, 5, off);
    assert_eq!(has(&w), (1, 0), "left, and still running");
    // Back before the 8 s are over, and gone again later.
    walks(&mut w, w1(), 221, 5, near);
    ran_to(&w, 500);
    assert_eq!(has(&w), (1, 1), "somebody is there: it goes on");
    walks(&mut w, w1(), 501, 5, off);
    assert_eq!(w.now().tree().timers_on(pegs()).count(), 1, "8 s to go");
    let sent = w.sent;
    w.run.stop();

    let mut w = served(&made, &store, &kinds);
    w.sent = sent;
    ran_to(&w, 800);
    assert_eq!(has(&w), (0, 0), "asleep, over a restart");
    // The world stops while somebody is there, and starts with nobody near.
    walks(&mut w, w1(), 801, 5, near);
    walks(&mut w, w2(), 902, 5, spot(400_000, 3_600_000));
    assert_eq!(has(&w), (1, 1), "awake again");
    let woke = written(&w, pegs(), runs).into_iter().filter(|v| *v == 1);
    assert_eq!(woke.count(), 3, "each time nobody was there before");
    w.run.stop();
    let w = served(&made, &store, &kinds);
    ran_to(&w, 1_200);
    assert_eq!(has(&w), (0, 0), "nobody was there at the start");
    w.run.stop();
}

/// A bell of `kind` that counts its rings.
fn bell(kind: &str) -> (String, Json) {
    let ring = r#""forms": { "ring": { "who": "anyone", "starts": "act", "needs": [], "steps": [],
      "effects": [{ "change": "set", "field": "rings", "by": 1, "event": "rang" }] } }"#;
    entry(kind, &count("rings", N), ring)
}

/// A gate that opens to the cart's bell, the sign's and the tray's, in this order, and begins again at a wrong one.
#[test]
fn i11548_a_gate_opens_to_three_bells_in_their_order() {
    const BELLS: [&str; 3] = [CART, SIGN, TRAY];
    let at = |i: u64| id(180 + i);
    let hears = |bell: &str, need: &str, does: &str| {
        format!(
            r#"{{ "when": {{ "on": "near_changed", "kind": "{bell}", "field": "rings", "within_mm": 9000 }},
          "needs": [{{ "need": "state", "field": "open", "is": false }}, {{ "need": "state", "field": "step", {need} }}],
          "do": [{does}] }}"#
        )
    };
    let step = |to: u64| format!(r#"{{ "change": "set", "field": "step", "to": {to} }}"#);
    let opens = format!(
        r#"{}, {{ "change": "set", "field": "open", "to": true, "event": "opened" }}"#,
        step(3)
    );
    let reactions = [
        ("first", hears(BELLS[0], r#""at_least": 0"#, &step(1))),
        ("second", hears(BELLS[1], r#""is": 1"#, &step(2))),
        ("second_wrong", hears(BELLS[1], r#""not": 1"#, &step(0))),
        ("third", hears(BELLS[2], r#""is": 2"#, &opens)),
        ("third_wrong", hears(BELLS[2], r#""not": 2"#, &step(0))),
    ];
    let reactions = reactions.map(|(n, r)| format!(r#""{n}": {r}"#)).join(", ");
    let state = [count("step", N), flag("open", N + 1)].join(", ");
    let gate = entry(PEGS, &state, &format!(r#""reactions": {{ {reactions} }}"#));
    let kinds = kinds_with(std::iter::once(gate).chain(BELLS.map(bell)).collect());
    let bells = (0..3).map(|i| {
        let dx = 1_500_000 * (i64::try_from(i).unwrap() - 1);
        create(
            at(i),
            BELLS[usize::try_from(i).unwrap()],
            ground(),
            spot(dx, 3_500_000),
        )
    });
    let made = laid_out(false, &[], bells.collect());
    let played = |rung: &[u64]| {
        let store = Mem::with(Vec::new());
        let mut w = served(&made, &store, &kinds);
        let (mut t, mut steps) = (10, Vec::new());
        for i in rung {
            w.one(t, t + 10, w1(), "test:ring", at(*i), none())
                .expect("rung");
            t += 11;
            steps.push(value(&w, pegs(), N));
        }
        let open = value(&w, pegs(), N + 1);
        let version = w.now().version();
        w.run.stop();
        (steps, open, version)
    };
    let right = played(&[0, 1, 2]);
    assert_eq!(
        (&right.0[..], right.1),
        (&[1, 2, 3][..], 1),
        "in their order"
    );
    assert_eq!(played(&[0, 1, 2]), right, "the same acts, the same world");
    let wrong = played(&[1, 0, 2, 0, 0, 1, 1, 2]);
    assert_eq!((&wrong.0[..], wrong.1), (&[0, 1, 0, 1, 1, 2, 0, 0][..], 0));
    let at_last = played(&[2, 0, 1, 2, 1]);
    assert_eq!(
        (&at_last.0[..], at_last.1),
        (&[0, 1, 2, 3, 3][..], 1),
        "and it stays open"
    );
}

/// A thing answers the one it is tied to, however far that stands, and no other of its kind; also after a restart.
#[test]
fn i11548_a_thing_answers_the_one_it_is_tied_to() {
    let everyone = r#""audience": { "rule": "everyone" }"#;
    let more = format!(
        r#""links": {{ "hears": {{ "n": 1, "from": "thing", "most": 1, {everyone} }} }},
      "reactions": {{ "nods": {{ "when": {{ "on": "linked_changed", "link": "hears", "field": "rings" }},
        "do": [{{ "change": "add", "field": "nods", "by": 1, "event": "nodded" }}] }} }}"#
    );
    let kinds = kinds_with(vec![entry(PEGS, &count("nods", N), &more), bell(CART)]);
    let (its, other) = (id(180), id(181));
    let tie = Change::Link {
        link: id(190),
        ty: name("test:hears"),
        ends: [its, pegs()],
        owner: replica::world_model::End::Second,
        audience: Audience::Everyone,
    };
    let more = vec![
        create(its, CART, ground(), spot(-14_000_000, 3_500_000)),
        create(other, CART, ground(), spot(1_500_000, 3_500_000)),
        (pegs(), tie),
    ];
    let (made, store) = (laid_out(false, &[], more), Mem::with(Vec::new()));
    let mut w = served(&made, &store, &kinds);
    let nods = |w: &mut Laid, t: i64, bell: Id| {
        w.one(t, t + 10, w1(), "test:ring", bell, none())
            .expect("rung");
        value(w, pegs(), N)
    };
    assert_eq!(nods(&mut w, 10, other), 0, "another bell, near");
    assert_eq!(nods(&mut w, 21, its), 1, "its own, 14 m off");
    let sent = w.sent;
    w.run.stop();
    let mut w = served(&made, &store, &kinds);
    w.sent = sent;
    assert_eq!(nods(&mut w, 100, its), 2, "after a restart");
    w.run.stop();
}

/// A statue answers a wave made near it by a ring of its bell: not a jump there, nor a wave far off.
#[test]
fn i11548_a_statue_answers_a_wave_made_near_it() {
    let more = r#""reactions": { "rings_back": {
        "when": { "on": "gestured", "gesture": "wave", "within_mm": 4000 },
        "do": [{ "change": "add", "field": "rings", "by": 1, "event": "rang" }] } }"#;
    let kinds = kinds_with(vec![entry(PEGS, &count("rings", N), more)]);
    let made = laid_out(false, &[], Vec::new());
    let mut w = served(&made, &Mem::with(Vec::new()), &kinds);
    let mut does = |t: i64, who: Id, verb: &str| {
        w.one(t, t + 5 * S, who, verb, who, none()).expect("done");
        value(&w, pegs(), N)
    };
    assert_eq!(does(10, w1(), "test:jump"), 0, "a jump is no wave");
    assert_eq!(does(120, w1(), "test:wave"), 1);
    assert_eq!(does(230, w2(), "test:wave"), 2);
    walks(&mut w, w1(), 340, 8, spot(-100_000, -2_000_000));
    w.one(510, 610, w1(), "test:wave", w1(), none())
        .expect("waved");
    assert_eq!(value(&w, pegs(), N), 2, "7 m off");
    w.run.stop();
}

/// What begins once two are there begins as the second comes, and again only after one has left and somebody has come.
#[test]
fn i11548_what_waits_for_two_begins_as_the_second_comes() {
    let more = r#""reactions": { "starts": { "when": { "on": "body_entered", "within_mm": 2000, "at_least": 2 },
        "do": [{ "change": "add", "field": "nights", "by": 1, "event": "started" }] } }"#;
    let kinds = kinds_with(vec![entry(PEGS, &count("nights", N), more)]);
    let made = laid_out(false, &[], Vec::new());
    let mut w = served(&made, &Mem::with(Vec::new()), &kinds);
    walks(&mut w, w1(), 10, 5, spot(-300_000, 3_500_000));
    assert_eq!(value(&w, pegs(), N), 0, "one is there");
    walks(&mut w, w2(), 120, 5, spot(500_000, 3_500_000));
    assert_eq!(value(&w, pegs(), N), 1, "both");
    walks(&mut w, w2(), 230, 5, stands()[1]);
    walks(&mut w, w2(), 340, 5, spot(500_000, 3_500_000));
    assert_eq!(value(&w, pegs(), N), 2, "both again");
    w.run.stop();
}

/// A fortune: somebody who comes near sets a timer, and its act draws one of three outcomes, by weight, one of them a
/// field's. What is drawn is in the log: the world started again has the same, and one run again from the start draws the
/// same.
#[test]
fn i11548_a_thing_draws_what_comes_of_somebody_near() {
    let more = r#""forms": { "falls": { "who": "world", "starts": "timer", "steps": [],
        "effects": [{ "change": "draw", "outcomes": [
          { "name": "low", "weight": 2, "event": "low", "set": [{ "field": "drawn", "to": 1 }] },
          { "name": "high", "weight": 3, "event": "high", "set": [{ "field": "drawn", "to": 2 }] },
          { "name": "never", "weight": { "field": "luck" }, "event": "never", "set": [{ "field": "drawn", "to": 9 }] }] }] } },
      "reactions": { "tells": { "when": { "on": "body_entered", "within_mm": 2000 },
        "do": [{ "change": "timer", "form": "falls", "after_us": 500000 }] } }"#;
    let state = [count("drawn", N), count("luck", N + 1)].join(", ");
    let kinds = kinds_with(vec![entry(PEGS, &state, more)]);
    let made = laid_out(false, &[], Vec::new());
    let run = || {
        let store = Mem::with(Vec::new());
        let mut w = served(&made, &store, &kinds);
        ran_to(&w, 10);
        for i in 0..8 {
            let z = if i % 2 == 0 { 3_500_000 } else { 1_000_000 };
            walks(&mut w, w1(), 11 + i * 80, 3, spot(-100_000, z));
        }
        let (drawn, now) = (written(&w, pegs(), N), value(&w, pegs(), N));
        w.run.stop();
        let w = served(&made, &store, &kinds);
        ran_to(&w, 700);
        assert_eq!(value(&w, pegs(), N), now, "after a restart");
        w.run.stop();
        drawn
    };
    let drawn = run();
    println!("#11548: drawn {drawn:?}");
    assert_eq!(drawn.len(), 4, "once for each who came");
    assert!(drawn.iter().all(|d| matches!(d, 1 | 2)), "{drawn:?}");
    assert_eq!(drawn, run(), "the same world draws the same");
}

/// `fields` of the world's own node written, and what wrote them.
fn world_sets(r: &mut Replica, fields: Vec<(u64, Value)>) -> Vec<Effect> {
    let node = r.tree().node(r.tree().root()).expect("the world").id();
    let sets = fields.into_iter().map(|(field, to)| ChangeRec {
        change: Change::Set {
            node,
            field,
            to,
            by: None,
        },
        rest: Rest::new(),
    });
    let set = vec![Effect {
        envelope: Envelope {
            sequence: r.version(),
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node,
        },
        body: Body::Changes(sets.collect()),
        events: None,
        rest: Rest::new(),
    }];
    sim::commit::write(r, &set).expect("written");
    set
}

/// A clock strikes each hour of a day of 48 s, one that waits for the third hour only then, and a world started again
/// goes on with the hours.
#[test]
fn i11548_a_clock_strikes_each_hour_of_the_worlds_day() {
    let more = r#""reactions": {
        "strikes": { "when": { "on": "world", "field": "hour" }, "do": [{ "change": "add", "field": "struck", "by": 1 }] },
        "opens": { "when": { "on": "world", "field": "hour", "is": 3 }, "do": [{ "change": "set", "field": "open", "to": true }] } }"#;
    let state = [count("struck", N), flag("open", N + 1)].join(", ");
    let kinds = kinds_with(vec![entry(PEGS, &state, more)]);
    let mut made = laid_out(false, &[], Vec::new());
    let day = replica::sky::Calendar {
        day_s: 48,
        origin: 0,
        offsets: vec![(0, 0)],
    };
    world_sets(&mut made, day.fields());
    let store = Mem::with(Vec::new());
    let w = served(&made, &store, &kinds);
    let has = |w: &Laid, tick: i64| {
        ran_to(w, tick);
        (value(w, pegs(), N), value(w, pegs(), N + 1))
    };
    assert_eq!(has(&w, 30), (0, 0), "before one");
    assert_eq!(has(&w, 50), (1, 0), "one o'clock");
    assert_eq!(has(&w, 90), (2, 0));
    w.run.stop();
    let w = served(&made, &store, &kinds);
    assert_eq!(has(&w, 130), (3, 1), "three, after a restart");
    assert_eq!(has(&w, 170), (4, 1));
    w.run.stop();
}

/// A reaction that begins itself again (no creator can define one) ends after eight, and says so; the world goes on.
#[test]
fn i11548_a_chain_of_reactions_ends() {
    let more = r#""forms": { "ring": { "who": "anyone", "starts": "act", "needs": [], "steps": [],
        "effects": [{ "change": "set", "field": "rings", "by": 1, "event": "rang" }] } },
      "reactions": { "echoes": { "when": { "on": "changed", "field": "rings" },
        "do": [{ "change": "add", "field": "rings", "by": 1, "event": "echoed" }] } }"#;
    let kinds = kinds_with(vec![entry(PEGS, &count("rings", N), more)]);
    let made = laid_out(false, &[], Vec::new());
    let mut w = served(&made, &Mem::with(Vec::new()), &kinds);
    let rung = |w: &mut Laid, t: i64| w.one(t, t + 30, w1(), "test:ring", pegs(), none());
    rung(&mut w, 10).expect("rung");
    assert_eq!(value(&w, pegs(), N), 9, "one ring and eight echoes");
    let why = said(&w.run, worldd::acts::TIMER_REFUSED);
    assert_eq!(why.len(), 1, "{why:?}");
    let text = Value::Bytes(b"too-many-steps".to_vec());
    assert_eq!(why[0].get(&2), Some(&text), "{why:?}");
    rung(&mut w, 60).expect("rung again");
    assert_eq!(value(&w, pegs(), N), 18, "the next ring echoes as well");
    w.run.stop();
}

/// A thing that rings by itself after the sign near it was rung.
fn answers_the_sign(kind: &str) -> (String, Json) {
    let more = format!(
        r#""reactions": {{ "answers": {{
          "when": {{ "on": "near_changed", "kind": "{SIGN}", "field": "rings", "within_mm": 9000 }},
          "do": [{{ "change": "add", "field": "rings", "by": 1, "event": "rang" }}] }} }}"#
    );
    entry(kind, &count("rings", N), &more)
}

/// What everybody may not see begins nothing on another thing: a field that is its owner's, and a thing in a closed
/// locker. The same thing in the open does, and so does the thing's own field on itself.
#[test]
fn i11548_what_is_kept_from_people_begins_nothing_elsewhere() {
    let hears = |bell: &str, field: &str| {
        format!(
            r#"{{ "when": {{ "on": "near_changed", "kind": "{bell}", "field": "rings", "within_mm": 9000 }},
          "do": [{{ "change": "add", "field": "{field}", "by": 1 }}] }}"#
        )
    };
    let state = [count("heard", N), count("told", N + 1)].join(", ");
    let more = format!(
        r#""reactions": {{ "hears": {}, "tells": {} }}"#,
        hears(TRAY, "heard"),
        hears(CART, "told")
    );
    // The cart's count is its owner's to see; the cart itself counts it once more in a field for all.
    let own = count("rings", N).replace("everyone", "owner");
    let ring = r#""forms": { "ring": { "who": "anyone", "starts": "act", "needs": [], "steps": [],
        "effects": [{ "change": "set", "field": "rings", "by": 1, "event": "rang" }] } },
      "reactions": { "knows": { "when": { "on": "changed", "field": "rings" },
        "do": [{ "change": "add", "field": "known", "by": 1 }] } }"#;
    let cart = entry(CART, &[own, count("known", N + 1)].join(", "), ring);
    let kinds = kinds_with(vec![
        entry(PEGS, &state, &more),
        cart,
        bell(SIGN),
        answers_the_sign(TRAY),
    ]);
    let (cart, sign, open, shut) = (id(180), id(181), id(182), id(183));
    let more = vec![
        create(id(150), LOCKER, ground(), spot(3_000_000, 5_000_000)),
        create(cart, CART, ground(), spot(-1_500_000, 3_500_000)),
        create(sign, SIGN, ground(), spot(1_500_000, 3_500_000)),
        create(open, TRAY, ground(), spot(-3_000_000, 5_000_000)),
        inside(shut, TRAY, id(150), 1),
    ];
    let made = laid_out(false, &[], more);
    let mut w = served(&made, &Mem::with(Vec::new()), &kinds);
    w.one(10, 30, w1(), "test:ring", cart, none())
        .expect("rung");
    assert_eq!(value(&w, cart, N + 1), 1, "the cart knows its own");
    assert_eq!(value(&w, pegs(), N + 1), 0, "the owner's field");
    w.one(31, 60, w1(), "test:ring", sign, none())
        .expect("rung");
    assert_eq!(
        (value(&w, open, N), value(&w, shut, N)),
        (1, 1),
        "both rang"
    );
    assert_eq!(value(&w, pegs(), N), 1, "the one in the open alone");
    w.run.stop();
}

/// Somebody who hides in a closed thing beside a statue is there for it no more: they have left, and a wave from in
/// there is none. As they come out they have come.
#[test]
fn i11548_somebody_who_hides_is_not_near() {
    let everyone = r#""audience": { "rule": "everyone" }"#;
    let hides = format!(
        r#""links": {{ "opener": {{ "n": 1, "from": "body", "most": 4, {everyone} }} }},
      "closed": {{ "audience": {{ "rule": "linked", "link": "opener" }}, "fields": [] }},
      "forms": {{
        "open": {{ "who": "anyone", "starts": "act", "needs": [], "steps": [],
          "effects": [{{ "change": "link", "link": "opener", "from": "actor", "event": "opened" }}] }},
        "hide": {{ "who": "anyone", "starts": "act", "needs": [{{ "need": "slot_free", "slot": "nook" }}],
          "steps": [{{ "step": "walk_to", "point": "by" }}],
          "effects": [{{ "change": "reparent", "what": "actor", "into": "nook", "event": "hid" }},
            {{ "change": "unlink", "link": "opener", "from": "all", "event": "shut" }}] }},
        "come_out": {{ "who": "anyone", "starts": "act", "needs": [], "steps": [{{ "step": "walk_to", "point": "by" }}],
          "effects": [{{ "change": "reparent", "what": "actor", "into": "here", "event": "came_out" }}] }} }}"#
    );
    let sees = r#""reactions": {
        "comes": { "when": { "on": "body_entered", "within_mm": 2000 },
          "do": [{ "change": "set", "field": "there", "to": true }] },
        "goes": { "when": { "on": "body_left", "within_mm": 2000 },
          "do": [{ "change": "set", "field": "there", "to": false }] },
        "answers": { "when": { "on": "gestured", "gesture": "wave", "within_mm": 4000 },
          "do": [{ "change": "add", "field": "waves", "by": 1 }] } }"#;
    let state = [flag("there", N), count("waves", N + 1)].join(", ");
    let kinds = kinds_with(vec![
        entry(PEGS, &flag("marked", N), &hides),
        entry(CART, &state, sees),
    ]);
    let statue = id(180);
    let more = vec![create(statue, CART, ground(), spot(3_000_000, 5_500_000))];
    let made = laid_out(false, &[], more);
    let mut w = served(&made, &Mem::with(Vec::new()), &kinds);
    let has = |w: &Laid| (value(w, statue, N), value(w, statue, N + 1));
    w.one(10, 30, w1(), "test:open", pegs(), none())
        .expect("opened");
    w.one(31, 31 + 8 * S, w1(), "test:hide", pegs(), none())
        .expect("hid");
    assert_eq!(parent(&w.now(), w1()), (Some(pegs()), Some(3)));
    let there = written(&w, statue, N);
    assert_eq!(
        (&there[..], has(&w)),
        (&[1, 0][..], (0, 0)),
        "came, and hid"
    );
    let waved = w.one(200, 200 + 5 * S, w1(), "test:wave", w1(), none());
    println!("#11548 a wave from in there: {waved:?}");
    assert_eq!(has(&w), (0, 0), "nobody sees it");
    w.one(310, 310 + 4 * S, w1(), "test:come_out", pegs(), none())
        .expect("came out");
    assert_eq!(has(&w), (1, 0), "there again");
    w.one(400, 400 + 5 * S, w1(), "test:wave", w1(), none())
        .expect("waved");
    assert_eq!(has(&w), (1, 1), "and seen");
    w.run.stop();
}

/// A start of the world is nobody's leaving: what counts those who left counts none more, however often it is started.
#[test]
fn i11548_a_start_is_nobodys_leaving() {
    let more = r#""reactions": { "is_left": { "when": { "on": "body_left", "within_mm": 2000 },
        "do": [{ "change": "add", "field": "nights", "by": 1, "event": "over" }] } }"#;
    let kinds = kinds_with(vec![entry(PEGS, &count("nights", N), more)]);
    let (made, store) = (laid_out(false, &[], Vec::new()), Mem::with(Vec::new()));
    let mut sent = 0;
    for start in 0..3 {
        let mut w = served(&made, &store, &kinds);
        w.sent = sent;
        ran_to(&w, 20 + start * 300);
        assert_eq!(value(&w, pegs(), N), start.min(1), "start {start}");
        if start == 0 {
            walks(&mut w, w1(), 21, 5, spot(-100_000, 3_500_000));
            walks(&mut w, w1(), 122, 5, stands()[0]);
            assert_eq!(value(&w, pegs(), N), 1, "one has left");
        }
        sent = w.sent;
        w.run.stop();
    }
}

/// Two that wake each other through a timer of 50 ms, the shortest clock there is, go on: no chain, whatever its round.
#[test]
fn i11548_a_clock_of_one_tick_goes_on() {
    let more = r#""forms": {
        "ring": { "who": "anyone", "starts": "act", "needs": [], "steps": [],
          "effects": [{ "change": "set", "field": "on", "to": true, "event": "rang" }] },
        "up": { "who": "world", "starts": "timer", "needs": [], "steps": [],
          "effects": [{ "change": "set", "field": "on", "to": true, "event": "tick" }] },
        "down": { "who": "world", "starts": "timer", "needs": [], "steps": [],
          "effects": [{ "change": "set", "field": "on", "to": false, "event": "tock" }] } },
      "reactions": {
        "falls": { "when": { "on": "changed", "field": "on", "is": true },
          "do": [{ "change": "timer", "form": "down", "after_us": 50000 }] },
        "rises": { "when": { "on": "changed", "field": "on", "is": false },
          "do": [{ "change": "timer", "form": "up", "after_us": 50000 }] } }"#;
    let kinds = kinds_with(vec![entry(PEGS, &flag("on", N), more)]);
    let made = laid_out(false, &[], Vec::new());
    let mut w = served(&made, &Mem::with(Vec::new()), &kinds);
    w.one(10, 300, w1(), "test:ring", pegs(), none())
        .expect("rung");
    let turns = written(&w, pegs(), N);
    println!("#11548: {} turns in 290 ticks", turns.len());
    assert!(turns.len() > 80, "{turns:?}");
    let stopped = said(&w.run, worldd::acts::TIMER_REFUSED);
    assert!(stopped.is_empty(), "{stopped:?}");
    w.run.stop();
}

/// 770 lamps that light at dusk where they are not lit yet: 64 begin in one tick, those past them in the next ones,
/// each once; a tick where nothing happens looks at nothing.
#[test]
#[allow(clippy::disallowed_methods)] // (what it costs is a measure, not world time)
fn i11548_770_lamps_light_at_dusk_a_few_a_tick() {
    const LAMPS: usize = 770;
    let more = r#""reactions": {
        "lights": { "when": { "on": "world", "field": "light", "is": "dusk" },
          "needs": [{ "need": "state", "field": "lit", "is": false }],
          "do": [{ "change": "set", "field": "lit", "to": true }] },
        "goes_out": { "when": { "on": "world", "field": "light", "is": "day" },
          "needs": [{ "need": "state", "field": "lit", "is": true }],
          "do": [{ "change": "set", "field": "lit", "to": false }] } }"#;
    let lamps = (0..LAMPS).map(|i| {
        let (n, of) = (i64::try_from(i).unwrap(), 2_000_000);
        let at = spot(n % 40 * of, 10_000_000 + n / 40 * of);
        create(id(2_000 + u64::try_from(i).unwrap()), SIGN, ground(), at)
    });
    let mut made = laid_out(false, &[], lamps.collect());
    let light = |r: &mut Replica, to: &str| {
        world_sets(r, vec![(replica::sky::F_LIGHT, Value::Text(name(to)))])
    };
    let mut acts = worldd::acts::Acts::new(
        kinds_with(vec![entry(SIGN, &flag("lit", N), more)]),
        worldd::acts::library().expect("the moves"),
        header(ground()),
        Scope([0x63; 16]),
    );
    let mut due = |r: &Replica, effects: &[Effect]| {
        let began = std::time::Instant::now();
        let out = acts.reactions(r.tree(), None, effects, 1_000_000);
        (out, began.elapsed())
    };
    light(&mut made, "souls:evening");
    let (none, first) = due(&made, &[]);
    assert_eq!(none.len(), 0);
    let dusk = light(&mut made, "souls:dusk");
    let (set, all) = due(&made, &dusk);
    assert_eq!(set.len(), LAMPS);
    let mut ticks = BTreeMap::<i64, usize>::new();
    for e in &set {
        let Body::Timers(t) = &e.body else {
            panic!("{e:?}")
        };
        let [replica::effects::TimerRec::Set { due, .. }] = t[..] else {
            panic!("{t:?}")
        };
        *ticks.entry(due).or_default() += 1;
    }
    assert_eq!(ticks.len(), LAMPS.div_ceil(64), "{ticks:?}");
    assert!(ticks.values().all(|n| *n <= 64), "{ticks:?}");
    let same = light(&mut made, "souls:dusk");
    assert_eq!(due(&made, &same).0.len(), 0, "dusk already");
    let (still, idle) = due(&made, &[]);
    assert_eq!(still.len(), 0);
    println!(
        "#11548 {LAMPS} lamps: taken up in {first:?}, begun at dusk in {all:?}, a still tick {idle:?}"
    );
}

/// A thing that counts how often the last of its guests and its hosts has gone, `words` being its reaction (or none).
fn counts_ends(words: &str) -> Json {
    let link = |name: &str, n: u64| {
        format!(
            r#""{name}": {{ "n": {n}, "from": "body", "most": 4, "audience": {{ "rule": "everyone" }} }}"#
        )
    };
    let act = |name: &str, who: &str, effects: &str| {
        format!(
            r#""{name}": {{ "who": {who}, "starts": "act", "needs": [], "steps": [], "effects": [{effects}] }}"#
        )
    };
    let tie = |change: &str, link: &str, from: &str| {
        format!(
            r#"{{ "change": "{change}", "link": "{link}", "from": "{from}", "event": "said" }}"#
        )
    };
    let anyone = r#""anyone""#;
    let forms = [
        act("visit", anyone, &tie("link", "guest", "actor")),
        act("host", anyone, &tie("link", "host", "actor")),
        act("watch", anyone, &tie("link", "watcher", "actor")),
        act(
            "go",
            r#"{ "link": "guest" }"#,
            &tie("unlink", "guest", "actor"),
        ),
        act(
            "stop",
            r#"{ "link": "host" }"#,
            &tie("unlink", "host", "actor"),
        ),
        act(
            "close",
            anyone,
            &[tie("unlink", "guest", "all"), tie("unlink", "host", "all")].join(", "),
        ),
        act(
            "take_over",
            anyone,
            &[tie("unlink", "guest", "all"), tie("link", "host", "actor")].join(", "),
        ),
    ]
    .join(", ");
    let links = [link("guest", 1), link("host", 2), link("watcher", 3)].join(", ");
    let more = format!(r#""links": {{ {links} }}, "forms": {{ {forms} }}{words}"#);
    kinds_with(vec![entry(PEGS, &count("ends", N), &more)])
}

const ENDS: &str = r#", "reactions": { "over": { "when": { "on": "unlinked", "links": ["guest", "host"] },
    "do": [{ "change": "add", "field": "ends", "by": 1, "event": "ended" }] } }"#;

/// Each part of the log that ends a tie, and whether the timer it begins stands in it too.
fn ends_said(w: &Laid) -> Vec<bool> {
    let log = w.run.store.0.lock().unwrap().bytes.clone();
    let records = recover(&log).unwrap().records;
    let of = records.iter().filter(|r| !sim::recorder::is_input(r));
    let has = |p: &Part, f: &dyn Fn(&Effect) -> bool| p.effects.iter().any(f);
    let unlinks = |e: &Effect| match &e.body {
        Body::Changes(all) => (all.iter()).any(|c| matches!(c.change, Change::Unlink { .. })),
        _ => false,
    };
    let sets = |e: &Effect| matches!(&e.body, Body::Timers(t) if !t.is_empty());
    of.map(|r| Part::read(r).unwrap())
        .filter(|p| has(p, &unlinks))
        .map(|p| has(&p, &sets))
        .collect()
}

/// #12210, #12211: what begins as the last one tied to a thing goes begins once, in the tick in which that tie goes: not
/// while another stays, once for two who go in one tick, and not where somebody else came in the tick the last went.
/// Who is tied by another link counts for nothing. A start of the world is nobody's end; the log read again from its
/// first record gives the same; and the same entry without the word begins nothing.
#[test]
fn i12211_the_last_who_goes_is_one_end_and_only_the_last() {
    let (made, store) = (laid_out(false, &[], Vec::new()), Mem::with(Vec::new()));
    let kinds = counts_ends(ENDS);
    let mut w = served(&made, &store, &kinds);
    let does = |w: &mut Laid, at: i64, all: &[(Id, &str)]| {
        let all: Vec<_> = (all.iter())
            .map(|(who, act)| (*who, *act, pegs(), none()))
            .collect();
        for said in w.acts(at, at + 10, &all) {
            said.expect("done");
        }
        value(w, pegs(), N)
    };
    assert_eq!(
        does(&mut w, 10, &[(w1(), "test:visit"), (w2(), "test:host")]),
        0
    );
    assert_eq!(
        does(&mut w, 30, &[(w1(), "test:go")]),
        0,
        "the host is there"
    );
    let sent = w.sent;
    w.run.stop();
    let mut w = served(&made, &store, &kinds);
    w.sent = sent;
    ran_to(&w, 60);
    assert_eq!(value(&w, pegs(), N), 0, "a start is nobody's end");
    assert_eq!(does(&mut w, 70, &[(w1(), "test:watch")]), 0);
    assert_eq!(
        does(&mut w, 90, &[(w2(), "test:stop")]),
        1,
        "one looks on: over"
    );
    let said = ends_said(&w);
    assert_eq!(said.last(), Some(&true), "begun in the tick the tie goes");
    assert_eq!(said.iter().filter(|x| **x).count(), 1, "and only then");
    // Two who go in one tick, by their own acts and by one that lets both go.
    does(&mut w, 110, &[(w1(), "test:visit"), (w2(), "test:host")]);
    assert_eq!(
        does(&mut w, 130, &[(w1(), "test:go"), (w2(), "test:stop")]),
        2,
        "one end"
    );
    does(&mut w, 150, &[(w1(), "test:visit"), (w2(), "test:host")]);
    assert_eq!(does(&mut w, 170, &[(w1(), "test:close")]), 3, "one end");
    // One comes in the tick the last goes, in one act and in two, whichever is done first.
    does(&mut w, 190, &[(w1(), "test:visit")]);
    assert_eq!(
        does(&mut w, 210, &[(w2(), "test:take_over")]),
        3,
        "another is there"
    );
    assert_eq!(
        does(&mut w, 230, &[(w1(), "test:visit"), (w2(), "test:stop")]),
        3
    );
    assert_eq!(
        does(&mut w, 250, &[(w1(), "test:go"), (w2(), "test:visit")]),
        3
    );
    let sent = w.sent;
    w.run.stop();
    let mut w = served(&made, &store, &kinds);
    w.sent = sent;
    ran_to(&w, 280);
    assert_eq!(value(&w, pegs(), N), 3, "over a restart with one there");
    assert_eq!(does(&mut w, 290, &[(w2(), "test:go")]), 4);
    let lived = w.now();
    w.run.stop();
    let again = served(&made, &store, &kinds);
    ran_to(&again, 320);
    assert_eq!(
        value(&again, pegs(), N),
        4,
        "over a restart with nobody there"
    );
    assert_eq!(lived.tree().timers_on(pegs()).count(), 0, "nothing is due");
    again.run.stop();

    let mut w = served(&made, &Mem::with(Vec::new()), &counts_ends(""));
    does(&mut w, 10, &[(w1(), "test:visit")]);
    assert_eq!(does(&mut w, 30, &[(w1(), "test:go")]), 0);
    assert!(!ends_said(&w).contains(&true), "without the word: no timer");
    w.run.stop();
}

/// What the watcher makes of a world's ticks, each handed to it as the changes it wrote.
struct Watched {
    r: Replica,
    reacts: worldd::reacts::Reacts,
    entry: Json,
    mint: replica::ids::Minter,
}

impl Watched {
    /// The laid-out world with a guest and a host tied to the pegs.
    fn new() -> Watched {
        let tie = |link: Id, ty: &str, who: Id| (pegs(), tied(link, ty, who));
        let more = vec![tie(id(190), "guest", w1()), tie(id(191), "host", w2())];
        let kinds = counts_ends(ENDS);
        let mut entry = (kinds.obj().unwrap().iter())
            .find(|(k, _)| k == PEGS)
            .map(|(_, e)| e.clone())
            .unwrap();
        assert!(replica::kinds::reactions::take_in(&mut entry).is_empty());
        Watched {
            r: laid_out(false, &[], more),
            reacts: Default::default(),
            entry,
            mint: replica::ids::Minter::new(replica::ids::FIXTURE_SCOPE_A),
        }
    }

    /// How many timers one tick of these changes begins, each change an entry of its own at its node.
    fn tick(&mut self, changes: Vec<(Id, Change)>) -> usize {
        let from = self.r.version();
        let effects: Vec<Effect> = (changes.into_iter().zip(from..))
            .map(|((node, change), sequence)| Effect {
                envelope: Envelope {
                    sequence,
                    at: 0,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience: Audience::Everyone,
                    node,
                },
                body: Body::Changes(vec![ChangeRec {
                    change,
                    rest: Rest::new(),
                }]),
                events: None,
                rest: Rest::new(),
            })
            .collect();
        if !effects.is_empty() {
            sim::commit::write(&mut self.r, &effects).expect("written");
        }
        let entry = |n: &replica::tree::NodeRef<'_>| {
            Some(match n.id() == pegs() {
                true => self.entry.clone(),
                false => Json::Null,
            })
        };
        let now = worldd::reacts::Now {
            tree: self.r.tree(),
            bodies: None,
            closed: &worldd::closed::Closed::of(&[]),
            entry: &entry,
            ready: &|_, _, _| true,
            at: 0,
        };
        self.reacts.due(&now, &effects, &mut self.mint).len()
    }
}

fn tied(link: Id, ty: &str, who: Id) -> Change {
    Change::Link {
        link,
        ty: name(&format!("test:{ty}")),
        ends: [who, pegs()],
        owner: replica::world_model::End::Second,
        audience: Audience::Everyone,
    }
}

/// #12211: who is gone from the world is tied to nothing in it, though no entry says so of each tie: that is an end as
/// any other. Of a thing that is taken away itself nothing begins. What the first tick of a start takes down counts too.
#[test]
fn i12211_who_is_gone_from_the_world_has_gone_and_a_thing_that_is_gone_begins_nothing() {
    let gone = |node: Id| (node, Change::Remove { node });
    let ends = |link: u64| (pegs(), Change::Unlink { link: id(link) });

    let mut w = Watched::new();
    assert_eq!(w.tick(vec![]), 0, "the start");
    assert_eq!(w.tick(vec![gone(w1())]), 0, "the host is there");
    assert_eq!(w.tick(vec![gone(w2())]), 1, "the last is gone");
    assert_eq!(w.tick(vec![]), 0, "once");

    let mut w = Watched::new();
    w.tick(vec![]);
    assert_eq!(w.tick(vec![gone(w1()), gone(w2())]), 1, "both in one tick");

    let mut w = Watched::new();
    w.tick(vec![]);
    assert_eq!(w.tick(vec![gone(pegs())]), 0, "the thing itself");
    assert_eq!(w.tick(vec![gone(w1()), gone(w2())]), 0);

    let mut w = Watched::new();
    w.tick(vec![]);
    assert_eq!(
        w.tick(vec![ends(190), ends(191), gone(pegs())]),
        0,
        "all let go of it, and it is taken away"
    );

    let mut w = Watched::new();
    assert_eq!(w.tick(vec![ends(190)]), 0, "one, in the first tick");
    let mut w = Watched::new();
    assert_eq!(
        w.tick(vec![ends(190), ends(191)]),
        1,
        "both, in the first tick"
    );

    // One who comes in the tick the last goes, whichever is written first.
    for comes_first in [true, false] {
        let mut w = Watched::new();
        w.tick(vec![ends(191)]);
        let mut both = vec![ends(190), (pegs(), tied(id(192), "host", w2()))];
        if comes_first {
            both.reverse();
        }
        assert_eq!(w.tick(both), 0, "somebody is there");
        assert_eq!(w.tick(vec![ends(192)]), 1);
    }
}
