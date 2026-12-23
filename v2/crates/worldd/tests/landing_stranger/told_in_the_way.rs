// #10083: who stands where a crew's load has to come down is told so, also when it is in the crew no longer.

/// Everything one Soul's own view is sent, as the gateway asks for it.
type Sent = std::sync::Arc<std::sync::Mutex<Vec<replica::effects::Event>>>;

/// Follows the body of Soul `k` on the world's view socket.
fn view_of(c: &Case, k: usize) -> Sent {
    let (soul, body) = (c.w.souls[k], body_of(&c.w, c.w.souls[k]));
    let mut s = connect_socket(&c.socket.with_extension("views"));
    let follow = Value::Map(BTreeMap::from([(2, body.to_value())]));
    let request = BTreeMap::from([
        (1, Value::Array(vec![follow])),
        (2, Value::Uint(replica::views::Level::Full.number())),
        (3, Value::Uint(1_000_000)),
    ]);
    let ask = encode(&Value::Map(BTreeMap::from([
        (1, Value::Uint(1)),
        (2, Value::Map(request)),
        (3, Value::Array(vec![soul.to_value(), body.to_value()])),
    ])))
    .unwrap();
    s.write_all(&u32::try_from(ask.len()).unwrap().to_be_bytes())
        .unwrap();
    s.write_all(&ask).unwrap();
    let (sent, (held, first)) = (Sent::default(), channel());
    let out = sent.clone();
    std::thread::spawn(move || {
        let mut len = [0u8; 4];
        while s.read_exact(&mut len).is_ok() {
            let mut f = vec![0u8; u32::from_be_bytes(len) as usize];
            if s.read_exact(&mut f).is_err() {
                return;
            }
            let Value::Map(m) = decode(&f).unwrap().value else {
                panic!("a view frame")
            };
            assert!(!m.contains_key(&3), "subscribed: {m:?}");
            let _ = held.send(());
            let Some(Value::Bytes(item)) = m.get(&2) else {
                continue;
            };
            let Value::Map(mut item) = decode(item).unwrap().value else {
                continue;
            };
            // An entry of a body near, or one addressed to this one.
            let entry = match (item.remove(&1), item.remove(&2)) {
                (Some(Value::Uint(1)), Some(v)) => v,
                (Some(Value::Uint(replica::speech::ADDRESSED)), Some(Value::Bytes(b))) => {
                    decode(&b).unwrap().value
                }
                _ => continue,
            };
            let part = encode(&Value::Map(BTreeMap::from([
                (1, Value::Bytes([&[0x12, 0x20][..], &[0; 32]].concat())),
                (2, Value::Array(vec![entry])),
            ])))
            .unwrap();
            if let Ok(part) = replica::effects::Part::read(&part) {
                let events = part.effects.into_iter().flat_map(|e| e.events).flatten();
                out.lock().unwrap().extend(events);
            }
        }
    });
    first
        .recv_timeout(Duration::from_secs(60))
        .expect("the view is held");
    sent
}

/// Three are a crew and one of them, a low one, leaves it first. The other two carry the crate, and the one who left
/// goes and stands under it. When a second one asks to leave, the load can't come down: the one under it is told so in
/// its own view, though it is in the crew no longer, and so is the one who still holds; a fourth who stands by is not.
/// It steps away, and the load comes down.
#[test]
fn i10083_who_left_the_crew_and_stands_in_its_loads_way_is_told() {
    let mut c = Case::setup_souls("told-in-the-way", |_, text| text, 4, &[2], &[]);
    let at = p(0, 8 * M);
    let load = sim::activity::carry::Load::of(&crate_entry()).unwrap();
    let [back, front] = load.places();
    for (k, z) in [(0, front), (1, back)] {
        c.walk(k, Vec3::new(at.x - 2 * M, 0, at.z + z));
        c.walk(k, Vec3::new(at.x, 0, at.z + z));
    }
    let [x, z] = worldd::engine::on_plan(load.side_places()[0], [0, M]);
    c.walk(2, Vec3::new(at.x + x, 0, at.z + z));
    let invited = [1, 2].map(|k| body_of(&c.w, c.w.souls[k]).to_value());
    let got = c.hands[0].act(
        "activity:offer",
        c.w.ground,
        BTreeMap::from([
            (1, pinned_activity(&c.w, "mars:carry_activity")),
            (2, Value::Text(Name::new("mars:front").unwrap())),
            (3, Value::Array(invited.to_vec())),
        ]),
    );
    assert_eq!(got.kind, 1, "offer: {got:?}");
    let crew = created_by(&c.w, &got.entries, "mars:carry_activity@");
    for (k, verb) in [
        (1, "activity:accept"),
        (2, "activity:accept"),
        (2, "activity:leave"),
    ] {
        let got = c.hands[k].act(verb, crew, BTreeMap::new());
        assert_eq!(got.kind, 1, "{k} {verb}: {got:?}");
    }
    assert_eq!(members_of(&c.w, crew).len(), 2, "SETUP: one has left");
    let lift = BTreeMap::from([(1, c.nodes["crate"].to_value())]);
    let got = c.hands[0].act("carry:lift", crew, lift);
    assert_eq!(got.kind, 1, "lift: {got:?}");
    c.settle();
    c.carry(Vec3::new(4 * M, 0, 0));
    let middle = middle_of(c.at(0), c.at(1));
    c.walk(2, middle);
    c.walk(3, Vec3::new(middle.x + 4 * M, 0, middle.z));
    let sent = [0, 2, 3].map(|k| view_of(&c, k));
    let told = |v: &Sent| {
        let v = v.lock().unwrap();
        let word = |e: &&replica::effects::Event| e.name.as_str() == "souls:set-down-waiting";
        v.iter().filter(word).cloned().collect::<Vec<_>>()
    };
    c.hands[1].send("activity:leave", crew, BTreeMap::new());
    let end = Instant::now() + Duration::from_secs(20);
    while told(&sent[1]).is_empty() {
        assert!(
            Instant::now() < end,
            "the one in the way is never told; the one who holds: {:?}",
            told(&sent[0])
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    std::thread::sleep(Duration::from_secs(1));
    let word = told(&sent[1]);
    assert_eq!(word.len(), 1, "once: {word:?}");
    let who = body_of(&c.w, c.w.souls[2]).to_value();
    assert_eq!(word[0].fields.get(&1), Some(&crew.to_value()));
    assert_eq!(word[0].fields.get(&2), Some(&c.nodes["crate"].to_value()));
    assert_eq!(word[0].fields.get(&5), Some(&Value::Array(vec![who])));
    assert_eq!(told(&sent[0]), word, "the one who holds is told the same");
    assert!(told(&sent[2]).is_empty(), "the one who stands by is not");
    c.walk(2, Vec3::new(middle.x - 3 * M, 0, middle.z));
    comes_down(&c, "crate", 20);
}
