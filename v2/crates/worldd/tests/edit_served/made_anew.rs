//! #12143: a creator mends a thing's kind and puts the mended one in its place in one edit, as `define --instead` does. What
//! ran on the old one runs on in the new one, due when it was, and in what stands on it; what the new kind has no form for
//! is named in the receipt. An undo and a redo have each run as it did.
use super::undo_after::{Yard, does, walks};
use super::*;
use replica::effects::{Body, Change};
use replica::kinds::defined::{self, Defined};

/// Whether it is out, and whether it has sung.
const OUT: u64 = 28;
const SUNG: u64 = 29;
/// Where it lies, m.
const HERE: [i64; 2] = [-36, 32];

/// A whale `high` mm high that goes out on its round for 40 s; one that `sings` does so 10 s after it is back.
fn whale(high: i64, sings: bool) -> Defined {
    let (timer, sing) = match sings {
        true => (
            r#",{"change":"timer","form":"sing","after_us":50000000}"#,
            r#","sing":{"who":"world","starts":"timer","needs":[],"steps":[],"effects":[{"change":"set","field":"sung","to":true,"event":"sang"}]}"#,
        ),
        false => ("", ""),
    };
    let state = |n: u64| {
        format!(r#"{{"n":{n},"type":"bool","default":false,"audience":{{"rule":"everyone"}}}}"#)
    };
    let text = format!(
        r#"{{"format":"souls-entry/1","kind":"garden:whale","owner":"thing","state":{{"out":{},"sung":{}}},
        "geometry":{{"bounds_mm":[600,{high},600],"solids_mm":[[0,0,300,300,0,0,{high}]]}},"forms":{{
        "set_out":{{"who":"anyone","starts":"act","needs":[],"steps":[],"effects":[{{"change":"set","field":"out","to":true,"event":"went_out"}},
          {{"change":"timer","form":"come_home","after_us":40000000}}{timer}]}},
        "come_home":{{"who":"world","starts":"timer","needs":[{{"need":"state","field":"out","is":true}}],"steps":[],
          "effects":[{{"change":"set","field":"out","to":false,"event":"came_home"}}]}}{sing}}}}}"#,
        state(OUT),
        state(SUNG)
    );
    defined::read(text.as_bytes(), &|_| false).expect("a creator's record")
}

fn defines(y: &Yard, name: u64, kind: &Defined) -> Op {
    Op::Place {
        name,
        kind: Name::new(&defined::kind().0).unwrap(),
        parent: Ref::Node(y.w.root),
        at: spot([0; 3], Support::None),
        audience: Audience::Everyone,
        fields: BTreeMap::from([(defined::ENTRY, Value::Bytes(kind.bytes.clone()))]),
    }
}

fn spot([x, y, z]: [i64; 3], support: Support) -> Spot {
    Spot {
        slot: None,
        position: v3(x, y, z),
        orientation: Quat::IDENTITY,
        support,
    }
}

/// One of `kind` in `parent` at `at`, mm, on the surface of `on`; `out` on its round or not.
fn puts(name: u64, kind: &Defined, parent: Ref, at: [i64; 3], on: Option<Id>, out: bool) -> Op {
    let support = on.map_or(Support::None, |surface| Support::Surface {
        surface,
        height: at[1] * 1_000,
    });
    Op::Place {
        name,
        kind: Name::new(&kind.full).unwrap(),
        parent,
        at: spot(at.map(|mm| mm * 1_000), support),
        audience: Audience::Everyone,
        fields: out.then_some((OUT, Value::Uint(1))).into_iter().collect(),
    }
}

fn edits(y: &Yard, ops: Vec<Op>) -> Got {
    let got = y.ask(&Asked::Batch(ops, None));
    assert_eq!(got.kind, 1, "{got:?}");
    got
}

/// What runs on `thing`: each timer's name and when it is due, the soonest first.
fn runs(y: &Yard, thing: Id) -> Vec<(i64, String)> {
    let (copy, _) = served_copy(&y.w);
    let timers = copy.tree().timers_on(thing);
    let mut all: Vec<_> = timers
        .map(|(_, t)| (t.due, t.name.as_str().to_owned()))
        .collect();
    all.sort();
    all
}

/// When the world wrote that `thing` came home, by its log.
fn came_home(y: &Yard, thing: Id) -> Option<i64> {
    let home = |c: &Change| matches!(c, Change::Set { node, field: OUT, to, .. } if *node == thing && *to == Value::Uint(0));
    logged(&y.w).iter().flat_map(|p| &p.effects).find_map(|e| {
        let Body::Changes(all) = &e.body else {
            return None;
        };
        all.iter().any(|c| home(&c.change)).then_some(e.envelope.at)
    })
}

#[test]
fn i12143_what_runs_on_a_thing_runs_on_in_the_one_put_in_its_place() {
    let y = Yard::on(
        "i12143",
        &testworld::generate(1, 0).unwrap().text,
        (-40, 30),
    );
    let (old, new) = (whale(500, true), whale(700, false));
    let (ground, here) = (y.w.ground, [HERE[0] * 1_000, 0, HERE[1] * 1_000]);
    edits(&y, vec![defines(&y, 1, &old)]);
    let whale = puts(1, &old, Ref::Node(ground), here, Some(ground), false);
    let whale = edits(&y, vec![whale]).names[&1];
    let calf = puts(1, &old, Ref::Node(whale), [0, 500, 0], Some(whale), false);
    let calf = edits(&y, vec![calf]).names[&1];

    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    walks(&y, &mut ada, [-40, 31]);
    does(&mut ada, "garden:set_out", whale);
    pass(&y.w, Duration::from_secs(5));
    does(&mut ada, "garden:set_out", calf);
    pass(&y.w, Duration::from_secs(5));
    let before = [runs(&y, whale), runs(&y, calf)];
    println!("ROW before: {before:?}");
    let named = |all: &[(i64, String)]| all.iter().map(|(_, n)| n.clone()).collect::<Vec<_>>();
    for all in &before {
        assert_eq!(named(all), ["garden:come_home", "garden:sing"]);
    }

    // The mended one in its place, and the calf on its back, which is higher.
    let got = edits(
        &y,
        vec![
            defines(&y, 1, &new),
            Op::Remove {
                node: Ref::Node(whale),
            },
            puts(2, &new, Ref::Node(ground), here, Some(ground), true),
            puts(3, &new, Ref::New(2), [0, 700, 0], None, true),
        ],
    );
    println!("ROW put in its place: {}", got.detail);
    let anew = [got.names[&2], got.names[&3]];
    let on = [&before[0][..1], &before[1][..1]];
    assert_eq!(
        anew.map(|t| runs(&y, t)),
        on,
        "each comes home when it would have"
    );
    for thing in anew {
        let said = format!(
            "`sing` of the whale {}, ",
            replica::world_model::show(thing)
        );
        assert!(got.detail.contains(&said), "{} says {said}", got.detail);
    }

    // Taken back, the old ones run as they did; done again, the new ones.
    assert_eq!(y.ask(&Asked::Undo).kind, 1);
    assert_eq!([whale, calf].map(|t| runs(&y, t)), before);
    assert_eq!(y.ask(&Asked::Redo).kind, 1);
    assert_eq!(anew.map(|t| runs(&y, t)), on);

    pass(&y.w, Duration::from_secs(45));
    for (thing, on) in anew.into_iter().zip(on) {
        let (due, home) = (on[0].0, came_home(&y, thing));
        println!("ROW home: due {due}, came {home:?}");
        let in_time = home.is_some_and(|at| (due..=due + 100_000).contains(&at));
        assert!(in_time, "due {due}, came {home:?}");
        assert_eq!(runs(&y, thing), []);
    }

    // One taken away and another put beside where it was: nothing was in its place, and nothing is said.
    does(&mut ada, "garden:set_out", anew[0]);
    let beside = [here[0] + 2_000, 0, here[2]];
    let got = edits(
        &y,
        vec![
            Op::Remove {
                node: Ref::Node(anew[0]),
            },
            puts(1, &new, Ref::Node(ground), beside, Some(ground), true),
        ],
    );
    assert_eq!(runs(&y, got.names[&1]), []);
    assert!(!got.detail.contains("timer"), "{}", got.detail);
    drop(y.served);
}
