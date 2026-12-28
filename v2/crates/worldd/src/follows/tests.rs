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
    let live = Replica::restored(header, im.tree.frozen(), next);
    let tree = live.tree();
    let on = tree.children(tree.handle(im.nodes["ground"]).unwrap());
    let on = on.unwrap().iter().filter_map(|h| tree.node(*h));
    let two: Vec<NodeRef<'_>> = (on.filter(|n| !n.fields().contains_key(&F_SOLIDS)))
        .take(2)
        .collect();
    assert_eq!(two.len(), 2, "two things that nothing stands of");
    let kinds = two
        .iter()
        .map(|n| import_eden::entry_name(n.kind().as_str(), n.fields()).to_owned());
    let entries = Json::Obj(kinds.map(|k| (k, gate())).collect());
    let shut = |things: &[NodeRef<'_>]| {
        let on = things.iter().map(|n| Effect {
            envelope: Envelope {
                sequence: 0,
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: n.id(),
            },
            body: Body::Changes(vec![ChangeRec {
                change: Change::Set {
                    node: n.id(),
                    field: STATE,
                    to: Value::Uint(1),
                    by: None,
                },
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        });
        let (all, _) = with(&entries, tree, &on.collect::<Vec<_>>()).expect("what stands");
        assert!(changes_what_stands(&all), "a wall stands then");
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
