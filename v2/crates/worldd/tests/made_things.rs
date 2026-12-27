//! #11041: an act makes a thing of a creator's own kind with its fields set, on a served world. A god defines a candle, a
//! mug and a hearth. A Soul with a candle in its hand lights it at the hearth: the candle it held is gone and the one it
//! holds now is lit, in the world's record, and again after the world is started anew. A mug is made with an amount in it
//! and a named state, and a candle of the library's is made lit too. An act that never could make its thing is refused
//! where it is defined, in words that say what to write.
#![allow(clippy::disallowed_methods, dead_code)]
include!("creator_restart/support.rs");
include!("creator_geometry/actor.rs");

use replica::kinds::defined;

const M: i64 = 1_000_000;

fn all_parts(w: &Seeded) -> Vec<replica::effects::Part> {
    sim::log::recover(&std::fs::read(w.dir.join("log")).unwrap())
        .unwrap()
        .records
        .into_iter()
        .filter(|r| !sim::recorder::is_input(r))
        .map(|r| replica::effects::Part::read(&r).unwrap())
        .collect()
}

/// A thing of kind `kind` that one hand holds, with the state fields `state`.
fn small(kind: &str, state: &str) -> String {
    format!(
        r#"{{"format":"souls-entry/1","kind":"{kind}","owner":"thing","state":{state},
        "points":{{"grip":{{"role":"grip","at_mm":[0,70,0]}}}},
        "geometry":{{"bounds_mm":[80,200,80]}},
        "forms":{{"take":{{"who":"anyone","starts":"act","needs":[{{"need":"hand","free":true}}],
          "steps":[{{"step":"take"}}],
          "effects":[{{"change":"reparent","what":"this","into":"actor_hand","event":"taken"}}]}}}},
        "motion":{{"how":"one_hand"}},"loose":{{"ever":true}}}}"#
    )
}

const LIT: &str =
    r#"{"lit":{"n":28,"type":"bool","default":false,"audience":{"rule":"everyone"}}}"#;
const FILLED: &str = r#"{"tea":{"n":28,"type":"int","unit":"g","default":0,"min":0,"max":300,"audience":{"rule":"everyone"}},
    "taste":{"n":29,"type":"enum","values":["plain","minty"],"default":"plain","audience":{"rule":"everyone"}}}"#;
/// The same named state, its names listed with their namespace.
const NAMED: &str = r#"{"taste":{"n":29,"type":"enum","values":["mine:plain","mine:minty"],
    "default":"mine:plain","audience":{"rule":"everyone"}}}"#;

/// The effect that makes a `kind` into the Soul's hand with `set`, a list of fields.
fn makes(kind: &str, set: &str) -> String {
    format!(
        r#"{{"change":"create","kind":"{kind}","into":"actor_hand","set":[{set}],"event":"made"}}"#
    )
}

fn at(field: &str, to: &str) -> String {
    format!(r#"{{"field":"{field}","to":{to}}}"#)
}

/// A low hearth, whose acts `forms` each have the effects they are given with.
fn hearth(forms: &[(&str, &str)]) -> String {
    let forms: Vec<String> = forms
        .iter()
        .map(|(name, effects)| {
            format!(
                r#""{name}":{{"who":"anyone","starts":"act","needs":[],"steps":[],"effects":[{effects}]}}"#
            )
        })
        .collect();
    format!(
        r#"{{"format":"souls-entry/1","kind":"mine:hearth","owner":"thing",
        "geometry":{{"bounds_mm":[600,300,600]}},"forms":{{{}}},
        "motion":{{"how":"fixed"}},"loose":{{"ever":true}}}}"#,
        forms.join(",")
    )
}

/// The god of the served world, whose edits are sent one after another.
struct God {
    ws: Ws,
    actor: Actor,
    sequence: u64,
}

impl God {
    async fn edit(&mut self, w: &Seeded, op: Op) -> Got {
        self.sequence += 1;
        let version = served_copy(w).0.version();
        let bytes = edit_batch_intent(w, self.actor, self.sequence, version, vec![op]);
        send(&mut self.ws, bytes).await.0
    }

    async fn define(&mut self, w: &Seeded, record: &str) -> Got {
        let op = Op::Place {
            name: 1,
            kind: Name::new(&defined::kind().0).unwrap(),
            parent: Ref::Node(w.root),
            at: Spot {
                slot: None,
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::None,
            },
            audience: Audience::Everyone,
            fields: BTreeMap::from([(defined::ENTRY, Value::Bytes(record.as_bytes().to_vec()))]),
        };
        self.edit(w, op).await
    }

    /// Defines `record`, which the world takes: its full name.
    async fn defines(&mut self, w: &Seeded, record: &str) -> String {
        let got = self.define(w, record).await;
        assert_eq!(got.kind, 1, "defined: {got:?}");
        defined::read(record.as_bytes(), &|_| false).unwrap().full
    }

    /// One of `kind` on the open ground, `x` m along.
    async fn places(&mut self, w: &Seeded, kind: &str, x: i64) -> Id {
        let op = Op::Place {
            name: 1,
            kind: Name::new(kind).unwrap(),
            parent: Ref::Node(w.ground),
            at: Spot {
                slot: None,
                position: v3(x * M, 0, 6 * M),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: w.ground,
                    height: 0,
                },
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
        let got = self.edit(w, op).await;
        assert_eq!(got.kind, 1, "{kind} is placed: {got:?}");
        got.names[&1]
    }
}

fn does(h: &mut Hand, verb: &str, thing: Id) {
    h.send(verb, thing, BTreeMap::new());
    let got = socket_end(&mut h.s);
    println!("{verb}: {} {} {}", got.kind, got.reason, got.detail);
    assert_eq!(got.kind, 1, "{verb}: {got:?}");
}

/// What `body` holds, as the world's log has it: each thing's id, its plain kind and its own fields 28 and 29.
fn held(w: &Seeded, body: Id) -> Vec<(Id, String, Option<Value>, Option<Value>)> {
    let (copy, _) = served_copy(w);
    let state = copy.tree().to_state();
    let mut held: Vec<_> = (state.nodes.iter())
        .filter(|(_, n)| n.parent == Some(body) && !n.kind.as_str().starts_with("souls:"))
        .map(|(id, n)| {
            let kind = replica::world_model::plain(n.kind.as_str()).to_owned();
            let field = |k: u64| n.fields.get(&k).cloned();
            (*id, kind, field(28), field(29))
        })
        .collect();
    held.sort_by(|a, b| a.1.cmp(&b.1));
    held
}

#[tokio::test(flavor = "multi_thread")]
async fn an_act_makes_a_creators_thing_with_its_fields_and_again_after_a_restart() {
    let d = scratch("madething");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    for kind in ["body/humanoid.json", "lights/candle.json"] {
        let to = entries.join(Path::new(kind).file_name().unwrap());
        std::fs::copy(kinds.join(kind), to).unwrap();
    }
    let facts = testworld::generate(1, 0).unwrap().text;
    let w = seed_entries(&d, &facts, 1, (5, 5), Some(&entries));
    let (id, actor) = creator(0xdb);
    static_creator(&w, id);
    let socket = d.join("s");
    let process = serve_with(&w, &socket, None);
    process.line("listening ", 120);
    let library = {
        let (_, rules) = served_copy(&w);
        let mut names = rules.kinds.keys();
        names
            .find(|k| k.starts_with("eden:candle@"))
            .expect("the library's candle")
            .clone()
    };
    let (url, tokens) = gateway(&socket, &[actor]).await;
    let mut god = God {
        ws: sign_in(&url, &tokens[0]).await,
        actor,
        sequence: 0,
    };
    let candle = god.defines(&w, &small("mine:candle", LIT)).await;
    let mug = god.defines(&w, &small("mine:mug", FILLED)).await;
    let cup = god.defines(&w, &small("mine:cup", NAMED)).await;

    // What never could be made is refused where it is defined: the act, what is wrong and what to write.
    let two = |a: &str, b: &str| format!("{a},{b}");
    for (effect, words) in [
        (
            makes("mine:candle", &at("lit", "true")),
            format!("warm: creates mine:candle: write the full name, {candle}"),
        ),
        (
            makes("eden:candle", &at("lit", "true")),
            format!("warm: creates eden:candle: write the full name, {library}"),
        ),
        (
            makes("mine:lamp", &at("lit", "true")),
            "warm: creates mine:lamp, a kind this world neither pins nor defines".to_owned(),
        ),
        (
            makes(&candle, &at("burning", "true")),
            "warm: a new mine:candle is given lit, not burning".to_owned(),
        ),
        (
            makes(&library, &at("burning", "true")),
            "warm: a new eden:candle is given lit, not burning".to_owned(),
        ),
        (
            makes(&candle, &at("lit", "1")),
            "warm: mine:candle's lit is true or false, not 1".to_owned(),
        ),
        (
            makes(&mug, &two(&at("taste", "\"minty\""), &at("tea", "400"))),
            "warm: mine:mug's tea is a whole number, 0 to 300, not 400".to_owned(),
        ),
        (
            makes(&mug, &at("taste", "\"salty\"")),
            "warm: mine:mug's taste is one of plain, minty, not salty".to_owned(),
        ),
    ] {
        let record = hearth(&[("warm", &effect)]);
        let got = god.define(&w, &record).await;
        println!("refused: {}", got.detail);
        refused_as(&got, "kind.effects", &words);
        assert!(got.detail.contains(&words), "{words:?}: {}", got.detail);
        // One that a world took before this was looked at is read as it was, so it goes on standing.
        let took = defined::read(record.as_bytes(), &|_| false).unwrap();
        assert!(defined::stored(&took.full, &took.bytes).is_some());
    }

    let snuffed = r#"{"change":"remove","what":{"held":"mine:candle"},"event":"swapped"}"#;
    let lit = makes(&candle, &at("lit", "true"));
    let brewed = two(&at("tea", "250"), &at("taste", "\"minty\""));
    let record = hearth(&[
        ("light", &two(snuffed, &lit)),
        ("brew", &makes(&mug, &brewed)),
        ("lend", &makes(&library, &at("lit", "true"))),
        (
            "tidy",
            r#"{"change":"remove","what":{"held":"mine:mug"},"event":"tidied"}"#,
        ),
        ("pour", &makes(&cup, &at("taste", "\"minty\""))),
        (
            "rinse",
            r#"{"change":"remove","what":{"held":"mine:cup"},"event":"rinsed"}"#,
        ),
    ]);
    let hearth_kind = god.defines(&w, &record).await;
    let fire = god.places(&w, &hearth_kind, 6).await;
    let unlit = god.places(&w, &candle, 8).await;

    let soul = {
        let meta = std::fs::read_to_string(w.dir.join("world.json")).unwrap();
        let meta = json::parse(&meta).unwrap();
        let scope = meta.get("souls_scope").and_then(json::Value::str).unwrap();
        let scope: [u8; 16] = (replica::encode::from_hex(scope).unwrap())
            .try_into()
            .unwrap();
        Id::new(Scope(scope), 1).unwrap()
    };
    let mut h = Hand::new(&socket, &w, soul);
    let to = |h: &mut Hand, x: i64| {
        h.walk_to(w.ground, v3(x, 0, 6 * M));
        let got = socket_end(&mut h.s);
        assert_eq!(got.kind, 1, "the Soul walks: {got:?}");
    };
    to(&mut h, 7_600_000);
    does(&mut h, "mine:take", unlit);
    let body = body_of(&w, h.soul);
    let before = held(&w, body);
    assert_eq!(before.len(), 1, "{before:?}");
    assert_eq!(before[0].0, unlit);
    assert_ne!(before[0].2, Some(Value::Uint(1)), "not lit yet");
    to(&mut h, 6_700_000);
    does(&mut h, "mine:light", fire);
    let now = held(&w, body);
    println!("lit: {now:?}");
    assert_eq!(now.len(), 1, "one candle for the other: {now:?}");
    assert_ne!(now[0].0, unlit, "a new thing");
    assert_eq!(
        (&*now[0].1, &now[0].2),
        ("mine:candle", &Some(Value::Uint(1)))
    );
    does(&mut h, "mine:brew", fire);
    let now = held(&w, body);
    println!("brewed: {now:?}");
    let minty = Value::Text(Name::new("mine:minty").unwrap());
    assert_eq!(now.len(), 2, "{now:?}");
    assert_eq!(&*now[1].1, "mine:mug");
    assert_eq!(
        (&now[1].2, &now[1].3),
        (&Some(Value::Uint(250)), &Some(minty.clone()))
    );
    does(&mut h, "mine:tidy", fire);
    does(&mut h, "mine:pour", fire);
    let now = held(&w, body);
    println!("poured: {now:?}");
    assert_eq!(
        (&*now[1].1, &now[1].3),
        ("mine:cup", &Some(minty)),
        "a name of a list that has them with their namespace"
    );
    does(&mut h, "mine:rinse", fire);
    // The library's own, which an act could make with its fields before, still is.
    does(&mut h, "mine:lend", fire);
    let now = held(&w, body);
    println!("lent: {now:?}");
    assert_eq!(now.len(), 2, "{now:?}");
    assert_eq!(
        (&*now[0].1, &now[0].2),
        ("eden:candle", &Some(Value::Uint(1)))
    );

    // Started again: what was made is as it was, and the act makes another.
    let sequence = h.sequence;
    drop(h);
    drop(god.ws);
    drop(process);
    let process = serve_with(&w, &socket, None);
    process.line("listening ", 120);
    assert_eq!(held(&w, body), now, "after a restart");
    let mut h = Hand::new(&socket, &w, soul);
    h.sequence = sequence;
    does(&mut h, "mine:light", fire);
    let again = held(&w, body);
    println!("again: {again:?}");
    assert_eq!(again.len(), 2, "{again:?}");
    assert_ne!(again[1].0, now[1].0, "another candle");
    assert_eq!(
        (&*again[1].1, &again[1].2),
        ("mine:candle", &Some(Value::Uint(1)))
    );
    drop(process);
}
