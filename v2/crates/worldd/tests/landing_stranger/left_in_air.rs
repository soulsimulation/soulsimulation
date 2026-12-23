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
    use replica::edit::{Op, Ref, Spot, wire};
    let (copy, _) = served_copy(&c.w);
    let t = copy.tree();
    let at = (t.handle(c.nodes["crate"]).and_then(|h| t.node(h)))
        .and_then(|n| n.place())
        .unwrap();
    let op = Op::Move {
        node: Ref::Node(c.nodes["crate"]),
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
    let now = where_is(&c.w, c.nodes["crate"]);
    assert_eq!(now, (Some(c.w.ground), None, to));
}

/// Names `creator` in the world's own file and starts it again.
fn with_a_creator(c: &mut Case) -> Id {
    let creator = Id::new(Scope([0xc7; 16]), 1).unwrap();
    let path = c.w.dir.join("world.json");
    let text = std::fs::read_to_string(&path).unwrap();
    let (fields, _) = text.rsplit_once('}').unwrap();
    let name = replica::encode::to_hex(&creator.scope().0);
    let named = format!("{fields}, \"creator\": \"{name}-{}\"}}", creator.counter());
    c.process.take();
    std::fs::write(path, named).unwrap();
    restart_with(c, &[]);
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

/// Trial only: serves the world again with `--checkpoint-every 1`, by the released program when `old`.
fn restart_checkpointing(c: &mut Case, old: bool) {
    let sequences: Vec<u64> = c.hands.iter().map(|h| h.sequence).collect();
    c.process.take();
    let envs: &[(&str, &str)] = if old { &[("OLD_ENGINE", "1")] } else { &[] };
    let process = serve_options(&c.w, &c.socket, None, envs, &["--checkpoint-every", "1"]);
    process.line("listening ", 120);
    c.process = Some(process);
    for (i, sequence) in sequences.into_iter().enumerate() {
        c.hands[i] = Hand {
            sequence,
            ..Hand::new(&c.socket, &c.w, c.w.souls[i])
        };
    }
}

fn newest_checkpoint(c: &Case) -> Option<String> {
    let files = std::fs::read_dir(c.w.dir.join("checkpoints")).ok()?;
    files
        .filter_map(|f| f.ok()?.file_name().into_string().ok())
        .filter(|n| n.starts_with("ckpt-"))
        .max()
}

/// Trial only: the released program opens the log and the checkpoint that carry field 167 and goes on; the new one then
/// still finds the load.
#[test]
fn i9493_the_released_program_reads_it_and_the_new_one_finds_the_load_after_it() {
    let (mut c, at, stood) = hangs("in-air-old");
    says_in_the_air(&c, 1);
    let said = left_there(&c).expect("its node says where");
    let mut near = stood;
    let mut seen = Vec::new();
    for (step, old) in [false, true, true, false].into_iter().enumerate() {
        restart_checkpointing(&mut c, old);
        // Out from under it first: a restart has it on the walkers' map, and nobody walks about beneath it.
        near = Vec3::new(near.x, 0, near.z + if step % 2 == 0 { 2 * M } else { M });
        c.walk(2, near);
        std::thread::sleep(Duration::from_secs(2));
        seen.push((old, newest_checkpoint(&c), in_the_air(&c)));
        eprintln!("TRIAL step {step} old {old}: {:?}", seen.last().unwrap());
        assert_eq!(left_there(&c), Some(said.clone()), "step {step}");
        assert_eq!(where_is(&c.w, c.nodes["crate"]).2, at, "step {step}");
    }
    let marks: Vec<_> = seen.iter().map(|s| s.1.clone()).collect();
    assert!(marks.iter().all(Option::is_some), "{marks:?}");
    assert!(marks.windows(2).all(|w| w[0] < w[1]), "each run wrote its own: {marks:?}");
    says_in_the_air(&c, 1);
}
