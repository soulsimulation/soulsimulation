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
        unshown: BTreeSet::new(),
        made: Made::default(),
        stands: false,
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

/// Whose edit it was is said when it was another side's than the asker's, with how long ago; else nothing is.
#[test]
fn an_edit_of_the_other_side_is_said_to_be_so() {
    let id = |n: u64| Id::new(Scope([9; 16]), n).unwrap();
    let (creator, before) = (id(1), id(2));
    let [operator, second] = [3, 4].map(|n| id(replica::operator::OPERATORS + n));
    let minute = 60_000_000;
    let told = |by: Id, asker: Id, ago: i64| {
        let made = Made {
            by: Some(by),
            at: 7,
        };
        whose(&made, Actor::Creator(asker), 7 + ago)
    };
    let (n, words) = told(operator, creator, 12 * minute).expect("said");
    assert_eq!(n, OPERATORS_EDIT);
    assert_eq!(
        words,
        "an operator of this site made that edit, 12 minutes before"
    );
    let (_, words) = told(operator, creator, 59_999_999).expect("said");
    assert!(words.ends_with("less than a minute before"), "{words}");
    let (_, words) = told(operator, second, 90 * minute).expect("another operator's");
    assert!(words.ends_with("1 hour before"), "{words}");
    let (n, words) = told(creator, operator, 72 * 60 * minute).expect("said");
    assert_eq!(n, CREATORS_EDIT);
    assert_eq!(words, "this world's creator made that edit, 3 days before");
    for (by, asker) in [(creator, creator), (before, creator), (operator, operator)] {
        assert_eq!(told(by, asker, minute), None);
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
    // The thing itself is counted and not named, nor told as a fact; what goes with it keeps silent on it.
    let changed = |hidden: Hidden<'_>| {
        let by = Some(Actor::World);
        let all = vec![
            stays(a, Fact::Place, Why::Changed(by)),
            stays(b, Fact::There, Why::With(a)),
        ];
        left(&live, hidden, all)
    };
    let seen = changed(&|_, _| false);
    let place = format!("{}'s place (by the world); ", show(a));
    assert!(seen.words.contains(&place), "{}", seen.words);
    assert_eq!((seen.stays.len(), seen.stays[1].other), (2, Some(a)));
    let not = changed(&|_, id| id == a);
    let want = "(it goes with something that stays); one that is not for everyone; next: ";
    assert!(not.words.contains(want), "{}", not.words);
    assert!(!not.words.contains(&show(a)), "{}", not.words);
    assert_eq!((not.stays.len(), not.stays[0].other), (1, None));
    let none = changed(&|_, _| true);
    assert!(
        none.words.ends_with("stays: 2 that are not for everyone"),
        "{}",
        none.words
    );
    assert_eq!((none.stays.len(), none.left.len()), (0, 1));
}

/// One that is gone by now is told of as it was when the edit was made.
#[test]
fn i10401_what_is_gone_is_told_of_as_it_was() {
    let (live, on) = world();
    let gone = Id::new(Scope([0x66; 16]), 9).unwrap();
    let part = crate::undo::part_on(&live, Vec::new()).expect("a part");
    let mut r = Reversed {
        part: part.into(),
        reverses: 0,
        weather_stays: false,
        stays: vec![
            stays(gone, Fact::There, Why::Gone),
            stays(on[0], Fact::There, Why::With(gone)),
        ],
        beside: Default::default(),
        stopped: Vec::new(),
        unshown: BTreeSet::new(),
        made: Made::default(),
        stands: false,
    };
    let open = |_: &Tree, _: Id| false;
    let says = |r: &Reversed| said(live.tree(), &parse(ENTRIES).unwrap(), &open, r, false).unwrap();
    assert!(says(&r).words.contains(&show(gone)));
    r.unshown.insert(gone);
    let not = says(&r);
    assert!(!not.words.contains(&show(gone)), "{}", not.words);
    assert_eq!((not.stays.len(), not.stays[0].other), (1, None));
}

/// What went behind another on its line, which has gone on: whether it stays or is back, and what to do.
#[test]
fn i10401_what_went_behind_another_is_said_with_what_to_do() {
    let (live, on) = world();
    let [a, first] = [on[0], on[1]];
    let open = |_: &Tree, _: Id| false;
    let says = |fact| left(&live, &open, vec![stays(a, fact, Why::GoneOn(first))]);
    let [stood, back] = [says(Fact::Place), says(Fact::There)];
    println!("{}\n{}", stood.words, back.words);
    let begins = format!(
        "nothing is taken back; the place {} stays where it is: the ",
        show(a)
    );
    assert!(stood.words.starts_with(&begins), "{}", stood.words);
    let begins = format!("the place {} is back by itself: the ", show(a));
    assert!(back.words.starts_with(&begins), "{}", back.words);
    let stops = ", and stops before it when it comes round";
    for (said, fact, more) in [(stood, "place", ""), (back, "there", stops)] {
        let ends = format!(
            "{} it went behind has gone on{more}; next: put it behind the other at a stop",
            show(first)
        );
        assert!(said.words.ends_with(&ends), "{}", said.words);
        assert_eq!(said.left, [name(GONE_ON)]);
        let s = &said.stays[0];
        assert_eq!(
            (s.fact.as_str(), s.why.as_str(), s.other),
            (fact, "gone-on", Some(first))
        );
    }
    // One whose first is gone altogether waits for no one.
    let no_more = Id::new(Scope([0x77; 16]), 5).unwrap();
    let gone = vec![stays(a, Fact::There, Why::GoneOn(no_more))];
    let gone = left(&live, &open, gone).words;
    let ends =
        "is back by itself: what it went behind is gone; next: put it behind another at a stop";
    assert!(gone.ends_with(ends), "{gone}");
    // One that goes behind the same one again was not left by it.
    let again = says_behind(&live, a, first);
    assert_eq!(again.left, [name(CHANGED)]);
    let ends = format!(
        "{} again); next: change by hand what should be otherwise",
        show(first)
    );
    assert!(again.words.ends_with(&ends), "{}", again.words);
    let s = &again.stays[0];
    assert_eq!((s.why.as_str(), s.other), ("behind", Some(first)));
}

fn says_behind(live: &Replica, thing: Id, first: Id) -> Said {
    let open = |_: &Tree, _: Id| false;
    let behind = stays(thing, Fact::Place, Why::Behind(first));
    left(live, &open, vec![behind])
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

/// What stands beside its place is named with what stands there; where that is not for everyone it is counted alone, and
/// where the other is not, it is something.
#[test]
fn i10415_what_stands_beside_its_place_is_named_unless_it_is_not_for_everyone() {
    use replica::pose::Vec3;
    let (live, on) = world();
    let [a, b, by] = [on[0], on[1], on[2]];
    let (from, at) = (Vec3::ZERO, Vec3::new(2_000_000, 0, 0));
    let part = crate::undo::part_on(&live, Vec::new()).expect("a part");
    let r = Reversed {
        part: part.into(),
        reverses: 0,
        weather_stays: false,
        stays: Vec::new(),
        stopped: Vec::new(),
        beside: [a, b].map(|id| (id, Aside { from, at, by })).into(),
        unshown: BTreeSet::new(),
        made: Made::default(),
        stands: false,
    };
    let entries = parse(ENTRIES).unwrap();
    let says = |hidden: Hidden<'_>| said(live.tree(), &entries, hidden, &r, false).unwrap();
    let first = a.min(b);
    let open = says(&|_, _| false);
    assert!(
        open.words.contains("is 2.0 m beside its place"),
        "{}",
        open.words
    );
    assert!(open.words.contains(&show(first)) && open.words.contains("(and 1 more"));
    assert_eq!((open.stays.len(), open.stays[0].other), (2, Some(by)));
    let one = says(&|_, id| id == first || id == by);
    assert!(!one.words.contains(&show(first)) && !one.words.contains(&show(by)));
    assert!(one.words.contains(&show(a.max(b))), "{}", one.words);
    assert_eq!((one.stays.len(), one.stays[0].other), (1, None));
    let none = says(&|_, _| true);
    let all = "2 that are not for everyone stand beside their places";
    assert_eq!((none.words.as_str(), none.stays.len()), (all, 0));
}

/// Where it stands is said in the frame of what it is in, with its height where that is another. What has no other spot
/// is named with what stands there, and stays or is not back.
#[test]
fn i10415_where_it_stands_and_what_stays_are_said() {
    use replica::pose::Vec3;
    let (live, on) = world();
    let [a, b, by] = [on[0], on[1], on[2]];
    let open = |_: &Tree, _: Id| false;
    let entries = parse(ENTRIES).unwrap();
    let tree = live.tree();
    let (it, other) = (the(tree, a, None), the(tree, by, None));
    let on = tree.node(tree.handle(a).unwrap()).unwrap().parent();
    let frame = the(tree, on.unwrap(), None);
    for (up, height) in [
        (-200_000, " and 0.20 m lower"),
        (5_000, ""),
        (50_000, " and 0.05 m higher"),
    ] {
        let from = Vec3::new(1_000_000, 100_000, 0);
        let at = Vec3::new(2_500_000, 100_000 + up, -30_000);
        let r = Reversed {
            part: crate::undo::part_on(&live, Vec::new()).unwrap().into(),
            reverses: 0,
            weather_stays: false,
            stays: Vec::new(),
            stopped: Vec::new(),
            beside: [(a, Aside { from, at, by })].into(),
            unshown: BTreeSet::new(),
            made: Made::default(),
            stands: false,
        };
        let all = said(tree, &entries, &open, &r, false).unwrap();
        println!("{}", all.words);
        let says = format!(
            "{it} is 1.5 m beside its place{height}, at (2.50, -0.03) in the frame of {frame}: {other} stands there by now"
        );
        assert_eq!(all.words, says);
        assert_eq!(
            (all.left, all.stays[0].why.as_str()),
            (vec![name(BESIDE)], "beside")
        );
    }

    let both = || {
        vec![
            stays(a, Fact::Place, Why::Taken(Some(by))),
            stays(b, Fact::There, Why::Taken(None)),
        ]
    };
    let all = left(&live, &open, both());
    println!("{}", all.words);
    let [it, gone] = [a, b].map(|id| the(tree, id, Some(&name("eden:place@1"))));
    let says = format!(
        "nothing is taken back; what was changed since stays: {it}'s place ({other} stands there by now); {gone} (not \
         back: too much stands there by now); next: change by hand what should be otherwise"
    );
    assert_eq!((all.words, all.left), (says, vec![name(CHANGED)]));
    let whys: Vec<_> = (all.stays.iter())
        .map(|s| (s.why.as_str(), s.other))
        .collect();
    assert_eq!(whys, [("taken", Some(by)), ("taken", None)]);
    let solids = Fact::Field(replica::select::F_SOLIDS);
    let shape = left(&live, &open, vec![stays(a, solids, Why::Taken(Some(by)))]);
    let says = format!("{it}'s shape ({other} stands there by now)");
    assert!(shape.words.contains(&says), "{}", shape.words);
    let unseen = left(&live, &|_, id| id == by, both());
    assert!(
        unseen.words.contains("(something stands there by now)"),
        "{}",
        unseen.words
    );
    assert_eq!(unseen.stays[0].other, None);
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
    // What another side's newer edit holds is still the asker's next one: the words say how to go past it.
    let held = vec![stays(a, Fact::Field(31), Why::Edited)];
    let mut held = Reversed {
        part: crate::undo::part_on(&live, Vec::new())
            .expect("a part")
            .into(),
        reverses: 0,
        weather_stays: false,
        stays: held,
        beside: Default::default(),
        stopped: Vec::new(),
        unshown: BTreeSet::new(),
        made: Made::default(),
        stands: true,
    };
    let boot = parse(ENTRIES).unwrap();
    for (redo, next) in [(false, STILL_STANDS), (true, STILL_UNDONE)] {
        let told = said(live.tree(), &boot, &open, &held, redo).expect("it stays");
        assert!(
            told.words.ends_with(&format!("{a_is}'s wind up{next}")),
            "{}",
            told.words
        );
        assert_eq!(told.stays[0].why, name("changed"));
    }
    held.stands = false;
    let told = said(live.tree(), &boot, &open, &held, false).expect("it stays");
    assert!(
        told.words
            .ends_with("next: change by hand what should be otherwise")
    );
    // One that is not for everyone is counted with its kind of reason.
    let never = vec![stays(a, Fact::Field(199), Why::Never)];
    let none = left(&live, &|_, _| true, never);
    let counted = "what has no undo stays: one that is not for everyone";
    assert!(none.words.contains(counted), "{}", none.words);
    assert_eq!((none.left, none.stays.len()), (vec![name(NO_UNDO)], 0));

    let r = Reversed {
        part: crate::undo::part_on(&live, Vec::new()).unwrap().into(),
        reverses: 0,
        weather_stays: false,
        stays: Vec::new(),
        beside: Default::default(),
        stopped: vec![b],
        unshown: BTreeSet::new(),
        made: Made::default(),
        stands: false,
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
