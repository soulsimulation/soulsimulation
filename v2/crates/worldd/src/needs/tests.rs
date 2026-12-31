use super::*;
use crate::closed::Closed;

/// A refusal's words alone ([`super::words`]).
fn words(need: Option<&Value>, reason: &str, verdict: &Value, asked: &Asked) -> String {
    super::words(need, reason, verdict, asked).0.words()
}

/// #8867: a hand on a crew's load reads as full but holds nothing of the actor's own. A form of the load that only
/// its holder may start (`who: holder`) is not the actor's, and a need of a free hand is not met; a thing the actor
/// does hold, in hand or as a two-handed thing's second hand, is still read as its own.
#[test]
fn i8867_a_hand_on_a_load_holds_nothing_of_the_actors() {
    let scope = replica::ids::Scope([0x86; 16]);
    let id = |n| Id::new(scope, n).unwrap();
    let (actor, load, crate_) = (id(1), id(2), id(3));
    use sim::slots::hands::Hand;
    let hand = |slot| Hand {
        resource: replica::encode::Name::new(&format!("test:hand-{slot}")).unwrap(),
        slot,
    };
    let all = [hand(1), hand(2)];
    let p = |s: &str| replica::rules::json::parse(s).unwrap();
    let kinds = p(r#"{"test:plank": {"kind": "test:plank", "forms": {
            "spin": {"who": "holder", "starts": "act", "needs": [{"need": "hand", "free": true}], "steps": []}}}}"#);
    // Both hands on the load; one on the load and one free; a two-handed thing held, no load.
    // What the hands' slots hold, the hands free, the two-handed things held, and how the hands read.
    type Row<'a> = (&'a [Option<Id>], &'a [Hand], &'a [Id], [Value; 2]);
    let rows: [Row; 3] = [
        (&[None, None], &[], &[], [load_in_hand(), load_in_hand()]),
        (
            &[None, None],
            &[hand(1)],
            &[],
            [Value::Null, load_in_hand()],
        ),
        (
            &[Some(crate_), None],
            &[],
            &[crate_],
            [Value::Str(key(crate_)), Value::Str(key(crate_))],
        ),
    ];
    for (held, free, two, want) in rows {
        let hands = hands_read(&all, held, free, two);
        let read: Vec<Value> = hands.iter().map(|(_, v)| v.clone()).collect();
        assert_eq!(read, want, "{held:?} {free:?}");
        assert!(
            !read.contains(&Value::Str(key(load))),
            "the load is never the actor's: {read:?}"
        );
        let state = Value::object([
            ("actor", Value::Str(key(actor))),
            (
                "nodes",
                Value::Obj(vec![
                    (
                        key(actor),
                        Value::object([
                            ("kind", Value::s("souls:body")),
                            ("hands", Value::Obj(hands)),
                        ]),
                    ),
                    (key(load), Value::object([("kind", Value::s("test:plank"))])),
                ]),
            ),
        ]);
        let act = Value::object([("this", Value::Str(key(load))), ("form", Value::s("spin"))]);
        let may = replica::who_may::who_may_parts(
            Some(&kinds),
            Some(&act),
            Some(&state),
            Some(&Value::s("world")),
        );
        println!(
            "#8867 {read:?}: who may spin the load: {:?}",
            may.get("verdict")
        );
        assert_eq!(
            may.get("verdict").and_then(Value::str),
            Some("no"),
            "a hand on the load is not its holder's: {read:?}"
        );
    }
}

/// #8935: a thing that borrows a two-handed entry (field 27) is two-handed in the actor's hands, as its record
/// reads it, though its own kind's entry says nothing; one of its own two-handed kind is too, and one that borrows
/// a one-handed entry is not, whatever its own kind's entry says.
#[test]
fn i8935_a_borrowed_entry_says_the_hands() {
    let kinds = replica::world_model::parse_kinds(
        r#"
{1: "test:ground", 2: "place", 11: ["thing"]}
{1: "test:crate", 2: "thing"}
{1: "test:box", 2: "thing"}
{1: "test:mug", 2: "thing"}
"#,
    )
    .expect("the kinds");
    let world = r#"{1: [], 2: {}, 3: [
            {1: 1, 2: "test:ground"},
            {1: 2, 2: "test:box", 3: 1, 6: {27: "test:crate"}},
            {1: 3, 2: "test:crate", 3: 1},
            {1: 4, 2: "test:crate", 3: 1, 6: {27: "test:mug"}},
            {1: 5, 2: "test:box", 3: 1}
        ], 4: []}"#;
    let draft = replica::world_model::parse_world(&kinds, world).expect("the world");
    let (tree, _) = Tree::load(&draft).expect("loads");
    let entries = replica::rules::json::parse(
        r#"{"test:crate": {"kind": "test:crate", "motion": {"how": "two_hands"}},
                "test:box": {"kind": "test:box"},
                "test:mug": {"kind": "test:mug", "motion": {"how": "one_hand"}}}"#,
    )
    .expect("the entries");
    let id = |n| Id::new(replica::ids::FIXTURE_SCOPE_A, n).unwrap();
    for (n, what, want) in [
        (2, "a box borrowing the crate's entry", true),
        (3, "a crate", true),
        (4, "a crate borrowing the mug's entry", false),
        (5, "a box", false),
    ] {
        assert_eq!(two_handed(&tree, &[], &entries, id(n)), want, "{what}");
    }
}

/// #9480: ids, names and numbers are told; anything else leaves no step.
#[test]
fn i9480_a_step_names_only_what_the_act_was_decided_with() {
    let id = |n| Id::new(replica::ids::Scope([0x94; 16]), n).unwrap();
    let of = |args: Vec<(&str, Value, bool)>| ActNow {
        form: "brush".into(),
        this: Value::Str(key(id(1))),
        args: args
            .into_iter()
            .map(|(k, v, thing)| (k.to_owned(), v, thing))
            .collect(),
    };
    let thing = |n| Value::Str(key(id(n)));
    let step = of(vec![
        ("with", thing(2), true),
        ("way", Value::s("along"), false),
    ]);
    let (this, step) = step.sent(&[id(1), id(2)]).expect("both are named");
    assert_eq!(this, id(1));
    assert_eq!(step.ids().collect::<Vec<_>>(), [id(1), id(2)]);
    // A thing, or the thing it is done on, the act was not decided with; a choice that is no name; a yes or no.
    for (args, named) in [
        (vec![("with", thing(3), true)], vec![id(1), id(2)]),
        (vec![], vec![id(2)]),
        (vec![("way", Value::s("two words"), false)], vec![id(1)]),
        (vec![("way", Value::Bool(true), false)], vec![id(1)]),
    ] {
        assert!(of(args).sent(&named).is_none());
    }
}

/// #9480: a need of a field kept from others, met or not, leaves the same answer: no step, so its absence says
/// nothing of the field. The same need of a field that is everyone's gives the step when it is met.
#[test]
fn i9480_a_step_says_nothing_of_a_field_kept_from_the_asker() {
    let p = |t: &str| replica::rules::json::parse(t).unwrap();
    let steps = |audience: &str, secret: bool| {
        let entry = p(&format!(
            r#"{{ "format": "souls-entry/1", "kind": "test:chest", "owner": "thing",
                "state": {{ "shut": {{ "n": 28, "type": "bool", "default": true, "audience": {{ "rule": "everyone" }} }},
                  "secret": {{ "n": 29, "type": "bool", "default": false, "audience": {{ "rule": "{audience}" }} }} }},
                "forms": {{ "open": {{ "who": "anyone", "starts": "act",
                  "needs": [{{ "need": "state", "field": "secret", "is": true }}], "steps": [], "effects": [] }} }} }}"#
        ));
        let kinds = Value::object([("test:chest", entry.clone())]);
        let act = p(r#"{"this": "c1", "form": "look", "args": {}}"#);
        let state = p(&format!(
            r#"{{"actor": "b1", "now_us": 0, "moves": {{}}, "nodes": {{ "b1": {{"hands": {{"left": null, "right": null}}}},
                  "c1": {{"kind": "test:chest", "fields": {{"secret": {secret}}}}} }} }}"#
        ));
        let asked = Asked {
            entry: &entry,
            act: &act,
            state: &state,
            kinds: [&kinds, &kinds, &Value::Null],
            holder: None,
            hidden: &Hidden::new(),
            filling: None,
            raised: None,
        };
        asked.act_now("open", &Value::s("c1"), Vec::new()).is_some()
    };
    assert_eq!([true, false].map(|s| steps("everyone", s)), [true, false]);
    assert_eq!([true, false].map(|s| steps("owner", s)), [false, false]);
}

/// #9480: a step whose own need counts over the thing's siblings (`most_per`) is told only where the input states
/// them: unstated, the rules count this thing alone and find room the world does not.
#[test]
fn i9480_a_step_that_counts_siblings_is_told_only_where_they_are_stated() {
    let p = |t: &str| replica::rules::json::parse(t).unwrap();
    let entry = p(
        r#"{ "format": "souls-entry/1", "kind": "test:note", "owner": "thing",
            "links": { "author": { "n": 1, "from": "soul", "most": 1, "most_per": 1, "per": "parent",
              "audience": { "rule": "everyone" } } },
            "forms": { "pin": { "who": "anyone", "starts": "act",
              "needs": [{ "need": "most_per", "link": "author" }], "steps": [], "effects": [] } } }"#,
    );
    let kinds = Value::object([("test:note", entry.clone())]);
    let act = p(r#"{"this": "n1", "form": "look", "args": {}}"#);
    let step = |board: &str, other: &str| {
        let state = p(&format!(
            r#"{{"actor": "b1", "now_us": 0, "moves": {{}}, "nodes": {{ "b1": {{"hands": {{"left": null}}}}{board},
                  "n1": {{"kind": "test:note", "links": {{"author": []}}}},
                  "n2": {{"kind": "test:note", "links": {{"author": [{other}]}}}} }} }}"#
        ));
        let asked = Asked {
            entry: &entry,
            act: &act,
            state: &state,
            kinds: [&kinds, &kinds, &Value::Null],
            holder: None,
            hidden: &Hidden::new(),
            filling: None,
            raised: None,
        };
        asked.act_now("pin", &Value::s("n1"), Vec::new()).is_some()
    };
    let board = r#", "parent of n1": {"children": ["n1", "n2"]}"#;
    assert!(step(board, ""), "none has one yet");
    assert!(!step(board, r#""b1""#), "the actor has its one");
    assert!(!step("", r#""b1""#), "the siblings are not stated");
    assert!(!step("", ""), "nor is it guessed when there is room");
}

/// #8935: a need of every hand empty refused while a hand is on a crew's load names the way out, leaving the
/// crew, as a need of a free hand does (#8867), never a put; a body on no load, or another refusal, keeps R2's.
#[test]
fn i8935_hands_on_a_load_are_freed_by_leaving_the_crew() {
    let id = |n| Id::new(replica::ids::Scope([0x89; 16]), n).unwrap();
    let on = sim::slots::hands::OnLoad {
        activity: id(1),
        load: id(2),
        hands: 1,
    };
    for name in ["no_free_hand", "hand_not_empty"] {
        let said = left_by_the_crew(name, id(3), Some(on)).map(|r| r.detail);
        println!("#8935 {name}: {said:?}");
        let said = said.unwrap_or_else(|| panic!("{name}: the crew's way out"));
        assert!(
            said.contains("activity:leave") && !said.contains("put"),
            "{name}: {said}"
        );
        assert!(
            left_by_the_crew(name, id(3), None).is_none(),
            "{name}, no load"
        );
    }
    assert!(left_by_the_crew("not_held", id(3), Some(on)).is_none());
}

/// #7616: a state need read through a link names the link by the entry's kind, so a thing of another namespace
/// that borrows the entry finds the links the entry's forms made.
#[test]
fn a_link_is_named_by_the_entrys_kind() {
    let entry = replica::rules::json::parse(r#"{"kind": "lib:board"}"#).unwrap();
    assert_eq!(link_kind(&entry, "own:stand@2"), "lib:board");
    assert_eq!(
        replica::audience::link_type(link_kind(&entry, "own:stand@2"), "white"),
        replica::audience::link_type("lib:board", "white")
    );
    let none = replica::rules::json::parse("{}").unwrap();
    assert_eq!(link_kind(&none, "own:stand@2"), "own:stand");
}

/// [`words`] for a verdict as it was recorded; `input` its `{act, state}`, where the words read them.
fn say(
    need: Option<&Value>,
    reason: &str,
    verdict: &Value,
    entry: &Value,
    input: &Value,
) -> String {
    let none = Value::Null;
    let asked = Asked {
        entry,
        act: input.get("act").unwrap_or(&none),
        state: input.get("state").unwrap_or(&none),
        kinds: [&none, &none, &none],
        holder: None,
        hidden: &Hidden::new(),
        filling: None,
        raised: None,
    };
    words(need, reason, verdict, &asked)
}

/// A refusal's words about a field kept from the asker say what is wanted of it and never a value: what it is, what
/// several come to, what it has or has room for, the amount as cut down to it, what the world will make of it,
/// and what it will be when a form of the world is refused. For an asker the field is told to, the verdict is the
/// one it was, so its words are the same bytes.
#[test]
fn a_refusal_says_no_value_of_a_field_kept_from_the_asker() {
    let p = |s: &str| replica::rules::json::parse(s).unwrap();
    let other = "0123456789abcdef0123456789abcdef:7";
    let cases = [
        (
            r#"{"need": "state", "field": "count", "at_least": 3}"#,
            r#"{"reason": "field_differs", "detail": {"field": "count", "found": 41, "wanted": {"at_least": 3}}}"#.to_owned(),
            "its count must be at least 3",
        ),
        (
            r#"{"need": "state", "field": "count", "is": 41}"#,
            r#"{"reason": "field_differs", "detail": {"field": "count", "found": 41, "wanted": {"is": 41}, "already": true}}"#.to_owned(),
            "its count must be 41",
        ),
        (
            r#"{"need": "state", "field": "count", "at_most": 3, "link": "home"}"#,
            r#"{"reason": "field_differs", "detail": {"field": "count", "found": 41, "wanted": {"at_most": 3}}}"#.to_owned(),
            "its home's count must be at most 3",
        ),
        (
            r#"{"need": "state", "field": "count", "at_most": 3}"#,
            format!(r#"{{"reason": "field_differs", "detail": {{"node": "{other}", "field": "count", "found": 41, "wanted": {{"at_most": 3}}}}}}"#),
            "01:7's count must be at most 3",
        ),
        (
            r#"{"need": "sum", "fields": ["count", "spare"], "at_least": 50}"#,
            r#"{"reason": "field_differs", "detail": {"fields": ["count", "spare"], "found": 41, "wanted": {"at_least": 50}, "after_moves": true}}"#.to_owned(),
            "its count and spare together must be at least 50",
        ),
        (
            r#"{"need": "any", "fields": ["count", "spare"], "not": 41}"#,
            r#"{"reason": "field_differs", "detail": {"fields": ["count", "spare"], "found": [41, 41], "wanted": {"not": 41}}}"#.to_owned(),
            "at least one of its count and spare must not be 41",
        ),
        (
            r#"{"need": "enough", "field": "count"}"#,
            format!(r#"{{"reason": "not_enough", "detail": {{"node": "{other}", "field": "count", "has": 41, "amount": 99}}}}"#),
            "01:7's count is not enough for this act",
        ),
        (
            r#"{"need": "room", "field": "count"}"#,
            format!(r#"{{"reason": "no_room", "detail": {{"node": "{other}", "field": "count", "room": 41, "amount": 41}}}}"#),
            "01:7's count has no room for what this act puts in",
        ),
    ];
    let input = p(r#"{"act": {"this": "0123456789abcdef0123456789abcdef:1"}}"#);
    for (need, verdict, kept_words) in &cases {
        let (need, verdict) = (p(need), p(verdict));
        let reason = verdict.get("reason").and_then(Value::str).unwrap();
        let far = need.get("link").map(|_| Some(unkey(other).unwrap()));
        // Told the field: the verdict it was.
        let told = kept_out(&verdict, far, &|_, _| false);
        assert_eq!(told.to_json(), verdict.to_json());
        // Not told it: no value, in the detail or in the words.
        let cut = kept_out(&verdict, far, &|_, field| field == "count");
        assert!(
            !cut.to_json().contains("41") || need.get("is").is_some() || need.get("not").is_some(),
            "{}",
            cut.to_json()
        );
        let left = cut.get("detail").and_then(Value::obj).unwrap();
        for (k, _) in left {
            assert!(k == "kept" || TOLD.contains(&k.as_str()), "{k}");
        }
        let w = say(Some(&need), reason, &cut, &p("{}"), &input);
        assert!(w.starts_with(kept_words), "{w}");
    }
    // The node the detail names is asked, the far end of the need's link, else the thing itself; one that cannot
    // be read is kept.
    let at = std::cell::RefCell::new(Vec::new());
    let note = |id: Option<Id>, _: &str| {
        at.borrow_mut().push(id);
        false
    };
    let far = unkey("fedcba9876543210fedcba9876543210:9").unwrap();
    kept_out(&p(&cases[0].1), None, &note);
    kept_out(&p(&cases[3].1), None, &note);
    kept_out(&p(&cases[0].1), Some(Some(far)), &note);
    assert_eq!(*at.borrow(), vec![None, unkey(other), Some(far)]);
    let unread = p(
        r#"{"reason": "field_differs", "detail": {"node": "nowhere", "field": "count", "found": 41, "wanted": {"is": 1}}}"#,
    );
    for cut in [
        kept_out(&unread, None, &|_, _| false),
        kept_out(&p(&cases[0].1), Some(None), &|_, _| false),
    ] {
        assert!(cut.get("detail").unwrap().get("found").is_none());
    }
    // Only what is listed is told: a key not known here is not.
    let later = p(
        r#"{"reason": "field_differs", "detail": {"field": "count", "wanted": {"at_least": 3}, "later": 41}}"#,
    );
    let cut = kept_out(&later, None, &|_, _| true);
    assert!(!cut.to_json().contains("41"), "{}", cut.to_json());
    // What the world will make of the field, and a form of the world that will be refused on the way.
    let changes = r#""changes": {"in_s": 2, "to": 41, "form": "fill", "stops": {"form": "sprout", "in_s": 60, "field": "water", "found": 41, "wanted": {"at_least": 50}}}"#;
    let verdict = p(&format!(
        r#"{{"reason": "field_differs", "detail": {{"field": "count", "found": 41, "wanted": {{"at_least": 50}}, {changes}}}}}"#
    ));
    let cut = kept_out(&verdict, None, &|_, field| field == "count");
    assert!(!cut.to_json().contains("41"), "{}", cut.to_json());
    let cut = kept_out(&verdict, None, &|_, field| field == "water");
    let c = cut.get("detail").unwrap().get("changes").unwrap();
    assert!(c.get("stops").unwrap().get("found").is_none());
    assert_eq!(
        c.get("to"),
        Some(&Value::Int(41)),
        "the field told is as it was"
    );
    // The form's field is asked of the node the need reads: the far end of its link.
    at.borrow_mut().clear();
    kept_out(&verdict, Some(Some(far)), &note);
    assert_eq!(*at.borrow(), vec![Some(far), Some(far)]);
    let cut = kept_out(&verdict, Some(None), &|_, _| false);
    assert!(!cut.to_json().contains("41"), "no far end: kept");
    assert_eq!(
        changes_said("count", c).unwrap().0,
        "; its count becomes 41 in 2 s, by the world's fill, which is not as needed; the world's sprout in 60 s \
         will be refused: its water must be at least 50 then"
    );
}

/// #8188: the refusals of the every-act sweep (#8123) that reached the agent as `need n (what) {json}`, each read
/// again from R2's verdict as it was recorded: words from the need, the kind's own words for it, and the next
/// step, never the index or the JSON.
#[test]
fn i8188_a_needs_refusal_is_in_say() {
    let p = |s: &str| replica::rules::json::parse(s).unwrap();
    let raw = |w: &str| w.contains("need ") || w.contains('{');
    // The piano's play_secondo by a Soul already its player: need 1, `unlinked` `player`, `end: actor`.
    let piano = p(r#"{"text": {"not_playing": "You are not playing it."}}"#);
    let need = p(r#"{"need": "unlinked", "link": "player", "end": "actor"}"#);
    let verdict = p(
        r#"{"verdict": "no", "reason": "already_linked", "need": 1, "detail": {"link": "player", "count": 1},
              "fix": {"form": "leave_secondo"}}"#,
    );
    let w = say(Some(&need), "already_linked", &verdict, &piano, &p("{}"));
    assert_eq!(w, "you are already its player; next: leave_secondo");
    // Its `secondo` taken by another: named by the short id the client resolves.
    let need = p(r#"{"need": "unlinked", "link": "secondo"}"#);
    let verdict = p(
        r#"{"verdict": "no", "reason": "already_linked", "need": 0, "detail": {"link": "secondo", "count": 1}}"#,
    );
    let ada = p(
        r#"{"act": {"this": "t1"}, "state": {"actor": "b1", "nodes": {"t1": {"links": {
              "secondo": ["a20123456789abcdef0123456789abcd:0"]}}}}}"#,
    );
    let w = say(Some(&need), "already_linked", &verdict, &piano, &ada);
    assert_eq!(w, "its secondo place is taken by a2:0");
    // The rain barrel's collect in no place: need 3, `state` `rain` through its `place` link, which ends nowhere.
    // Its `says` is about the rain's amount, so it is not said: the barrel is not waiting for rain.
    let barrel = p(
        r#"{"text": {"no_rain": "There is no collectable rain now; wait for authoritative rainy weather."}}"#,
    );
    let need = p(
        r#"{"need": "state", "link": "place", "field": "rain", "at_least": 101, "says": "no_rain"}"#,
    );
    let verdict = p(
        r#"{"verdict": "no", "reason": "not_linked", "need": 3, "detail": {"link": "place", "count": 0},
              "fix": null, "says": "no_rain"}"#,
    );
    let w = say(Some(&need), "not_linked", &verdict, &barrel, &p("{}"));
    assert_eq!(
        w,
        "it has no place in sight to read its rain from; next: choose another act"
    );
    assert!(!raw(&w));
    // The guitar's play_sad while it plays happy: need 2, `state` `music`.
    let need = p(r#"{"need": "state", "field": "music", "is": "silent"}"#);
    let verdict = p(r#"{"verdict": "no", "reason": "field_differs", "need": 2,
              "detail": {"field": "music", "found": "happy", "wanted": {"is": "silent"}},
              "fix": {"form": "stop"}}"#);
    let w = say(Some(&need), "field_differs", &verdict, &p("{}"), &p("{}"));
    assert_eq!(w, "its music is happy; it must be silent; next: stop");
    // #9085: the kind author's own words come first and may be long; cut to an answer's 240 bytes, the step stays.
    let guitar = p(&format!(
        r#"{{"text": {{"loud": "{}"}}}}"#,
        "The guitar is still ringing from the last song, and a sad one cannot start over it. "
            .repeat(4)
    ));
    let verdict = p(r#"{"verdict": "no", "reason": "field_differs", "need": 2,
              "detail": {"field": "music", "found": "happy", "wanted": {"is": "silent"}},
              "fix": {"form": "stop"}, "says": "loud"}"#);
    let w = say(Some(&need), "field_differs", &verdict, &guitar, &p("{}"));
    assert!(
        w.len() > replica::intents::DETAIL_MOST && w.ends_with("; next: stop"),
        "{w}"
    );
    let said = replica::intents::answer_detail(&w).unwrap();
    assert!(said.len() <= replica::intents::DETAIL_MOST, "{said}");
    assert!(
        said.starts_with("its music is happy; it must be silent: The guitar"),
        "{said}"
    );
    assert!(said.ends_with("…; next: stop"), "{said}");
    // An author's own words are said whole, and the step is the world's.
    let own = || Said {
        what: "it is wet".into(),
        own: Some("Wait; next: dry it".into()),
        ..Said::default()
    };
    let trip = "; its rain becomes 0 in 2 s, when its trip ends";
    let stop = Said {
        step: Some("stop".into()),
        ..own()
    };
    assert_eq!(
        with_wait(stop, trip, Some(2)).words(),
        "it is wet: Wait; next: dry it; its rain becomes 0 in 2 s, when its trip ends; next: stop, or wait 2 s, \
         then ask again"
    );
    let waits = with_wait(own(), trip, Some(2));
    assert_eq!(waits.own, own().own, "not split at its own words");
    assert_eq!(waits.step.as_deref(), Some("wait 2 s, then ask again"));
    // One whose need no longer holds as it lands says what to do next.
    let now = changed(
        told_in("field_differs", own(), None),
        "before you were done",
    );
    assert_eq!(
        now.refusal.detail,
        "it changed before you were done: it is wet: Wait; next: dry it; next: look at it again and ask for what \
         it offers now"
    );
    let parts = now.parts().expect("its words are its parts'");
    assert_eq!(parts.own, own().own);
    assert_eq!(parts.step.as_deref(), Some(LOOK_AGAIN));
    // A bass guitar not in hand (`held_by_actor`, an empty detail), and a yes-or-no field.
    let verdict = p(
        r#"{"verdict": "no", "reason": "not_held", "need": 0, "detail": {},
              "fix": {"step": "take", "thing": "0123456789abcdef0123456789abcdef:7"}}"#,
    );
    let need = p(r#"{"need": "held_by_actor"}"#);
    let w = say(Some(&need), "not_held", &verdict, &p("{}"), &p("{}"));
    assert_eq!(w, "it is not in your hand; next: pick_up 01:7");
    let need = p(r#"{"need": "state", "field": "covered", "is": false}"#);
    let verdict = p(r#"{"verdict": "no", "reason": "field_differs", "need": 1,
              "detail": {"field": "covered", "found": true, "wanted": {"is": false}}}"#);
    let w = say(Some(&need), "field_differs", &verdict, &p("{}"), &p("{}"));
    assert_eq!(w, "it is covered; it must not be");
    // A reason with no words of its own keeps its detail, as words.
    let verdict = p(r#"{"verdict": "no", "reason": "no_room", "need": 0,
              "detail": {"from": "0123456789abcdef0123456789abcdef:7", "room": 3}}"#);
    let w = say(
        Some(&p(r#"{"need": "room"}"#)),
        "no_room",
        &verdict,
        &p("{}"),
        &p("{}"),
    );
    assert_eq!(w, "no room: from 01:7, room 3");
    // A kind named by its exact id: what is not held, and the take that would hold it.
    let verdict = p(
        r#"{"verdict": "no", "reason": "not_holding_kind", "need": 0, "detail": {"kind": "lib:letter"},
              "fix": {"step": "take", "kind": "lib:letter"}}"#,
    );
    let need = p(r#"{"need": "hand", "holding": "lib:letter"}"#);
    let w = say(
        Some(&need),
        "not_holding_kind",
        &verdict,
        &p("{}"),
        &p("{}"),
    );
    assert_eq!(w, "you hold no lib:letter; next: pick_up lib:letter");
    // What the act would make so already holds (R2's `already`, #8183): said so, with nothing to do.
    let need = p(r#"{"need": "state", "field": "locked", "is": true}"#);
    let verdict = p(r#"{"verdict": "no", "reason": "field_differs", "need": 0,
              "detail": {"field": "locked", "found": false, "wanted": {"is": true}, "already": true}, "fix": null}"#);
    let w = say(Some(&need), "field_differs", &verdict, &p("{}"), &p("{}"));
    assert_eq!(w, "it is already not locked; nothing needs doing");
    let verdict = p(r#"{"verdict": "no", "reason": "field_differs", "need": 0,
              "detail": {"field": "condition", "found": "whole", "wanted": {"is": "torn"}, "already": true}}"#);
    let w = say(Some(&need), "field_differs", &verdict, &p("{}"), &p("{}"));
    assert_eq!(w, "its condition is already whole; nothing needs doing");
    let verdict = p(r#"{"verdict": "no", "reason": "field_differs", "need": 0,
              "detail": {"field": "page", "found": null, "wanted": {"not": null}, "already": true}}"#);
    let w = say(Some(&need), "field_differs", &verdict, &p("{}"), &p("{}"));
    assert_eq!(w, "its page is already empty; nothing needs doing");
}

/// #8531: a set is a way out too: one to a value (`to`), and one on the thing an argument names. With none of
/// these two things' acts, the act of another kind that takes such a thing; with none at all, another thing like
/// it, and the word that no act does only when the kinds are known and none may.
#[test]
fn i8531_a_set_to_a_value_or_on_an_argument_is_the_way() {
    let p = |s: &str| replica::rules::json::parse(s).unwrap();
    let (none, empty) = (Value::Null, Value::Obj(Vec::new()));
    let say_with = |entry: &Value, kinds: &Value, input: &Value, verdict: &Value| {
        let asked = Asked {
            entry,
            act: input.get("act").unwrap_or(&none),
            state: input.get("state").unwrap_or(&none),
            // the world's own kinds: none defined where its kinds are known, else not known either
            kinds: [
                kinds,
                kinds,
                if kinds.obj().is_some() { &empty } else { &none },
            ],
            holder: None,
            hidden: &Hidden::new(),
            filling: None,
            raised: None,
        };
        let reason = verdict
            .get("reason")
            .and_then(Value::str)
            .unwrap()
            .to_owned();
        words(None, &reason, verdict, &asked)
    };
    // A kettle whose own `fill` sets its water to 4, an absolute value: the refill; `pour_out` sets it to 0.
    let kettle = p(r#"{"forms": {
            "pour": {"starts": "act", "effects": [{"change": "transfer", "field": "water", "from": "this", "into": "this", "into_field": "spare", "amount": 1}]},
            "fill": {"starts": "act", "effects": [{"change": "set", "field": "water", "to": 4}]},
            "pour_out": {"starts": "act", "effects": [{"change": "set", "field": "water", "to": 0}]}}}"#);
    let input = p(
        r#"{"act": {"this": "k1", "form": "pour"}, "state": {"nodes": {"k1": {"kind": "t:kettle"}}}}"#,
    );
    let short = p(
        r#"{"reason": "not_enough", "detail": {"node": "k1", "field": "water", "has": 0, "amount": 1}}"#,
    );
    assert_eq!(
        say_with(&kettle, &none, &input, &short),
        "its water is 0; the act takes 1; next: fill"
    );
    let full = p(
        r#"{"reason": "no_room", "detail": {"node": "k1", "field": "water", "room": 0, "amount": 1}}"#,
    );
    assert_eq!(
        say_with(&kettle, &none, &input, &full),
        "its water has room for 0; the act puts in 1; next: pour_out"
    );
    // A tap whose `fill` sets the water of the vessel its argument names; the act given that vessel.
    let tap = p(r#"{"forms": {
            "rinse": {"starts": "act", "takes": {"vessel": {"type": "thing"}}, "effects": [{"change": "transfer", "field": "water", "from": {"arg": "vessel"}, "into": "this", "amount": 1}]},
            "fill": {"starts": "act", "takes": {"vessel": {"type": "thing"}}, "effects": [{"change": "set", "of": {"arg": "vessel"}, "field": "water", "by": 2}]}}}"#);
    let input = p(
        r#"{"act": {"this": "t1", "form": "rinse", "args": {"vessel": "v1"}},
            "state": {"nodes": {"t1": {"kind": "t:tap"}, "v1": {"kind": "t:jug"}}}}"#,
    );
    let short = p(
        r#"{"reason": "not_enough", "detail": {"node": "v1", "field": "water", "has": 0, "amount": 1}}"#,
    );
    assert_eq!(
        say_with(&tap, &none, &input, &short),
        "v1's water is 0; the act takes 1; next: fill"
    );
    // Nothing of these two things refills it, and the world's kinds are not known: another like it is the way,
    // with no claim that no act does.
    let dry = p(r#"{"forms": {"rinse": {"starts": "act", "effects": []}}}"#);
    let w = say_with(&dry, &none, &input, &short);
    assert_eq!(
        w,
        "v1's water is 0; the act takes 1; next: find another like v1 that has water left"
    );
    // Another kind's act that takes a jug by an argument refills it (a well's `draw`, the kinds it selects a list).
    let well = r#""t:well": {"forms": {"draw": {"starts": "act",
            "takes": {"into": {"type": "thing", "select": {"of": "things", "kind": ["t:jug"]}}},
            "effects": [{"change": "transfer", "field": "water", "from": "this", "into": {"arg": "into"}, "amount": 1}]}}}"#;
    let kinds = p(&format!(r#"{{"t:tap": {{"forms": {{}}}}, {well}}}"#));
    assert_eq!(
        say_with(&dry, &kinds, &input, &short),
        "v1's water is 0; the act takes 1; next: draw, an act of t:well (find one)"
    );
    // The kinds known and none of their acts refills a jug (the well's fills another kind): said, with the way on.
    let kinds = p(&format!(
        r#"{{"t:jug": {{"forms": {{}}}}, {}}}"#,
        well.replace("t:jug", "t:pail")
    ));
    assert_eq!(
        say_with(&dry, &kinds, &input, &short),
        "v1's water is 0; the act takes 1, and no act the world's kinds offer refills it; next: find another like v1 that has water left"
    );
    // A kind the world itself defines that refills a jug is searched with the rest (#7636): its act is the step.
    let own = p(&format!("{{{}}}", well.replace("t:well", "w:well")));
    let asked = Asked {
        entry: &dry,
        act: input.get("act").unwrap(),
        state: input.get("state").unwrap(),
        kinds: [&kinds, &kinds, &own],
        holder: None,
        hidden: &Hidden::new(),
        filling: None,
        raised: None,
    };
    assert_eq!(
        words(None, "not_enough", &short, &asked),
        "v1's water is 0; the act takes 1; next: draw, an act of w:well (find one)"
    );
    // Two revisions of one world kind under one plain name, only the newer with the act: it is judged too, so
    // its act is the step and nothing says that no act refills it, whichever order they are held in.
    let (old_rev, new_rev) = (p(r#"{"forms": {}}"#), own.get("w:well").unwrap().clone());
    for revs in [[&old_rev, &new_rev], [&new_rev, &old_rev]] {
        let own = Value::Obj(
            revs.iter()
                .map(|e| ("w:well".to_owned(), (*e).clone()))
                .collect(),
        );
        let asked = Asked {
            entry: &dry,
            act: input.get("act").unwrap(),
            state: input.get("state").unwrap(),
            kinds: [&kinds, &kinds, &own],
            holder: None,
            hidden: &Hidden::new(),
            filling: None,
            raised: None,
        };
        assert_eq!(
            words(None, "not_enough", &short, &asked),
            "v1's water is 0; the act takes 1; next: draw, an act of w:well (find one)"
        );
    }
    // The world's own kinds not read: no claim that none does.
    let asked = Asked {
        kinds: [&kinds, &kinds, &none],
        ..asked
    };
    assert_eq!(
        words(None, "not_enough", &short, &asked),
        "v1's water is 0; the act takes 1; next: find another like v1 that has water left"
    );
    let full = p(
        r#"{"reason": "no_room", "detail": {"node": "v1", "field": "water", "room": 0, "amount": 1}}"#,
    );
    assert_eq!(
        say_with(&dry, &kinds, &input, &full),
        "v1's water has room for 0; the act puts in 1, and no act the world's kinds offer empties it; next: find another like v1 with room for water"
    );
    // An act that may refill it in a way not judged (a rain barrel's rate, on a thing it takes of any kind): no
    // claim that none does.
    let kinds = p(
        r#"{"t:rain": {"forms": {"fall": {"starts": "timer", "takes": {"under": {"type": "thing"}},
            "effects": [{"change": "set", "of": {"arg": "under"}, "field": "water", "rate": 1}]}}}}"#,
    );
    assert_eq!(
        say_with(&dry, &kinds, &input, &short),
        "v1's water is 0; the act takes 1; next: find another like v1 that has water left"
    );
}

/// #8188: R2's own verdict on real kinds, said as the agent reads it (`says` of each case, its `about` the rule).
/// #9480: and each case whose words name a next step has it as a fact too (`step`), the same act the words name, or
/// says why there is none (`no_step`).
#[test]
fn i8188_real_verdicts_in_words() {
    let p = |s: &str| replica::rules::json::parse(s).unwrap();
    let kinds = Value::Obj(
        [
            include_str!("../../../../../content/kinds/field/angling_pool.json"),
            include_str!("../../../../../content/kinds/field/creel.json"),
            include_str!("../../../../../content/kinds/camp/camp_pillow.json"),
            include_str!("../../../../../content/kinds/camp/pillow_repair_kit.json"),
            include_str!("../../../../../content/kinds/food/marshmallow_fire.json"),
            include_str!("../../../../../content/kinds/food/marshmallow_skewer.json"),
            include_str!("../../../../../content/kinds/panel_drilling/camp_drill_press.json"),
            include_str!("../../../../../content/kinds/panel_drilling/drilling_panel.json"),
            include_str!("../../../../../content/kinds/food/tea_caddy.json"),
            include_str!("../../../../../content/kinds/games/chess_table.json"),
            include_str!("../../../../../content/kinds/games/card_table.json"),
            include_str!("../../../../../content/kinds/play/petanque_piste.json"),
            include_str!("../../../../../content/kinds/gathering/lecture.json"),
            include_str!("../../../../../content/kinds/kitchen/bread_loaf.json"),
            include_str!("../../../../../content/kinds/kitchen/pot.json"),
            include_str!("../../../../../content/kinds/land/sand_garden.json"),
            include_str!("../../../../../content/kinds/music/guitar.json"),
            include_str!("../../../../../content/kinds/puzzles/abacus.json"),
            include_str!("../../../../../content/kinds/rest/piano.json"),
            include_str!("../../../../../content/kinds/containers/field_gate.json"),
            include_str!("../../../../../content/kinds/seating/bench.json"),
            include_str!("../../../../../content/kinds/seating/sofa.json"),
            include_str!("../../../../../content/kinds/storage/provision_rack.json"),
            include_str!("../../../../../content/kinds/body/humanoid.json"),
            include_str!("../../../../../content/kinds/water/pitcher.json"),
            include_str!("../../../../../content/kinds/water/rain_collector.json"),
        ]
        .iter()
        .map(|e| p(e))
        .map(|e| (e.get("kind").and_then(Value::str).unwrap().to_owned(), e))
        .collect(),
    );
    let doc = p(include_str!("../../tests/fixtures/needs-refusals.json"));
    let mut wrong = Vec::new();
    for case in doc.get("cases").and_then(Value::arr).unwrap() {
        let (act, state) = (case.get("act").unwrap(), case.get("state").unwrap());
        let asker = p(r#"{"sees": "all"}"#);
        let verdict = decide_parts(Some(&kinds), Some(act), Some(state), Some(&asker));
        let kind = state
            .get("nodes")
            .and_then(|n| n.get(act.get("this")?.str()?)?.get("kind")?.str());
        let entry = kinds.get(kind.unwrap()).unwrap();
        let form = act.get("form").and_then(Value::str).unwrap();
        let needs = entry.get("forms").and_then(|f| f.get(form)?.get("needs"));
        let need = match verdict.get("need") {
            Some(Value::Int(i)) => needs
                .and_then(Value::arr)
                .and_then(|n| n.get(usize::try_from(*i).ok()?)),
            _ => None,
        };
        // #8761: a case's `hidden` lists the links the asker could not read by looking, as `[node, link]`.
        let hidden: Hidden = case
            .get("hidden")
            .and_then(Value::arr)
            .unwrap_or(&[])
            .iter()
            .filter_map(|l| {
                let l = l.arr()?;
                Some((l.first()?.str()?.to_owned(), l.get(1)?.str()?.to_owned()))
            })
            .collect();
        // The world always states the kind of the actor's body.
        let mut state = state.clone();
        let actor = state.get("actor").and_then(Value::str).unwrap().to_owned();
        if let Value::Obj(s) = &mut state
            && let Some((_, Value::Obj(nodes))) = s.iter_mut().find(|(k, _)| k == "nodes")
            && let Some((_, Value::Obj(me))) = nodes.iter_mut().find(|(k, _)| *k == actor)
            && !me.iter().any(|(k, _)| k == "kind")
        {
            me.push(("kind".into(), Value::s("eden:humanoid")));
        }
        let (parts, step) = super::words(
            need,
            verdict.get("reason").and_then(Value::str).unwrap_or(""),
            &verdict,
            &Asked {
                entry,
                act,
                state: &state,
                kinds: [&kinds, &kinds, &Value::Obj(Vec::new())],
                holder: case.get("holder").map(said),
                hidden: &hidden,
                filling: None,
                raised: None,
            },
        );
        let w = parts.words();
        let says = case.get("says").and_then(Value::str).unwrap();
        if w != says {
            let about = case.get("about").and_then(Value::str).unwrap();
            wrong.push(format!(
                "{about}\n  want {says}\n  got  {w}\n  {}",
                verdict.to_json()
            ));
        }
        let step = step.map(|s| {
            let mut args: Vec<_> = s.args.into_iter().map(|(k, v, _)| (k, v)).collect();
            args.sort_by(|a, b| a.0.cmp(&b.0));
            // What the words name last begins with the act the fact names.
            let named = w
                .rsplit_once("; next: ")
                .map(|(_, n)| n)
                .unwrap_or_default();
            assert_eq!(named.split([' ', ',']).next(), Some(s.form.as_str()), "{w}");
            let step = Value::object([
                ("act", Value::Str(s.form)),
                ("this", s.this),
                ("args", Value::Obj(args)),
            ]);
            step.to_json()
        });
        let want = case.get("step").map(Value::to_json);
        let listed = want.is_some() || case.get("no_step").is_some();
        if step != want || listed != w.contains("; next: ") {
            wrong.push(format!(
                "{w}\n  step {step:?}, want {want:?} (or a `no_step` that says why, where the words name one)"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Every entry this checkout ships, by its kind.
fn shipped() -> Value {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let (mut dirs, mut all) = (vec![root], Vec::new());
    while let Some(dir) = dirs.pop() {
        for f in std::fs::read_dir(&dir).expect("the entries") {
            let path = f.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|x| x == "json") {
                let text = std::fs::read_to_string(&path).unwrap();
                let e = replica::rules::json::parse(&text).expect("an entry");
                if let Some(kind) = e.get("kind").and_then(Value::str) {
                    all.push((kind.to_owned(), e.clone()));
                }
            }
        }
    }
    all.sort_by(|a, b| a.0.cmp(&b.0));
    Value::Obj(all)
}

/// A world of the thing `t1`, the body `b1` and what the thing's places hold, in which acts of the thing are asked
/// and the steps their refusals name are followed.
struct Stage<'a> {
    kinds: &'a Value,
    entry: &'a Value,
    kind: &'a str,
    fields: BTreeMap<String, Value>,
    links: BTreeMap<String, bool>,
    slots: BTreeMap<String, Vec<String>>,
    hands: [Option<String>; 2],
    /// The kind of each thing in a place or a hand.
    things: BTreeMap<String, String>,
}

impl Stage<'_> {
    fn form(&self, form: &str) -> &Value {
        self.entry.get("forms").unwrap().get(form).unwrap()
    }

    fn list(&self, form: &str, key: &str) -> &[Value] {
        self.form(form).get(key).and_then(Value::arr).unwrap_or(&[])
    }

    /// Sets the thing as the needs of `form` ask, its places aside.
    fn ready(&mut self, form: &str) {
        for n in self.list(form, "needs").to_vec() {
            let at = |k: &str| n.get(k).and_then(Value::str).map(str::to_owned);
            match (at("need").as_deref(), at("field"), at("link")) {
                (Some("state"), Some(field), None) => {
                    let v = ["is", "at_least", "at_most"].iter().find_map(|k| n.get(k));
                    if let Some(v) = v.filter(|v| v.get("arg").is_none()) {
                        self.fields.insert(field, v.clone());
                    }
                }
                (Some("linked"), _, Some(link)) => {
                    self.links.insert(link, true);
                }
                _ => {}
            }
        }
    }

    /// The refusal of `form` with `args` now: its reason, its words and the step they name as a fact. None when it is
    /// taken.
    fn ask(&self, form: &str, args: &Value) -> Option<(String, String, Option<ActNow>)> {
        let (reason, words, step, _) = self.ask_all(form, args)?;
        Some((reason, words, step))
    }

    /// [`Self::ask`], and the kind it says to look for (#10067).
    fn ask_all(
        &self,
        form: &str,
        args: &Value,
    ) -> Option<(String, String, Option<ActNow>, Option<String>)> {
        let id = |s: &String| Value::Str(s.clone());
        let held = |h: &Option<String>| h.as_ref().map_or(Value::Null, id);
        let obj = |o: Vec<(String, Value)>| Value::Obj(o);
        let ends = |on: &bool| Value::Arr(if *on { vec![Value::s("b1")] } else { vec![] });
        let slots = (self.slots.iter())
            .map(|(k, v)| (k.clone(), Value::Arr(v.iter().map(id).collect())))
            .collect();
        let links = self.links.iter().map(|(k, v)| (k.clone(), ends(v)));
        let fields = self.fields.iter().map(|(k, v)| (k.clone(), v.clone()));
        let me = Value::object([
            ("kind", Value::s("eden:humanoid")),
            (
                "hands",
                Value::object([
                    ("left", held(&self.hands[0])),
                    ("right", held(&self.hands[1])),
                ]),
            ),
        ]);
        let this = Value::object([
            ("kind", Value::s(self.kind)),
            ("fields", obj(fields.collect())),
            ("links", obj(links.collect())),
            ("slots", obj(slots)),
        ]);
        let mut nodes = vec![("b1".to_owned(), me), ("t1".to_owned(), this)];
        for (t, kind) in &self.things {
            nodes.push((t.clone(), Value::object([("kind", Value::s(kind))])));
        }
        let state = Value::object([
            ("actor", Value::s("b1")),
            ("nodes", obj(nodes)),
            ("now_us", Value::Int(0)),
        ]);
        let act = Value::object([
            ("this", Value::s("t1")),
            ("form", Value::s(form)),
            ("args", args.clone()),
        ]);
        // (the world walks the body into reach)
        let bound = decided_needs(self.entry, form).map_or(self.entry.clone(), |(e, _)| e);
        let mut kinds = self.kinds.obj().unwrap().to_vec();
        kinds.retain(|(k, _)| k != self.kind);
        kinds.push((self.kind.to_owned(), bound));
        let kinds = Value::Obj(kinds);
        let all = Value::object([("sees", Value::s("all"))]);
        let verdict = decide_parts(Some(&kinds), Some(&act), Some(&state), Some(&all));
        if verdict.get("verdict").and_then(Value::str) != Some("no") {
            return None;
        }
        let reason = verdict.get("reason").and_then(Value::str).unwrap();
        let needs = kinds.get(self.kind).unwrap().get("forms").unwrap();
        let needs = needs.get(form).unwrap().get("needs").and_then(Value::arr);
        let need = match verdict.get("need") {
            Some(Value::Int(i)) => {
                needs.and_then(|n| usize::try_from(*i).ok().and_then(|i| n.get(i)))
            }
            _ => None,
        };
        let slot = verdict.get("detail").and_then(|d| d.get("slot"));
        let filling: Option<Vec<Value>> = slot
            .and_then(Value::str)
            .and_then(|s| self.slots.get(s))
            .map(|v| v.iter().map(id).collect());
        let (own, hidden) = (Value::Obj(Vec::new()), Hidden::new());
        let asked = Asked {
            entry: self.entry,
            act: &act,
            state: &state,
            kinds: [&kinds, self.kinds, &own],
            holder: None,
            hidden: &hidden,
            filling: filling.as_deref().map(|f| (f, f)),
            raised: None,
        };
        let (parts, step) = super::words(need, reason, &verdict, &asked);
        let words = parts.words();
        let find = asked.to_find(reason, &verdict).map(str::to_owned);
        Some((reason.to_owned(), words, step, find))
    }

    /// Does `form` of the thing, as far as its own fields and the body's links go.
    fn does(&mut self, form: &str) {
        for e in self.list(form, "effects").to_vec() {
            let at = |k: &str| e.get(k).and_then(Value::str).map(str::to_owned);
            match (at("change").as_deref(), at("link"), at("field")) {
                (Some("link"), Some(l), _) if at("from").as_deref() == Some("actor") => {
                    self.links.insert(l, true);
                }
                (Some("unlink"), Some(l), _) => {
                    self.links.insert(l, false);
                }
                (Some("set"), _, Some(f)) => match (e.get("to"), e.get("by")) {
                    (Some(v), _) if v.get("arg").is_none() => {
                        self.fields.insert(f, v.clone());
                    }
                    (_, Some(Value::Int(by))) => {
                        if let Some(Value::Int(n)) = self.fields.get_mut(&f) {
                            *n += by;
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }
    }
}

/// The stage of `kind`, its fields as they are at first and nobody and nothing at it.
fn stage<'a>(kinds: &'a Value, kind: &'a str) -> Stage<'a> {
    let entry = kinds.get(kind).unwrap();
    let of = |key: &str| entry.get(key).and_then(Value::obj).unwrap_or(&[]);
    let first = |(k, d): &(String, Value)| Some((k.clone(), d.get("default")?.clone()));
    Stage {
        kinds,
        entry,
        kind,
        fields: of("state").iter().filter_map(first).collect(),
        links: of("links")
            .iter()
            .map(|(k, _)| (k.clone(), false))
            .collect(),
        slots: BTreeMap::new(),
        hands: [None, None],
        things: BTreeMap::new(),
    }
}

/// #10067: over every act content ships that needs a thing of a kind in its asker's hand: with none held, the kind to
/// look for is told as a fact exactly where the words say to pick one up, and never beside an act: with both hands
/// full they are emptied first, and a player with no cards draws them from the pack, as the table's own words say.
#[test]
fn i10067_a_kind_to_hold_is_told_where_the_words_say_to_pick_one_up() {
    let kinds = shipped();
    let none = Value::Obj(Vec::new());
    let mut told = Vec::new();
    for (kind, entry) in kinds.obj().unwrap() {
        for (form, f) in entry.get("forms").and_then(Value::obj).unwrap_or(&[]) {
            let needs = f.get("needs").and_then(Value::arr).unwrap_or(&[]);
            let Some(holds) = needs
                .iter()
                .find_map(|n| n.get("holds").and_then(Value::str))
            else {
                continue;
            };
            let mut w = stage(&kinds, kind);
            w.ready(form);
            // (one who plays at the table: it alone draws from the pack)
            if let Some(player) = w.links.get_mut("player") {
                *player = true;
            }
            let Some((reason, words, step, find)) = w.ask_all(form, &none) else {
                continue;
            };
            if reason != "not_holding_kind" {
                continue;
            }
            let picks = words.ends_with(&format!("; next: pick_up {holds}"));
            assert_eq!(
                find.is_some(),
                picks && step.is_none(),
                "{kind} {form}: {words}"
            );
            if let Some(k) = find {
                assert_eq!(k, holds, "{kind} {form}");
                told.push(format!("{kind} {form}: {words}"));
            }
            w.hands = [Some("x1".to_owned()), Some("x2".to_owned())];
            w.things.insert("x1".to_owned(), "eden:book".to_owned());
            w.things.insert("x2".to_owned(), "eden:book".to_owned());
            if holds != "eden:book" {
                let (_, words, _, find) = w.ask_all(form, &none).expect("refused");
                assert_eq!(find, None, "{kind} {form}, both hands full: {words}");
            }
        }
    }
    told.iter().for_each(|l| println!("#10067 {l}"));
    let can = "eden:planter water: you hold no eden:watering_can; next: pick_up eden:watering_can";
    assert!(told.iter().any(|l| l == can), "{told:#?}");
    let mut w = stage(&kinds, "eden:card_table");
    w.ready("play_card");
    w.fields.insert("cards".to_owned(), Value::Int(52));
    w.links.insert("player".to_owned(), true);
    let (reason, words, step, find) = w.ask_all("play_card", &none).expect("refused");
    println!("#10067 {words}");
    assert_eq!(reason, "not_holding_kind", "{words}");
    assert!(words.ends_with("; next: draw_a_hand"), "{words}");
    assert_eq!(step.map(|s| s.form).as_deref(), Some("draw_a_hand"));
    assert_eq!(find, None, "asked of the table, not looked for");
}

/// #9480: over every act content ships that needs a place for a thing free: with the place full, the words never say
/// to wait, for what is there stays; the act they name takes it out, and the first act is then no more refused for
/// that place.
#[test]
fn i9480_a_place_full_of_things_is_emptied_not_waited_for() {
    let kinds = shipped();
    let (mut out, mut hands, mut none, mut other) = (vec![], vec![], vec![], vec![]);
    let mut bad: Vec<String> = Vec::new();
    for (kind, entry) in kinds.obj().unwrap() {
        let slots = entry.get("slots").and_then(Value::obj).unwrap_or(&[]);
        for (form, f) in entry.get("forms").and_then(Value::obj).unwrap_or(&[]) {
            let needs = f.get("needs").and_then(Value::arr).unwrap_or(&[]);
            let need = |n: &&Value| n.get("need").and_then(Value::str) == Some("slot_free");
            let Some(slot) = needs.iter().find(need).and_then(|n| n.get("slot")) else {
                continue;
            };
            let for_things =
                |s: &&(String, Value)| s.1.get("admits").and_then(Value::str) == Some("thing");
            let named = |s: &&(String, Value)| slot.str().is_none_or(|n| n == s.0);
            let places: Vec<_> = slots.iter().filter(for_things).filter(named).collect();
            if places.is_empty() {
                continue;
            }
            let mut w = stage(&kinds, kind);
            w.ready(form);
            // What the act makes there, else what the place says it takes, else a thing a hand takes up.
            let made = f.get("effects").and_then(Value::arr).unwrap_or(&[]).iter();
            let made = made.filter(|e| e.get("change").and_then(Value::str) == Some("create"));
            let made = made
                .filter_map(|e| e.get("kind").and_then(Value::str))
                .next();
            for (name, s) in &places {
                let takes = s.get("kinds").and_then(Value::arr).unwrap_or(&[]);
                let takes = takes.iter().filter_map(Value::str).next();
                let is = made.or(takes).filter(|k| kinds.get(k).is_some());
                let most = match s.get("most") {
                    Some(Value::Int(n)) => *n,
                    _ => 1,
                };
                for i in 0..most {
                    let thing = format!("{name}_{i}");
                    w.things
                        .insert(thing.clone(), is.unwrap_or("eden:bread_roll").to_owned());
                    w.slots.entry(name.clone()).or_default().push(thing);
                }
            }
            // One thing in a hand for each the act is given, and the first place where it is given one.
            let mut args = Vec::new();
            for (arg, t) in f.get("takes").and_then(Value::obj).unwrap_or(&[]) {
                match t.get("type").and_then(Value::str) {
                    Some("thing") => {
                        let first = w.things.values().next().unwrap().clone();
                        w.things.insert("held".to_owned(), first);
                        w.hands[0] = Some("held".to_owned());
                        args.push((arg.clone(), Value::s("held")));
                    }
                    Some("slot") => args.push((arg.clone(), Value::s(&places[0].0))),
                    _ => {}
                }
            }
            let (args, act) = (Value::Obj(args), format!("{kind} {form}"));
            let Some((reason, words, step)) = w.ask(form, &args) else {
                other.push(format!("{act}: taken"));
                continue;
            };
            if reason != "slot_taken" {
                other.push(format!("{act}: {words}"));
                continue;
            }
            let Some(step) = step else {
                let list = if words.contains("; next: put down what you hold, then ") {
                    &mut hands
                } else if words.ends_with("; next: find another like it") {
                    &mut none
                } else {
                    &mut bad
                };
                list.push(format!("{act}: {words}"));
                continue;
            };
            let is_one = |t: &String| w.things.contains_key(t);
            let named = |v: &Value| v.str().map(str::to_owned).filter(is_one);
            let thing = named(&step.this).or_else(|| step.args.iter().find_map(|a| named(&a.1)));
            let Some(thing) = thing.filter(|t| words.contains(t)) else {
                bad.push(format!("{act}: {words}: {step:?}"));
                continue;
            };
            for held in w.slots.values_mut() {
                held.retain(|t| *t != thing);
            }
            *w.hands.iter_mut().find(|h| h.is_none()).expect("a hand") = Some(thing);
            match w.ask(form, &args) {
                Some((again, then, _)) if again == "slot_taken" => {
                    bad.push(format!("{act}: {words}, then {then}"));
                }
                _ => out.push(format!("{act}: {words}")),
            }
        }
    }
    for (what, list) in [
        ("taken out", &out),
        ("hands first", &hands),
        ("no act takes it out", &none),
        ("not refused for the place", &other),
        ("wrong", &bad),
    ] {
        println!("#9480 {what}, {}:", list.len());
        list.iter().for_each(|l| println!("#9480   {l}"));
    }
    assert!(bad.is_empty(), "{bad:#?}");
    let has = |list: &[String], act: &str| list.iter().any(|l| l.starts_with(act));
    assert!(has(
        &out,
        "eden:bread_board prepare: its out is taken by out_0; next: take on out_0"
    ));
    assert!(
        out.len() + hands.len() + none.len() >= 20,
        "most of them are asked about"
    );
    // Both hands held: they are emptied first, and nothing is a step to send before they are.
    let mut w = stage(&kinds, "eden:bread_board");
    w.ready("prepare");
    w.slots.insert("out".to_owned(), vec!["out_0".to_owned()]);
    w.things
        .insert("out_0".to_owned(), "eden:bread_roll".to_owned());
    for (hand, held) in ["held_0", "held_1"].into_iter().enumerate() {
        w.things
            .insert(held.to_owned(), "eden:bread_roll".to_owned());
        w.hands[hand] = Some(held.to_owned());
    }
    let full = w.ask("prepare", &Value::Obj(Vec::new())).expect("refused");
    println!("#9480 both hands full: {}", full.1);
    let words = "its out is taken by out_0; next: put down what you hold, then take on out_0, then ask again";
    assert_eq!((full.0.as_str(), full.1.as_str()), ("slot_taken", words));
    assert_eq!(full.2, None);
}

/// #9480: over every act content ships that one who has a link already is refused: the step the words name, followed
/// as often as each answer says, never comes back to the same refusal, nor to the thing just as it was. A kind that
/// says that step in its own words means it (a table's "to start afresh, leave, then sit in").
#[test]
fn i9480_no_step_undoes_what_the_asker_has_and_leads_back() {
    let kinds = shipped();
    let (mut asked, mut steps, mut bad) = (0, Vec::new(), Vec::new());
    for (kind, entry) in kinds.obj().unwrap() {
        for (form, f) in entry.get("forms").and_then(Value::obj).unwrap_or(&[]) {
            let needs = f.get("needs").and_then(Value::arr).unwrap_or(&[]);
            // An act that writes what the asker brings leaves the thing with new words.
            let effects = f.get("effects").and_then(Value::arr).unwrap_or(&[]);
            let brings = |e: &Value| e.get("to").and_then(|t| t.get("arg")).is_some();
            let writes = effects.iter().any(brings);
            for n in needs {
                let at = |k: &str| n.get(k).and_then(Value::str);
                let (Some("unlinked"), Some(link)) = (at("need"), at("link")) else {
                    continue;
                };
                let mut w = stage(&kinds, kind);
                w.ready(form);
                w.links.insert(link.to_owned(), true);
                let start = (w.fields.clone(), w.links.clone());
                let none = Value::Obj(Vec::new());
                let Some((reason, first, _)) = w.ask(form, &none) else {
                    continue;
                };
                if reason != "already_linked" {
                    continue;
                }
                asked += 1;
                let mut words = first.clone();
                for _ in 0..6 {
                    let next = words.rsplit_once("; next: ").map(|(_, n)| n.to_owned());
                    let next = next.unwrap_or_default();
                    let name = next.split([' ', ',']).next().unwrap_or_default();
                    if entry.get("forms").and_then(|f| f.get(name)).is_none() {
                        break;
                    }
                    let says = at("says").and_then(|k| entry.get("text")?.get(k)?.str());
                    if says.is_some_and(|s| s.contains(name)) {
                        steps.push(format!("{kind} {form}: {first} (its own words)"));
                        break;
                    }
                    w.does(name);
                    match w.ask(form, &none) {
                        Some((_, again, _)) if again == first => {
                            bad.push(format!("{kind} {form}: {first}: again after {name}"));
                            break;
                        }
                        Some((_, again, _)) => words = again,
                        None => {
                            w.does(form);
                            let same = (w.fields.clone(), w.links.clone()) == start && !writes;
                            let list = if same { &mut bad } else { &mut steps };
                            list.push(format!("{kind} {form}: {first}"));
                            break;
                        }
                    }
                }
            }
        }
    }
    println!("#9480 {asked} acts refused to one who has the link; those with a step:");
    steps.iter().for_each(|l| println!("#9480   {l}"));
    assert!(bad.is_empty(), "{bad:#?}");
    assert!(asked >= 10, "{asked}");
    let mut w = stage(&kinds, "eden:chest");
    w.ready("look_in");
    w.links.insert("looker".to_owned(), true);
    let (_, words, step) = w.ask("look_in", &Value::Obj(Vec::new())).expect("refused");
    assert!(words.ends_with("; next: choose another act"), "{words}");
    assert_eq!(step, None);
}

/// #9454: a listed place, of a `part` or a `slot`, is asked about in a form that needs nothing; and where the entry
/// has no list to say, none is said.
#[test]
fn i9454_a_listed_place_is_asked_about_without_needs_and_an_empty_list_is_not_said() {
    let p = |s: &str| replica::rules::json::parse(s).unwrap();
    for (take, asks) in [
        (r#"{"type": "part", "of": ["latch"]}"#, true),
        (r#"{"type": "slot", "of": ["left"]}"#, true),
        (r#"{"type": "part"}"#, false),
        (r#"{"type": "slot"}"#, false),
        (r#"{"type": "value", "of": ["a"]}"#, false),
    ] {
        let form = p(&format!(r#"{{"takes": {{"side": {take}}}}}"#));
        assert_eq!(lists_places(&form), asks, "{take}");
    }
    let verdict = p(
        r#"{"reason": "bad_input", "detail": {"what": "not_a_choice", "arg": "side"}, "fix": null}"#,
    );
    let none = p("{}");
    let (act, state) = (p(r#"{"this": "g1", "form": "open"}"#), p("{}"));
    let said = |of: &str| {
        let entry = p(&format!(
            r#"{{"forms": {{"open": {{"takes": {{"side": {{"type": "part"{of}}}}}}}}}}}"#
        ));
        let asked = Asked {
            entry: &entry,
            act: &act,
            state: &state,
            kinds: [&none, &none, &none],
            holder: None,
            hidden: &Hidden::new(),
            filling: None,
            raised: None,
        };
        words(None, "bad_input", &verdict, &asked)
    };
    assert_eq!(
        said(r#", "of": ["latch", "hinge"]"#),
        "its side is one of latch, hinge; next: ask again with one of these"
    );
    for of in ["", r#", "of": []"#] {
        assert_eq!(
            said(of),
            "the form's need cannot be decided here: not a choice"
        );
    }
}

/// #8122: the times a fix's act takes are said where the entry's step and the count as it stands give them, and
/// nowhere else. A made-up thing that is no pack of food: a wall of 6 courses, laid one at a time.
#[test]
fn i8122_the_times_a_step_takes_are_read_from_the_entry() {
    let p = |s: &str| replica::rules::json::parse(s).unwrap();
    let entry = |effect: &str, ty: &str| {
        p(&format!(
            r#"{{"state": {{"courses": {{"type": "{ty}"}}}}, "forms": {{"lay": {{"who": "anyone",
                "starts": "act", "effects": [{effect}]}}}}}}"#
        ))
    };
    let verdict = |found: i32, wanted: &str, fix: &str| {
        p(&format!(
            r#"{{"reason": "field_differs", "detail": {{"field": "courses", "found": {found}, "wanted": {wanted}}}, "fix": {fix}}}"#
        ))
    };
    let step = |by: i32| format!(r#"{{"change": "set", "field": "courses", "by": {by}}}"#);
    let lay = r#"{"form": "lay"}"#;
    let of = |e: &Value, v: &Value| times(e, None, "field_differs", v);
    let up = verdict(2, r#"{"at_least": 6}"#, lay);
    assert_eq!(of(&entry(&step(1), "int"), &up), Some(4));
    assert_eq!(of(&entry(&step(3), "int"), &up), Some(2), "rounded up");
    assert_eq!(of(&entry(&step(4), "int"), &up), None, "once is not said");
    assert_eq!(of(&entry(&step(-1), "int"), &up), None, "the other way");
    let down = verdict(5, r#"{"at_most": 1}"#, lay);
    assert_eq!(of(&entry(&step(-1), "int"), &down), Some(4));
    // Not a fact of the entry: a value set outright, a field an argument names, a second effect on it, a rate, a
    // fix that needs more than the act (an argument, another thing, another's act), a field that is no count.
    let outright = r#"{"change": "set", "field": "courses", "to": 6}"#;
    assert_eq!(of(&entry(outright, "int"), &up), None);
    let named = r#"{"change": "set", "field": {"arg": "which"}, "by": 1}"#;
    assert_eq!(of(&entry(named, "int"), &up), None);
    let twice = format!("{}, {}", step(1), step(1));
    assert_eq!(of(&entry(&twice, "int"), &up), None);
    let rate = r#"{"change": "set", "field": "courses", "by": 1, "rate": 2}"#;
    assert_eq!(of(&entry(rate, "int"), &up), None);
    for fix in [
        r#"{"form": "lay", "args": {"n": 1}}"#,
        r#"{"form": "lay", "this": "v2"}"#,
        r#"{"form": "lay", "by": "mason"}"#,
        r#"{"step": "put"}"#,
        "null",
    ] {
        let v = verdict(2, r#"{"at_least": 6}"#, fix);
        assert_eq!(of(&entry(&step(1), "int"), &v), None, "{fix}");
    }
    assert_eq!(of(&entry(&step(1), "timed"), &up), None);
    let hatched = p(
        r#"{"state": {"courses": {"type": "int"}}, "forms": {"lay": {"who": "anyone", "starts": "act",
            "hatch": "mason", "effects": [{"change": "set", "field": "courses", "by": 1}]}}}"#,
    );
    assert_eq!(of(&hatched, &up), None, "code answers it");
    // #9480: an act that by its own effect ends what it needs is not done twice in a row (each laid course hands
    // the trowel on); one that sets another field, or this one as it needs it, still is.
    let passes = |need: &str, to: &str| {
        p(&format!(
            r#"{{"state": {{"courses": {{"type": "int"}}, "trowel": {{"type": "enum"}}}}, "forms": {{"lay": {{
                "who": "anyone", "starts": "act", "needs": [{{"need": "state", "field": "trowel", {need}}}],
                "effects": [{}, {{"change": "set", "field": "trowel", "to": "{to}"}}]}}}}}}"#,
            step(1)
        ))
    };
    assert_eq!(of(&passes(r#""is": "mine""#, "theirs"), &up), None);
    assert_eq!(of(&passes(r#""not": "theirs""#, "theirs"), &up), None);
    assert_eq!(of(&passes(r#""is": "mine""#, "mine"), &up), Some(4));
    assert_eq!(of(&passes(r#""not": "theirs""#, "mine"), &up), Some(4));
    // On a need read through a link the count is another thing's: not said.
    let through = p(r#"{"need": "state", "link": "site", "field": "courses"}"#);
    let e = entry(&step(1), "int");
    assert_eq!(times(&e, Some(&through), "field_differs", &up), None);
}

/// #8721: the acts that alone move a count are named when the entry says so and all are for one link, never on less.
#[test]
fn i8721_the_sole_mover_is_read_from_the_entry() {
    let p = |s: &str| replica::rules::json::parse(s).unwrap();
    let verdict = p(
        r#"{"reason": "field_differs", "detail": {"field": "n", "found": 1, "wanted": {"at_least": 3}}, "fix": null}"#,
    );
    let of = |ty: &str, effect: &str, more: &str| {
        let entry = p(&format!(
            r#"{{"state": {{"n": {{"type": "{ty}"}}}}, "forms": {{"add": {{"who": {{"link": "turn"}},
                "starts": "act", "effects": [{effect}]}}{more}}}}}"#
        ));
        sole_movers(&entry, None, "field_differs", &verdict)
            .map(|m| format!("{} {} {} {}", m.forms.join("+"), m.link, m.field, m.up))
    };
    let step = r#"{"change": "set", "field": "n", "by": 1}"#;
    let one = Some("add turn n true".to_owned());
    assert_eq!(of("int", step, ""), one);
    let other = |e: &str| format!(r#", "other": {{"starts": "act", "effects": [{e}]}}"#);
    let falls = other(r#"{"change": "set", "field": "n", "to": 0}"#);
    assert_eq!(of("int", step, &falls), one, "a reset to 0 raises nothing");
    let named = other(r#"{"change": "set", "field": {"arg": "cell"}, "to": {"arg": "v"}}"#);
    assert_eq!(of("int", step, &named), None, "a field an argument names");
    assert_eq!(of("int", step, &other(step)), None, "a second mover");
    // #9298: a second for the same link's holders is named beside the first; for another link's it is not the only one.
    let of_link = |link: &str| {
        format!(
            r#", "other": {{"who": {{"link": "{link}"}}, "starts": "act", "effects": [{step}]}}"#
        )
    };
    let two = Some("add+other turn n true".to_owned());
    assert_eq!(of("int", step, &of_link("turn")), two);
    assert_eq!(of("int", step, &of_link("top")), None, "another's act");
    assert_eq!(
        of("timed", step, ""),
        None,
        "a field that changes by itself"
    );
    let out = r#"{"change": "transfer", "field": "n", "from": "this", "into": {"arg": "to"}}"#;
    assert_eq!(of("int", out, ""), None, "an amount that leaves it");
    // #8854: between two fields of this thing, the one it lands in rises and the one it comes out of does not.
    let lands = r#"{"change": "transfer", "field": "m", "from": "this", "into": "this", "into_field": "n"}"#;
    assert_eq!(of("int", lands, ""), one, "an amount that lands in it");
    let leaves = r#"{"change": "transfer", "field": "n", "from": "this", "into": "this", "into_field": "m"}"#;
    assert_eq!(
        of("int", lands, &other(leaves)),
        one,
        "one that comes out of it raises nothing"
    );
    assert_eq!(of("int", step, &other(lands)), None, "a second mover");
    let theirs = r#"{"change": "set", "of": {"arg": "to"}, "field": "n", "by": 1}"#;
    assert_eq!(of("int", theirs, ""), None, "another thing's");
}

/// #8184: a change the world makes in time reads as what the field becomes, when and by what, and the wait as the
/// next step only when waiting brings what the need asks.
#[test]
fn a_change_in_time_is_said_with_the_wait_when_it_meets_the_need() {
    let both = |c: &str| changes_said("under_way", &replica::rules::json::parse(c).unwrap());
    // #9480: the wait is the step's, never among the words before it.
    let said = |c: &str| {
        let (then, wait) = both(c)?;
        assert!(!then.contains("next:"), "{then}");
        Some(with_wait(Said::default(), &then, wait).words())
    };
    assert_eq!(
        said(r#"{"trip_end":true,"to":false,"in_s":5,"met_in_s":5}"#).unwrap(),
        "; its under way becomes false in 5 s, when its trip ends; next: wait 5 s, then ask again"
    );
    assert_eq!(
        said(r#"{"form":"leaf","to":"leafy","in_s":3600,"met_in_s":176400}"#).unwrap(),
        "; its under way becomes leafy in 3600 s, by the world's leaf, and as needed in 176400 s; next: wait 176400 s, then ask again"
    );
    assert_eq!(
        said(r#"{"form":"sprout","to":"sprout","in_s":60}"#).unwrap(),
        "; its under way becomes sprout in 60 s, by the world's sprout, which is not as needed"
    );
    assert_eq!(
        said(r#"{"stops":{"form":"sprout","in_s":86400,"field":"water","found":0,"wanted":{"at_least":1360000}}}"#).unwrap(),
        "; the world's sprout in 86400 s will be refused: its water will be 0 then, and must be at least 1360000"
    );
    let both = said(
        r#"{"form":"sprout","to":"sprout","in_s":60,"stops":{"form":"leaf","in_s":90,"field":"lid_up","found":false,"wanted":{"is":true}}}"#,
    )
    .unwrap();
    assert!(!both.contains("next:"), "no wait that never helps: {both}");
    assert!(
        both.ends_with("its lid up will be false then, and must be true"),
        "{both}"
    );
    assert_eq!(said(r#"{"form":"sprout","to":"sprout"}"#), None);
}

/// #8188 with #8184: the fix's step and the world's wait are one `next:`.
#[test]
fn i8188_the_fix_and_the_wait_are_one_next_step() {
    let when = "; its ringing becomes false in 2 s, by the world's fade";
    let hush = |step: Option<&str>| Said {
        what: "it is ringing; it must not be".into(),
        step: step.map(str::to_owned),
        ..Said::default()
    };
    assert_eq!(
        with_wait(hush(Some("hush")), when, Some(2)).words(),
        "it is ringing; it must not be; its ringing becomes false in 2 s, by the world's fade; next: hush, or wait 2 s, then ask again"
    );
    assert_eq!(
        with_wait(hush(None), when, Some(2)).words(),
        format!("it is ringing; it must not be{when}; next: wait 2 s, then ask again")
    );
    let stops = "; the world's echo in 3 s will be refused: its ringing will be false then, and must be true";
    assert_eq!(
        with_wait(hush(Some("hush")), stops, None).words(),
        format!("it is ringing; it must not be{stops}; next: hush")
    );
}

/// #8761: a refusal names who is at a link only where the asker could read that link by looking. A made-up kind
/// whose `player` is held by another Soul: through a link everyone sees, the outsider is told who holds it;
/// through one shown to an audience the outsider is not in, only that the place is taken. The verdict is the same.
#[test]
fn i8761_a_private_links_holder_is_not_named() {
    let kinds = replica::world_model::parse_kinds(&format!(
        "{}\n{{1: \"test:stand\", 2: \"thing\"}}",
        replica::world_model::FIXTURE_KINDS
    ))
    .expect("the kinds");
    let entry = replica::rules::json::parse(
        r#"{"kind": "test:stand",
                "links": {"player": {"n": 1, "from": "soul", "most": 1, "audience": {"rule": "everyone"}}},
                "forms": {"join": {"who": "anyone", "starts": "act",
                    "needs": [{"need": "unlinked", "link": "player"}], "steps": []}}}"#,
    )
    .expect("the entry");
    let entries = Value::object([("test:stand", entry.clone())]);
    let closed = Closed::of(entries.obj().unwrap_or(&[]));
    let read = Entries::of(&entries, &closed);
    let said = |audience: &str| {
        let world = format!(
            r#"{{1: [100, 101], 2: {{9: [100]}}, 3: [
                    {{1: 1, 2: "souls:place"}},
                    {{1: 2, 2: "test:stand", 3: 1}},
                    {{1: 3, 2: "souls:body", 3: 1}},
                    {{1: 4, 2: "souls:body", 3: 1}}
                ], 4: [
                    {{1: 5, 2: "souls:body-of", 3: [3, 100], 4: 0, 5: "everyone"}},
                    {{1: 6, 2: "souls:body-of", 3: [4, 101], 4: 0, 5: "everyone"}},
                    {{1: 7, 2: "test:player", 3: [100, 2], 4: 1, 5: {audience}}}
                ]}}"#
        );
        let draft = replica::world_model::parse_world(&kinds, &world).expect("the world");
        let (tree, _) = Tree::load(&draft).expect("loads");
        let id = |n| Id::new(replica::ids::FIXTURE_SCOPE_A, n).unwrap();
        let r = check(
            &tree,
            None,
            read,
            &[],
            id(4),
            id(2),
            &entry,
            "join",
            &Args::new(),
            0,
        )
        .expect_err("the place is taken");
        let r = r.refusal;
        println!("#8761 link shown to {audience}: {}: {}", r.name, r.detail);
        assert_eq!(r.name, "already_linked");
        r.detail
    };
    let holder = replica::world_model::show(
        Id::new(replica::world_model::FIXTURE_SCOPE_SOULS, 100).unwrap(),
    );
    let open = said("\"everyone\"");
    assert!(
        open.contains("its player place is taken by") && open.contains(&holder),
        "a link everyone sees names its holder: {open}"
    );
    let private = said("9");
    assert!(
        private.contains("its player place is taken") && !private.contains(&holder),
        "a link the asker cannot read names the role alone: {private}"
    );
}

/// #8761, the same tick: one act's entry links a Soul as `player` and is not in the tree yet; another act, landing
/// in that tick, is refused by it. The link keeps the audience its entry gives it: one the asker is not in names
/// the role alone, one everyone sees names the holder.
#[test]
fn i8761_a_private_link_written_this_tick_is_not_named() {
    use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Envelope, Rest};
    let kinds = replica::world_model::parse_kinds(&format!(
        "{}\n{{1: \"test:stand\", 2: \"thing\"}}",
        replica::world_model::FIXTURE_KINDS
    ))
    .expect("the kinds");
    let entry = replica::rules::json::parse(
        r#"{"kind": "test:stand",
                "links": {"player": {"n": 1, "from": "soul", "most": 1, "audience": {"rule": "everyone"}}},
                "forms": {"join": {"who": "anyone", "starts": "act",
                    "needs": [{"need": "unlinked", "link": "player"}], "steps": []}}}"#,
    )
    .expect("the entry");
    let entries = Value::object([("test:stand", entry.clone())]);
    let closed = Closed::of(entries.obj().unwrap_or(&[]));
    let read = Entries::of(&entries, &closed);
    let world = r#"{1: [100, 101], 2: {9: [100]}, 3: [
                {1: 1, 2: "souls:place"},
                {1: 2, 2: "test:stand", 3: 1},
                {1: 3, 2: "souls:body", 3: 1},
                {1: 4, 2: "souls:body", 3: 1}
            ], 4: [
                {1: 5, 2: "souls:body-of", 3: [3, 100], 4: 0, 5: "everyone"},
                {1: 6, 2: "souls:body-of", 3: [4, 101], 4: 0, 5: "everyone"}
            ]}"#;
    let draft = replica::world_model::parse_world(&kinds, world).expect("the world");
    let (tree, _) = Tree::load(&draft).expect("loads");
    let id = |n| Id::new(replica::ids::FIXTURE_SCOPE_A, n).unwrap();
    let soul = Id::new(replica::world_model::FIXTURE_SCOPE_SOULS, 100).unwrap();
    let ty = replica::audience::link_type("test:stand", "player");
    let said = |audience: Audience| {
        let written = Effect {
            envelope: Envelope {
                sequence: tree.next(),
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience,
                node: id(2),
            },
            body: Body::Changes(vec![ChangeRec {
                change: Change::Link {
                    link: id(7),
                    ty: replica::encode::Name::new(&ty).expect("a name"),
                    ends: [soul, id(2)],
                    owner: replica::world_model::End::Second,
                    audience,
                },
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        };
        let args = Args::new();
        let r = landing(
            (&tree, None, read, &[written], Some(&BTreeMap::new())),
            id(4),
            id(2),
            (&entry, "join", &args),
            0,
        )
        .expect_err("the place was taken in this tick")
        .refusal;
        println!(
            "#8761 link written this tick for {audience:?}: {}: {}",
            r.name, r.detail
        );
        assert_eq!(r.name, "already_linked");
        r.detail
    };
    let holder = replica::world_model::show(soul);
    let open = said(Audience::Everyone);
    assert!(
        open.contains("its player place is taken by") && open.contains(&holder),
        "a link everyone sees, written this tick, names its holder: {open}"
    );
    let private = said(Audience::Of(id(9)));
    assert!(
        private.contains("its player place is taken") && !private.contains(&holder),
        "a link the asker cannot read, written this tick, names the role alone: {private}"
    );
}

/// Where a thing of [`gate_and_bell`]'s world is: on the floor, in the box, or in the box's one place.
const FLOOR: &str = "3: 1";
const IN_THE_BOX: &str = "3: 5";
const IN_ITS_PLACE: &str = "3: 5, 4: 1";

/// Node `n` of that world: 2 the gate, 3 the body of the Soul that owns the box, 4 another's, 5 the box, 6 the bell.
fn of_the_gate(n: u64) -> Id {
    Id::new(replica::ids::FIXTURE_SCOPE_A, n).unwrap()
}

/// #9211: a world of made-up kinds, as a creator's own are, with its entries: a gate that may follow one bell and asks
/// for the bell's level, the bell at `level`, and a box whose inside only its owner sees, with one place. The bell and
/// the owner's body are where `bell` and `body` say; the gate follows the bell when `tied`.
fn gate_and_bell(level: u32, bell: &str, body: &str, tied: bool) -> (Tree, Value) {
    let kinds = replica::world_model::parse_kinds(&format!(
        "{}\n{{1: \"test:gate\", 2: \"thing\"}}\n{{1: \"test:bell\", 2: \"thing\"}}\n\
         {{1: \"test:box\", 2: \"thing\", 6: {{1: [\"thing\", \"souls:body\"]}}, 11: [\"thing\"]}}",
        replica::world_model::FIXTURE_KINDS
    ))
    .expect("the kinds");
    let entries = replica::rules::json::parse(
        r#"{
              "test:gate": {"kind": "test:gate",
                "links": {"follows": {"n": 1, "from": "thing", "most": 1, "audience": {"rule": "everyone"}}},
                "forms": {
                  "pass": {"who": "anyone", "starts": "act", "steps": [],
                    "needs": [{"need": "state", "link": "follows", "field": "level", "at_least": 101}]},
                  "tick": {"who": "world", "starts": "timer", "steps": [],
                    "needs": [{"need": "state", "link": "follows", "field": "level", "at_least": 101}]}}},
              "test:bell": {"kind": "test:bell",
                "state": {"level": {"n": 28, "type": "int", "default": 0, "audience": {"rule": "everyone"}}}},
              "test:box": {"kind": "test:box",
                "closed": {"audience": {"rule": "owner"}, "fields": []},
                "slots": {"shelf": {"admits": ["thing", "souls:body"], "most": 1}},
                "forms": {"fill": {"who": "anyone", "starts": "act", "steps": [],
                    "needs": [{"need": "slot_free", "slot": "shelf"}]}}}}"#,
    )
    .expect("the entries");
    let tie = match tied {
        true => r#", {1: 13, 2: "test:follows", 3: [6, 2], 4: 1, 5: "everyone"}"#,
        false => "",
    };
    let world = format!(
        r#"{{1: [100, 101], 2: {{}}, 3: [
                {{1: 1, 2: "souls:place"}},
                {{1: 2, 2: "test:gate", 3: 1}},
                {{1: 3, 2: "souls:body", {body}}},
                {{1: 4, 2: "souls:body", 3: 1}},
                {{1: 5, 2: "test:box", 3: 1}},
                {{1: 6, 2: "test:bell", {bell}, 6: {{28: {level}}}}}
            ], 4: [
                {{1: 10, 2: "souls:body-of", 3: [3, 100], 4: 0, 5: "everyone"}},
                {{1: 11, 2: "souls:body-of", 3: [4, 101], 4: 0, 5: "everyone"}},
                {{1: 12, 2: "souls:owns", 3: [100, 5], 4: 1, 5: "everyone"}}{tie}
            ]}}"#
    );
    let draft = replica::world_model::parse_world(&kinds, &world).expect("the world");
    (Tree::load(&draft).expect("loads").0, entries)
}

/// How an act is asked: as it is taken, as the walk to its thing ends, and as its effects land.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Asking {
    Taken,
    Arrived,
    Lands,
}

/// The answer to `by`, who asks form `form` of node `on` of [`gate_and_bell`]'s world at `asking`, by its name and its
/// words. As it lands, `out` is what this tick wrote.
fn answer(
    (tree, entries): &(Tree, Value),
    asking: Asking,
    by: Id,
    (on, form): (Id, &str),
    out: &[Effect],
) -> Result<(), (&'static str, String)> {
    let kind = tree
        .handle(on)
        .and_then(|h| tree.node(h))
        .expect("it is there");
    let entry = entries.get(plain(kind.kind().as_str())).expect("its entry");
    let args = Args::new();
    // Who is in the box's one place: asked again only where the act needs it free.
    let inside = tree
        .handle(on)
        .and_then(|h| tree.children(h))
        .unwrap_or(&[])
        .iter();
    let inside = inside
        .filter_map(|c| tree.node(*c))
        .filter(|n| n.slot() == Some(1));
    let others = BTreeMap::from([(1, inside.map(|n| n.id()).collect())]);
    let empty = BTreeSet::from([1]);
    let closed = Closed::of(entries.obj().unwrap_or(&[]));
    let read = Entries::of(entries, &closed);
    let r = match asking {
        Asking::Taken => check(tree, None, read, out, by, on, entry, form, &args, 0),
        Asking::Arrived => still(tree, None, read, out, by, on, entry, form, &args, &empty, 0),
        Asking::Lands => {
            let world = (tree, None, read, out, Some(&others));
            landing(world, by, on, (entry, form, &args), 0)
        }
    };
    let r = r.map_err(|t| {
        assert_eq!(t.place, None, "no place to stand is told");
        (t.refusal.name, t.refusal.detail)
    });
    println!("#9211 {by:?} asks {form} of {on:?}, {asking:?}: {r:?}");
    r
}

/// #9211: a `state` need read through a tie to a thing in a closed container is answered as if there were no tie, for
/// whoever the container keeps it from: the same reason and the same words whatever the thing's field is, before it
/// is read. Whoever sees in, and anyone once the thing is in the open, is answered by the field as ever. The kinds are
/// made up, as a creator's own are. A form the world starts is asked by nobody and reads its tie as ever; its refusal,
/// told to everyone, does not say the field.
#[test]
fn i9211_a_need_through_a_tie_to_a_thing_out_of_sight_finds_no_tie() {
    let (owner, other) = (of_the_gate(3), of_the_gate(4));
    // The answer to `by` at the gate: the bell it is tied to (or no bell) at `level`, in the box or on the floor.
    let asked = |by: Id, form: &str, level: u32, in_the_box: bool, tied: bool| {
        let bell = if in_the_box { IN_THE_BOX } else { FLOOR };
        let world = gate_and_bell(level, bell, FLOOR, tied);
        answer(&world, Asking::Taken, by, (of_the_gate(2), form), &[])
    };
    let no_tie = asked(other, "pass", 140, false, false).expect_err("nothing to read");
    assert_eq!(no_tie.0, "not_linked");
    for level in [40, 140] {
        assert_eq!(
            asked(other, "pass", level, true, true).expect_err("out of sight"),
            no_tie,
            "a bell out of sight at {level} is no tie"
        );
    }
    for (by, in_the_box) in [(owner, true), (other, false)] {
        assert_eq!(asked(by, "pass", 140, in_the_box, true), Ok(()));
        let low = asked(by, "pass", 40, in_the_box, true).expect_err("too low");
        assert!(low.1.contains("40"), "in sight, by its field: {low:?}");
    }
    assert_eq!(asked(of_the_gate(2), "tick", 140, true, true), Ok(()));
    let low = asked(of_the_gate(2), "tick", 40, true, true).expect_err("too low");
    assert!(
        low.0 != "not_linked" && !low.1.contains("40"),
        "the world reads its tie, and tells nobody the field: {low:?}"
    );
    let low = asked(of_the_gate(2), "tick", 40, false, true).expect_err("too low");
    assert!(low.1.contains("40"), "in the open it is told: {low:?}");
}

/// #9211: an act is asked again as its effects land on what this tick wrote, so a tie written in the same tick, not in
/// the tree yet, is read with the field at its far end; it is no tie to one the far end is kept from, and one cut in
/// the same tick is none either.
#[test]
fn a_tie_written_this_tick_is_read_as_an_act_lands() {
    use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Envelope, Rest};
    let gate = of_the_gate(2);
    let lands = |by: Id, (level, bell, tied): (u32, &str, bool), written: Option<Change>| {
        let world = gate_and_bell(level, bell, FLOOR, tied);
        let out = written.map(|change| Effect {
            envelope: Envelope {
                sequence: world.0.next(),
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: gate,
            },
            body: Body::Changes(vec![ChangeRec {
                change,
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        });
        answer(&world, Asking::Lands, by, (gate, "pass"), out.as_slice())
    };
    let tie = || {
        let ty = replica::audience::link_type("test:gate", "follows");
        Some(Change::Link {
            link: of_the_gate(13),
            ty: replica::encode::Name::new(&ty).expect("a name"),
            ends: [of_the_gate(6), gate],
            owner: replica::world_model::End::Second,
            audience: Audience::Everyone,
        })
    };
    let (owner, other) = (of_the_gate(3), of_the_gate(4));
    assert_eq!(lands(other, (140, FLOOR, false), tie()), Ok(()));
    let low = lands(other, (40, FLOOR, false), tie()).expect_err("too low");
    assert!(low.0 == "field_differs" && low.1.contains("40"), "{low:?}");
    let no_tie = lands(other, (140, FLOOR, false), None).expect_err("nothing to read");
    assert_eq!(no_tie.0, "not_linked");
    for level in [40, 140] {
        let hidden = lands(other, (level, IN_THE_BOX, false), tie());
        assert_eq!(hidden.expect_err("out of sight"), no_tie);
    }
    assert_eq!(lands(owner, (140, IN_THE_BOX, false), tie()), Ok(()));
    let cut = Change::Unlink {
        link: of_the_gate(13),
    };
    let cut = lands(other, (140, FLOOR, true), Some(cut));
    assert_eq!(cut.expect_err("the tie was cut"), no_tie);
}

/// #9211 with #9214: an act asked again, as the walk to its thing ends and as its effects land, finds no tie to a thing
/// kept from the one who does it, as when it was asked: the same words whatever the thing's field is. Whoever sees it is
/// answered by the field.
#[test]
fn a_tie_out_of_sight_is_no_tie_as_a_walk_ends_and_as_an_act_lands() {
    let (owner, other) = (of_the_gate(3), of_the_gate(4));
    for asking in [Asking::Arrived, Asking::Lands] {
        let asked = |by: Id, level: u32, bell: &str, tied: bool| {
            let world = gate_and_bell(level, bell, FLOOR, tied);
            answer(&world, asking, by, (of_the_gate(2), "pass"), &[])
        };
        let no_tie = asked(other, 140, FLOOR, false).expect_err("nothing to read");
        assert_eq!(no_tie.0, "not_linked");
        for level in [40, 140] {
            let hidden = asked(other, level, IN_THE_BOX, true);
            assert_eq!(hidden.expect_err("out of sight"), no_tie, "{asking:?}");
        }
        for (by, bell) in [(owner, IN_THE_BOX), (other, FLOOR)] {
            assert_eq!(asked(by, 140, bell, true), Ok(()));
            let low = asked(by, 40, bell, true).expect_err("too low");
            assert!(low.1.contains("40"), "in sight, by its field: {low:?}");
        }
    }
}

/// #9214 with #9211: an act that needs a place of a closed thing free is told that it is taken, and never by whom or by
/// what, each time it is asked: the words are the same for a thing in it and for a body.
#[test]
fn a_taken_place_of_a_closed_thing_names_nobody_in_all_three_askings() {
    let (shut, other) = (of_the_gate(5), of_the_gate(4));
    for asking in [Asking::Taken, Asking::Arrived, Asking::Lands] {
        let asked = |bell: &str, body: &str| {
            let world = gate_and_bell(40, bell, body, false);
            answer(&world, asking, other, (shut, "fill"), &[])
        };
        assert_eq!(asked(FLOOR, FLOOR), Ok(()), "{asking:?}: it is free");
        let thing = asked(IN_ITS_PLACE, FLOOR).expect_err("the bell is in it");
        let body = asked(FLOOR, IN_ITS_PLACE).expect_err("a body is in it");
        assert_eq!(thing, body, "{asking:?}: the same whoever is in it");
        assert!(
            thing.0 == "slot_taken" && thing.1.contains("its shelf is taken"),
            "{thing:?}"
        );
        // #9480: nor is one told to wait for what may be a thing, which stays there.
        assert!(thing.1.ends_with("; next: choose another act"), "{thing:?}");
        let soul = Id::new(replica::world_model::FIXTURE_SCOPE_SOULS, 100).unwrap();
        for kept in [of_the_gate(3), of_the_gate(6), soul] {
            let kept = replica::world_model::show(kept);
            assert!(
                !thing.1.contains(&kept),
                "{asking:?} names {kept}: {thing:?}"
            );
        }
    }
}

/// #9480: a taken place with a thing in it that is another's alone (6) and one anybody may take (7): the words tell of
/// both, for both are seen, and the way on is to take 7; with the first alone there, another thing like this one. The
/// same place found taken by an act the world starts is told to everyone, so of 7 alone, and says no next step.
#[test]
fn i9480_a_thing_that_is_anothers_alone_is_not_the_one_to_take_out() {
    let kinds = replica::world_model::parse_kinds(&format!(
        "{}\n{{1: \"test:bell\", 2: \"thing\"}}\n\
         {{1: \"test:ledge\", 2: \"thing\", 6: {{1: [\"thing\"]}}, 11: [\"thing\"]}}",
        replica::world_model::FIXTURE_KINDS
    ))
    .expect("the kinds");
    let entries = replica::rules::json::parse(
        r#"{
              "test:bell": {"kind": "test:bell",
                "forms": {"lift": {"who": "anyone", "starts": "act", "needs": [], "steps": [],
                    "effects": [{"change": "reparent", "what": "this", "into": "actor_hand"}]}}},
              "test:ledge": {"kind": "test:ledge",
                "slots": {"top": {"admits": "thing", "most": 2}},
                "forms": {
                  "fill": {"who": "anyone", "starts": "act", "steps": [],
                    "needs": [{"need": "slot_free", "slot": "top"}]},
                  "drop": {"who": "world", "starts": "timer", "steps": [],
                    "needs": [{"need": "slot_free", "slot": "top"}]}}}}"#,
    )
    .expect("the entries");
    let theirs = r#", 6: {143: "group:them", 144: 2}"#;
    let world = |seven: &str| {
        let world = format!(
            r#"{{1: [100], 2: {{}}, 3: [
                    {{1: 1, 2: "souls:place"}},
                    {{1: 3, 2: "souls:body", 3: 1}},
                    {{1: 5, 2: "test:ledge", 3: 1}},
                    {{1: 6, 2: "test:bell", 3: 5, 4: 1{theirs}}},
                    {{1: 7, 2: "test:bell", 3: 5, 4: 1{seven}}}
                ], 4: [{{1: 10, 2: "souls:body-of", 3: [3, 100], 4: 0, 5: "everyone"}}]}}"#
        );
        let draft = replica::world_model::parse_world(&kinds, &world).expect("the world");
        (Tree::load(&draft).expect("loads").0, entries.clone())
    };
    let (me, ledge) = (of_the_gate(3), of_the_gate(5));
    let [six, seven] = [6, 7].map(|n| replica::world_model::show(of_the_gate(n)));
    let ask = |w: &(Tree, Value), form: &str| {
        let (name, words) =
            answer(w, Asking::Taken, me, (ledge, form), &[]).expect_err("it is full");
        assert_eq!(name, "slot_taken", "{words}");
        words
    };
    let open = world("");
    assert_eq!(
        ask(&open, "fill"),
        format!("its top is taken by {six} and more; next: lift on {seven}, then ask again")
    );
    assert_eq!(ask(&open, "drop"), format!("its top is taken by {seven}"));
    let shut = world(theirs);
    assert_eq!(
        ask(&shut, "fill"),
        format!("its top is taken by {six} and more; next: find another like it")
    );
    let all = ask(&shut, "drop");
    assert!(!all.contains(&six) && !all.contains(&seven), "{all}");
}

/// #9211: a need with a `side` counts the ties this thing made, or those made to it, and says which; and a thing the
/// act ties this one to is asked about again as the act lands, so one put out of the Soul's sight meanwhile is
/// answered as one that is gone, in words that tell nothing of it, while one who sees into the box is not refused.
#[test]
fn i9211_a_need_counts_the_ties_of_the_side_it_names_and_a_hidden_source_is_gone() {
    let kinds = replica::world_model::parse_kinds(&format!(
        "{}\n{{1: \"test:sign\", 2: \"thing\"}}\n{{1: \"test:box\", 2: \"thing\", 11: [\"thing\"]}}",
        replica::world_model::FIXTURE_KINDS
    ))
    .expect("the kinds");
    let form = |side: &str| {
        format!(
            r#"{{"who": "anyone", "starts": "act", "steps": [],
                    "needs": [{{"need": "unlinked", "link": "follows"{side}}}]}}"#
        )
    };
    let sign = replica::rules::json::parse(&format!(
        r#"{{"kind": "test:sign", "owner": "thing",
                "links": {{"follows": {{"n": 1, "from": "thing", "most": 1, "audience": {{"rule": "everyone"}}}}}},
                "forms": {{"either": {}, "own": {}, "other": {},
                  "follow": {{"who": "anyone", "starts": "act", "steps": [], "takes": {{"source": {{"type": "thing"}}}}, "needs": [],
                    "effects": [{{"change": "link", "link": "follows", "from": {{"arg": "source"}}}}]}}}}}}"#,
        form(""),
        form(r#", "side": "own""#),
        form(r#", "side": "other""#),
    ))
    .expect("the sign's entry");
    let shut = replica::rules::json::parse(
        r#"{"kind": "test:box", "closed": {"audience": {"rule": "owner"}, "fields": []}}"#,
    )
    .expect("the box's entry");
    let entries = Value::object([("test:sign", sign.clone()), ("test:box", shut)]);
    let closed = Closed::of(entries.obj().unwrap_or(&[]));
    let read = Entries::of(&entries, &closed);
    let id = |n| Id::new(replica::ids::FIXTURE_SCOPE_A, n).unwrap();
    let (owner, other) = (id(3), id(4));
    // The sign 2 follows the sign 6, which is in the box or on the floor.
    // The sign 7 is shown to the first Soul alone.
    let its = Id::new(replica::world_model::FIXTURE_SCOPE_SOULS, 100).unwrap();
    let world = |in_the_box: bool| {
        let up = if in_the_box { 5 } else { 1 };
        let mut draft = replica::world_model::parse_world(
            &kinds,
            &format!(
                r#"{{1: [100, 101], 2: {{}}, 3: [
                    {{1: 1, 2: "souls:place"}},
                    {{1: 2, 2: "test:sign", 3: 1}},
                    {{1: 3, 2: "souls:body", 3: 1}},
                    {{1: 4, 2: "souls:body", 3: 1}},
                    {{1: 5, 2: "test:box", 3: 1}},
                    {{1: 6, 2: "test:sign", 3: {up}}},
                    {{1: 7, 2: "test:sign", 3: 1}}
                ], 4: [
                    {{1: 10, 2: "souls:body-of", 3: [3, 100], 4: 0, 5: "everyone"}},
                    {{1: 11, 2: "souls:body-of", 3: [4, 101], 4: 0, 5: "everyone"}},
                    {{1: 12, 2: "souls:owns", 3: [100, 5], 4: 1, 5: "everyone"}},
                    {{1: 13, 2: "test:follows", 3: [6, 2], 4: 1, 5: "everyone"}}
                ]}}"#
            ),
        )
        .expect("the world");
        draft.audiences.insert(its, BTreeSet::from([its]));
        draft
            .nodes
            .iter_mut()
            .find(|n| n.id == id(7))
            .unwrap()
            .audience = Audience::Of(its);
        Tree::load(&draft).expect("loads").0
    };
    let tree = world(false);
    let asked = |node: Id, form: &str| {
        let none = Args::new();
        let r = check(&tree, None, read, &[], other, node, &sign, form, &none, 0)
            .map_err(|t| (t.refusal.name, t.refusal.detail));
        println!("#9211 {node:?} {form}: {r:?}");
        r
    };
    for node in [2, 6] {
        let either = asked(id(node), "either").expect_err("an end of a tie");
        assert_eq!(either.0, "already_linked");
    }
    let own = asked(id(2), "own").expect_err("it made the tie");
    assert!(
        own.0 == "already_linked" && own.1.contains("already tied to"),
        "{own:?}"
    );
    assert_eq!(asked(id(2), "other"), Ok(()), "nothing is tied to it");
    assert_eq!(asked(id(6), "own"), Ok(()), "it made no tie");
    let made = asked(id(6), "other").expect_err("another is tied to it");
    assert!(
        made.0 == "already_linked" && made.1.contains("another thing is tied to it"),
        "{made:?}"
    );

    let lands = |in_the_box: bool, by: Id| {
        let tree = world(in_the_box);
        let args = Args::from([("source".to_owned(), Arg::Node(id(6)))]);
        landing(
            (&tree, None, read, &[], None),
            by,
            id(2),
            (&sign, "follow", &args),
            0,
        )
        .map_err(|t| (t.refusal.name, t.refusal.detail))
    };
    assert_eq!(lands(false, other), Ok(()));
    assert_eq!(lands(true, owner), Ok(()), "the box's owner sees into it");
    let gone = lands(true, other).expect_err("out of sight");
    assert_eq!(gone, ("thing-missing", crate::acts::gone_words(id(6))));
    // One shown to one Soul alone: as it asks and as it lands, to another it is not there, as one that never was, and
    // that Soul is told why a tie everyone sees does not lead to it.
    for (of, by, name, words) in [
        (
            id(7),
            other,
            "thing-missing",
            crate::acts::gone_words(id(7)),
        ),
        (
            id(99),
            other,
            "thing-missing",
            crate::acts::gone_words(id(99)),
        ),
        (
            id(7),
            owner,
            "bad_input",
            "ask again with a thing everyone sees".to_owned(),
        ),
    ] {
        let args = Args::from([("source".to_owned(), Arg::Node(of))]);
        let on = id(2);
        let asked = check(&tree, None, read, &[], by, on, &sign, "follow", &args, 0);
        let world = (&tree, None, read, &[][..], None);
        let landed = landing(world, by, on, (&sign, "follow", &args), 0);
        for r in [asked, landed] {
            let r = r.expect_err("no thing to follow").refusal;
            println!("#9211 {of:?} by {by:?}: {r:?}");
            assert_eq!(r.name, name);
            assert!(r.detail.ends_with(&words), "{}", r.detail);
        }
    }
    // Another's body is no thing to follow, nor is the sign itself.
    for (of, name, words) in [
        (owner, "bad_input", "never a body or a place"),
        (id(2), "tied_to_itself", "ask again with another thing"),
    ] {
        let args = Args::from([("source".to_owned(), Arg::Node(of))]);
        let why = check(
            &tree,
            None,
            read,
            &[],
            other,
            id(2),
            &sign,
            "follow",
            &args,
            0,
        )
        .expect_err("no thing to follow");
        assert_eq!(why.refusal.name, name);
        assert!(why.refusal.detail.contains(words), "{}", why.refusal.detail);
    }
}

/// #11937: no refusal of these modules tells the world's clock, a long number nobody can read the time by; they say in
/// how many seconds. A text with a time in it ends that time in its unit, so the unit of the clock is what is sought.
#[test]
fn i11937_no_refusal_tells_the_worlds_clock() {
    let files: Vec<(String, String)> = [
        "worldd/src/needs",
        "worldd/src/acts",
        "worldd/src/carrier",
        "sim/src/slots",
    ]
    .iter()
    .flat_map(|at| source_text::module(at))
    .collect();
    let clock = ["}", " us"].concat();
    let told: Vec<String> = files
        .iter()
        .flat_map(|(file, text)| text.lines().map(move |l| (file, l.trim())))
        .filter(|(_, l)| {
            let mut after = l.split(&clock).skip(1);
            after.any(|rest| !rest.starts_with(char::is_alphanumeric))
        })
        .map(|(file, l)| format!("{file}: {l}"))
        .collect();
    assert!(told.is_empty(), "{told:#?}");
}
