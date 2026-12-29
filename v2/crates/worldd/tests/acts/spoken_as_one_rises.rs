//! #10251: a Soul speaks in the tick after another begins to rise from its seat. The word is written as it arrives, at
//! that tick's time; the rise's record for viewers was written after it with the time of the tick before, so the
//! world's time in the log ran back 50 ms and a page refused the whole minute of the past. The real writer, its log read
//! by the strict reader the page uses.
use super::*;

/// The first Soul does each of `acts` (at a tick, a form, its thing); the second says a word at each of `words`. Every
/// entry logged.
fn beside_words(acts: &[(i64, &str, Option<Id>)], words: &[i64]) -> Vec<Part> {
    let run = lockstep();
    let (reply, _answers) = std::sync::mpsc::channel();
    let arrive = |tick, bytes| {
        let reply = reply.clone();
        run.world
            .events
            .send(answers::Event::ArrivalAt { tick, bytes, reply })
            .unwrap();
    };
    let none = BTreeMap::new;
    for (n, (tick, form, thing)) in (1..).zip(acts) {
        arrive(*tick, intent_bytes(w1(), n, form, *thing, none()));
    }
    for (n, tick) in (1..).zip(words) {
        let said = Value::Map(BTreeMap::from([(23, Value::Bytes(b"well".to_vec()))]));
        let p = BTreeMap::from([(1, said)]);
        arrive(*tick, intent_bytes(w2(), n, "test:say", None, p));
    }
    let (done, ran) = std::sync::mpsc::channel();
    run.world
        .events
        .send(answers::Event::RunTo { tick: 900, done })
        .unwrap();
    ran.recv().unwrap();
    let store = run.store.clone();
    run.stop();
    let bytes = store.0.lock().unwrap().bytes.clone();
    recover(&bytes)
        .unwrap()
        .records
        .into_iter()
        .filter(|record| !sim::recorder::is_input(record))
        .map(|record| Part::read(&record).unwrap())
        .collect()
}

/// The time of an entry is never before the one written before it.
fn in_order(parts: &[Part]) {
    let effects: Vec<_> = parts.iter().flat_map(|p| &p.effects).collect();
    for pair in effects.windows(2) {
        let (a, b) = (&pair[0].envelope, &pair[1].envelope);
        assert!(
            a.at <= b.at,
            "the log's time runs back: sequence {} at {} then sequence {} at {}",
            a.sequence,
            a.at,
            b.sequence,
            b.at,
        );
    }
}

/// Each entry with an event named `name`: its sequence and its time.
fn events(parts: &[Part], name: &str) -> Vec<(u64, i64)> {
    parts
        .iter()
        .flat_map(|p| &p.effects)
        .filter(|e| e.events.iter().flatten().any(|v| v.name.as_str() == name))
        .map(|e| (e.envelope.sequence, e.envelope.at))
        .collect()
}

#[test]
fn i10251_a_word_said_as_another_rises_never_turns_the_logs_time_back() {
    let sat_and_rose = |words: &[i64]| {
        let acts = [(31, "test:sit", Some(sofa())), (700, "eden:rise", None)];
        beside_words(&acts, words)
    };
    let moved = |parts: &[Part]| {
        let mut all = events(parts, "souls:form-move");
        all.retain(|(_, at)| *at >= 700 * 50_000);
        all
    };
    // When the rise's records are written, with nobody speaking; then a word at the tick after each.
    let quiet = moved(&sat_and_rose(&[]));
    let mut words: Vec<i64> = quiet.iter().map(|(_, at)| at / 50_000 + 1).collect();
    words.dedup();
    assert!(!words.is_empty(), "the rise is recorded");
    let parts = sat_and_rose(&words);
    let said = events(&parts, "souls:said");
    assert_eq!(said.len(), words.len(), "every word is in the log");
    assert!(
        moved(&parts)
            .iter()
            .any(|(n, _)| said.iter().any(|(w, _)| w + 1 == *n)),
        "a word is written straight before a record of the rise: {said:?}, {:?}",
        moved(&parts)
    );
    in_order(&parts);
    let initial = world();
    let state = initial.tree().to_state();
    let redactions = replica::views::Redactions::default();
    let key = replica::views::Key {
        node: state.root,
        level: replica::views::Level::Sampled,
        audience: Audience::Everyone,
    };
    let views =
        replica::views::build(&state, initial.header(), &parts, &[key], &redactions).unwrap();
    let bundle = replica::history::Bundle::new(
        initial.header().hash().to_bytes(),
        0,
        60_000_000,
        replica::history::public_snapshot(&state, &redactions),
        views[0].to_value(),
    )
    .unwrap();
    replica::history::timeline::Timeline::read(
        initial.header().stored(),
        bundle.bytes(),
        &bundle.hash(),
        0,
        60_000_000,
    )
    .expect("the minute plays");
}

/// An act the world refuses at its last step still writes its run's end, on its own, with the time of the bodies' last
/// step: not before a word written in the same tick either.
#[test]
fn i10251_a_refused_acts_end_beside_a_word_never_turns_the_logs_time_back() {
    let refused = |words: &[i64]| beside_words(&[(31, "test:overstock_late", Some(rack()))], words);
    let quiet = events(&refused(&[]), "souls:form-ended");
    let [(_, ended)] = quiet[..] else {
        panic!("one run, one end: {quiet:?}")
    };
    // A word in each tick about the one that writes the end: one of them is written in that very tick.
    let tick = ended / 50_000;
    let parts = refused(&[tick, tick + 1, tick + 2]);
    let said = events(&parts, "souls:said");
    assert_eq!(said.len(), 3, "every word is in the log");
    let ends = events(&parts, "souls:form-ended");
    assert_eq!(ends.len(), 1, "the refused run ends once: {ends:?}");
    assert!(
        said.iter().any(|(n, at)| *n < ends[0].0 && *at > ended),
        "a word later than the run's last step is written before its end: {said:?}, {ends:?}, {ended}"
    );
    in_order(&parts);
}
