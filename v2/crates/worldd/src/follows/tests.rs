//! What opens a thing again, and how a refusal says it (#11564).

use super::*;
use replica::effects::{Actor, Cause, Envelope};
use replica::rules::json::parse;
use replica::world_model::Audience;

const STATE: u64 = 28;

/// A gate that is a wall while it is on: `turn_off` opens it from anywhere, `join` as whoever takes a place at it.
fn gate() -> Json {
    let set = |to: bool, more: &str| {
        format!(
            r#"{{"who":"anyone","starts":"act","needs":[],"steps":[],"effects":[{{"change":"set","field":"on","to":{to}}}{more}]}}"#
        )
    };
    let link = r#",{"change":"link","from":"actor","link":"guest"}"#;
    parse(&format!(
        r#"{{"owner":"thing","state":{{"on":{{"n":{STATE},"type":"bool","default":false,"audience":{{"rule":"everyone"}}}}}},"points":{{}},"roles":{{"guest":{{"places":{{"in":"here","within_mm":2000}}}}}},"geometry":{{"bounds_mm":[2000,2000,400],"solids_mm":[],"while":[{{"field":"on","is":["true"],"solids_mm":[[0,0,1000,200,0,0,2000]]}}]}},"forms":{{"turn_on":{},"turn_off":{},"join":{}}}}}"#,
        set(true, ""),
        set(false, ""),
        set(false, link)
    ))
    .unwrap()
}

#[test]
fn i11564_one_that_joins_a_role_walks_there_first_and_opens_nothing() {
    assert_eq!(done_at(&gate(), "turn_off"), Some(Vec::new()));
    assert_eq!(done_at(&gate(), "join"), None);
}

#[test]
fn i11564_an_act_that_shuts_two_things_has_none_that_opens_them() {
    let im = import_eden::load(&testworld::generate(1, 0).unwrap().text).expect("it loads");
    let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
    let next = im.tree.to_state().next;
    let mut live = Replica::restored(header, im.tree.frozen(), next);
    let set = |node: Id, field: u64, to: Value| Effect {
        envelope: Envelope {
            sequence: 0,
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node,
        },
        body: Body::Changes(vec![ChangeRec {
            change: Change::Set {
                node,
                field,
                to,
                by: None,
            },
            rest: Rest::new(),
        }]),
        events: None,
        rest: Rest::new(),
    };
    // Two things of it that aren't laid along a line, with nothing of them standing.
    let two: Vec<(Id, String)> = {
        let tree = live.tree();
        let on = tree.children(tree.handle(im.nodes["ground"]).unwrap());
        let on = on.unwrap().iter().filter_map(|h| tree.node(*h));
        let plain = on.filter(|n| !is_floor(n) && !shaped(&|f| n.fields().contains_key(&f)));
        let named = |n: NodeRef<'_>| {
            let kind = import_eden::entry_name(n.kind().as_str(), n.fields());
            (n.id(), kind.to_owned())
        };
        plain.take(2).map(named).collect()
    };
    assert_eq!(two.len(), 2, "two things on its ground");
    let none = |(id, _): &(Id, String)| set(*id, F_SOLIDS, Value::Array(Vec::new()));
    let mut bare: Vec<Effect> = two.iter().map(none).collect();
    let part = numbered(live.header(), live.version(), &mut bare).expect("a part");
    live.apply(&part).expect("it is written");
    let tree = live.tree();
    let entries = Json::Obj(two.iter().map(|(_, k)| (k.clone(), gate())).collect());
    let shut = |things: &[(Id, String)]| {
        let on = |(id, _): &(Id, String)| set(*id, STATE, Value::Uint(1));
        let on: Vec<Effect> = things.iter().map(on).collect();
        let (all, _) = with(&entries, tree, &on).expect("what stands");
        let walls = all.iter().filter(|e| says_what_stands(e)).count();
        assert_eq!(walls, things.len(), "a wall stands of each then");
        let o = openers(&live, &entries, &all).expect("what opens it");
        o.acts.into_iter().map(|o| o.form).collect::<Vec<_>>()
    };
    assert_eq!(shut(&two[..1]), ["turn_off"]);
    assert_eq!(shut(&two), [""; 0]);
}

#[test]
fn i11564_a_kind_is_said_as_a_person_reads_it_and_an_id_stays() {
    let words = "you hold no eden:watering_can, nor mine:key@1220ab: Soul 8f:12 has it (why: 8f:3)";
    assert_eq!(
        plainly(words),
        "you hold no watering can, nor key: Soul 8f:12 has it (why: 8f:3)"
    );
}
