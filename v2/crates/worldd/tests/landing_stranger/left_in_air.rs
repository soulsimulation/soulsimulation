// #9493: a load let go in the air with nobody at it: the world knows it, and no other.

/// What the world's `health.json` says of the loads that hang in the air (`count`, `oldest_s`): none while it is not
/// written.
fn in_the_air_of(c: &Case, what: &str) -> Option<u64> {
    let text = std::fs::read_to_string(c.w.dir.join("health.json")).ok()?;
    let health = json::parse(&text).ok()?;
    match health.get("loads_in_air")?.get(what)? {
        json::Value::Int(n) => u64::try_from(*n).ok(),
        _ => None,
    }
}

/// How many loads the world says hang in the air.
fn in_the_air(c: &Case) -> Option<u64> {
    in_the_air_of(c, "count")
}

/// Waits until the world's health says `n` loads hang in the air.
fn says_in_the_air(c: &Case, n: u64) {
    let end = Instant::now() + Duration::from_secs(15);
    while in_the_air(c) != Some(n) {
        let said = in_the_air(c);
        assert!(Instant::now() < end, "health says {said:?}, not {n}");
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// What the crate's own node says of being left in the air.
fn left_there(c: &Case) -> Option<Value> {
    let (copy, _) = served_copy(&c.w);
    let t = copy.tree();
    let n = t.node(t.handle(c.nodes["crate"])?)?;
    n.fields().get(&167).cloned()
}

/// The crate, 1.2 m off its floor with nobody at it: both its carriers left the world while Soul 2 stood under it and no
/// place near took it. The case, where the crate hangs and where Soul 2 stands.
fn hangs(tag: &str) -> (Case, Vec3, Vec3) {
    let (mut c, _, stood) = held_over_a_stranger(tag, &[]);
    for hand in [1, 0] {
        c.hands[hand].send_to("life:leave", None, BTreeMap::new());
        let got = socket_end(&mut c.hands[hand].s);
        assert_eq!(got.kind, 1, "Soul {hand} leaves the world: {got:?}");
    }
    let end = Instant::now() + Duration::from_secs(20);
    let at = loop {
        let (parent, slot, at) = where_is(&c.w, c.nodes["crate"]);
        if (parent, slot) == (Some(c.w.ground), None) {
            break at;
        }
        assert!(Instant::now() < end, "the load went with its crew");
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(at.y > 100_000, "it hangs: {at:?}");
    (c, at, stood)
}

/// The world's creator moves the crate to `to`, resting on the ground by its record, as the creator's client writes it.
fn creator_moves(c: &Case, creator: Id, sequence: u64, to: Vec3) {
    creator_puts(c, creator, sequence, "crate", to);
}

/// As [`creator_moves`], the thing `name`.
fn creator_puts(c: &Case, creator: Id, sequence: u64, name: &str, to: Vec3) {
    use replica::edit::{Op, Ref, Spot, wire};
    let (copy, _) = served_copy(&c.w);
    let t = copy.tree();
    let at = (t.handle(c.nodes[name]).and_then(|h| t.node(h)))
        .and_then(|n| n.place())
        .unwrap();
    let op = Op::Move {
        node: Ref::Node(c.nodes[name]),
        at: Spot {
            slot: None,
            position: to,
            orientation: at.orientation,
            support: at.support,
        },
    };
    let i = Intent {
        actor: Actor::Creator(creator),
        verb: Name::new(wire::VERB).unwrap(),
        target: None,
        parameters: wire::parameters(&[op]),
        sequence,
        basis: basis(c.w.root.scope(), copy.version()),
        expiry: i64::MAX,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    let bytes = encode(&i.to_value()).unwrap();
    let mut s = connect_socket(&c.socket);
    s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
    s.write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
        .unwrap();
    s.write_all(&bytes).unwrap();
    let got = socket_end(&mut s);
    assert_eq!(got.kind, 1, "the creator's move: {got:?}");
    let now = where_is(&c.w, c.nodes[name]);
    assert_eq!(now, (Some(c.w.ground), None, to));
}

/// Names `creator` in the world's own file and starts it again.
fn with_a_creator(c: &mut Case) -> Id {
    with_a_creator_and(c, &[])
}

/// As [`with_a_creator`], `envs` set for the run.
fn with_a_creator_and(c: &mut Case, envs: &[(&str, &str)]) -> Id {
    let creator = Id::new(Scope([0xc7; 16]), 1).unwrap();
    let path = c.w.dir.join("world.json");
    let text = std::fs::read_to_string(&path).unwrap();
    let (fields, _) = text.rsplit_once('}').unwrap();
    let name = replica::encode::to_hex(&creator.scope().0);
    let named = format!("{fields}, \"creator\": \"{name}-{}\"}}", creator.counter());
    c.process.take();
    std::fs::write(path, named).unwrap();
    restart_with(c, envs);
    creator
}

/// The world counts such a load in its health, a restart finds it again, and it is where it was.
#[test]
fn i9493_a_load_left_in_the_air_is_counted_and_found_again_after_a_restart() {
    let (mut c, at, _) = hangs("in-air");
    says_in_the_air(&c, 1);
    let said = left_there(&c).expect("its node says where");
    assert!(
        matches!(&said, Value::Array(v) if v.len() == 2),
        "{said:?}"
    );
    std::thread::sleep(Duration::from_secs(5));
    let hung = in_the_air_of(&c, "oldest_s").unwrap();
    assert!(hung >= 3, "it has hung for {hung} s");
    c.process.take();
    std::fs::remove_file(c.w.dir.join("health.json")).unwrap();
    restart_with(&mut c, &[]);
    says_in_the_air(&c, 1);
    let since = in_the_air_of(&c, "oldest_s").unwrap();
    assert!(since >= hung, "counted on from {hung} s: {since} s");
    assert_eq!(where_is(&c.w, c.nodes["crate"]).2, at);
    assert_eq!(left_there(&c), Some(said));
}

/// A creator moves it: it is the creator's thing where it is now, in the air or not, also after a restart. It stays, is
/// counted no more, and its node no longer says it was left.
#[test]
fn i9493_a_load_left_in_the_air_that_a_creator_moves_stays_where_it_is_put() {
    let (mut c, at, _) = hangs("in-air-moved");
    let creator = with_a_creator(&mut c);
    says_in_the_air(&c, 1);
    let to = Vec3::new(at.x + 6 * M, at.y + 200_000, at.z);
    creator_moves(&c, creator, 1, to);
    says_in_the_air(&c, 0);
    assert_eq!(left_there(&c), Some(Value::Array(Vec::new())));
    for _ in 0..2 {
        std::thread::sleep(Duration::from_secs(4));
        assert_eq!(where_is(&c.w, c.nodes["crate"]), (Some(c.w.ground), None, to));
        assert_eq!(in_the_air(&c), Some(0));
        restart_with(&mut c, &[]);
    }
}

/// A crew carried it and set it down, and then a creator raised it: its record reads as that of a load left in the air
/// (it says where a crew took it from, and that it stands on the ground). It is the creator's, and stays.
#[test]
fn i9493_a_load_a_crew_had_carried_and_a_creator_raised_is_never_touched() {
    let mut c = Case::new("in-air-raised");
    let creator = with_a_creator(&mut c);
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    let got = c.set_down(crew);
    assert_eq!(got.kind, 1, "{got:?}");
    comes_down(&c, "crate", 20);
    let (_, _, lies) = where_is(&c.w, c.nodes["crate"]);
    let (copy, _) = served_copy(&c.w);
    assert!(
        sim::activity::carry::origin(copy.tree(), c.nodes["crate"]).is_some(),
        "it says where a crew took it from"
    );
    let to = Vec3::new(lies.x, lies.y + 900_000, lies.z);
    creator_moves(&c, creator, 1, to);
    for _ in 0..2 {
        std::thread::sleep(Duration::from_secs(4));
        assert_eq!(where_is(&c.w, c.nodes["crate"]), (Some(c.w.ground), None, to));
        assert_eq!(in_the_air(&c), Some(0));
        restart_with(&mut c, &[]);
    }
    assert_eq!(left_there(&c), None);
}

/// Its carriers come back into the world and take it up again from where it hangs: it hangs no more.
#[test]
fn i9493_a_load_left_in_the_air_can_be_taken_up_again() {
    let (mut c, at, _) = hangs("in-air-taken");
    says_in_the_air(&c, 1);
    for hand in [0, 1] {
        c.hands[hand].send_to("life:join", None, BTreeMap::new());
        let got = socket_end(&mut c.hands[hand].s);
        assert_eq!(got.kind, 1, "Soul {hand} comes back: {got:?}");
    }
    let crew = c.crew("crate", Vec3::new(at.x, 0, at.z), &crate_entry());
    let (parent, ..) = where_is(&c.w, c.nodes["crate"]);
    assert_eq!(parent, Some(crew), "it is in the crew's hands");
    says_in_the_air(&c, 0);
    assert_eq!(left_there(&c), Some(Value::Array(Vec::new())));
}

/// `text`'s world with a crate more for each of `more`, lying there.
fn with_crates(text: &str, more: &[(String, Vec3)]) -> String {
    let mut f = json::parse(text).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    let (_, json::Value::Arr(things)) = top.iter_mut().find(|(k, _)| k == "things").unwrap() else {
        panic!("things")
    };
    let id = |t: &json::Value| t.get("id").and_then(json::Value::str).map(str::to_owned);
    let first = things.iter().find(|t| id(t).as_deref() == Some("crate"));
    let json::Value::Obj(first) = first.unwrap().clone() else {
        panic!("the crate")
    };
    let num = |n: i64| json::Value::Int(i128::from(n));
    for (name, at) in more {
        let row = first.iter().map(|(k, v)| {
            let v = match k.as_str() {
                "id" | "name" => json::Value::s(name),
                "pose" => json::Value::Arr([at.x / 1000, 0, at.z / 1000, 0].map(num).to_vec()),
                _ => v.clone(),
            };
            (k.clone(), v)
        });
        things.push(json::Value::Obj(row.collect()));
    }
    f.to_json()
}

/// Appends to the stopped world's log that each of `loads` was let go in the air just now with nobody left at it, so
/// far above where it lies and turned so, as the engine writes it (field 167).
fn left_hanging(c: &mut Case, loads: &[(&str, i64, replica::pose::Quat)]) {
    use replica::effects::{Body, Cause, Change, ChangeRec, Effect, Envelope, Part, Rest};
    use replica::pose::{Frame, Pose};
    c.process.take();
    let (copy, _) = served_copy(&c.w);
    let t = copy.tree();
    let parts = logged(&c.w);
    let at = (parts.iter().flat_map(|p| p.effects.iter()))
        .map(|e| e.envelope.at)
        .max()
        .unwrap();
    let on = Frame {
        node: c.w.ground,
        slot: None,
    };
    let rows = loads.iter().zip(copy.version()..);
    let effects = rows.map(|((name, up, turn), sequence)| {
        let node = c.nodes[*name];
        let n = t.node(t.handle(node).unwrap()).unwrap();
        let lies = n.place().unwrap();
        let pose = Pose {
            frame: on,
            position: Vec3::new(lies.position.x, lies.position.y + up, lies.position.z),
            orientation: *turn,
            support: lies.support,
        };
        let since = Value::Uint(u64::try_from(at).unwrap());
        let said = Change::Set {
            node,
            field: 167,
            to: Value::Array(vec![pose.to_value(), since]),
            by: None,
        };
        let raised = Change::Reparent {
            node,
            from: on,
            pose,
        };
        Effect {
            envelope: Envelope {
                sequence,
                at,
                cause: Cause::World,
                actor: Actor::World,
                audience: n.audience(),
                node,
            },
            body: Body::Changes(
                [raised, said]
                    .map(|change| ChangeRec {
                        change,
                        rest: Rest::new(),
                    })
                    .into(),
            ),
            events: None,
            rest: Rest::new(),
        }
    });
    let effects = effects.collect();
    let part = Part::of_effects(copy.header().hash().to_bytes().to_vec(), effects).unwrap();
    let store = sim::log::FileStore::open(&c.w.dir.join("log")).unwrap();
    let (mut log, _) = sim::log::Log::open(store, 1).unwrap();
    let n = log.append(part.stored().to_vec()).unwrap();
    log.wait_durable(n + 1).unwrap();
    drop(log.close());
}

/// #9493: found again after a restart, the load hangs while somebody stands under it, and once nobody does it comes down
/// by itself: nobody holds it, it is counted no more, its node no longer says so, and a restart leaves it lying.
#[test]
fn i9493_a_load_left_in_the_air_comes_down_after_a_restart_once_nobody_is_under_it() {
    let (mut c, at, stood) = hangs("in-air-down");
    restart_with(&mut c, &[]);
    std::thread::sleep(Duration::from_secs(5));
    assert_eq!(
        where_is(&c.w, c.nodes["crate"]),
        (Some(c.w.ground), None, at),
        "it stays up over somebody"
    );
    assert_eq!(c.at(2), stood);
    c.walk(2, Vec3::new(stood.x, 0, stood.z + 1_600_000));
    let out = c.at(2);
    comes_down(&c, "crate", 20);
    says_in_the_air(&c, 0);
    assert_eq!(left_there(&c), Some(Value::Array(Vec::new())));
    let lies = where_is(&c.w, c.nodes["crate"]);
    assert_eq!(c.at(2), out, "nobody was moved");
    restart_with(&mut c, &[]);
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(where_is(&c.w, c.nodes["crate"]), lies);
    assert_eq!(in_the_air(&c), Some(0));
}

/// The world comes back a minute behind its clock and runs the ticks it owes back to back, and the search for a place
/// takes 3 s: it is waited for all the same, and the load comes down.
#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "the clock's step and the slow search are a debug build's only"
)]
fn i9493_a_load_left_in_the_air_comes_down_in_a_world_behind_its_clock() {
    let mut c = Case::new("in-air-behind");
    let level = replica::pose::Quat::IDENTITY;
    left_hanging(&mut c, &[("crate", 900_000, level)]);
    let step = c.w.dir.with_file_name("step");
    std::fs::write(&step, "60000000").unwrap();
    let step = step.display().to_string();
    let envs = [
        ("WORLDD_TEST_CLOCK_STEP", step.as_str()),
        ("WORLDD_TEST_SEARCH_MS", "3000"),
    ];
    restart_with(&mut c, &envs);
    comes_down(&c, "crate", 20);
    says_in_the_air(&c, 0);
}

/// `c`'s world served in lockstep, with `envs`: its clock, and the tick it stands at.
fn in_lockstep(c: &mut Case, envs: &[(&str, &str)]) -> (UnixStream, i64) {
    c.process.take();
    let mut all = vec![("WORLDD_TEST_CLOCK", "1")];
    all.extend_from_slice(envs);
    let process = serve_env(&c.w, &c.socket, None, &all);
    process.line("listening ", 120);
    c.process = Some(process);
    let mut clock = connect_socket(&c.socket.with_extension("clock"));
    let long = Some(Duration::from_secs(60));
    clock.set_read_timeout(long).unwrap();
    let tick = run_to(&mut clock, i64::MIN);
    (clock, tick)
}

/// Runs a lockstep world to `tick`: the tick it stands at then (`test_clock_listen` in `serve.rs`).
fn run_to(clock: &mut UnixStream, tick: i64) -> i64 {
    clock.write_all(&tick.to_be_bytes()).unwrap();
    clock.write_all(&0u64.to_be_bytes()).unwrap();
    let mut said = [0u8; 8 + 32 + 8 + 4];
    clock.read_exact(&mut said).unwrap();
    for _ in 0..u32::from_be_bytes(said[48..].try_into().unwrap()) {
        let mut long = [0u8; 4];
        clock.read_exact(&mut long).unwrap();
        let mut frame = vec![0; u32::from_be_bytes(long) as usize];
        clock.read_exact(&mut frame).unwrap();
    }
    i64::from_be_bytes(said[..8].try_into().unwrap())
}

/// How many ticks after a start a load left in the air lies again, in a world that runs in lockstep and whose search
/// for a place takes `ms`.
fn lies_after_ticks(tag: &str, ms: &str) -> i64 {
    // Never served on the machine's clock: such a world does not go on in lockstep.
    let d = scratch(tag);
    let text = facts(&d);
    let nodes = import_eden::load(&text).unwrap().nodes;
    let mut c = Case {
        w: seed_entries(&d, &text, 3, (-42, 35), Some(&d.join("entries"))),
        process: None,
        socket: world_child::socket_dir(&d.file_name().unwrap().to_string_lossy()).join("s"),
        hands: Vec::new(),
        nodes: nodes.into_iter().collect(),
    };
    let (mut clock, tick) = in_lockstep(&mut c, &[]);
    run_to(&mut clock, tick + 20);
    // Read once while it runs: it writes its header on a thread of its own, and stopped before that it leaves none.
    served_copy(&c.w);
    left_hanging(&mut c, &[("crate", 900_000, replica::pose::Quat::IDENTITY)]);
    let (mut clock, first) = in_lockstep(&mut c, &[("WORLDD_TEST_SEARCH_MS", ms)]);
    for n in 1..200 {
        assert_eq!(run_to(&mut clock, first + n), first + n);
        if where_is(&c.w, c.nodes["crate"]).2.y < 100_000 {
            return n;
        }
    }
    panic!("the load stays up for 200 ticks");
}

/// A lockstep world waits for the search as for every result it asked another thread for: however long that takes, the
/// load comes down at the same tick.
#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "the slow search is a debug build's only"
)]
fn i9493_in_lockstep_a_load_left_in_the_air_comes_down_at_the_same_tick() {
    let quick = lies_after_ticks("in-air-tick-0", "0");
    let slow = lies_after_ticks("in-air-tick-3", "3000");
    assert_eq!(quick, slow, "ticks from the start");
}

/// A crew holds another load beside one that hangs: it stays up for as long as they do, though places for it are found.
/// Once they have set theirs down it comes down by itself: nobody moves or touches it.
#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "the slow search is a debug build's only"
)]
fn i9493_a_load_left_in_the_air_comes_down_once_a_crew_beside_it_is_done() {
    let beside = Vec3::new(p(0, 0).x - 1_600_000, 0, p(0, 8 * M).z);
    let second = ("second".to_owned(), beside);
    let mut c = Case::new_with("in-air-crew", |_, text| with_crates(&text, &[second]));
    let [back, front] = sim::activity::carry::Load::of(&crate_entry())
        .unwrap()
        .places();
    for (i, z) in [(0, front), (1, back)] {
        c.walk(i, Vec3::new(beside.x - 2 * M, 0, beside.z + z));
        c.walk(i, Vec3::new(beside.x, 0, beside.z + z));
    }
    left_hanging(&mut c, &[("crate", 900_000, replica::pose::Quat::IDENTITY)]);
    // Long enough for them to have theirs up before the first search is back: a crew's load is set down by a restart.
    restart_with(&mut c, &[("WORLDD_TEST_SEARCH_MS", "6000")]);
    let start = Instant::now();
    let invited = vec![body_of(&c.w, c.w.souls[1]).to_value()];
    let crew = c.lift_between("second", invited, false);
    c.settle();
    let took = start.elapsed();
    assert!(took < Duration::from_secs(6), "they lift too late: {took:?}");
    // The first search is back after 6 s and the second after some 13 s.
    std::thread::sleep(Duration::from_secs(16).saturating_sub(start.elapsed()));
    says_in_the_air(&c, 1);
    let held = where_is(&c.w, c.nodes["second"]).0;
    assert_eq!(held, Some(crew), "they still hold theirs");
    let got = c.set_down(crew);
    assert_eq!(got.kind, 1, "they set theirs down: {got:?}");
    let stand = [0, 1, 2].map(|i| c.at(i));
    comes_down(&c, "crate", 40);
    says_in_the_air(&c, 0);
    assert_eq!([0, 1, 2].map(|i| c.at(i)), stand, "nobody moved");
}

/// The search for a place takes long: the world goes on meanwhile. What a creator puts under the load in that time is
/// seen before it comes down: it lies on that or beside it, never in it.
#[test]
fn i9493_what_is_put_under_a_load_in_the_air_while_its_place_is_looked_for_is_seen() {
    let slab = ("slab", p(4 * M, 8 * M), [400, 500], 300);
    let mut c = Case::new_with("in-air-slab", |d, text| with_boxes(d, text, &[slab]));
    let under = where_is(&c.w, c.nodes["crate"]).2;
    left_hanging(&mut c, &[("crate", 900_000, replica::pose::Quat::IDENTITY)]);
    let creator = with_a_creator_and(&mut c, &[("WORLDD_TEST_SEARCH_MS", "8000")]);
    says_in_the_air(&c, 1);
    std::thread::sleep(Duration::from_secs(2));
    creator_puts(&c, creator, 1, "slab", Vec3::new(under.x, 0, under.z));
    let asked = Instant::now();
    c.walk(0, p(-6 * M, 6 * M));
    assert!(
        asked.elapsed() < Duration::from_secs(5),
        "a walk of a metre took {:?}",
        asked.elapsed()
    );
    assert_eq!(in_the_air(&c), Some(1), "its place is still looked for");
    let end = Instant::now() + Duration::from_secs(40);
    while in_the_air(&c) != Some(0) {
        assert!(Instant::now() < end, "it stays up");
        std::thread::sleep(Duration::from_millis(200));
    }
    let (_, _, lies) = where_is(&c.w, c.nodes["crate"]);
    let (dx, dz) = ((lies.x - under.x).abs(), (lies.z - under.z).abs());
    assert!(
        (lies.y - under.y - 300_000).abs() <= 1_000
            || ((lies.y - under.y).abs() <= 1_000 && (dx >= 700_000 || dz >= 1_500_000)),
        "on the slab or beside it: {lies:?}, the slab at {under:?}"
    );
}

/// One load's search never comes back: the world goes on, and the next load is brought down all the same.
#[test]
fn i9493_a_search_that_never_comes_back_keeps_no_other_load_up() {
    let second = ("second".to_owned(), p(6 * M, 8 * M));
    let mut c = Case::new_with("in-air-lost", |_, text| with_crates(&text, &[second]));
    let level = replica::pose::Quat::IDENTITY;
    left_hanging(&mut c, &[("crate", 900_000, level), ("second", 900_000, level)]);
    let never = format!("600000@{}", replica::world_model::show(c.nodes["crate"]));
    restart_with(&mut c, &[("WORLDD_TEST_SEARCH_MS", &never)]);
    says_in_the_air(&c, 2);
    comes_down(&c, "second", 40);
    c.walk(0, p(-6 * M, 6 * M));
    let (_, _, at) = where_is(&c.w, c.nodes["crate"]);
    assert!(at.y > 800_000, "its own place was never found: {at:?}");
    says_in_the_air(&c, 1);
}

/// A load that leans is counted and named as one that needs a crew, and nothing moves it.
#[test]
fn i9493_a_leaning_load_left_in_the_air_is_counted_and_stays() {
    let mut c = Case::new("in-air-leans");
    // 20 degrees about its long side.
    let [w, _, half, _] = replica::pose::Quat::from_yaw_mdeg(20_000).unwrap().parts();
    let turn = replica::pose::Quat::new(w, 0, 0, half).unwrap();
    left_hanging(&mut c, &[("crate", 900_000, turn)]);
    restart_with(&mut c, &[]);
    says_in_the_air(&c, 1);
    let at = where_is(&c.w, c.nodes["crate"]);
    std::thread::sleep(Duration::from_secs(6));
    assert_eq!(in_the_air_of(&c, "leaning_needs_crew"), Some(1));
    assert_eq!(in_the_air_of(&c, "not_looked_yet"), Some(0));
    assert_eq!(where_is(&c.w, c.nodes["crate"]), at);
}
