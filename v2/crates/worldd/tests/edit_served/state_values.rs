//! #9928: a served world holds the state values that an edit brings to the entry of the thing's kind. One set of a
//! wrong value is refused with what the field takes. A batch, and a thing placed by itself (a clone of one thing is no
//! other on the wire), is never refused for one: the value is brought to one the field takes, and the receipt says what
//! became of it, checked only or committed. What the world holds already is not judged: a thing whose state is past its
//! most is edited as before, and an undo and a restart bring the world's own past back as it was written.

use super::*;
use replica::kinds::defined;

/// The campfire's state fields (`content/kinds/camp/campfire.json`): lit or not, and its fuel, 0 to 6.
const LIT: u64 = 28;
const FUEL: u64 = 29;
const TAKES: &str = "eden:campfire's fuel is a whole number, 0 to 6";

/// The test world with a thing at its middle that borrows the campfire's entry and holds 99 fuel, more than it can.
fn with_an_overfull_fire() -> String {
    let mut f = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    let hash = replica::encode::to_hex(&replica::ids::sha256(b"souls/testworld/test-stove@1"));
    let kind = format!(
        r#"{{"ref": "test-stove@1", "hash": "{hash}", "name": "test:stove", "form": "point"}}"#
    );
    let thing = r#"{"id": "stove", "def": "test-stove@1", "ref": "test-stove@1", "parent": null,
        "pose": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "a stove", "entry": "eden:campfire",
        "state": {"lit": true, "fuel": 99}}"#;
    for (k, v) in top.iter_mut() {
        match (k.as_str(), v) {
            ("kinds", json::Value::Arr(a)) => a.push(json::parse(&kind).unwrap()),
            ("things", json::Value::Arr(a)) => a.push(json::parse(thing).unwrap()),
            _ => {}
        }
    }
    f.to_json()
}

/// A creator at the gateway of a served world.
struct Creator<'a> {
    w: &'a Seeded,
    actor: Actor,
    ws: Ws,
    sequence: u64,
    version: u64,
}

impl Creator<'_> {
    /// `parameters` sent as an edit, again on `edit.stale`: its answer, and what its field 11 names.
    async fn ask(&mut self, parameters: BTreeMap<u64, Value>) -> (Got, Vec<String>) {
        loop {
            self.sequence += 1;
            let i = Intent {
                actor: self.actor,
                verb: Name::new(VERB).unwrap(),
                target: None,
                parameters: parameters.clone(),
                sequence: self.sequence,
                basis: basis(self.w.root.scope(), self.version),
                expiry: i64::MAX,
                resources: Vec::new(),
                fallbacks: Vec::new(),
                replaces: None,
                body: None,
                reflex: false,
            };
            put(&mut self.ws, encode(&i.to_value()).unwrap()).await;
            let frame = next(&mut self.ws).await;
            let got = read_answer(&frame);
            self.version = self.version.max(got.version);
            if got.reason == "edit.stale" {
                continue;
            }
            let Value::Map(frame) = &frame else {
                panic!("a frame")
            };
            let named = match frame.get(&2) {
                Some(Value::Map(a)) => match a.get(&11) {
                    Some(Value::Array(names)) => names.clone(),
                    _ => Vec::new(),
                },
                _ => panic!("an answer"),
            };
            let named = named.iter().map(|n| match n {
                Value::Text(t) => t.as_str().to_owned(),
                other => panic!("a name, not {other:?}"),
            });
            return (got, named.collect());
        }
    }

    async fn edit(&mut self, ops: Vec<Op>) -> (Got, Vec<String>) {
        self.ask(parameters(&ops)).await
    }

    /// `ops` taken with every value as it was sent.
    async fn plain(&mut self, ops: Vec<Op>, what: &str) -> Got {
        let (got, named) = self.edit(ops).await;
        assert_eq!((got.kind, got.detail.as_str()), (1, ""), "{what}: {got:?}");
        assert!(named.is_empty(), "{what}: {named:?}");
        got
    }

    /// `ops` taken, the receipt saying `words` of the values it brought to others.
    async fn brought(&mut self, ops: Vec<Op>, words: &str, what: &str) -> Got {
        let (got, named) = self.edit(ops).await;
        assert_eq!(
            (got.kind, got.detail.as_str()),
            (1, words),
            "{what}: {got:?}"
        );
        assert_eq!(named, ["souls:state-value"], "{what}");
        got
    }
}

fn set(node: Id, field: u64, to: Value) -> Op {
    Op::Set {
        node: Ref::Node(node),
        field,
        to,
    }
}

fn text(t: &str) -> Value {
    Value::Text(Name::new(t).unwrap())
}

/// One of `kind` on the open ground at `(x, z)` m.
fn at(w: &Seeded, name: u64, kind: &str, (x, z): (i64, i64), fields: &[(u64, Value)]) -> Op {
    Op::Place {
        name,
        kind: Name::new(kind).unwrap(),
        parent: Ref::Node(w.ground),
        at: Spot {
            slot: None,
            position: Vec3::new(x * M, 0, z * M),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: w.ground,
                height: 0,
            },
        },
        audience: Audience::Everyone,
        fields: fields.iter().cloned().collect(),
    }
}

/// Field `field` of each of `nodes`, as the world's log holds it.
fn held(w: &Seeded, field: u64, nodes: &[Id]) -> Vec<Option<Value>> {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    let of = |id: &Id| t.node(t.handle(*id)?)?.fields().get(&field).cloned();
    nodes.iter().map(of).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn i9928_an_edit_brings_no_state_value_that_the_things_kind_does_not_take() {
    let f = with_an_overfull_fire();
    let stove = import_eden::load(&f).unwrap().nodes["stove"];
    let d = scratch("state-values");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds/camp/campfire.json"),
        entries.join("campfire.json"),
    )
    .unwrap();
    let w = seed_entries(&d, &f, 1, (-40, 30), Some(&entries));
    let (id, actor) = creator(0xc9);
    static_creator(&w, id);
    let socket = d.join("s");
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let fire = rules
        .kinds
        .keys()
        .find(|k| replica::world_model::plain(k) == "eden:campfire")
        .expect("the world pins eden:campfire")
        .clone();
    let (url, tokens) = gateway(&socket, &[actor]).await;
    let mut c = Creator {
        w: &w,
        actor,
        ws: sign_in(&url, &tokens[0]).await,
        sequence: 0,
        version: 0,
    };
    let one = |v: Value| vec![Some(v)];
    let six = Value::Uint(6);

    // What the world holds already is not judged: its fire is put out with 99 on it, and nothing is said of them.
    assert_eq!(held(&w, FUEL, &[stove]), one(Value::Uint(99)), "as seeded");
    c.plain(vec![set(stove, LIT, Value::Uint(0))], "a value it takes")
        .await;
    assert_eq!(held(&w, FUEL, &[stove]), one(Value::Uint(99)), "it stands");

    // One wrong value by itself is refused with what the field takes, and nothing is written.
    let (before, _) = served_copy(&w);
    for (field, to, words) in [
        (FUEL, Value::Uint(50), format!("{TAKES}, not 50")),
        (FUEL, text("eden:plenty"), format!("{TAKES}, not plenty")),
        (
            LIT,
            text("eden:yes"),
            "eden:campfire's lit is true or false, not yes".to_owned(),
        ),
    ] {
        let (got, named) = c.edit(vec![set(stove, field, to)]).await;
        assert_eq!(
            (got.kind, got.reason.as_str(), got.detail.as_str()),
            (2, "state.value", words.as_str()),
            "{got:?}"
        );
        assert!(named.is_empty(), "{named:?}");
    }
    for field in [LIT, FUEL] {
        let was = before.tree();
        let was = was.node(was.handle(stove).unwrap()).unwrap();
        let was = was.fields().get(&field).cloned();
        assert_eq!(held(&w, field, &[stove]), [was], "field {field} stays");
    }

    // A batch with the same values is taken: checked only it says what becomes of them and writes nothing, then it is
    // committed with the values the fields take.
    let batch = vec![
        set(stove, FUEL, Value::Uint(50)),
        set(stove, LIT, text("eden:yes")),
    ];
    let words =
        format!("{TAKES}: 50 becomes 6; eden:campfire's lit is true or false: yes becomes false");
    let check = replica::edit::wire::with_check(parameters(&batch), true);
    let (got, named) = c.ask(check).await;
    assert_eq!((got.kind, &got.detail), (1, &words), "checked: {got:?}");
    assert_eq!(named, ["souls:state-value"]);
    assert_eq!(held(&w, FUEL, &[stove]), one(Value::Uint(99)), "a check");
    c.brought(batch, &words, "the batch").await;
    assert_eq!(held(&w, FUEL, &[stove]), one(six.clone()));
    assert_eq!(held(&w, LIT, &[stove]), one(Value::Uint(0)));

    // Its undo brings the 99 back as they were written, and the redo what the batch wrote.
    for (asked, fuel) in [(Asked::Undo, 99), (Asked::Redo, 6)] {
        let (got, named) = c.ask(parameters_of(&asked)).await;
        assert_eq!((got.kind, got.detail.as_str()), (1, ""), "{got:?}");
        assert!(named.is_empty(), "{named:?}");
        assert_eq!(held(&w, FUEL, &[stove]), one(Value::Uint(fuel)));
    }

    // A thing placed by itself, as a clone of one thing is, and three in one batch, as an import places them.
    let full = [(FUEL, Value::Uint(99)), (LIT, Value::Uint(1))];
    let words = format!("{TAKES}: 99 becomes 6");
    let got = c
        .brought(
            vec![at(&w, 1, &fire, (-20, 20), &full)],
            &words,
            "a thing placed by itself",
        )
        .await;
    let alone = got.names[&1];
    let import = (1..=3)
        .map(|n| at(&w, n, &fire, (-20 + 10 * n as i64, 20), &full))
        .chain([at(&w, 4, &fire, (20, 0), &[(FUEL, Value::Uint(3))])])
        .collect();
    let got = c
        .brought(import, &format!("{words} (3 times)"), "an import")
        .await;
    let fires: Vec<Id> = [alone].into_iter().chain(got.names.into_values()).collect();
    let mut fuel = vec![Some(six.clone()); 4];
    fuel.push(Some(Value::Uint(3)));
    assert_eq!(held(&w, FUEL, &fires), fuel, "what the import stores");
    assert_eq!(held(&w, LIT, &fires[..1]), one(Value::Uint(1)));

    // A kind of the creator's own, defined in the batch that places one of it, and a set of the placed one after.
    let record = r#"{"format":"souls-entry/1","kind":"garden:valve","owner":"thing","state":{"flow":{"n":28,"type":"enum","values":["shut","open"],"default":"shut","audience":{"rule":"everyone"}}},"geometry":{"bounds_mm":[300,300,300]},"text":{"name":"valve"}}"#;
    let valve = defined::read(record.as_bytes(), &|_| false).unwrap().full;
    let define = Op::Place {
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
    let ajar = [(28, text("garden:ajar"))];
    let got = c
        .brought(
            vec![define, at(&w, 2, &valve, (20, -20), &ajar)],
            "garden:valve's flow is one of shut, open: ajar becomes shut",
            "a kind and one of it",
        )
        .await;
    let placed = got.names[&2];
    assert_eq!(held(&w, 28, &[placed]), one(text("garden:shut")));
    let (got, _) = c.edit(vec![set(placed, 28, text("garden:ajar"))]).await;
    assert_eq!(
        (got.reason.as_str(), got.detail.as_str()),
        (
            "state.value",
            "garden:valve's flow is one of shut, open, not ajar"
        )
    );
    c.plain(vec![set(placed, 28, text("garden:open"))], "a name it has")
        .await;

    // The world started again from its log, with the 99 in its past, holds what it held.
    let fields = |w: &Seeded| (held(w, FUEL, &fires), held(w, FUEL, &[stove]));
    let before = fields(&w);
    drop(s);
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    assert_eq!(fields(&w), before, "after a restart");
}
