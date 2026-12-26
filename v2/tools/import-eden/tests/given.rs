//! #9623: a world given by its nodes, as a creator's `god export` writes them, stands as the file has it, each thing by
//! this build's kind, whatever revision the file names.

use replica::encode::{Value, to_hex};
use replica::ids::sha256;
use replica::pose::Support;
use replica::world_model::plain;

const OLD: &str = "@1220aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

/// An empty world's facts with the nodes `more` beside a world (its palette set) and its ground, and one word.
fn facts(more: &str) -> String {
    let word = to_hex(&sha256(b"a mug"));
    let empty = include_str!("../../../../worlds/templates/empty/facts.json").trim_end();
    format!(
        r#"{}, "names": {{"{word}": "a mug"}}, "nodes": [
            {{"id": "ab-0", "kind": "souls:place{OLD}", "parent": null, "fields": {{"60": 5, "89": "souls:dusk"}}}},
            {{"id": "ab-1", "kind": "eden:ground{OLD}", "parent": "ab-0", "fields": {{"1": {{"hex": "00"}}, "103": "souls:grass"}}}}{more}]}}"#,
        empty.strip_suffix('}').unwrap()
    )
}

fn node(id: &str, kind: &str, parent: &str, fields: &str, pose: &str) -> String {
    format!(
        r#", {{"id": "{id}", "kind": "{kind}{OLD}", "parent": "{parent}", "fields": {{{fields}}}{pose}}}"#
    )
}

fn at(parent: &str, slot: &str, x: i64, support: &str) -> String {
    format!(
        r#", "pose": {{"frame": "{parent}", {slot}"at": [{x}, 0, -7], "orientation": [759250125, 0, -759250125, 0], "support": {support}}}"#
    )
}

#[test]
fn a_world_stands_as_its_nodes_say() {
    let on = |n: &str| format!(r#"{{"which": 1, "node": "{n}", "height": 0}}"#);
    // The mug comes before the table it stands in a slot of is made: the file's order is not relied on.
    let text = facts(
        &[
            node("ab-9", "t:mug", "ab-5", r#""200": -3"#, &at("ab-5", r#""slot": 2, "#, 0, r#"{"which": 2}"#)),
            node("ab-5", "t:table", "ab-4", r#""80": {"map": [[1, 4], [2, {"id": "ab-3"}]]}"#, &at("ab-4", "", 5, &on("ab-4"))),
            node("ab-3", "t:house", "ab-1", r#""22": [[{"id": "ab-77"}, "eden:arch", 0]]"#, &at("ab-1", "", 1_000_000, &on("ab-1"))),
            node("ab-4", "eden:floor", "ab-3", "", &at("ab-3", "", 0, &on("ab-3"))),
        ]
        .concat()
        .replacen(
            r#""parent": "ab-1", "#,
            r#""parent": "ab-1", "links": [{"id": "ab-77", "type": "eden:doorway", "ends": ["ab-3", "ab-1"], "owner": 0}], "#,
            1,
        ),
    );
    let im = import_eden::load(&text).expect("loads");
    let mut all = vec![im.tree.handle(im.nodes["world"]).expect("the world")];
    for k in 0.. {
        let Some(&h) = all.get(k) else { break };
        all.extend(im.tree.children(h).unwrap_or(&[]));
    }
    let find = |kind: &str| {
        (all.iter())
            .filter_map(|&h| im.tree.node(h))
            .find(|n| plain(n.kind().as_str()) == kind)
            .unwrap_or_else(|| panic!("no {kind}"))
    };
    let (house, floor, table, mug) = (
        find("t:house"),
        find("eden:floor"),
        find("t:table"),
        find("t:mug"),
    );
    assert!(
        !mug.kind().as_str().ends_with(&OLD[1..]),
        "this build's own revision"
    );
    let place = mug.place().expect("a pose");
    assert_eq!((mug.parent(), mug.slot()), (Some(table.id()), Some(2)));
    assert_eq!((place.support, place.position.z), (Support::Slot, -7));
    assert_eq!(mug.fields().get(&200), Some(&Value::Nint(2)));
    assert_eq!(house.place().map(|p| p.position.x), Some(1_000_000));
    assert_eq!(table.parent(), Some(floor.id()));
    // What a field names is the new node, inside a map too; a link's row names the new link.
    let Some(Value::Map(course)) = table.fields().get(&80) else {
        panic!("the map");
    };
    assert_eq!(course.get(&2), Some(&house.id().to_value()));
    let links: Vec<_> = im
        .effects
        .iter()
        .filter(|e| format!("{:?}", e.body).contains("eden:doorway"))
        .collect();
    assert_eq!(links.len(), 1);
    // The world keeps its own clock and takes the file's palette; the ground keeps its origin and takes the rest.
    let world = im.tree.node(all[0]).expect("the world");
    assert_eq!(world.fields().get(&60), None);
    assert!(format!("{:?}", world.fields().get(&89)).contains("souls:dusk"));
    let ground = find("eden:ground");
    assert_eq!(
        ground.fields().get(&import_eden::F_ORIGIN),
        Some(&Value::Bytes(b"ground".to_vec()))
    );
    assert!(ground.fields().contains_key(&103));
    assert!(im.texts.values().any(|t| t == "a mug"));
}

#[test]
fn what_this_build_cannot_read_is_said() {
    let on = r#"{"which": 1, "node": "ab-1", "height": 0}"#;
    let here = |x: &str| at("ab-1", "", 0, &on.replace("ab-1", x));
    for (more, said) in [
        (
            node("ab-2", "souls:bygone", "ab-1", "", &here("ab-1")),
            "no kind souls:bygone",
        ),
        (
            node(
                "ab-2",
                "t:mug",
                "ab-1",
                r#""7": {"id": "cd-1"}"#,
                &here("ab-1"),
            ),
            "a t:mug, field 7: it names something that is not in the file",
        ),
        (
            node("ab-2", "t:mug", "ab-1", "", &here("ab-8")),
            "in something that is not in it, one of them a t:mug",
        ),
        (
            node(
                "ab-2",
                "t:mug",
                "ab-1",
                "",
                &at("ab-1", "", 0, r#"{"which": 9}"#),
            ),
            "a support this build does not know",
        ),
    ] {
        let e = import_eden::load(&facts(&more)).err().expect("refused");
        assert!(
            e.contains(said) && !e.contains("ab-") && !e.contains("cd-1"),
            "{e}"
        );
    }
    let e = import_eden::load(&facts("").replace("a mug", "another"))
        .err()
        .expect("refused");
    assert!(e.contains("not the ones their hash names"), "{e}");
}

/// #11111: what a creator wrote about a thing is a reference in this world, as in that one, and its words are found by it.
#[test]
fn words_about_a_thing_are_a_reference_to_them() {
    let on = r#"{"which": 1, "node": "ab-1", "height": 0}"#;
    let said = |h: &str| {
        let mug = r#""106": {"words": "HASH"}, "4": {"hex": "HASH"}"#.replace("HASH", h);
        facts(&node("ab-2", "t:mug", "ab-1", &mug, &at("ab-1", "", 0, on)))
    };
    let hash = sha256(b"a mug");
    let im = import_eden::load(&said(&to_hex(&hash))).expect("loads");
    let root = im.tree.handle(im.nodes["world"]).expect("the world");
    let ground = im.tree.children(root).expect("its ground")[0];
    let mug = im.tree.children(ground).expect("the mug")[0];
    let fields = im.tree.node(mug).expect("the mug").fields();
    assert_eq!(fields.get(&4), Some(&Value::Bytes(hash.to_vec())));
    let r = replica::audience::reference(&fields[&106]).expect("a reference");
    assert_eq!(import_eden::given::words_of(&im.texts, r), Some("a mug"));
    let other = replica::ids::Id::new(r.scope(), r.counter() ^ 1).expect("an id");
    assert_eq!(import_eden::given::words_of(&im.texts, other), None);
    let e = import_eden::load(&said("aa")).err().expect("refused");
    assert!(e.contains("a t:mug, field"), "{e}");
}

/// A kind its creator made, as the file holds it under the revision `rev`.
fn made(id: &str, rev: char, record: &str) -> String {
    let kind = record.split('"').nth(7).expect("the record's kind");
    let was = format!("{kind}@1220{}", rev.to_string().repeat(64));
    let hex = to_hex(record.as_bytes());
    format!(
        r#", {{"id": "{id}", "kind": "souls:kind{OLD}", "parent": "ab-0", "fields": {{"1": "{was}", "2": {{"hex": "{hex}"}}}}}}"#
    )
}

/// #10891: the kinds its creator made are the creator's in this world too, and every thing is of the revision it was of.
/// One that names another kind by its revision names this world's; an empty text in one is read as any other.
#[test]
fn the_kinds_its_creator_made_are_defined_in_it() {
    let on = r#"{"which": 1, "node": "ab-1", "height": 0}"#;
    let cup = |card: &str| {
        format!(
            r#"{{"format": "souls-entry/1", "kind": "garden:cup", "owner": "thing", "text": {{"card": "{card}"}}}}"#
        )
    };
    let tap = |creates: &str| {
        format!(
            r#"{{"format": "souls-entry/1", "kind": "garden:tap", "owner": "thing", "links": {{"holder": {{"n": 1, "from": "body", "most": 1, "audience": {{"rule": "everyone"}}}}}}, "forms": {{"fill": {{"who": "anyone", "starts": "act", "effects": [{{"change": "create", "kind": "{creates}", "into": "hand"}}]}}}}}}"#
        )
    };
    let was = |kind: &str, rev: char| format!("{kind}@1220{}", rev.to_string().repeat(64));
    let thing = |id: &str, kind: &str| {
        node(id, "KIND", "ab-1", "", &at("ab-1", "", 0, on)).replace(&format!("KIND{OLD}"), kind)
    };
    // The tap stands before the cup it makes, and both of the cup's revisions are in use.
    let text = facts(
        &[
            thing("ab-2", &was("garden:cup", 'b')),
            thing("ab-3", &was("garden:cup", 'c')),
            thing("ab-4", &was("garden:tap", 'd')),
            thing("ab-5", &was("garden:tap", 'e')),
            node("ab-6", "t:mug", "ab-1", "", &at("ab-1", "", 0, on)),
            made("ab-12", 'd', &tap(&was("garden:cup", 'c'))),
            made("ab-13", 'e', &tap(&format!("t:mug{OLD}"))),
            made("ab-10", 'b', &cup("")),
            made("ab-11", 'c', &cup("Blue.")),
        ]
        .concat(),
    );
    let im = import_eden::load(&text).expect("loads");
    let own = replica::kinds::defined::nodes(&im.tree);
    assert_eq!(own.len(), 4);
    let of = |part: &str| {
        let mut found = own
            .iter()
            .filter(|(_, _, b)| String::from_utf8_lossy(b).contains(part));
        let (one, more) = (found.next(), found.next());
        assert!(more.is_none(), "{part}");
        one.unwrap_or_else(|| panic!("no {part}")).1.clone()
    };
    let (plain_cup, blue, mug) = (of(r#""card":"""#), of("Blue."), of("t:mug@"));
    let of_cup = of(&format!(r#""kind":"{blue}""#));
    let things: Vec<String> = im
        .effects
        .iter()
        .flat_map(|e| match &e.body {
            replica::effects::Body::Changes(cs) => cs.clone(),
            _ => Vec::new(),
        })
        .filter_map(|c| match c.change {
            replica::effects::Change::Create { kind, .. } => Some(kind.as_str().to_owned()),
            _ => None,
        })
        .collect();
    let mugs = things.iter().find(|k| plain(k) == "t:mug").expect("a mug");
    assert!(!mugs.ends_with(&OLD[1..]) && mug != of_cup);
    let named = own.iter().find(|(_, full, _)| *full == mug).unwrap();
    assert!(String::from_utf8_lossy(&named.2).contains(&format!(r#""kind":"{mugs}""#)));
    for kind in [&plain_cup, &blue, &of_cup, &mug] {
        assert_eq!(things.iter().filter(|k| *k == kind).count(), 1, "{kind}");
        assert!(replica::kinds::defined::defined_named(&im.tree, kind).is_some());
    }

    // Two names right behind each other are two names, each this build's own revision.
    let mug = format!("t:mug{OLD}");
    let close = made("ab-10", 'b', &cup(&format!("{mug}{mug}")));
    let im = import_eden::load(&facts(&[thing("ab-5", &mug), close].concat())).expect("loads");
    let own = replica::kinds::defined::nodes(&im.tree);
    let said = String::from_utf8_lossy(&own[0].2).into_owned();
    assert_eq!(said.matches("t:mug@1220").count(), 2, "{said}");
    assert!(!said.contains(&OLD[1..]), "{said}");

    // What this build cannot read of one is said, by its name.
    let bad = cup("").replace(r#""text""#, r#""smell""#);
    let e = import_eden::load(&facts(&made("ab-10", 'b', &bad)))
        .err()
        .expect("refused");
    assert!(
        e.contains("this build cannot read the kind garden:cup: kind.invalid"),
        "{e}"
    );
}
