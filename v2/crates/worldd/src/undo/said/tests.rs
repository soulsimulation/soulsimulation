//! What a receipt says of what an undo left: as words and as facts, the most of each, and nothing of what is hidden.

use super::*;
use replica::apply::Replica;
use replica::ids::Scope;
use replica::rules::json::parse;

const ENTRIES: &str = r#"{"eden:place":{"state":{"wind_up":{"n":31,"type":"int"}}}}"#;

/// A small world and the things on its ground.
fn world() -> (Replica, Vec<Id>) {
    let im = import_eden::load(&testworld::generate(1, 0).unwrap().text).expect("it loads");
    let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
    let next = im.tree.to_state().next;
    let live = Replica::restored(header, im.tree.frozen(), next);
    let tree = live.tree();
    let on = tree.children(tree.handle(im.nodes["ground"]).unwrap());
    let on = on.unwrap().iter().filter_map(|h| tree.node(*h));
    let on = on.map(|n| n.id()).collect();
    (live, on)
}

fn left(live: &Replica, hidden: Hidden<'_>, stays: Vec<Stays>) -> Said {
    let part = crate::undo::part_on(live, Vec::new()).expect("a part");
    let r = Reversed {
        part: part.into(),
        reverses: 0,
        weather_stays: false,
        stays,
        beside: Default::default(),
        stopped: Vec::new(),
    };
    said(live.tree(), &parse(ENTRIES).unwrap(), hidden, &r, false).expect("it left something")
}

fn stays(thing: Id, fact: Fact, why: Why) -> Stays {
    let kind = name("eden:place@1");
    Stays {
        thing,
        kind,
        fact,
        why,
    }
}

#[test]
fn i10401_what_was_left_is_said_in_words_and_as_facts() {
    let (live, on) = world();
    let [a, b] = [on[0], on[1]];
    let open = |_: &Tree, _: Id| false;
    let soul = Actor::Soul(Id::new(Scope([0x77; 16]), 5).unwrap());
    let all = left(
        &live,
        &open,
        vec![
            stays(a, Fact::Field(31), Why::Changed(Some(soul))),
            stays(a, Fact::There, Why::Holds(b)),
        ],
    );
    println!("{}", all.words);
    let begins = format!(
        "nothing is taken back; what was changed since stays: the place {}'s wind up (by someone); the place {} (it holds the ",
        show(a),
        show(a)
    );
    assert!(all.words.starts_with(&begins), "{}", all.words);
    assert!(all.words.contains(&show(b)));
    assert!(
        all.words
            .ends_with("; next: change by hand what should be otherwise")
    );
    assert_eq!(all.left, [name(CHANGED)]);
    let facts: Vec<_> = (all.stays.iter())
        .map(|s| (s.thing, s.fact.as_str(), s.field, s.why.as_str(), s.other))
        .collect();
    // Nobody may be told of a Soul whose body the world does not show.
    let want = [
        (a, "field", Some(31), "changed", None),
        (a, "there", None, "holds", Some(b)),
    ];
    assert_eq!(facts, want);
}

/// What is in a closed container is not named, nor who was at it.
#[test]
fn i10401_nothing_hidden_is_named() {
    let (live, on) = world();
    let [a, b] = [on[0], on[1]];
    let holds = left(
        &live,
        &|_, id| id == b,
        vec![stays(a, Fact::There, Why::Holds(b))],
    );
    assert!(
        holds.words.contains("somebody put something"),
        "{}",
        holds.words
    );
    assert!(!holds.words.contains(&show(b)) && holds.stays[0].other.is_none());
    let changed = |hidden: Hidden<'_>| {
        let by = Some(Actor::World);
        left(&live, hidden, vec![stays(a, Fact::Place, Why::Changed(by))])
    };
    let [seen, not] = [changed(&|_, _| false), changed(&|_, _| true)];
    assert!(
        seen.words.contains("'s place (by the world); next: "),
        "{}",
        seen.words
    );
    assert!(not.words.contains("'s place; next: "), "{}", not.words);
}

/// Many are counted: the words name three and stay within what an answer takes, and the facts are cut too.
#[test]
fn i10401_many_that_were_left_are_counted() {
    let (live, on) = world();
    let open = |_: &Tree, _: Id| false;
    let many = (0..100).map(|k| stays(on[0], Fact::Field(200 + k), Why::Changed(None)));
    let all = left(&live, &open, many.collect());
    assert!(all.words.contains(" stays (100): "), "{}", all.words);
    assert!(all.words.len() <= replica::intents::DETAIL_MOST);
    assert_eq!(all.stays.len(), STAYED_MOST);
}

/// #10422: what has no undo is said apart from what was changed since, and what was in motion is back at rest.
#[test]
fn i10422_what_has_no_undo_and_what_was_in_motion_are_said_too() {
    let (live, on) = world();
    let [a, b] = [on[0], on[1]];
    let open = |_: &Tree, _: Id| false;
    let both = vec![
        stays(a, Fact::Field(199), Why::Never),
        stays(a, Fact::Field(31), Why::Changed(None)),
    ];
    let all = left(&live, &open, both);
    println!("{}", all.words);
    let a_is = format!("the place {}", show(a));
    let says = format!(
        "nothing is taken back; what was changed since stays: {a_is}'s wind up; what has no undo stays: {a_is}'s \
         field 199; next: change by hand what should be otherwise"
    );
    assert_eq!(all.words, says);
    assert_eq!(all.left, [name(CHANGED), name(NO_UNDO)]);
    let whys: Vec<_> = all.stays.iter().map(|s| s.why.as_str()).collect();
    assert_eq!(whys, ["no-undo", "changed"]);

    let r = Reversed {
        part: crate::undo::part_on(&live, Vec::new()).unwrap().into(),
        reverses: 0,
        weather_stays: false,
        stays: Vec::new(),
        beside: Default::default(),
        stopped: vec![b],
    };
    let entries = parse(ENTRIES).unwrap();
    let all = said(live.tree(), &entries, &open, &r, false).expect("it says so");
    println!("{}", all.words);
    assert!(all.words.contains(&show(b)));
    assert!(
        all.words
            .ends_with(" was in motion and is back at rest, where it was")
    );
    assert_eq!(all.left, [name(AT_REST)]);
    let fact = &all.stays[0];
    let fact = (fact.thing, fact.fact.as_str(), fact.why.as_str());
    assert_eq!(fact, (b, "place", "stopped"));
}
