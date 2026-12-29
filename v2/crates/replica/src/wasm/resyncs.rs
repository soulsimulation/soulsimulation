//! #8471: [`edit_check`] keeps what it read of the copy's records by their hashes, and the kinds text it last read.
//! These checks change the copy between checks, by syncing it again from a small hand-made world, and compare each
//! verdict with the same check on a fresh copy of the same copy, which has read nothing before. Exported
//! only with the `vectors` feature; `v2/tools/ci.sh`'s `edit-check-resyncs` step runs it in Node.

use super::{WasmCopy, edit_check, id_text};
use crate::effects::Refusal;
use crate::encode::{Name, Value, encode};
use crate::ids::{Hash, Id, Purpose, Scope};
use crate::kinds::defined;
use crate::sync::Source;
use crate::world_model::parse_kinds;
use std::collections::{BTreeMap, BTreeSet};
use wasm_bindgen::prelude::wasm_bindgen;

/// A node of the hand-made world: its kind's full name, its parent, its fields, and the fields kept in records of
/// their own (big fields, key 0).
struct Node {
    kind: String,
    parent: Option<u64>,
    fields: BTreeMap<u64, Value>,
    big: BTreeMap<u64, Value>,
    /// The links it owns, each with its type and its ends.
    owned: Vec<(u64, &'static str, [u64; 2])>,
}

/// A world's nodes, sealed into records the way the copy reads them, with some records withheld.
#[derive(Default)]
struct World {
    nodes: BTreeMap<u64, Node>,
    records: BTreeMap<Vec<u8>, Vec<u8>>,
    root: Option<Vec<u8>>,
    withheld: BTreeSet<Vec<u8>>,
}

fn id(n: u64) -> Id {
    Id::new(Scope([0x5e; 16]), n).expect("a counter in range")
}

fn text(t: &str) -> Value {
    Value::Text(Name::new(t).expect("a name"))
}

impl World {
    fn put(&mut self, n: u64, kind: &str, parent: Option<u64>) {
        let node = Node {
            kind: kind.to_owned(),
            parent,
            fields: BTreeMap::new(),
            big: BTreeMap::new(),
            owned: Vec::new(),
        };
        self.nodes.insert(n, node);
    }

    fn keep(&mut self, record: Value) -> Vec<u8> {
        let bytes = encode(&record).expect("a record");
        let hash = Hash::of(Purpose::StatePrivate, &bytes).to_bytes();
        self.records.insert(hash.clone(), bytes);
        hash
    }

    /// Each node's record, children first, from the root down.
    fn seal(&mut self) {
        let root = self
            .nodes
            .iter()
            .find(|(_, x)| x.parent.is_none())
            .map(|(n, _)| *n);
        self.root = root.map(|r| self.sealed(r));
    }

    fn sealed(&mut self, n: u64) -> Vec<u8> {
        let below: Vec<u64> = self
            .nodes
            .iter()
            .filter(|(_, x)| x.parent == Some(n))
            .map(|(c, _)| *c)
            .collect();
        let children: Vec<Value> = below
            .into_iter()
            .map(|c| Value::Bytes(self.sealed(c)))
            .collect();
        let (kind, parent, fields, big) = {
            let x = &self.nodes[&n];
            (x.kind.clone(), x.parent, x.fields.clone(), x.big.clone())
        };
        let mut m = BTreeMap::from([
            (1, id(n).to_value()),
            (2, text(&kind)),
            (6, Value::Map(fields)),
        ]);
        if let Some(p) = parent {
            m.insert(3, id(p).to_value());
        }
        let owned = self.nodes[&n].owned.iter().map(|(link, ty, ends)| {
            let ends = Value::Array(ends.iter().map(|e| id(*e).to_value()).collect());
            let link_of = Value::Map(BTreeMap::from([(1, text(ty)), (2, ends)]));
            Value::Array(vec![id(*link).to_value(), link_of])
        });
        let owned: Vec<Value> = owned.collect();
        if !owned.is_empty() {
            m.insert(9, Value::Array(owned));
        }
        if !children.is_empty() {
            m.insert(10, Value::Array(children));
        }
        if !big.is_empty() {
            let bigs = big
                .into_iter()
                .map(|(f, v)| {
                    let h = self.keep(Value::Map(BTreeMap::from([(
                        6,
                        Value::Map(BTreeMap::from([(f, v)])),
                    )])));
                    Value::Array(vec![Value::Uint(f), Value::Bytes(h)])
                })
                .collect();
            m.insert(0, Value::Array(bigs));
        }
        self.keep(Value::Map(m))
    }

    /// The hash of the record that holds big field `field` of node `n`, as last sealed.
    fn big_record(&self, n: u64, field: u64) -> Vec<u8> {
        let v = self.nodes[&n].big[&field].clone();
        let bytes = encode(&Value::Map(BTreeMap::from([(
            6,
            Value::Map(BTreeMap::from([(field, v)])),
        )])))
        .expect("a record");
        Hash::of(Purpose::StatePrivate, &bytes).to_bytes()
    }

    /// The copy, synced again from the world as it is now.
    fn sync(&self, copy: &mut WasmCopy) {
        copy.copy.sync(&[id(0)], &mut Served(self)).expect("a sync");
    }
}

struct Served<'a>(&'a World);

impl Source for Served<'_> {
    fn hashes(&mut self, ids: &[Id]) -> Result<Vec<Option<Hash>>, Refusal> {
        let root = self.0.root.as_ref().expect("sealed");
        let bytes = &self.0.records[root];
        Ok(ids
            .iter()
            .map(|_| Some(Hash::of(Purpose::StatePrivate, bytes)))
            .collect())
    }

    fn records(&mut self, hashes: &[Vec<u8>]) -> Result<Vec<Vec<u8>>, Refusal> {
        Ok(hashes
            .iter()
            .map(|h| match self.0.withheld.contains(h) {
                true => Vec::new(),
                false => self.0.records.get(h).cloned().unwrap_or_default(),
            })
            .collect())
    }
}

/// One line for each check, `<stage> <batch> <kinds> <verdict's code> <same|DIFFERENT> <ok|WRONG: wanted ..>`: the
/// code is the long-lived copy's, `same` when a fresh copy's verdict is byte-identical, `ok` when it is the one the
/// stage expects.
#[wasm_bindgen(js_name = editCheckResyncs)]
pub fn edit_check_resyncs() -> String {
    let k1 = "{1: \"t:room\", 2: \"place\", 11: [\"t:box\"]}\n{1: \"t:box\", 2: \"thing\"}\n";
    let k2 = "{1: \"t:room\", 2: \"place\", 11: [\"t:box\"]}\n{1: \"t:lid\", 2: \"thing\"}\n";
    let pinned = parse_kinds(k1).expect("kinds text");
    let full = |plain: &str| {
        let at = format!("{plain}@");
        pinned
            .keys()
            .find(|k| k.starts_with(&at))
            .expect("pinned")
            .clone()
    };
    let (room, boxed) = (full("t:room"), full("t:box"));
    let own = format!("t:own@1220{}", "cd".repeat(32));
    let mut w = World::default();
    w.put(0, &room, None);
    // 1: a thing with a field of rows; 2 holds 3; 4 defines `own`, whose entry is a big field; 5 is an `own`.
    w.put(1, &boxed, Some(0));
    let rows = Value::Array(vec![Value::Array(vec![Value::Uint(1), Value::Uint(2)])]);
    w.nodes.get_mut(&1).expect("put").fields.insert(25, rows);
    w.put(2, &boxed, Some(0));
    w.put(3, &boxed, Some(2));
    w.put(4, &defined::kind().0, Some(0));
    let d = w.nodes.get_mut(&4).expect("put");
    d.fields.insert(defined::NAME, text(&own));
    d.big.insert(defined::ENTRY, Value::Bytes(vec![0xa0; 200]));
    w.put(5, &own, Some(0));
    w.seal();
    let (one, three, four, zero) = (
        id_text(id(1)),
        id_text(id(3)),
        id_text(id(4)),
        id_text(id(0)),
    );
    let batches: Vec<(&str, String)> = vec![
        (
            "rows-on-1",
            format!(r#"[{{"op":"rows","node":"{one}","field":25,"rows":[[3,4]]}}]"#),
        ),
        (
            "set-on-1",
            format!(r#"[{{"op":"set","node":"{one}","field":4,"value":7}}]"#),
        ),
        (
            "remove-2-then-set-3",
            format!(
                r#"[{{"op":"remove","node":"{}"}},{{"op":"set","node":"{three}","field":4,"value":7}}]"#,
                id_text(id(2))
            ),
        ),
        (
            "remove-the-definition",
            format!(r#"[{{"op":"remove","node":"{four}"}}]"#),
        ),
        (
            "place-a-box",
            format!(
                r#"[{{"op":"place","name":1,"kind":"{boxed}","in":"{zero}","at":[1000,0,1000],"fields":{{}}}}]"#
            ),
        ),
    ];
    let mut live = WasmCopy::default();
    let mut out = String::new();
    let code = |v: &str| {
        let at = v.find(r#""code":""#).map(|i| i + 8);
        at.and_then(|i| v[i..].split('"').next())
            .unwrap_or("ok")
            .to_owned()
    };
    let mut checks = |stage: &str,
                      w: &World,
                      live: &mut WasmCopy,
                      kinds: &[(&str, &str)],
                      want: &[(&str, &str)]| {
        w.sync(live);
        // Each check again on a fresh copy of the same copy, which has read nothing before.
        let fresh = |live: &WasmCopy, b: &str, k: &str| {
            let new = WasmCopy {
                copy: live.copy.clone(),
                ..WasmCopy::default()
            };
            edit_check(&new, b, k)
        };
        for (name, kinds_text) in kinds {
            for (batch, b) in &batches {
                let (got, again) = (edit_check(live, b, kinds_text), fresh(live, b, kinds_text));
                let wanted = want
                    .iter()
                    .find(|(n, _)| n == batch)
                    .map_or("ok", |(_, c)| *c);
                let wanted = if *name == "k2" && *batch == "place-a-box" {
                    "edit.kind-unknown"
                } else {
                    wanted
                };
                let c = code(&got);
                out.push_str(&format!(
                    "{stage} {batch} {name} {c} {} {}\n",
                    if got == again { "same" } else { "DIFFERENT" },
                    if c == wanted {
                        "ok".to_owned()
                    } else {
                        format!("WRONG: wanted {wanted}")
                    }
                ));
            }
        }
    };
    let all: &[(&str, &str)] = &[("none", ""), ("k1", k1), ("k2", k2), ("k1", k1)];
    let removed = [("remove-2-then-set-3", "edit.node-missing")];
    // The definition's entry is withheld at the first sync: it is no definition yet, so removing it leaves no thing
    // without its kind.
    w.withheld.insert(w.big_record(4, defined::ENTRY));
    checks("entry-withheld", &w, &mut live, all, &removed);
    // It arrives at the next sync, under the same hash, named by a new node with the same big field: the definition's
    // own record is as it was, and the thing of its kind is left, so the remove is refused.
    w.withheld.clear();
    w.put(6, &boxed, Some(0));
    let entry = w.nodes[&4].big[&defined::ENTRY].clone();
    w.nodes
        .get_mut(&6)
        .expect("put")
        .big
        .insert(defined::ENTRY, entry);
    w.seal();
    let in_use = [removed[0], ("remove-the-definition", "kind.in-use")];
    checks("entry-arrived", &w, &mut live, all, &in_use);
    // 1's record is replaced (its field of rows is now a number), under a new hash, as are its ancestors'.
    w.nodes
        .get_mut(&1)
        .expect("put")
        .fields
        .insert(25, Value::Uint(7));
    w.seal();
    let replaced = [in_use[0], in_use[1], ("rows-on-1", "edit.rows")];
    checks("record-replaced", &w, &mut live, all, &replaced);
    // 1 is removed: a batch that names it names a node that is not here.
    w.nodes.remove(&1);
    w.seal();
    let gone = [
        in_use[0],
        in_use[1],
        ("rows-on-1", "edit.node-missing"),
        ("set-on-1", "edit.node-missing"),
    ];
    checks("node-removed", &w, &mut live, all, &gone);
    // #11801: nothing is an `own` any more, and 6 is shown as one: the definition stays, until 6 is itself again.
    w.nodes.remove(&5);
    let six = w.nodes.get_mut(&6).expect("put");
    six.fields.insert(defined::F_SHOWN_AS, text("t:own"));
    w.seal();
    checks("only-shown", &w, &mut live, all, &gone);
    let six = w.nodes.get_mut(&6).expect("put");
    six.fields.insert(defined::F_SHOWN_AS, Value::Uint(0));
    w.seal();
    checks(
        "shown-no-more",
        &w,
        &mut live,
        all,
        &[gone[0], gone[2], gone[3]],
    );
    out
}

/// #9050: [`edit_check`] judges a place into a borrowed place (field 27) as the world does: a slot the parent borrows
/// takes what the borrowed entry's slot lists, beside its own kind's, field 27 read as the batch has left it, the rule
/// `edit::check` judges by (worldd's `i9029` test). One line a check, `<case> <code>
/// <ok|WRONG: wanted ..>`. `v2/tools/ci.sh`'s `edit-check-borrowed` step runs it in Node.
#[wasm_bindgen(js_name = editCheckBorrowed)]
pub fn edit_check_borrowed() -> String {
    // A shelf of no places of its own; a tray's tags' place (slot 2) takes tags; the room takes shelves and tags.
    let kinds = "{1: \"t:room\", 2: \"place\", 11: [\"t:shelf\", \"t:tag\"]}\n{1: \"t:shelf\", 2: \"thing\"}\n\
                 {1: \"t:tray\", 2: \"thing\", 6: {2: [\"t:tag\"]}}\n{1: \"t:tag\", 2: \"thing\"}\n";
    let pinned = parse_kinds(kinds).expect("kinds text");
    let full = |plain: &str| {
        let at = format!("{plain}@");
        pinned
            .keys()
            .find(|k| k.starts_with(&at))
            .expect("pinned")
            .clone()
    };
    let (room, shelf, tag) = (full("t:room"), full("t:shelf"), full("t:tag"));
    let mut w = World::default();
    w.put(0, &room, None);
    // 1 borrows the tray's entry by its plain name, as an imported map row does; 2 borrows nothing.
    w.put(1, &shelf, Some(0));
    w.nodes
        .get_mut(&1)
        .expect("put")
        .fields
        .insert(crate::tree::F_BORROWS, text("t:tray"));
    w.put(2, &shelf, Some(0));
    w.seal();
    let mut live = WasmCopy::default();
    w.sync(&mut live);
    let (one, two, zero) = (id_text(id(1)), id_text(id(2)), id_text(id(0)));
    let into = |node: &str, slot: u64| {
        format!(
            r#"[{{"op":"place","name":1,"kind":"{tag}","in":"{node}","at":[0,0,0],"slot":{slot},"fields":{{}}}}]"#
        )
    };
    let cases: Vec<(&str, String, &str)> = vec![
        ("tag-into-the-borrowed-tags-place", into(&one, 2), "ok"),
        (
            "tag-into-a-place-the-tray-lacks",
            into(&one, 1),
            "edit.child-not-admitted",
        ),
        (
            "tag-into-a-shelf-that-borrows-nothing",
            into(&two, 2),
            "edit.child-not-admitted",
        ),
        (
            "a-shelf-placed-borrowing-then-a-tag-into-it",
            format!(
                r#"[{{"op":"place","name":1,"kind":"{shelf}","in":"{zero}","at":[1000,0,0],"fields":{{"27":"t:tray"}}}},{{"op":"place","name":2,"kind":"{tag}","in":1,"at":[0,0,0],"slot":2,"fields":{{}}}}]"#
            ),
            "ok",
        ),
        (
            "a-shelf-set-to-borrow-then-a-tag-into-it",
            format!(
                r#"[{{"op":"set","node":"{two}","field":27,"value":"t:tray"}},{{"op":"place","name":1,"kind":"{tag}","in":"{two}","at":[0,0,0],"slot":2,"fields":{{}}}}]"#
            ),
            "ok",
        ),
    ];
    let code = |v: &str| {
        let at = v.find(r#""code":""#).map(|i| i + 8);
        at.and_then(|i| v[i..].split('"').next())
            .unwrap_or("ok")
            .to_owned()
    };
    let mut out = String::new();
    for (name, batch, wanted) in cases {
        let got = edit_check(&live, &batch, kinds);
        let c = code(&got);
        out.push_str(&format!(
            "{name} {c} {}\n",
            if c == wanted {
                "ok".to_owned()
            } else {
                format!("WRONG: wanted {wanted}: {got}")
            }
        ));
    }
    out
}

/// #11801: [`edit_check`] judges what a batch does to the openings of a wall as the world's own check does (worldd's
/// `i11801` test), by the same functions (`edit::openings`): moved, added and taken away; a link left without its row or
/// a row without its link; a door that hangs in one. One line a check, `<case> <code> <ok|WRONG: wanted ..>`.
/// `v2/tools/ci.sh`'s `edit-check-openings` step runs it in Node.
#[wasm_bindgen(js_name = editCheckOpenings)]
pub fn edit_check_openings() -> String {
    let kinds = "{1: \"t:yard\", 2: \"place\", 11: [\"t:wall\", \"t:door\"]}\n{1: \"t:wall\", 2: \"thing\"}\n\
                 {1: \"t:door\", 2: \"thing\"}\n";
    let pinned = parse_kinds(kinds).expect("kinds text");
    let full = |plain: &str| {
        let at = format!("{plain}@");
        let mut names = pinned.keys();
        names.find(|k| k.starts_with(&at)).expect("pinned").clone()
    };
    let mut w = World::default();
    w.put(0, &full("t:yard"), None);
    // A wall with two openings, a door in the second.
    w.put(1, &full("t:wall"), Some(0));
    w.put(2, &full("t:door"), Some(0));
    let row = |link: u64, x: u64| {
        let mut row = vec![id(link).to_value(), text("t:gate")];
        row.extend([x, 0, 0, 900, 2000].map(Value::Uint));
        Value::Array(row)
    };
    let wall = w.nodes.get_mut(&1).expect("put");
    let rows = Value::Array(vec![row(11, 0), row(12, 5000)]);
    wall.fields.insert(crate::edit::openings::F_DOORWAYS, rows);
    wall.owned = [11, 12].map(|l| (l, "eden:doorway", [1, 0])).to_vec();
    let door = w.nodes.get_mut(&2).expect("put");
    door.fields.insert(7, id(12).to_value());
    w.seal();
    let mut live = WasmCopy::default();
    w.sync(&mut live);
    let (zero, one, two) = (id_text(id(0)), id_text(id(1)), id_text(id(2)));
    let link = |n: u64| {
        let (scope, n) = (crate::encode::to_hex(&id(n).scope().0), id(n).counter());
        format!(r#"[{{"hex":"{scope}"}},{n}]"#)
    };
    let row =
        |l: u64, x: i64, width: i64| format!(r#"[{},"t:gate",{x},0,0,{width},2000]"#, link(l));
    let rows = |r: &str| format!(r#"{{"op":"rows","node":"{one}","field":22,"rows":[{r}]}}"#);
    let set = |r: &str| format!(r#"{{"op":"set","node":"{one}","field":22,"value":[{r}]}}"#);
    let out = |n: u64| {
        let link = id_text(id(n));
        format!(r#"{{"op":"link-out","link":"{link}","field":22}}"#)
    };
    let add = format!(
        r#"{{"op":"link","name":1,"type":"eden:doorway","ends":["{one}","{zero}"],"owner":0,"field":22,"row":["t:gate",2000,0,0,900,2000]}}"#
    );
    let gone = format!(r#"{{"op":"remove","node":"{two}"}}"#);
    let moved = format!(r#"{{"op":"move","node":"{two}","at":[1000,0,0]}}"#);
    let unhung = format!(r#"{{"op":"set","node":"{two}","field":7,"value":0}}"#);
    let (both, name) = (format!("{},{}", row(11, 0, 900), row(12, 5000, 900)), "ok");
    let (lost, bad, door) = ("edit.link-missing", "edit.doorway-row", "edit.door-in-it");
    let cases: Vec<(&str, Vec<String>, &str)> = vec![
        ("moved", vec![rows(&row(11, 700, 900))], name),
        ("made-wider", vec![rows(&row(11, 0, 1500))], name),
        ("made-of-no-width", vec![rows(&row(11, 0, 0))], bad),
        ("added", vec![add.clone()], name),
        ("taken-away", vec![out(11)], name),
        ("taken-away-twice", vec![out(11), out(11)], lost),
        ("one-that-is-not-there", vec![out(13)], lost),
        ("set-to-none", vec![set("")], bad),
        ("set-to-what-it-was", vec![set(&both)], name),
        ("set-after-a-new-one", vec![add, set(&both)], bad),
        ("a-row-of-no-link", vec![rows(&row(13, 700, 900))], bad),
        (
            "a-row-of-one-that-went",
            vec![out(11), rows(&row(11, 0, 900))],
            bad,
        ),
        ("away-from-its-door", vec![out(12)], door),
        ("moved-from-its-door", vec![rows(&row(12, 6000, 900))], door),
        (
            "moved-with-its-door",
            vec![moved, rows(&row(12, 6000, 900))],
            name,
        ),
        (
            "gone-with-its-door",
            vec![gone.clone(), rows(&row(11, 700, 900))],
            name,
        ),
        (
            "gone-with-its-door-and-again",
            vec![gone.clone(), out(12)],
            lost,
        ),
        // The door taken out of it first: the opening stays, to be moved or taken away.
        (
            "left-by-its-door-and-moved",
            vec![unhung.clone(), gone.clone(), rows(&row(12, 6000, 900))],
            name,
        ),
        (
            "left-by-its-door-and-taken-away",
            vec![unhung, gone, out(12)],
            name,
        ),
    ];
    let code = |v: &str| {
        let at = v.find(r#""code":""#).map(|i| i + 8);
        let of = at.and_then(|i| v[i..].split('"').next());
        of.unwrap_or("ok").to_owned()
    };
    let mut said = String::new();
    for (name, batch, wanted) in cases {
        let got = edit_check(&live, &format!("[{}]", batch.join(",")), kinds);
        let c = code(&got);
        let how = match c == wanted {
            true => "ok".to_owned(),
            false => format!("WRONG: wanted {wanted}: {got}"),
        };
        said.push_str(&format!("{name} {c} {how}\n"));
    }
    said
}

/// #9078: [`edit_check`] on a fork's kinds text as `worldd`'s start serves it when this build reads a kept entry
/// otherwise: this build's line of the tray (its tags' place takes tags), the fork's kept line (that place takes jars)
/// as a `# souls-kind-kept` comment, and the fork's pin taken as this build's revision (`# souls-kind-taken`). A tray of
/// the fork's pin and a shelf borrowing `t:tray` (field 27) each take a tag in the tags' place and refuse a jar, as the
/// world's write, commit and edit check do (worldd's `i9078` tests). The control: the text a fork served before, the
/// kept line as the pin's kind line and this build's line left out, reads the kept reading (a jar taken, a tag
/// refused). One line a check, `<case> <code> <ok|WRONG: wanted ..>`. `v2/tools/ci.sh`'s `edit-check-forked` step runs
/// it in Node.
#[wasm_bindgen(js_name = editCheckForked)]
pub fn edit_check_forked() -> String {
    let base = "{1: \"t:room\", 2: \"place\", 11: [\"t:shelf\", \"t:tray\", \"t:tag\", \"t:jar\"]}\n\
                {1: \"t:shelf\", 2: \"thing\"}\n{1: \"t:tag\", 2: \"thing\"}\n{1: \"t:jar\", 2: \"thing\"}\n";
    let (ours, kept) = (
        "{1: \"t:tray\", 2: \"thing\", 6: {2: [\"t:tag\"]}}",
        "{1: \"t:tray\", 2: \"thing\", 6: {2: [\"t:jar\"]}}",
    );
    let pin = |line: &str| {
        parse_kinds(line)
            .expect("a kind line")
            .into_keys()
            .next()
            .expect("its kind")
    };
    let (mine, theirs) = (pin(ours), pin(kept));
    let served =
        format!("{base}{ours}\n# souls-kind-kept {kept}\n# souls-kind-taken {theirs} {mine}\n");
    let before = format!("{base}{kept}\n");
    let pinned = parse_kinds(base).expect("kinds text");
    let full = |plain: &str| {
        let at = format!("{plain}@");
        pinned
            .keys()
            .find(|k| k.starts_with(&at))
            .expect("pinned")
            .clone()
    };
    let (room, shelf, tag, jar) = (
        full("t:room"),
        full("t:shelf"),
        full("t:tag"),
        full("t:jar"),
    );
    let mut w = World::default();
    w.put(0, &room, None);
    // 1 is the fork's own tray; 2 borrows the tray's entry by its plain name, as an imported map row does.
    w.put(1, &theirs, Some(0));
    w.put(2, &shelf, Some(0));
    w.nodes
        .get_mut(&2)
        .expect("put")
        .fields
        .insert(crate::tree::F_BORROWS, text("t:tray"));
    w.seal();
    let mut live = WasmCopy::default();
    w.sync(&mut live);
    let (one, two) = (id_text(id(1)), id_text(id(2)));
    let into = |node: &str, kind: &str| {
        format!(
            r#"[{{"op":"place","name":1,"kind":"{kind}","in":"{node}","at":[0,0,0],"slot":2,"fields":{{}}}}]"#
        )
    };
    let refused = "edit.child-not-admitted";
    let cases: Vec<(&str, &str, String, &str)> = vec![
        (
            "served-tag-into-the-forks-tray",
            &served,
            into(&one, &tag),
            "ok",
        ),
        (
            "served-jar-into-the-forks-tray",
            &served,
            into(&one, &jar),
            refused,
        ),
        (
            "served-tag-into-the-borrowing-shelf",
            &served,
            into(&two, &tag),
            "ok",
        ),
        (
            "served-jar-into-the-borrowing-shelf",
            &served,
            into(&two, &jar),
            refused,
        ),
        (
            "before-tag-into-the-forks-tray",
            &before,
            into(&one, &tag),
            refused,
        ),
        (
            "before-jar-into-the-forks-tray",
            &before,
            into(&one, &jar),
            "ok",
        ),
    ];
    let code = |v: &str| {
        let at = v.find(r#""code":""#).map(|i| i + 8);
        at.and_then(|i| v[i..].split('"').next())
            .unwrap_or("ok")
            .to_owned()
    };
    let mut out = String::new();
    for (name, kinds, batch, wanted) in cases {
        let got = edit_check(&live, &batch, kinds);
        let c = code(&got);
        out.push_str(&format!(
            "{name} {c} {}\n",
            if c == wanted {
                "ok".to_owned()
            } else {
                format!("WRONG: wanted {wanted}: {got}")
            }
        ));
    }
    out
}
