// #9559: a leave has one final answer, and it is what happened.

/// The next answer on `hand`'s socket within `secs`; `None` when there is none.
fn heard(hand: &mut Hand, secs: u64) -> Option<Got> {
    let mut len = [0u8; 4];
    hand.s
        .set_read_timeout(Some(Duration::from_secs(secs)))
        .unwrap();
    let first = hand.s.read_exact(&mut len);
    hand.s
        .set_read_timeout(Some(Duration::from_secs(90)))
        .unwrap();
    first.ok()?;
    let mut frame = vec![0u8; u32::from_be_bytes(len) as usize];
    hand.s.read_exact(&mut frame).unwrap();
    Some(read_answer(&decode(&frame).unwrap().value))
}

/// `hand` is told within `secs` that its leave waits, and nothing that ends it.
fn told_it_waits(c: &mut Case, hand: usize, secs: u64) {
    let got = heard(&mut c.hands[hand], secs);
    assert_eq!(
        got.as_ref().map(|g| g.kind),
        Some(3),
        "Soul {hand} is told that its leave waits: {got:?}"
    );
}

/// How many times the log says that `soul` left `crew`.
fn times_left(w: &Seeded, crew: Id, soul: Id) -> usize {
    logged(w)
        .iter()
        .flat_map(|p| &p.effects)
        .filter(|e| e.envelope.node == crew && e.envelope.actor == Actor::Soul(soul))
        .flat_map(|e| e.events.iter().flatten())
        .filter(|v| v.name.as_str() == "souls:activity-left")
        .count()
}

/// Both holders of a crate ask to leave with a body standing under it. Each is told at once that its leave waits, and
/// again past the act's own 10 s deadline. Once the body has gone each has its one final answer, that it left, and it
/// did, once. `restart`: the world restarts while they wait, and each asks again as its gateway would, by the same
/// request; a restarted world may find the load a place clear of the body, so there nobody steps aside. Before, the world said nothing of such a leave, so the gateway refused it `act.timed-out` and it went
/// through all the same.
fn waiting_leaves(tag: &str, restart: bool) {
    let mut c = Case::under_load(tag);
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    let (a, b) = (c.at(0), c.at(1));
    let center = Vec3::new((a.x + b.x) / 2, 0, (a.z + b.z) / 2);
    c.walk(2, center);
    let sent = Instant::now();
    for hand in [0, 1] {
        c.hands[hand].send("activity:leave", crew, BTreeMap::new());
    }
    for hand in [0, 1] {
        told_it_waits(&mut c, hand, 5);
    }
    for hand in [0, 1] {
        told_it_waits(&mut c, hand, 15);
    }
    std::thread::sleep(Duration::from_secs(12).saturating_sub(sent.elapsed()));
    let asked = [0, 1].map(|hand: usize| c.hands[hand].last.clone());
    let souls = [c.w.souls[0], c.w.souls[1]];
    assert_eq!(
        souls.map(|s| times_left(&c.w, crew, s)),
        [0, 0],
        "nobody has left while the body stands there"
    );
    assert_eq!(
        where_is(&c.w, c.nodes["crate"]).0,
        Some(crew),
        "the load is held"
    );
    if restart {
        c.restart();
        for hand in [0, 1] {
            c.hands[hand].send_bytes(asked[hand].clone());
        }
    } else {
        c.walk(2, Vec3::new(center.x + 3 * M, 0, center.z));
    }
    let ends = [0, 1].map(|hand: usize| socket_end(&mut c.hands[hand].s));
    for got in &ends {
        assert_eq!(got.kind, 1, "each leave is done: {got:?}");
    }
    // Not claimed without a restart: with the leaves of both holders waiting, the load is left up where it was held once
    // they go, as it was before #9559 too.
    if restart {
        comes_down(&c, "crate", 20);
    }
    assert_eq!(
        souls.map(|s| times_left(&c.w, crew, s)),
        [1, 1],
        "each left, once"
    );
    // Nothing follows the final answer; the same request again is given that answer.
    for hand in [0, 1] {
        let more = heard(&mut c.hands[hand], 2);
        assert!(more.is_none(), "a second end: {more:?}");
        c.hands[hand].send_bytes(asked[hand].clone());
        let again = heard(&mut c.hands[hand], 20).expect("the kept answer");
        assert_eq!(
            (again.kind, &again.entries),
            (1, &ends[hand].entries),
            "the same answer again"
        );
    }
}

#[test]
fn i9559_a_leave_that_waits_is_told_so_and_has_one_true_end() {
    waiting_leaves("leave-waits", false);
}

#[test]
fn i9559_a_leave_that_waits_over_a_restart_has_one_true_end() {
    waiting_leaves("leave-waits-restart", true);
}

/// A leave whose own expiry passes while it waits is refused `intent.expired`, and that is true too: once the body has
/// gone the Soul is still in the crew, holding. Before, it had no answer from the world, and it left.
#[test]
fn i9559_a_leave_that_runs_out_while_it_waits_is_never_carried_out() {
    let mut c = Case::under_load("leave-runs-out");
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    let (a, b) = (c.at(0), c.at(1));
    let center = Vec3::new((a.x + b.x) / 2, 0, (a.z + b.z) / 2);
    c.walk(2, center);
    let hand = &mut c.hands[1];
    hand.sequence += 1;
    let leave = Intent {
        actor: Actor::Soul(hand.soul),
        verb: Name::new("activity:leave").unwrap(),
        target: Some(Target::Node(crew)),
        parameters: BTreeMap::new(),
        sequence: hand.sequence,
        basis: basis(hand.lineage, 0),
        expiry: answers::now() + 14_000_000,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    hand.send_bytes(encode(&leave.to_value()).unwrap());
    told_it_waits(&mut c, 1, 5);
    let end = Instant::now() + Duration::from_secs(30);
    let got = loop {
        match heard(&mut c.hands[1], 5) {
            Some(got) if got.kind != 3 => break got,
            _ => assert!(Instant::now() < end, "the leave never ran out"),
        }
    };
    assert_eq!(got.kind, 2, "it ran out: {got:?}");
    assert!(
        got.why.starts_with("intent.expired you are still in the crew"),
        "in words: {got:?}"
    );
    c.walk(2, Vec3::new(center.x + 3 * M, 0, center.z));
    std::thread::sleep(Duration::from_secs(5));
    assert_eq!(times_left(&c.w, crew, c.w.souls[1]), 0, "it did not leave");
    assert_eq!(
        where_is(&c.w, c.nodes["crate"]).0,
        Some(crew),
        "the crew still holds the load"
    );
}

/// A leave of a crew that is over, or that the Soul has left, says so in words. Before, it was a bare
/// `act.not-written`.
#[test]
fn i9559_a_leave_of_a_crew_one_is_not_in_says_so() {
    let mut c = Case::new("leave-twice");
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    let got = c.set_down(crew);
    assert_eq!(got.kind, 1, "set down: {got:?}");
    let not_in_it = |c: &mut Case, hand: usize| {
        let got = c.hands[hand].act("activity:leave", crew, BTreeMap::new());
        assert_eq!(got.kind, 2, "nothing was left to leave: {got:?}");
        assert!(
            got.why.starts_with("not-a-member you are not in it")
                && got.why.contains("nothing to let go"),
            "in words: {got:?}"
        );
    };
    let got = c.hands[1].act("activity:leave", crew, BTreeMap::new());
    assert_eq!(got.kind, 1, "the first of them leaves: {got:?}");
    not_in_it(&mut c, 1);
    let got = c.hands[0].act("activity:leave", crew, BTreeMap::new());
    assert_eq!(got.kind, 1, "the last leaves, and the crew is over: {got:?}");
    not_in_it(&mut c, 0);
}

/// #9586: both holders' leaves wait for a body under the load. Once it has stepped aside both go through, and the load
/// comes down: it is never left up with nobody holding it.
#[test]
fn i9586_a_load_both_holders_wait_to_leave_comes_down_once_the_place_is_clear() {
    let mut c = Case::under_load("both-leave-in-the-air");
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    let (a, b) = (c.at(0), c.at(1));
    let center = Vec3::new((a.x + b.x) / 2, 0, (a.z + b.z) / 2);
    c.walk(2, center);
    for hand in [0, 1] {
        c.hands[hand].send("activity:leave", crew, BTreeMap::new());
    }
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(members_of(&c.w, crew).len(), 2, "both leaves wait");
    c.walk(2, Vec3::new(center.x + 3 * M, 0, center.z));
    comes_down(&c, "crate", 20);
}

/// Nobody is in `crew` any more, and the load lies on the ground with nobody's hands on it.
fn left_and_down(c: &Case, crew: Id, load: &str) {
    assert_eq!(members_of(&c.w, crew), Vec::<Id>::new(), "both have left");
    let (parent, slot, at) = where_is(&c.w, c.nodes[load]);
    assert_eq!(
        (parent, slot, at.y),
        (Some(c.w.ground), None, 0),
        "the load lies on the ground"
    );
}

/// #9586: both holders ask to leave at once with nobody near. The load comes down and both have left: the last one is
/// never let go with the load still up.
#[test]
fn i9586_both_holders_leaving_at_once_on_clear_ground_set_the_load_down() {
    let mut c = Case::under_load("both-leave-clear");
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    for hand in [0, 1] {
        c.hands[hand].send("activity:leave", crew, BTreeMap::new());
    }
    comes_down(&c, "crate", 20);
    for hand in [0, 1] {
        let got = socket_end(&mut c.hands[hand].s);
        assert_eq!(got.kind, 1, "each leave is done: {got:?}");
    }
    left_and_down(&c, crew, "crate");
}

/// #9586: both holders' leaves wait for a body under the load, the world restarts, each asks again by the same request
/// as its gateway would, and the body steps aside. The load comes down and both have left.
#[test]
fn i9586_a_load_both_holders_wait_to_leave_comes_down_after_a_restart_too() {
    let mut c = Case::under_load("both-leave-restart");
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    let (a, b) = (c.at(0), c.at(1));
    let center = Vec3::new((a.x + b.x) / 2, 0, (a.z + b.z) / 2);
    c.walk(2, center);
    for hand in [0, 1] {
        c.hands[hand].send("activity:leave", crew, BTreeMap::new());
    }
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(members_of(&c.w, crew).len(), 2, "both leaves wait");
    let asked = [0, 1].map(|hand: usize| c.hands[hand].last.clone());
    c.restart();
    for hand in [0, 1] {
        c.hands[hand].send_bytes(asked[hand].clone());
    }
    c.walk(2, Vec3::new(center.x + 3 * M, 0, center.z));
    comes_down(&c, "crate", 20);
    for hand in [0, 1] {
        let got = socket_end(&mut c.hands[hand].s);
        assert_eq!(got.kind, 1, "each leave is done: {got:?}");
    }
    left_and_down(&c, crew, "crate");
}
