//! #7192: an act refused because the body is held reaches the Soul with the world's words for what holds it. A Soul
//! flops onto a sofa of two seats, then asks to jump: a whole-body move whose claim on the legs the flop's hold
//! refuses `resource-held`, and the refusal's detail names that hold and what would work.
//!
//! A sit on the sofa's other seat is no longer that case (#7265): a Soul seated in one place of a thing, asked to sit
//! in another place of the same thing in the posture it holds, moves over to it from its seat (a passenger taking the
//! helm of the boat it boarded), never walked to by legs the seat holds. A sit asked lying still walks, and is refused
//! (#7272).
//!
//! With the seat left out, the seat is the one the Soul already sits in, and since #7193 a form whose one posture step
//! seats the body in the slot it already holds is done where it is: that sit is answered, not refused.
use super::*;

/// The sofa's seat `name` as the form's `seat` argument.
fn seat_named(name: &str) -> BTreeMap<u64, Value> {
    BTreeMap::from([(
        1,
        Value::Array(vec![Value::Array(vec![
            Value::Bytes(b"seat".to_vec()),
            Value::Bytes(name.as_bytes().to_vec()),
        ])]),
    )])
}

#[test]
fn i7192_a_jump_while_flopped_on_the_sofa_is_refused_with_what_holds_the_body() {
    let (run, mut a, _b) = serve("i7192");
    let flop = a.act("test:flop", Some(sofa()), seat_named("seat_1"));
    println!("#7192 flop: {flop:?}");
    flop.expect("flopped onto the sofa");
    let jump = a.act("test:jump", Some(w1()), BTreeMap::new());
    let detail = a.detail();
    println!("#7192 jump: {jump:?} {detail:?}");
    // #8122: the refusal's own next step, taken, makes the act possible.
    let rise = a.act("test:rise", None, BTreeMap::new());
    let again = a.act("test:jump", Some(w1()), BTreeMap::new());
    println!(
        "#8122 rise: {rise:?}, jump again: {again:?} {:?}",
        a.detail()
    );
    // #7193: a sit with its seat left out is the seat the Soul holds, done where it is.
    let here = a.act("test:sit", Some(sofa()), BTreeMap::new());
    println!("#7193 sit where it sits: {here:?}");
    run.stop();
    assert_eq!(jump, Err("resource-held".to_owned()));
    let d = detail.expect("the refusal says what holds the body");
    let seat = replica::world_model::show(sofa());
    assert_eq!(
        d,
        format!("you are sitting in {seat}, which holds your legs; next: rise, then ask again"),
        "names the seat and the way out, and no resource or instance of the body's claims"
    );
    rise.expect("the rise it names is done");
    again.expect("and the jump, asked again, is done");
    assert!(
        here.is_ok(),
        "a sit into the seat it holds is done where it is: {here:?}"
    );
}

/// #7272: a Soul lying along a sofa's seat that asks to sit with its seat left out is not answered done while it
/// still lies there. The seat it holds is not the sit's (its posture differs), so the sit goes to the sofa's other
/// seat, whose walk the lying body's hold refuses `resource-held` with what holds it; the Soul lies on.
#[test]
fn i7272_a_sit_asked_lying_on_the_sofa_is_not_answered_done_lying() {
    let (run, mut a, _b) = serve("i7272");
    let lie = a.act("test:stretch_out", Some(sofa()), seat_named("seat_1"));
    println!("#7272 stretch out: {lie:?}");
    lie.expect("lay along the sofa");
    let sit = a.act("test:sit", Some(sofa()), BTreeMap::new());
    let detail = a.detail();
    println!("#7272 sit: {sit:?} {detail:?}");
    run.stop();
    assert_eq!(
        sit,
        Err("resource-held".to_owned()),
        "never done while it still lies there"
    );
    let d = detail.expect("the refusal says what holds the body");
    assert!(
        d.contains("you are lying in") && d.contains("next: rise, then ask again"),
        "names the hold and what would work: {d}"
    );
}

/// #7274: the world states a seated body's posture to the rules (`fields.posture`, its stance), so a sit that names
/// the very seat the Soul lies along is refused by the seat's need, `slot_taken`: the seat is not the sit's own, as
/// the rules' mirrors say too, and nothing is answered done while the Soul still lies there.
#[test]
fn i7274_a_sit_naming_the_seat_it_lies_along_is_refused_slot_taken() {
    let (run, mut a, _b) = serve("i7274");
    let lie = a.act("test:stretch_out", Some(sofa()), seat_named("seat_1"));
    println!("#7274 stretch out: {lie:?}");
    lie.expect("lay along the sofa");
    let sit = a.act("test:sit", Some(sofa()), seat_named("seat_1"));
    let detail = a.detail();
    println!("#7274 sit on seat_1: {sit:?} {detail:?}");
    run.stop();
    assert_eq!(sit, Err("slot_taken".to_owned()));
}

#[test]
fn i7265_a_sit_in_the_other_seat_of_the_sofa_it_flopped_on_moves_it_over() {
    let (run, mut a, _b) = serve("i7265");
    let flop = a.act("test:flop", Some(sofa()), BTreeMap::new());
    println!("#7265 flop: {flop:?}");
    flop.expect("flopped onto the sofa");
    let flopped = parent(&run.replay(), w1());
    let sit = a.act("test:sit_first", Some(sofa()), BTreeMap::new());
    println!("#7265 sit: {sit:?} {:?}", a.detail());
    let sat = parent(&run.replay(), w1());
    run.stop();
    println!("#7265 in {flopped:?}, then in {sat:?}");
    sit.expect("moved over to the other seat, done");
    assert_eq!(flopped.0, Some(sofa()), "flopped into a seat of the sofa");
    assert_eq!(sat.0, Some(sofa()), "still on the sofa: it never stood up");
    assert_ne!(sat.1, flopped.1, "in its other seat");
}

/// #7265 changed this from `resource-held`: a sit naming the sofa's other seat, asked flopped (seated) on one, moves
/// the Soul over to it from its seat, never walked to by the legs the seat holds.
#[test]
fn i7265_a_sit_naming_the_other_seat_while_flopped_moves_over_to_it() {
    let (run, mut a, _b) = serve("i7265n");
    a.act("test:flop", Some(sofa()), seat_named("seat_1"))
        .expect("flopped onto the sofa");
    let flopped = parent(&run.replay(), w1());
    let sit = a.act("test:sit", Some(sofa()), seat_named("seat_2"));
    println!("#7265 sit on seat_2: {sit:?} {:?}", a.detail());
    let sat = parent(&run.replay(), w1());
    run.stop();
    sit.expect("moved over to the other seat, done");
    assert_eq!(flopped.0, Some(sofa()));
    assert_eq!(sat.0, Some(sofa()), "still on the sofa: it never stood up");
    assert_ne!(sat.1, flopped.1, "in its other seat");
}

/// #10315: a walk asked while seated is refused `resource-held` by the check a client runs too, which knew the seat and
/// said only the walk's own aim: it says what holds the legs and the rise that frees them, as every other act does, and
/// after that rise the walk is taken.
#[test]
fn i10315_a_walk_asked_while_seated_says_what_holds_the_legs_and_the_rise() {
    let (run, mut a, _b) = serve("i10315walk");
    let off = || point(Vec3::new(sofa_at().x, 0, sofa_at().z + 3_000_000));
    a.act("test:flop", Some(sofa()), seat_named("seat_1"))
        .expect("flopped onto the sofa");
    let walk = a.act("test:walk", Some(ground()), off());
    let detail = a.detail();
    println!("#10315 walk while seated: {walk:?} {detail:?}");
    let rise = a.act("test:rise", None, BTreeMap::new());
    let again = a.act("test:walk", Some(ground()), off());
    run.stop();
    assert_eq!(walk, Err("resource-held".to_owned()));
    let seat = replica::world_model::show(sofa());
    assert_eq!(
        detail.as_deref(),
        Some(
            format!("you are sitting in {seat}, which holds your legs; next: rise, then ask again")
                .as_str()
        )
    );
    rise.expect("the rise it names is done");
    again.expect("and the walk, asked again, is done");
}

/// #10315: a rise asked while the Soul is still on its way to its seat said only the Soul's own name. It says to wait
/// until it is seated, the way there goes on, and the rise asked then is done; one asked in no place says so.
#[test]
fn i10315_a_rise_asked_on_the_way_to_a_seat_says_to_wait_until_it_is_in_it() {
    let (run, mut a, _b) = serve("i10315rise");
    let idle = a.act("test:rise", None, BTreeMap::new());
    let nowhere = a.detail();
    a.send("test:flop", Some(sofa()), seat_named("seat_1"));
    a.started();
    let early = a.act("test:rise", None, BTreeMap::new());
    let on_way = a.detail();
    let flop = a.answer();
    let rise = a.act("test:rise", None, BTreeMap::new());
    println!(
        "#10315 rise: {idle:?} {nowhere:?}, on the way {early:?} {on_way:?}, {flop:?}, {rise:?}"
    );
    run.stop();
    for r in [&idle, &early] {
        assert_eq!(r, &Err("not-seated".to_owned()));
    }
    assert_eq!(
        nowhere.as_deref(),
        Some(
            "you are in no place to get up from; next: walk as you are, or sit or lie down somewhere first"
        )
    );
    assert_eq!(
        on_way.as_deref(),
        Some(
            "you are still on your way into your place; next: wait until you are in it, then rise; or stop, or walk off, which frees you at once"
        )
    );
    flop.expect("it is seated all the same");
    rise.expect("in its seat, it rises");
}

/// #8122: the Soul client finds a refusal's next step in these exact words of the world's (soulsimulation/soul:
/// `src/daemon/ops-inspect.mjs` `suggestionFor`, `src/daemon/refusal.mjs` `fullHandsTry` and `selectedTry`). Whoever
/// rewords one changes the client's reader with it, or the client quietly goes back to offering another act of the
/// thing. Held against the source that writes them, so a rewording fails here by name.
#[test]
fn i8122_the_words_the_client_reads_a_next_step_from() {
    let read = [
        // any refusal: the step after "; next: " is given as the try
        (
            "the words' own next step",
            include_str!("../../src/needs.rs"),
            "; next: ",
        ),
        // full hands: the set-down of what is held, then the act again
        (
            "full hands",
            include_str!("../../src/needs.rs"),
            "\"put down what you hold\"",
        ),
        // seated: the rise, then the act again, also for an act of the thing sat in
        (
            "held by a seat",
            include_str!("../../src/needs.rs"),
            "; next: rise, then ask again",
        ),
        // none of the kind anywhere: no find is offered
        (
            "none anywhere",
            include_str!("../../src/acts.rs"),
            " is out anywhere in this world now",
        ),
    ];
    for (what, source, words) in read {
        assert!(source.contains(words), "{what}: the client reads {words:?}");
    }
}
