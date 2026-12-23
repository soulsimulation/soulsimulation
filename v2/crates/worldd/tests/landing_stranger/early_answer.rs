// #9568: a set-down's asker hears `accepted` as the world begins on it, then its one end: down, or refused.

/// The next frame a Soul is sent, whole, and its answer; `None` when none comes within `wait`.
fn next_frame(s: &mut UnixStream, wait: Duration) -> Option<(Vec<u8>, Got)> {
    s.set_read_timeout(Some(wait)).unwrap();
    let mut len = [0u8; 4];
    let first = s.read_exact(&mut len);
    s.set_read_timeout(Some(Duration::from_secs(90))).unwrap();
    match first {
        Ok(()) => {}
        Err(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
            ) =>
        {
            return None;
        }
        Err(e) => panic!("the socket: {e}"),
    }
    let mut frame = vec![0u8; u32::from_be_bytes(len) as usize];
    s.read_exact(&mut frame).unwrap();
    let got = read_answer(&decode(&frame).unwrap().value);
    Some((frame, got))
}

/// Soul 1 asks for the set-down and reads its first frame, which must be the early answer: the act's intent id, and the
/// log's sequence as the world said it.
fn early(c: &mut Case, crew: Id) -> (Id, u64) {
    c.hands[1].send("carry:set-down", crew, BTreeMap::new());
    let (frame, got) = next_frame(&mut c.hands[1].s, Duration::from_secs(90)).expect("an answer");
    assert_eq!(got.kind, 3, "accepted before its end: {got:?}");
    assert!(
        answers::is_progress(&frame),
        "in the form a walk's has, with the time left"
    );
    let Value::Map(f) = decode(&frame).unwrap().value else {
        panic!("a frame")
    };
    let (Some(Value::Array(version)), Some(Value::Map(a))) = (f.get(&1), f.get(&2)) else {
        panic!("a version and an answer")
    };
    let Some(Value::Uint(at)) = version.get(3) else {
        panic!("a sequence")
    };
    match a.get(&answers::LEFT) {
        Some(Value::Uint(left)) => assert!(*left > 0, "some time left"),
        left => panic!("no time left: {left:?}"),
    }
    let intent = replica::effects::read_id(a.get(&4).expect("its intent")).unwrap();
    (intent, *at)
}

/// The set-down sent again under its own number gets its kept end, never the early answer.
fn asked_again(c: &mut Case, crew: Id) -> Got {
    c.hands[1].sequence -= 1;
    c.hands[1].send("carry:set-down", crew, BTreeMap::new());
    next_frame(&mut c.hands[1].s, Duration::from_secs(90))
        .expect("an answer")
        .1
}

#[test]
fn i9568_a_set_down_is_accepted_before_its_load_is_down_then_answered_once() {
    let mut c = Case::new("early-down");
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    let (intent, at) = early(&mut c, crew);
    let (_, got) = next_frame(&mut c.hands[1].s, Duration::from_secs(90)).expect("its end");
    assert_eq!(got.kind, 1, "then done: {got:?}");
    let (parent, _, _) = where_is(&c.w, c.nodes["crate"]);
    assert_eq!(parent, Some(c.w.ground), "and the crate is down");
    // The load's own move to the ground is an entry of this act, written after the early answer.
    let down = got.entries.iter().max().expect("its entries");
    assert!(at < *down, "said at {at}, down at {down}");
    let more = next_frame(&mut c.hands[1].s, Duration::from_secs(3));
    assert!(more.is_none(), "nothing after its end: {more:?}");
    let other = next_frame(&mut c.hands[0].s, Duration::from_millis(200));
    assert!(other.is_none(), "only the asker is told: {other:?}");
    let again = asked_again(&mut c, crew);
    assert_eq!(
        (again.kind, &again.entries),
        (1, &got.entries),
        "its kept end"
    );
    assert_eq!(final_answers(&c.w, intent).len(), 1, "one end in the log");
}

#[test]
fn i9568_an_accepted_set_down_can_still_be_refused_and_the_crew_keeps_its_load() {
    let (mut c, crew, _, _) = pen("early-refused");
    let (intent, _) = early(&mut c, crew);
    let (_, got) = next_frame(&mut c.hands[1].s, Duration::from_secs(90)).expect("its end");
    assert_eq!(got.kind, 2, "refused: {got:?}");
    assert!(got.why.contains("edit.would-cut-off"), "why: {got:?}");
    let (parent, _, _) = where_is(&c.w, c.nodes["crate"]);
    assert_eq!(parent, Some(crew), "the crew keeps holding it");
    let more = next_frame(&mut c.hands[1].s, Duration::from_secs(3));
    assert!(more.is_none(), "nothing after its end: {more:?}");
    let again = asked_again(&mut c, crew);
    assert_eq!((again.kind, &again.why), (2, &got.why), "its kept end");
    assert_eq!(final_answers(&c.w, intent).len(), 1, "one end in the log");
}

#[test]
fn i9568_a_restart_after_the_early_answer_leaves_one_end() {
    let mut c = Case::new("early-restart");
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    let (intent, _) = early(&mut c, crew);
    // Stopped as soon as it is accepted, about a second before the load could rest.
    c.restart();
    let first = asked_again(&mut c, crew);
    assert_ne!(
        first.kind, 3,
        "an end, not a second early answer: {first:?}"
    );
    let second = asked_again(&mut c, crew);
    assert_eq!(
        (second.kind, &second.why),
        (first.kind, &first.why),
        "the same end"
    );
    let logged = final_answers(&c.w, intent);
    assert_eq!(logged.len(), 1, "one end in the log: {logged:?}");
    assert_eq!((logged[0].kind, &logged[0].why), (first.kind, &first.why));
    println!("#9568 its end after the restart: {first:?}");
}
