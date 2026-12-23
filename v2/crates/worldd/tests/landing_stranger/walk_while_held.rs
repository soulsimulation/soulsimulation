/// #9464: a crew holds its crate across the mouth of a pen, a Soul inside: the guard's own check, off the clock,
/// refuses every landing there. After a restart the crew's walk is refused with the reason, so the crate stays in the
/// restart's hands, where it was. Taken instead, the walk would lose the place it was found at, and nothing could set
/// it down any more. Once the Soul inside is gone the crate comes down by itself.
#[test]
fn a_walk_never_takes_a_load_out_of_a_restarts_hands() {
    let (mut c, crew, _, _) = pen("walk-while-held");
    c.restart();
    let held = where_is(&c.w, c.nodes["crate"]);
    assert_eq!(held.0, Some(crew), "held across the mouth");
    let end = Instant::now() + Duration::from_secs(20);
    while waiting_words(&c, 0).is_empty() {
        assert!(Instant::now() < end, "the landing was never refused");
        std::thread::sleep(Duration::from_millis(100));
    }
    let at = where_is(&c.w, crew).2;
    let front = c.at(0);
    // The hands are new since the restart: the walk names the crew, as its front's does.
    c.hands[0].crew = Some(crew);
    let got = c.aim(0, Vec3::new(front.x - 2 * M, 0, front.z));
    println!("the walk's answer: {got:?}");
    c.hands[2].send_to("life:leave", None, BTreeMap::new());
    let left = socket_end(&mut c.hands[2].s);
    assert_eq!(left.kind, 1, "the Soul inside leaves: {left:?}");
    let end = Instant::now() + Duration::from_secs(30);
    let rest = loop {
        let (parent, _, rest) = where_is(&c.w, c.nodes["crate"]);
        if parent == Some(c.w.ground) {
            break rest;
        }
        assert!(Instant::now() < end, "the crate never came down: {got:?}");
        std::thread::sleep(Duration::from_millis(250));
    };
    assert_eq!((rest.x, rest.z), (at.x, at.z), "straight down");
    assert_eq!(got.kind, 2, "the walk was refused: {got:?}");
    assert!(
        got.why.contains("it is to be set down by the world (souls:world-restarted)"),
        "and why: {got:?}"
    );
}
