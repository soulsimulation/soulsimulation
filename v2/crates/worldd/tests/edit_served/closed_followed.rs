//! #9130, served: a display follows a thing by a public link tied in the open; the thing is then put into a closed
//! container. From then on the public is told nothing that names the thing: the public stream's state holds neither
//! the thing nor the display's link to it, no entry of the stream names it, and neither does what the view tier sends
//! a second Soul who stands by. So a page that reads the public stream finds no link at the display, and its face is
//! off (`apps/web/src/v2-engine/followed-text.ts`, `display.unlinked`). Taken out again, the thing and the link are
//! in the public's state as before. The thing here is a mug: what is hidden with a
//! thing is the thing whole, its fields with it (#8861), so its words are not this test's subject; the link is.
use super::closed_public::{entries, entry_of, has, stream_past, watch};
use super::*;
use replica::effects::{Body, TransferRec};
use replica::stream::{StreamPart, public::PublicPlayer};

#[tokio::test(flavor = "multi_thread")]
async fn i9130_a_followed_thing_put_in_a_closed_container_leaves_no_link_in_public() {
    let d = scratch("i9130-closed");
    let facts = testworld::generate(1, 0).unwrap().text;
    let kinds = entries(&d);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    std::fs::copy(
        root.join("music/television.json"),
        kinds.join("television.json"),
    )
    .unwrap();
    let w = seed_entries(&d, &facts, 2, (-40, 30), Some(&kinds));
    let bucket = d.join("bucket");
    let (c, god) = creator(0xc9);
    record(&bucket, &w, c);
    let socket = d.join("s");
    let s = serve(&w, &socket, &bucket);
    s.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let pinned = |plain: &str| {
        let full = |k: &&String| replica::world_model::plain(k) == plain;
        Name::new(rules.kinds.keys().find(full).expect("pinned")).unwrap()
    };
    let place = |kind: &Name, x: i64, z: i64| Op::Place {
        name: 1,
        kind: kind.clone(),
        parent: Ref::Node(w.ground),
        at: Spot {
            slot: None,
            position: Vec3::new(x, 0, z),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: w.ground,
                height: 0,
            },
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let (url, tokens) = gateway(&socket, &[god]).await;
    let mut ws = sign_in(&url, &tokens[0]).await;
    let mut placed = Vec::new();
    let mut version = 0;
    for (what, x, z) in [
        ("eden:hollow_stump", -34 * M, 30 * M),
        ("eden:coffee_mug", -36 * M, 30 * M),
        ("eden:television", -33 * M, 33 * M),
    ] {
        let op = place(&pinned(what), x, z);
        let sequence = placed.len() as u64 + 1;
        let (got, _) = send(&mut ws, edit_intent(&w, god, sequence, version, op)).await;
        assert_eq!(got.kind, 1, "{what} placed: {got:?}");
        version = got.version;
        placed.push(got.names[&1]);
    }
    let (stump, mug, display) = (placed[0], placed[1], placed[2]);

    let (mut hider, mut by) = (
        Hand::new(&socket, &w, w.souls[0]),
        Hand::new(&socket, &w, w.souls[1]),
    );
    for (hand, x, z) in [(&mut hider, -37 * M, 30 * M), (&mut by, -36 * M, 33 * M)] {
        hand.walk_to(w.ground, v3(x, 0, z));
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "the Soul is born and walks: {got:?}");
    }
    let anothers = watch(&socket, w.souls[1], body_of(&w, w.souls[1]));
    // The creator ties the display to the mug, in the open: the display owns the link, for everyone.
    let op = Op::Link {
        name: 1,
        ty: Name::new("eden:follows").unwrap(),
        ends: [Ref::Node(display), Ref::Node(mug)],
        owner: replica::world_model::End::First,
        field: 0,
        row: Vec::new(),
        door: None,
        bare: true,
    };
    let mut sequence = 3;
    let got = loop {
        sequence += 1;
        let planned = served_copy(&w).0.version().max(version);
        let (got, _) = send(&mut ws, edit_intent(&w, god, sequence, planned, op.clone())).await;
        version = version.max(got.version);
        if got.reason != "edit.stale" || sequence > 20 {
            break got;
        }
    };
    assert_eq!(got.kind, 1, "the display tied to the mug: {got:?}");
    let newest = |w: &Seeded| {
        logged(w)
            .iter()
            .flat_map(|p| &p.effects)
            .last()
            .unwrap()
            .envelope
            .at
    };
    let tied = newest(&w);
    stream_past(&w, tied);

    let thing = BTreeMap::from([(
        1,
        Value::Array(vec![Value::Array(vec![
            Value::Bytes(b"thing".to_vec()),
            mug.to_value(),
        ])]),
    )]);
    for (verb, at, parameters) in [
        ("eden:take", mug, BTreeMap::new()),
        ("eden:hide", stump, thing),
    ] {
        let got = hider.act(verb, at, parameters);
        assert_eq!(got.kind, 1, "{verb}: {got:?}");
        stream_past(&w, newest(&w));
    }
    let hid = logged(&w)
        .iter()
        .flat_map(|p| &p.effects)
        .find_map(|e| match &e.body {
            Body::Transfer(TransferRec::Leave { node, pose, .. })
                if *node == mug && pose.frame.node == stump =>
            {
                Some(e.envelope.at)
            }
            _ => None,
        })
        .expect("the mug went into the stump");
    // A second passes with the mug inside; then the hider searches the stump, which takes the mug out again.
    let inside_until = hid + 1_000_000;
    stream_past(&w, inside_until);
    let got = hider.act("eden:search", stump, BTreeMap::new());
    assert_eq!(got.kind, 1, "the hider finds the mug again: {got:?}");
    let last = newest(&w).max(inside_until + 1);

    // The public stream as its reader plays it: after each part, whether the public's state names the mug at all (a
    // node, or a link's end at the display), and each entry it carries.
    let (dir, pointer, raw) = stream_past(&w, last);
    let Value::Map(fields) = decode(&raw).unwrap().value else {
        panic!("a pointer")
    };
    let Some(Value::Bytes(generation)) = fields.get(&8) else {
        panic!("a generation")
    };
    let headers = dir.ancestors().nth(3).unwrap().join("headers");
    let header = std::fs::read(headers.join(replica::encode::to_hex(&pointer.header))).unwrap();
    let parts = dir.join("g").join(replica::encode::to_hex(generation));
    let baseline = std::fs::read(parts.join("baseline")).unwrap();
    let mut player = PublicPlayer::start(&header, &baseline).unwrap();
    let (mut spans, mut entries) = (Vec::new(), Vec::new());
    for n in 0..=pointer.newest.unwrap() {
        let bytes = std::fs::read(parts.join(n.to_string())).unwrap();
        let p = StreamPart::read(&bytes).unwrap();
        player.play(&bytes).expect("the public reader plays it");
        let part = replica::effects::Part::read(&p.part).unwrap();
        entries.extend(
            part.effects
                .iter()
                .map(|e| (e.envelope.at, encode(&e.to_value()).unwrap())),
        );
        let Value::Map(state) = player.state() else {
            panic!("a public state")
        };
        let (nodes, links) = (
            has(&encode(&state[&2]).unwrap(), mug),
            has(&encode(&state[&3]).unwrap(), mug),
        );
        spans.push((p.from, p.to, nodes, links));
    }
    println!(
        "#9130 closed: tied at {tied}, hid at {hid}; parts (from, to, nodes name the mug, links name it): {spans:?}"
    );
    assert!(
        spans
            .iter()
            .any(|(_, to, nodes, links)| *to > tied && *to <= hid && *nodes && *links),
        "while the mug stands in the open the public's state holds it and the display's link to it: {spans:?}"
    );
    let mut tells = Vec::new();
    let inside = |to: i64| to > hid && to <= inside_until;
    for (from, to, nodes, links) in spans.iter().filter(|s| inside(s.1)) {
        if *nodes || *links {
            tells.push(format!(
                "the public's state after the part {from}..{to} names the mug (among the nodes: {nodes}; among the links: {links})"
            ));
        }
    }
    assert!(
        spans.iter().any(|s| inside(s.1)),
        "a part of the stream ends while the mug is inside: {spans:?}"
    );
    // Found, the mug stands in the open again, and the public's state has it and the display's link as before.
    assert!(
        spans.iter().any(|s| s.1 > inside_until && s.2 && s.3),
        "once the mug is taken out the public's state holds it and the link again: {spans:?}"
    );
    let said = |b: &[u8]| {
        entry_of(&decode(b).unwrap().value).map_or_else(
            || String::from("a subtree carried in"),
            |e| {
                let said: Vec<&str> = e.events.iter().flatten().map(|v| v.name.as_str()).collect();
                format!("{said:?} at {:?}", e.envelope.node)
            },
        )
    };
    for (at, b) in entries
        .iter()
        .filter(|(at, b)| inside(*at) && has(b, mug))
    {
        tells.push(format!(
            "the public stream names the mug {} us after it was hidden: {}",
            at - hid,
            said(b)
        ));
    }
    for (_, b) in entries.iter().filter(|(at, _)| *at == hid) {
        if has(b, mug) && has(b, stump) {
            tells.push(format!(
                "the public stream says the mug went into the stump: {}",
                said(b)
            ));
        }
    }
    let seen = anothers.lock().unwrap().clone();
    for (at, b) in seen.iter().filter(|(at, b)| inside(*at) && has(b, mug)) {
        tells.push(format!(
            "another Soul's view names the mug {} us after it was hidden: {}",
            at - hid,
            said(b)
        ));
    }
    assert!(tells.is_empty(), "told in public:\n{}", tells.join("\n"));
}
