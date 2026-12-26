//! #10933: a movement of a creator's own, as data, on a served world. A god defines a board whose form is done with the
//! board's own salute, made of keys, and then with a common wave; a Soul does it, and the record that viewers draw from
//! names the salute in full. A second kind makes the board's salute by that full name. A record past a limit is refused
//! by the world itself, at whatever path the fault is, and so is a movement made at a point of a thing. A Soul with a
//! loaf in one hand salutes with the other, and is refused a movement of both. The same is true after the world is
//! started again.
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

/// A movement of the hands at `hands`, `[left, right]` as JSON, with `more` keys of its own.
fn raised(hands: &str, more: &str) -> String {
    format!(
        r#"{{"claims":["manipulator"],"blocks":["manipulator"],"cancels_on":["claim_taken"],"effector":"hand",
        "reach_mm":700,"phases":{{"start_up_us":500000,"recovery_us":900000}}{more},
        "draw":{{"keys":[{{"at_permille":0,"hands":{hands}}},{{"at_permille":500,"hands":{hands}}}]}}}}"#
    )
}

/// A thing of kind `kind` with `moves` of its own, whose form `greet` makes `steps`.
fn board(kind: &str, moves: &str, steps: &str) -> String {
    format!(
        r#"{{"format":"souls-entry/1","kind":"{kind}","owner":"thing",
        "points":{{"knob":{{"role":"contact","at_mm":[0,900,0]}}}},
        "geometry":{{"bounds_mm":[300,900,300]}},"moves":{moves},
        "forms":{{"greet":{{"who":"anyone","starts":"act","steps":[{steps}]}}}},
        "motion":{{"how":"fixed"}},"loose":{{"ever":true}}}}"#
    )
}

fn step(mv: &str) -> String {
    format!(r#"{{"step":"move","move":"{mv}"}}"#)
}

fn define(w: &Seeded, record: &str) -> Op {
    Op::Place {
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
    }
}

/// The movements of `body` that viewers were told of, in order: each record's name and the hands it holds.
fn made(w: &Seeded, body: Id) -> Vec<(String, Vec<String>)> {
    all_parts(w)
        .into_iter()
        .flat_map(|p| p.effects)
        .flat_map(|e| e.events.into_iter().flatten())
        .filter(|v| {
            v.name.as_str() == "souls:form-move" && v.fields.get(&2) == Some(&body.to_value())
        })
        .filter_map(|v| {
            let Some(Value::Map(r)) = v.fields.get(&3) else {
                return None;
            };
            let text = |v: &Value| match v {
                Value::Text(n) => n.as_str().to_owned(),
                Value::Bytes(b) => String::from_utf8_lossy(b).into_owned(),
                v => panic!("not text: {v:?}"),
            };
            let limbs: Vec<String> = match r.get(&4) {
                Some(Value::Array(l)) => l.iter().map(text).collect(),
                _ => Vec::new(),
            };
            let hands = limbs.into_iter().filter(|l| l.contains("hand")).collect();
            Some((text(r.get(&2)?), hands))
        })
        .collect()
}

fn names(made: &[(String, Vec<String>)]) -> Vec<&str> {
    made.iter().map(|(n, _)| n.as_str()).collect()
}

/// A god of the served world, whose edits are sent one after another.
struct God {
    ws: Ws,
    actor: Actor,
    sequence: u64,
}

impl God {
    async fn edit(&mut self, w: &Seeded, ops: Vec<Op>) -> Got {
        self.sequence += 1;
        let version = served_copy(w).0.version();
        let bytes = edit_batch_intent(w, self.actor, self.sequence, version, ops);
        send(&mut self.ws, bytes).await.0
    }

    /// Defines `record`, which the world takes: its full name.
    async fn defines(&mut self, w: &Seeded, record: &str) -> String {
        let got = self.edit(w, vec![define(w, record)]).await;
        assert_eq!(got.kind, 1, "defined: {got:?}");
        defined::read(record.as_bytes(), &|_| false).unwrap().full
    }

    /// Defines `record`, which the world refuses as `kind.invalid`, its words holding each of `words`.
    async fn refused(&mut self, w: &Seeded, record: &str, words: [&str; 2]) {
        let got = self.edit(w, vec![define(w, record)]).await;
        refused_as(&got, "kind.invalid", words[0]);
        for word in words {
            assert!(got.detail.contains(word), "{word:?}: {}", got.detail);
        }
    }

    /// One of `kind` on the open ground, `x` µm along.
    async fn places(&mut self, w: &Seeded, kind: &str, x: i64) -> Id {
        let op = Op::Place {
            name: 1,
            kind: Name::new(kind).unwrap(),
            parent: Ref::Node(w.ground),
            at: Spot {
                slot: None,
                position: v3(x, 0, 6 * M),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: w.ground,
                    height: 0,
                },
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
        let got = self.edit(w, vec![op]).await;
        assert_eq!(got.kind, 1, "{kind} is placed: {got:?}");
        got.names[&1]
    }
}

fn walked(h: &mut Hand, w: &Seeded, x: i64) {
    h.walk_to(w.ground, v3(x, 0, 6 * M));
    let got = socket_end(&mut h.s);
    assert_eq!(got.kind, 1, "the Soul walks: {got:?}");
}

fn does(h: &mut Hand, verb: &str, thing: Id) -> Got {
    h.send(verb, thing, BTreeMap::new());
    socket_end(&mut h.s)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_souls_act_is_made_with_a_movement_its_world_defined_and_again_after_a_restart() {
    let d = scratch("ownmv");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    std::fs::copy(
        kinds.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .unwrap();
    let facts = testworld::generate(1, 0).unwrap().text;
    let w = seed_entries(&d, &facts, 1, (5, 5), Some(&entries));
    let (id, actor) = creator(0xda);
    static_creator(&w, id);
    let socket = d.join("s");
    let process = serve_with(&w, &socket, None);
    process.line("listening ", 120);
    let meta = json::parse(&std::fs::read_to_string(w.dir.join("world.json")).unwrap()).unwrap();
    let scope: [u8; 16] =
        replica::encode::from_hex(meta.get("souls_scope").and_then(json::Value::str).unwrap())
            .unwrap()
            .try_into()
            .unwrap();
    let (url, tokens) = gateway(&socket, &[actor]).await;
    let mut god = God {
        ws: sign_in(&url, &tokens[0]).await,
        actor,
        sequence: 0,
    };

    // The world itself refuses what is past a limit, whatever sent it.
    let table = |n: &str, hands: &str, more: &str| format!(r#"{{"{n}":{}}}"#, raised(hands, more));
    let salute = table("salute", "[null,[180,90,190]]", "");
    let both = step("salute") + "," + &step("wave");
    let far = table("salute", "[null,[180,90,900]]", "");
    let lying = table("salute", "[null,[180,90,190]]", r#","ground":true"#);
    let at_a_point = r#"{"step":"move","move":"salute","at":"knob"}"#;
    for (moves, steps, words) in [
        (&far, &*both, ["moves.salute.draw.keys.0.hands.1", "700 mm"]),
        (&lying, &both, ["moves.salute.ground", "where it stands"]),
        (
            &salute,
            &step("salut"),
            ["forms.greet.steps.0.move", "salute"],
        ),
        (&salute, at_a_point, ["forms.greet.steps.0.at", "leave"]),
    ] {
        god.refused(&w, &board("mine:board", moves, steps), words)
            .await;
    }

    let full = god.defines(&w, &board("mine:board", &salute, &both)).await;
    let named = format!("{full}/salute");
    // Another kind makes it by its full name; one that the board has not is refused, saying which it has.
    let two = |a: &str, b: &str| format!("{{{a},{b}}}");
    let cheer = two(
        &format!(r#""hail":{}"#, raised("[[180,90,190],null]", "")),
        &format!(
            r#""cheer_on":{}"#,
            raised("[[180,90,190],[180,90,190]]", "")
        ),
    );
    let unknown = step(&format!("{full}/bow_low"));
    god.refused(
        &w,
        &board("mine:post", &cheer, &unknown),
        ["bow_low", "that kind has salute"],
    )
    .await;
    let steps = [step(&named), step("hail"), step("cheer_on")].join(",");
    let post_kind = god.defines(&w, &board("mine:post", &cheer, &steps)).await;
    let loaf = std::fs::read_to_string(kinds.join("food/loaf_quarter.json")).unwrap();
    let loaf = loaf.replacen("eden:loaf_quarter", "mine:loaf", 1);
    let loaf_kind = god.defines(&w, &loaf).await;
    let at = god.places(&w, &full, 6 * M).await;
    let post = god.places(&w, &post_kind, 8 * M).await;
    let loaf = god.places(&w, &loaf_kind, 10 * M).await;
    // Its movement is in use, so the board's kind stays while the post is defined.
    let definition = defined::nodes(served_copy(&w).0.tree())
        .into_iter()
        .find(|(_, f, _)| *f == full)
        .map(|(id, ..)| id)
        .unwrap();
    let gone = [at, definition].map(|id| Op::Remove {
        node: Ref::Node(id),
    });
    let got = god.edit(&w, gone.to_vec()).await;
    refused_as(&got, "kind.in-use", "the board's kind is removed");
    let words = "mine:post still uses the movement salute of mine:board";
    assert!(got.detail.contains(words), "{}", got.detail);

    let mut h = Hand::new(&socket, &w, Id::new(Scope(scope), 1).unwrap());
    walked(&mut h, &w, 5_600_000);
    let body = body_of(&w, h.soul);
    let got = does(&mut h, "mine:greet", at);
    assert_eq!(got.kind, 1, "the board's greeting: {got:?}");
    assert_eq!(names(&made(&w, body)), [&*named, "souls:wave"]);
    walked(&mut h, &w, 7_600_000);
    let got = does(&mut h, "mine:greet", post);
    assert_eq!(got.kind, 1, "the post's greeting: {got:?}");
    let then = made(&w, body);
    println!("made: {then:?}");
    let [hailed, cheered] = ["hail", "cheer_on"].map(|n| format!("{post_kind}/{n}"));
    assert_eq!(names(&then[2..]), [&*named, &*hailed, &*cheered]);
    // Each with the hand it is written for: `[left, right]`.
    let [left, right] = ["souls:hand-left", "souls:hand-right"];
    assert_eq!(then[2].1, [right], "{then:?}");
    assert_eq!(then[3].1, [left], "{then:?}");
    assert_eq!(then[4].1.len(), 2, "{then:?}");

    // A loaf in one hand: the salute and the hail are made with the other, whichever they are written for, and what
    // takes both hands is refused, by name.
    walked(&mut h, &w, 9_600_000);
    let got = does(&mut h, "mine:take", loaf);
    assert_eq!(got.kind, 1, "the loaf is taken: {got:?}");
    let slot = {
        let (copy, _) = served_copy(&w);
        let t = copy.tree();
        let n = t.node(t.handle(loaf).unwrap()).unwrap();
        assert_eq!(n.parent(), Some(body), "the loaf is in a hand");
        n.slot()
    };
    walked(&mut h, &w, 7_600_000);
    let before = made(&w, body).len();
    let got = does(&mut h, "mine:greet", post);
    println!("with a loaf in hand slot {slot:?}: {got:?}");
    refused_as(&got, "hands-full", "both hands, one of them full");
    assert!(got.detail.contains("cheer_on"), "{}", got.detail);
    let with = made(&w, body);
    assert_eq!(names(&with[before..]), [&*named, &*hailed], "not the cheer");
    assert_eq!(with[before].1, with[before + 1].1, "the empty hand");
    println!("made with a loaf in hand: {:?}", &with[before..]);

    // Started again, the world makes it as before.
    let (sequence, before) = (h.sequence, with.len());
    drop(h);
    drop(god.ws);
    drop(process);
    let process = serve_with(&w, &socket, None);
    process.line("listening ", 120);
    let mut h = Hand::new(&socket, &w, Id::new(Scope(scope), 1).unwrap());
    h.sequence = sequence;
    walked(&mut h, &w, 5_600_000);
    let got = does(&mut h, "mine:greet", at);
    assert_eq!(got.kind, 1, "the greeting after a restart: {got:?}");
    assert_eq!(names(&made(&w, body)[before..]), [&*named, "souls:wave"]);
    drop(process);
}
