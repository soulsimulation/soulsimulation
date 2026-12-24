// #10427: whether a crew's load may come down where it is cannot be worked out.

/// Two who hold the crate, 4 m from where it lay, in a world where the checks named in the file it gives fail.
fn fails(tag: &str) -> (Case, Id, PathBuf) {
    let mut c = Case::new(tag);
    let file = c.w.dir.join("check-fails");
    restart_with(
        &mut c,
        &[("WORLDD_TEST_CHECK_FAILS", file.to_str().unwrap())],
    );
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    (c, crew, file)
}

/// How many checks of a landing failed since this was last asked.
fn failed_checks(c: &Case) -> usize {
    let said = c.process.as_ref().unwrap().lines.try_iter();
    said.filter(|l| l.starts_with("worldd: edit.failed: part Probe"))
        .count()
}

fn held(c: &Case, crew: Id) -> bool {
    where_is(&c.w, c.nodes["crate"]).0 == Some(crew)
}

/// A set-down whose check fails twice is refused with a reason and a next step, and the crew holds on. Asked for again
/// and again it is not checked each time. Carried on, the crate is checked there at once; worked out, it comes down.
#[test]
fn i10427_a_set_down_that_cannot_be_worked_out_is_refused_and_the_crew_holds_on() {
    let (mut c, crew, file) = fails("not-worked-out");
    failed_checks(&c);
    std::fs::write(&file, "part Probe").unwrap();
    let from = Instant::now();
    for n in 0..5 {
        let got = c.set_down(crew);
        assert_ne!(got.kind, 1, "{n}: refused: {got:?}");
        assert!(got.why.contains("edit.failed"), "{n}: by name: {got:?}");
        assert!(got.why.contains("next: carry it elsewhere"), "{n}: {got:?}");
        assert!(held(&c, crew), "{n}: the crew holds on");
    }
    let (took, checks) = (from.elapsed(), failed_checks(&c));
    println!("K10427 five set-downs in {took:?}: {checks} checks");
    assert!(checks >= 2, "asked once more at once: {checks}");
    assert!(checks <= 2 + took.as_secs() as usize / 10, "{checks} checks");
    c.carry(Vec3::new(2 * M, 0, 0));
    assert!(c.set_down(crew).why.contains("edit.failed"), "elsewhere too");
    let there = failed_checks(&c);
    assert!(there >= 2, "checked there at once: {there}");
    std::fs::remove_file(&file).unwrap();
    c.carry(Vec3::new(2 * M, 0, 0));
    let got = c.set_down(crew);
    assert_eq!(got.kind, 1, "worked out, it comes down: {got:?}");
    comes_down(&c, "crate", 5);
}

/// One of the two leaves, and the world asks by itself where the crate may come down: it stays up, the crew is told why
/// once, and it is checked ever less often. Once that works again it comes down with nobody asking.
#[test]
fn i10427_a_load_nobody_can_place_stays_up_and_is_looked_at_less_and_less() {
    let (mut c, crew, file) = fails("stays-up");
    let first = logged(&c.w).len();
    failed_checks(&c);
    std::fs::write(&file, "part Probe").unwrap();
    c.hands[1].send("activity:leave", crew, BTreeMap::new());
    std::thread::sleep(Duration::from_secs(25));
    let checks = failed_checks(&c);
    let words = said_on(&c, first, crew, "souls:set-down-waiting");
    println!("K10427 25 s: {checks} checks, told {words:?}");
    assert!(held(&c, crew), "it stays up");
    assert!((2..=4).contains(&checks), "{checks} checks in 25 s");
    let why = Value::Bytes(b"edit.failed".to_vec());
    assert!(
        !words.is_empty() && words.iter().all(|(_, e)| e.fields.get(&3) == Some(&why)),
        "told why: {words:?}"
    );
    assert!(words.len() <= 3, "not each time: {}", words.len());
    std::fs::remove_file(&file).unwrap();
    comes_down(&c, "crate", 40);
}

/// The last look, as the crate has come down to its place, fails: it is set down there by the clock.
#[test]
fn i10427_a_load_already_down_is_let_go_of_though_its_last_check_fails() {
    let (mut c, crew, file) = fails("already-down");
    std::fs::write(&file, "part GenericLanding").unwrap();
    let got = c.set_down(crew);
    println!("K10427 the last check: {got:?}");
    comes_down(&c, "crate", 5);
    assert_eq!(failed_checks(&c), 0);
}
