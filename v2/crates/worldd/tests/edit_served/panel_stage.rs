//! #9535: a panel tells no stage. Its entry set one as somebody took a place and nothing took it back, so a panel table
//! everybody had left said "speaking" for good. #9938: the card table's deal did the same with "playing".
use super::field_audience::held;
use super::*;

/// `phase`, the field the stage was: the panels', and the card table's.
const PHASE: u64 = 28;
const ROUND: u64 = 29;
const FILES: [&str; 2] = ["hall/panel_table.json", "hall/panel.json"];
const CARDS: [&str; 3] = [
    "games/card_table.json",
    "games/card_hand.json",
    "games/table_hand.json",
];
const KINDS: [&str; 2] = ["eden:panel_table", "eden:hall_panel"];

/// Member `key` of `v`.
fn at<'a>(v: &'a mut json::Value, key: &str) -> &'a mut json::Value {
    let json::Value::Obj(o) = v else {
        panic!("a record with {key}")
    };
    &mut o.iter_mut().find(|(k, _)| k == key).expect(key).1
}

/// The entry `text` with its stage told to everyone, as it was before.
fn told_to_all(text: &str) -> json::Value {
    let word = |s: &str| json::parse(s).unwrap();
    let mut e = word(text);
    *at(at(at(&mut e, "state"), "phase"), "audience") = word(r#"{"rule": "everyone"}"#);
    let json::Value::Obj(now) = at(at(&mut e, "roles"), "now") else {
        panic!("its now line")
    };
    now.retain(|(k, _)| k != "stage");
    now.push(("stage".into(), word(r#""phase""#)));
    e
}

/// A panel's entry `text` as it was before: its stage told to everyone, and set as a place is taken.
fn panel_as_it_was(text: &str) -> String {
    let mut e = told_to_all(text);
    let effects = at(at(at(&mut e, "forms"), "take_a_place"), "effects");
    let json::Value::Arr(effects) = effects else {
        panic!("its effects")
    };
    effects.retain(|e| e.get("field").and_then(json::Value::str) != Some("phase"));
    let set = r#"{"change": "set", "field": "phase", "to": "speaking", "event": "panel_began"}"#;
    effects.push(json::parse(set).unwrap());
    e.to_json()
}

/// The card table's entry `text` as it was before: its stage told to everyone, set by the deal and by the win, and asked
/// for by what is done in a round.
fn cards_as_they_were(text: &str) -> String {
    let mut e = told_to_all(text);
    let need = r#"{"need": "state", "field": "phase", "is": "playing", "says": "no_round"}"#;
    for form in ["play_card", "play_fourth_card", "take_the_pile"] {
        let needs = at(at(at(&mut e, "forms"), form), "needs");
        let json::Value::Arr(needs) = needs else {
            panic!("its needs")
        };
        let says = needs[0].get("says").and_then(json::Value::str);
        assert_eq!(says, Some("no_round"), "{form}");
        needs[0] = json::parse(need).unwrap();
    }
    for (form, to) in [("deal", "playing"), ("take_the_pile", "over")] {
        let effects = at(at(at(&mut e, "forms"), form), "effects");
        let json::Value::Arr(effects) = effects else {
            panic!("its effects")
        };
        let set =
            format!(r#"{{"change": "set", "field": "phase", "to": "{to}", "event": "phase_set"}}"#);
        effects.insert(1, json::parse(&set).unwrap());
    }
    e.to_json()
}

/// A world on the entries as they were (`d`/entries, each of `files` through `was`), the entries as they are in
/// `d`/release, one thing of each of `kinds` placed 10 m apart, and two Souls beside the first.
async fn stand<const N: usize>(
    d: &Path,
    files: &[&str],
    was: fn(&str) -> String,
    kinds: [&str; N],
) -> (Seeded, [Id; N]) {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let (old, release) = (d.join("entries"), d.join("release"));
    for f in [&old, &release] {
        std::fs::create_dir_all(f).unwrap();
        std::fs::copy(content.join("body/humanoid.json"), f.join("humanoid.json")).unwrap();
    }
    for f in files {
        let text = std::fs::read_to_string(content.join(f)).unwrap();
        let name = Path::new(f).file_name().unwrap();
        let before = if text.contains("\"phase\"") {
            was(&text)
        } else {
            text.clone()
        };
        std::fs::write(old.join(name), before).unwrap();
        std::fs::write(release.join(name), &text).unwrap();
    }
    let facts = testworld::generate(1, 0).expect("the test world").text;
    let w = seed_entries(d, &facts, 2, (0, 6), Some(&old));
    let (maker, god) = creator(0xc7);
    static_creator(&w, maker);
    let socket = d.join("s0");
    let served = serve_with(&w, &socket, None);
    served.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let ops = (1..).zip(kinds).map(|(name, plain)| {
        let full = |k: &&String| replica::world_model::plain(k) == plain;
        Op::Place {
            name,
            kind: Name::new(rules.kinds.keys().find(full).expect("pinned")).unwrap(),
            parent: Ref::Node(w.ground),
            at: Spot {
                slot: None,
                position: v3(0, 0, -10 * M * (i64::try_from(name).unwrap() - 1)),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: w.ground,
                    height: 0,
                },
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        }
    });
    let (url, tokens) = gateway(&socket, &[god]).await;
    let mut ws = sign_in(&url, &tokens[0]).await;
    let (got, _) = send(&mut ws, edit_batch_intent(&w, god, 1, 0, ops.collect())).await;
    assert_eq!(got.kind, 1, "{kinds:?}: {got:?}");
    let things = std::array::from_fn(|n| got.names[&(n as u64 + 1)]);
    for (soul, x) in w.souls.iter().zip([-1, 1]) {
        let mut h = Hand::new(&socket, &w, *soul);
        h.walk_to(w.ground, v3(x * M, 0, 4 * M));
        let got = socket_end(&mut h.s);
        assert_eq!(got.kind, 1, "walks: {got:?}");
    }
    drop((ws, served));
    (w, things)
}

/// The two Souls' hands on `socket`, their asks numbered from `from` on.
fn both(socket: &Path, w: &Seeded, from: u64) -> [Hand; 2] {
    [0, 1].map(|n| {
        let mut h = Hand::new(socket, w, w.souls[n]);
        h.sequence = from;
        h
    })
}

/// The release's entries go to the stopped world: `changed` of them, and none is held back.
fn take_the_release(d: &Path, w: &Seeded, changed: usize) {
    let (code, said) = entries_cmd("stage", &w.dir, &d.join("release"));
    println!("{said}");
    assert_eq!(code, 0, "{said}");
    assert!(!said.contains("kept: "), "{said}");
    let line = format!("{changed} changed and 0 added staged");
    assert!(said.contains(&line), "{said}");
}

/// How many `link`s stand at `thing`.
fn linked(w: &Seeded, thing: Id, link: &str) -> usize {
    let (now, _) = served_copy(w);
    let links = now.tree().links_at(thing).iter();
    let of = |e: &&replica::tree::Entry| now.tree().ty(e).as_str().ends_with(link);
    links.filter(of).count()
}

/// In a world on the entries as they were, both Souls speak and leave, and each thing still says "speaking" to anyone.
/// The release's entries are taken by that world, none held. From then on nobody is told a stage, the value that was
/// written stays on the thing unread, and the panels are used as before.
#[tokio::test(flavor = "multi_thread")]
async fn i9535_a_panel_everybody_has_left_tells_no_stage_and_one_that_stands_takes_the_change() {
    let d = scratch("panel-stage");
    let (w, things) = stand(&d, &FILES, panel_as_it_was, KINDS).await;
    let socket = d.join("s1");
    let served = serve_with(&w, &socket, None);
    served.line("listening ", 120);
    let mut hands = both(&socket, &w, 20);
    // Both take a place at each, and leave it one after the other.
    let speak = |hands: &mut [Hand; 2], when: &str| {
        for (thing, kind) in things.into_iter().zip(KINDS) {
            for verb in ["eden:take_a_place", "eden:step_down"] {
                for h in hands.iter_mut() {
                    let got = h.act(verb, thing, BTreeMap::new());
                    assert_eq!(got.kind, 1, "{when}, {kind}: {verb}: {got:?}");
                }
            }
        }
    };
    let speakers = |w: &Seeded, thing: Id| linked(w, thing, "speaker");
    let told = |w: &Seeded, socket: &Path, thing: Id| {
        held(w, socket, Actor::Soul(w.souls[1]), thing, PHASE)
    };
    let speaking = Some(Value::Text(Name::new("eden:speaking").unwrap()));
    speak(&mut hands, "as it was");
    for (thing, kind) in things.into_iter().zip(KINDS) {
        assert_eq!(speakers(&w, thing), 0, "{kind}: all have left");
        let said = told(&w, &socket, thing);
        println!("#9535 {kind}, as it was, everybody gone: {said:?}");
        assert_eq!(said, speaking, "{kind}, as it was");
    }

    take_the_release(&d, &w, 2);
    drop((hands, served));
    supervisor::deploy::swap_entries(&w.dir, true).unwrap();

    let socket = d.join("s2");
    let served = serve_with(&w, &socket, None);
    served.line("listening ", 120);
    let quiet = |when: &str| {
        for (thing, kind) in things.into_iter().zip(KINDS) {
            assert_eq!(speakers(&w, thing), 0, "{when}, {kind}: all have left");
            let said = told(&w, &socket, thing);
            println!("#9535 {kind}, {when}: {said:?}");
            assert_eq!(said, None, "{when}, {kind}");
            let state = served_copy(&w).0.tree().to_state();
            let kept = state.nodes[&thing].fields.get(&PHASE).cloned();
            assert_eq!(kept, speaking, "{when}, {kind}: what was written stays");
        }
    };
    quiet("after the change");
    let mut hands = both(&socket, &w, 40);
    speak(&mut hands, "after the change");
    quiet("used again");
    drop((hands, served));
    let _ = std::fs::remove_dir_all(&d);
}

/// A round everybody has left in the middle still says "playing" on the entries as they were. A round under way as the
/// release's entries come goes on with them; once all have left, nobody is told a phase, and the next to come deals.
#[tokio::test(flavor = "multi_thread")]
async fn i9938_a_card_table_everybody_has_left_tells_no_round_and_one_under_way_takes_the_change() {
    let d = scratch("cards-stage");
    let (w, [table]) = stand(&d, &CARDS, cards_as_they_were, ["eden:card_table"]).await;
    let ok = |h: &mut Hand, verbs: &[&str]| {
        for verb in verbs {
            let got = h.act(&format!("eden:{verb}"), table, BTreeMap::new());
            assert_eq!(got.kind, 1, "{verb}: {got:?}");
        }
    };
    let told = |socket: &Path| held(&w, socket, Actor::Soul(w.souls[1]), table, ROUND);
    let playing = Some(Value::Text(Name::new("eden:playing").unwrap()));
    let round = |hands: &mut [Hand; 2]| {
        for h in hands.iter_mut() {
            ok(h, &["sit_in", "draw_a_hand"]);
        }
        ok(&mut hands[0], &["deal", "play_card"]);
    };
    let socket = d.join("s1");
    let served = serve_with(&w, &socket, None);
    served.line("listening ", 120);
    let mut hands = both(&socket, &w, 20);
    round(&mut hands);
    for h in &mut hands {
        ok(h, &["leave"]);
    }
    assert_eq!(linked(&w, table, "player"), 0, "all have left");
    let said = told(&socket);
    println!("the card table, as it was, everybody gone: {said:?}");
    assert_eq!(said, playing);
    // The next round is under way as the change comes.
    round(&mut hands);
    take_the_release(&d, &w, 1);
    drop((hands, served));
    supervisor::deploy::swap_entries(&w.dir, true).unwrap();

    let socket = d.join("s2");
    let served = serve_with(&w, &socket, None);
    served.line("listening ", 120);
    let mut hands = both(&socket, &w, 60);
    ok(&mut hands[1], &["play_card"]);
    ok(&mut hands[0], &["play_card"]);
    ok(&mut hands[1], &["play_fourth_card", "take_the_pile"]);
    assert_eq!(linked(&w, table, "winner"), 1, "the round is won");
    assert_eq!(told(&socket), None, "after the change");
    let got = hands[1].act("eden:play_card", table, BTreeMap::new());
    println!("no round on: {} {} {}", got.kind, got.reason, got.detail);
    assert_ne!(got.kind, 1, "no round is on");
    ok(&mut hands[0], &["deal", "play_card"]);
    for h in &mut hands {
        ok(h, &["leave"]);
    }
    let said = told(&socket);
    println!("the card table, after the change, everybody gone: {said:?}");
    assert_eq!(said, None);
    assert_eq!(linked(&w, table, "turn"), 0, "nobody holds the turn");
    round(&mut hands);
    assert_eq!(linked(&w, table, "turn"), 1, "the next to come deals");
    drop((hands, served));
    let _ = std::fs::remove_dir_all(&d);
}

/// #10234: the same table in a world made from a template. A round under way as the release's entries come goes on with
/// them, and, back on the entries the world was made with, is played to its end.
#[tokio::test(flavor = "multi_thread")]
async fn a_round_in_a_world_from_a_template_goes_on_through_the_mend_and_back() {
    let d = scratch("cards-fork");
    let (w, [table]) = stand(&d, &CARDS, cards_as_they_were, ["eden:card_table"]).await;
    mended_fork::as_made_from_a_template(&w.dir);
    let first = mended_fork::files(&w.dir.join("entries"));
    let ok = |h: &mut Hand, verbs: &[&str]| {
        for verb in verbs {
            let got = h.act(&format!("eden:{verb}"), table, BTreeMap::new());
            assert_eq!(got.kind, 1, "{verb}: {got:?}");
        }
    };
    let serves = |tag: &str, from: u64| {
        let socket = d.join(tag);
        let served = serve_with(&w, &socket, None);
        served.line("listening ", 120);
        (served, both(&socket, &w, from))
    };
    let (served, mut hands) = serves("s1", 20);
    for h in &mut hands {
        ok(h, &["sit_in", "draw_a_hand"]);
    }
    ok(&mut hands[0], &["deal", "play_card"]);
    take_the_release(&d, &w, 1);
    drop((hands, served));
    supervisor::deploy::swap_entries(&w.dir, true).unwrap();

    let (served, mut hands) = serves("s2", 60);
    ok(&mut hands[1], &["play_card"]);
    // The world runs on while its way back is made ready.
    let old = mended_fork::before_the_list(&d.join("old-build"));
    let (code, said) = entries_back::done(entries_back::back(&w.dir, &old, &d.join("room")));
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains("put back eden:card_table ")
            && said.contains("(from what the world was made with)"),
        "{said}"
    );
    drop((hands, served));
    mended_fork::goes_back(&w.dir);
    assert_eq!(mended_fork::files(&w.dir.join("entries")), first);

    let (served, mut hands) = serves("s3", 100);
    ok(&mut hands[0], &["play_card"]);
    ok(&mut hands[1], &["play_fourth_card", "take_the_pile"]);
    assert_eq!(linked(&w, table, "winner"), 1, "the round is won");
    drop((hands, served));
    let _ = std::fs::remove_dir_all(&d);
}
