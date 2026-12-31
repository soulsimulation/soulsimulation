//! #8148 A1: a creator changes what the open ground is made of in one edit (its palette, `replica::ground_palette`),
//! which an undo takes back; a palette not of the list, the field on another node, a link's row into it and a Soul's act
//! are refused, with nothing written.

use super::*;
use replica::ground_palette::{F_GROUND_PALETTE, UNKNOWN, unset};

/// The open ground's palette on the served world once its log holds `want` (`None`: no field), within 30 s.
fn holds(w: &Seeded, want: Option<&Value>) {
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        let (copy, _) = served_copy(w);
        let t = copy.tree();
        let got = t
            .handle(w.ground)
            .and_then(|h| t.node(h))
            .and_then(|n| n.fields().get(&F_GROUND_PALETTE).cloned());
        if got.as_ref() == want {
            return;
        }
        assert!(
            Instant::now() < until,
            "the ground's palette is {got:?}, not {want:?}"
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_creator_sets_the_grounds_palette_in_one_edit_and_an_undo_takes_it_back() {
    let text = testworld::generate(1, 0).unwrap().text;
    let d = scratch("ground-palette");
    let w = seed(&d, &text, 1, (-40, 30));
    let bucket = d.join("bucket");
    let (c, creator) = creator(0xc8);
    record(&bucket, &w, c);
    let socket = d.join("s");
    let s = serve(&w, &socket, &bucket);
    s.line("listening ", 60);
    let (url, tokens) = gateway(&socket, &[creator]).await;
    let mut ws = sign_in(&url, &tokens[0]).await;
    let palette = |node: Id, to: Value| Op::Set {
        node: Ref::Node(node),
        field: F_GROUND_PALETTE,
        to,
    };
    let text = |t: &str| Value::Text(Name::new(t).unwrap());
    holds(&w, None);

    // A palette the list does not hold, and the field on the world's root, are refused by name.
    let (got, _) = send(
        &mut ws,
        edit_intent(&w, creator, 1, 0, palette(w.ground, text("souls:lava"))),
    )
    .await;
    assert_eq!((got.kind, got.reason.as_str()), (2, UNKNOWN), "{got:?}");
    assert!(
        got.detail.contains("desert"),
        "the refusal lists them: {got:?}"
    );
    let (got, _) = send(
        &mut ws,
        edit_intent(
            &w,
            creator,
            2,
            got.version,
            palette(w.root, text("souls:desert")),
        ),
    )
    .await;
    assert_eq!((got.kind, got.reason.as_str()), (2, UNKNOWN), "{got:?}");

    // The creator's set commits, in one edit, and is timed.
    let started = Instant::now();
    let (got, took) = send(
        &mut ws,
        edit_intent(
            &w,
            creator,
            3,
            got.version,
            palette(w.ground, text("souls:desert")),
        ),
    )
    .await;
    println!(
        "the ground made desert in one edit: {got:?}, answered in {:.1} ms ({:.1} ms with the send)",
        took.as_secs_f64() * 1000.0,
        started.elapsed().as_secs_f64() * 1000.0
    );
    assert_eq!(got.kind, 1, "{got:?}");
    holds(&w, Some(&text("souls:desert")));

    // A Soul's act cannot set it: the same set sent as the Soul's is refused, and the palette stays.
    let mut souls = connect_socket(&socket);
    souls
        .set_read_timeout(Some(Duration::from_secs(60)))
        .unwrap();
    let bytes = edit_intent(
        &w,
        Actor::Soul(w.souls[0]),
        1,
        got.version,
        palette(w.ground, text("souls:snow")),
    );
    souls
        .write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
        .unwrap();
    souls.write_all(&bytes).unwrap();
    let soul = socket_end(&mut souls);
    println!("a Soul's set of the ground's palette: {soul:?}");
    assert_eq!(soul.kind, 2, "a Soul's act is refused: {soul:?}");
    holds(&w, Some(&text("souls:desert")));

    // The set added the field: its undo sets it back to none (the empty list, the page's default), the redo again.
    let got = send(
        &mut ws,
        asked_intent(&w, creator, 4, got.version, &Asked::Undo),
    )
    .await
    .0;
    assert_eq!(got.kind, 1, "undone: {got:?}");
    holds(&w, Some(&unset()));

    // A link appends its row to its owner's field, which after the undo is a list: into the palette it is refused,
    // owned by the ground or by any other node, and the field stays none.
    let link = |name: u64, owner: Id, other: Id| Op::Link {
        name,
        ty: Name::new("mars:joint").unwrap(),
        ends: [Ref::Node(owner), Ref::Node(other)],
        owner: replica::world_model::End::First,
        field: F_GROUND_PALETTE,
        row: vec![Value::Uint(7)],
        door: None,
        bare: false,
    };
    let mut version = got.version;
    for (seq, op) in [
        (6, link(1, w.ground, w.root)),
        (7, link(2, w.root, w.ground)),
    ] {
        let (got, _) = send(&mut ws, edit_intent(&w, creator, seq, version, op)).await;
        assert_eq!(
            (got.kind, got.reason.as_str()),
            (2, UNKNOWN),
            "a link into the palette: {got:?}"
        );
        version = got.version;
    }
    holds(&w, Some(&unset()));
    let got = send(&mut ws, asked_intent(&w, creator, 8, version, &Asked::Redo))
        .await
        .0;
    assert_eq!(got.kind, 1, "redone: {got:?}");
    holds(&w, Some(&text("souls:desert")));
    drop(s);
}

/// A creator gives the world a mood and one ground its own colours, beside its palette, each in one edit that an undo
/// takes back, a mood with a moon and northern lights too; a colour too dark to see by, a moon too small, a mood on
/// another node and rows into it are refused by name.
#[tokio::test(flavor = "multi_thread")]
async fn a_creator_gives_the_world_a_mood_and_an_undo_takes_it_back() {
    use replica::mood::{F_GROUND_COLOURS, F_MOOD, MALFORMED};
    let text = testworld::generate(1, 0).unwrap().text;
    let d = scratch("mood");
    let w = seed(&d, &text, 1, (-40, 30));
    let bucket = d.join("bucket");
    let (c, creator) = creator(0xc9);
    record(&bucket, &w, c);
    let socket = d.join("s");
    let s = serve(&w, &socket, &bucket);
    s.line("listening ", 60);
    let (url, tokens) = gateway(&socket, &[creator]).await;
    let mut ws = sign_in(&url, &tokens[0]).await;
    let rows = |rows: &[(&str, u64)]| {
        let row = |&(n, x): &(&str, u64)| {
            Value::Array(vec![Value::Text(Name::new(n).unwrap()), Value::Uint(x)])
        };
        Value::Array(rows.iter().map(row).collect())
    };
    let set = |node: Id, field: u64, to: Value| Op::Set {
        node: Ref::Node(node),
        field,
        to,
    };
    let holds = |node: Id, field: u64, want: &Value| {
        let until = Instant::now() + Duration::from_secs(30);
        loop {
            let (copy, _) = served_copy(&w);
            let t = copy.tree();
            let n = t.handle(node).and_then(|h| t.node(h));
            let got = n.and_then(|n| n.fields().get(&field).cloned());
            if got.as_ref() == Some(want) {
                return;
            }
            assert!(Instant::now() < until, "field {field} is {got:?}");
            std::thread::sleep(Duration::from_millis(200));
        }
    };
    let evening = rows(&[("mood:horizon", 0xff_9ab0), ("mood:sight", 400)]);
    let night = rows(&[
        ("mood:zenith", 0x2a_1150),
        ("mood:moon", 0xf4_efe2),
        ("mood:moon-size", 600),
        ("mood:moon-lit", 100),
        ("mood:stars", 150),
        ("mood:aurora", 0x39_ff9c),
        ("mood:aurora-top", 0x7a_4dff),
        ("mood:aurora-strength", 120),
    ]);
    let red = rows(&[("ground:base", 0x9c_3b22)]);
    let mut version = 0;
    let mut seq = 0;
    for op in [
        set(w.root, F_MOOD, rows(&[("mood:horizon", 0)])),
        set(w.root, F_MOOD, rows(&[("mood:moon-size", 6)])),
        set(w.ground, F_MOOD, evening.clone()),
        set(w.root, F_GROUND_COLOURS, red.clone()),
        Op::Rows {
            node: Ref::Node(w.root),
            field: F_MOOD,
            rows: vec![rows(&[("mood:sight", 400)])],
        },
    ] {
        seq += 1;
        let (got, _) = send(&mut ws, edit_intent(&w, creator, seq, version, op)).await;
        assert_eq!((got.kind, got.reason.as_str()), (2, MALFORMED), "{got:?}");
        version = got.version;
    }
    for (node, field, to) in [
        (w.root, F_MOOD, evening),
        (w.root, F_MOOD, night),
        (w.ground, F_GROUND_COLOURS, red),
    ] {
        seq += 1;
        let op = set(node, field, to.clone());
        let (got, _) = send(&mut ws, edit_intent(&w, creator, seq, version, op)).await;
        assert_eq!(got.kind, 1, "{got:?}");
        holds(node, field, &to);
        seq += 1;
        let undo = asked_intent(&w, creator, seq, got.version, &Asked::Undo);
        let got = send(&mut ws, undo).await.0;
        assert_eq!(got.kind, 1, "undone: {got:?}");
        holds(node, field, &Value::Array(Vec::new()));
        version = got.version;
    }
    // A weather that stays, with a fog; then one with that same end that says nothing of the fog, which would come back
    // with it: refused, until it says there is none.
    const STAYS: u64 = 9_000_000_000_000_000;
    let weather = |kind: &str, fog: Option<Vec<Value>>| {
        use replica::{mood::F_FOG, sky};
        let mut ops: Vec<Op> = [
            (sky::F_WEATHER, Value::Text(Name::new(kind).unwrap())),
            (sky::F_CLOUD, Value::Uint(90)),
            (sky::F_RAIN, Value::Uint(0)),
            (sky::F_WIND, Value::Uint(20)),
            (sky::F_WEATHER_UNTIL, Value::Uint(STAYS)),
        ]
        .into_iter()
        .map(|(field, to)| set(w.root, field, to))
        .collect();
        ops.extend(fog.map(|f| set(w.root, F_FOG, Value::Array(f))));
        ops
    };
    let foggy = vec![Value::Uint(70), Value::Uint(STAYS)];
    for (ops, refused) in [
        (weather("souls:cloudy", Some(foggy)), false),
        (weather("souls:clear", None), true),
        (weather("souls:clear", Some(Vec::new())), false),
    ] {
        seq += 1;
        let asked = edit_batch_intent(&w, creator, seq, version, ops);
        let (got, _) = send(&mut ws, asked).await;
        let want = if refused {
            sim::edit::weather::PARTIAL
        } else {
            ""
        };
        assert_eq!(got.reason, want, "{got:?}");
        assert_eq!(got.kind, 1 + u64::from(refused), "{got:?}");
        version = got.version;
    }
    drop(s);
}
