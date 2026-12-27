//! #10179, served: a creator, through a real gateway, defines a kind the world moves by itself (`roams`) and places one
//! on the open ground of a served world. The world writes its walk (fields 112 and 113), and the public stream, which
//! every page and client reads, carries both, so whoever reads it knows where the thing is at any moment without a word
//! more. A Soul then walks up to it: the world writes one change, ahead of the moment it takes effect, and whoever read
//! the walk before it and whoever reads after agree on all that was before. A restart goes on with the same walk.
//!
//! The track as a reader of the stream has it is printed (`track` rows: ms, x, y, z mm, heading mdeg, mm/s, mm walked).

use super::closed_public::stream_past;
use super::*;
use replica::effects::{Body as Rec, Change, Effect, NodeState};
use replica::kinds::defined;
use replica::roam::{F_ROAM, F_ROAM_NOW, Moved, ROUND, Reading};
use replica::stream::{StreamPart, public::PublicPlayer};

/// What else goes by itself: a boat and a balloon a creator puts down.
#[path = "placed_rides.rs"]
mod placed;

const RECORD: &str = r#"{"format":"souls-entry/1","kind":"yard:small","owner":"thing","geometry":{"bounds_mm":[430,330,370]},"motion":{"how":"fixed"},"loose":{"ever":true},"roams":{"within_mm":4000,"speed_mm_s":250,"hurry_mm_s":600,"rest_us":[3000000,9000000]}}"#;

/// What a walk's two fields said from a world time on, and when the stream could first tell it.
type Said = (i64, i64, Option<Value>, Option<Value>);

/// The two fields of `thing` as a reader of the public stream has them, one after the other, up to past `t`.
fn told(w: &Seeded, thing: Id, t: i64) -> Vec<Said> {
    let (dir, pointer, raw) = stream_past(w, t);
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
    let mut out: Vec<Said> = Vec::new();
    let mut now = (None, None);
    if let Some(n) = row(player.state(), thing) {
        now = (
            n.fields.get(&F_ROAM).cloned(),
            n.fields.get(&F_ROAM_NOW).cloned(),
        );
        out.push((i64::MIN, i64::MIN, now.0.clone(), now.1.clone()));
    }
    for n in 0..=pointer.newest.unwrap() {
        let bytes = std::fs::read(parts.join(n.to_string())).unwrap();
        player.play(&bytes).expect("the public reader plays it");
        let p = StreamPart::read(&bytes).unwrap();
        let part = replica::effects::Part::read(&p.part).unwrap();
        for e in &part.effects {
            if says(e, thing, &mut now) {
                out.push((e.envelope.at, p.to, now.0.clone(), now.1.clone()));
            }
        }
    }
    // The state the stream ends with says the same.
    let n = row(player.state(), thing).expect("the thing in the public's state");
    assert_eq!(
        (n.fields.get(&F_ROAM), n.fields.get(&F_ROAM_NOW)),
        (now.0.as_ref(), now.1.as_ref())
    );
    out
}

/// Whether `e` says anew what `thing`'s two fields hold; `now` is what they hold.
fn says(e: &Effect, thing: Id, now: &mut (Option<Value>, Option<Value>)) -> bool {
    let Rec::Changes(cs) = &e.body else {
        return false;
    };
    let before = now.clone();
    for c in cs {
        match &c.change {
            Change::Create { node, fields, .. } if *node == thing => {
                *now = (
                    fields.get(&F_ROAM).cloned(),
                    fields.get(&F_ROAM_NOW).cloned(),
                );
            }
            Change::Set {
                node, field, to, ..
            } if *node == thing => {
                let to = Some(to.clone());
                match *field {
                    F_ROAM => now.0 = to,
                    F_ROAM_NOW => now.1 = to,
                    _ => {}
                }
            }
            _ => {}
        }
    }
    *now != before
}

/// The same from the world's own log, all there is in it.
fn in_the_log(w: &Seeded, thing: Id) -> Vec<Said> {
    let (mut now, mut out) = ((None, None), Vec::new());
    for part in logged(w) {
        for e in &part.effects {
            if says(e, thing, &mut now) {
                out.push((e.envelope.at, e.envelope.at, now.0.clone(), now.1.clone()));
            }
        }
    }
    out
}

fn row(state: &Value, id: Id) -> Option<NodeState> {
    let Value::Map(m) = state else {
        panic!("a public state")
    };
    let rows = match m.get(&2) {
        Some(Value::Array(rows)) => rows,
        other => panic!("the public state's nodes: {other:?}"),
    };
    rows.iter().find_map(|r| match r {
        Value::Array(p) if p.first() == Some(&id.to_value()) => NodeState::read(&p[1]).ok(),
        _ => None,
    })
}

fn moved(s: &Said) -> Option<Moved> {
    Moved::read(s.2.as_ref()?, s.3.as_ref())
}

/// The walk a reader holds at world time `t`: the newest said by then.
fn at(all: &[Said], t: i64) -> Option<Reading> {
    let s = all.iter().rev().find(|s| s.0 <= t)?;
    Some(moved(s)?.at(t))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_thing_the_world_moves_is_placed_through_the_gateway_and_read_from_the_stream() {
    let d = scratch("roams");
    let w = seed(&d, &testworld::generate(1, 0).unwrap().text, 1, (-40, 30));
    let bucket = d.join("bucket");
    let (c, god) = creator(0xd1);
    record(&bucket, &w, c);
    let socket = d.join("s");
    let s = serve(&w, &socket, &bucket);
    s.line("listening ", 60);
    let full = defined::read(RECORD.as_bytes(), &|_| false).unwrap().full;
    let put = |kind: &str, parent: Id, position: Vec3, support: Support, fields| Op::Place {
        name: 1,
        kind: Name::new(kind).unwrap(),
        parent: Ref::Node(parent),
        at: Spot {
            slot: None,
            position,
            orientation: Quat::IDENTITY,
            support,
        },
        audience: Audience::Everyone,
        fields,
    };
    let entry = BTreeMap::from([(defined::ENTRY, Value::Bytes(RECORD.as_bytes().to_vec()))]);
    let define = put(&defined::kind().0, w.root, Vec3::ZERO, Support::None, entry);
    let ground = Support::Surface {
        surface: w.ground,
        height: 0,
    };
    let home = Vec3::new(-30 * M, 0, 30 * M);
    let place = put(&full, w.ground, home, ground, BTreeMap::new());
    let (url, tokens) = gateway(&socket, &[god]).await;
    let mut ws = sign_in(&url, &tokens[0]).await;
    let (got, _) = send(&mut ws, edit_intent(&w, god, 1, 0, define)).await;
    assert_eq!(got.kind, 1, "the kind is defined: {got:?}");
    let (got, _) = send(&mut ws, edit_intent(&w, god, 2, got.version, place)).await;
    assert_eq!(got.kind, 1, "one is placed: {got:?}");
    let (thing, placed) = (got.names[&1], answers::now());

    // Nobody is near: it wanders, and after its first walk is written not a word more.
    let quiet = placed + 25_000_000;
    let first = told(&w, thing, quiet);
    let begun = first
        .iter()
        .find(|s| moved(s).is_some())
        .expect("its walk is written");
    println!(
        "roams served: its walk stands in the log {} ms after it was placed",
        (begun.0 - placed) / 1_000
    );
    let walks = |all: &[Said]| all.iter().filter(|s| moved(s).is_some()).count();
    assert_eq!(walks(&first), 1, "one walk, written once: {first:?}");
    // It sets out within seconds (#10395). The walk says where it is at moments still to come too, so a whole round of it is
    // read, and none waited for.
    let mut was: Option<Reading> = None;
    let mut far = 0;
    let mut leaves = None;
    for t in (begun.0..begun.0 + ROUND).step_by(100_000) {
        let r = at(&first, t).unwrap();
        if t < quiet {
            println!(
                "track {} {} {} {} {} {} {}",
                t / 1_000,
                r.at.x / 1_000,
                r.at.y / 1_000,
                r.at.z / 1_000,
                (r.facing[0] as f64).atan2(r.facing[1] as f64).to_degrees() * 1_000.0,
                r.speed / 1_000,
                r.went / 1_000
            );
        }
        if let Some(b) = was {
            let step = ((r.at.x - b.at.x) as f64).hypot((r.at.z - b.at.z) as f64);
            // 250 mm a second, on a way that bows up to three tenths longer than the line its speed is meant for.
            assert!(
                step <= 32_510.0,
                "a tenth of a second is no jump: {step} um at {t}"
            );
        }
        far = far.max((r.at.x - home.x).abs().max((r.at.z - home.z).abs()));
        if far >= 300_000 && leaves.is_none() {
            leaves = Some((t - begun.0) / 1_000);
        }
        was = Some(r);
    }
    println!(
        "roams served: {} places, up to {} mm from its home, 300 mm off it first after {leaves:?} ms",
        moved(begun).unwrap().roam.walk().places.len(),
        far / 1_000
    );
    assert!(
        (300_000..=4_000_000).contains(&far),
        "it walked, inside its circle: {far}"
    );
    // At most 4 s until it goes, and 300 mm at 250 mm a second.
    assert!(
        leaves.is_some_and(|ms| ms <= 6_000),
        "it goes soon after it was placed: {leaves:?} ms"
    );

    // The Soul walks up to where it is.
    let mut hand = Hand::new(&socket, &w, w.souls[0]);
    let here = at(&first, answers::now()).unwrap().at;
    hand.walk_to(w.ground, Vec3::new(here.x - 600_000, 0, here.z));
    let got = socket_end(&mut hand.s);
    println!("roams served: the Soul's walk up to it ended {got:?}");
    let met = answers::now() + 5_000_000;
    let after = told(&w, thing, met);
    println!("roams served: {} walks said by then", walks(&after));
    for s in after.iter().filter(|s| s.0 > quiet) {
        let m = moved(s).expect("a walk that reads");
        let since = m.change.as_ref().map(|c| c.since);
        println!(
            "roams served: a change said at {} ms, in the stream by {} ms, in force from {:?} ms",
            s.0 / 1_000,
            s.1 / 1_000,
            since.map(|t| t / 1_000)
        );
        // Whoever read the walk before it had it where it was until the change is in force.
        for t in [s.0 - 2_000_000, s.0 - 100_000, s.0] {
            let (old, new) = (at(&after[..after.len() - 1], t), m.at(t));
            if let Some(old) = old {
                let off = ((old.at.x - new.at.x) as f64).hypot((old.at.z - new.at.z) as f64);
                println!(
                    "roams served:   {} ms: the walk before and the one after are {off} um apart",
                    t / 1_000
                );
            }
        }
    }

    // The process stopped and started again. What it said until then is the log's to tell: a walk may be chosen anew at any
    // moment now, as somebody stands beside it.
    drop(ws);
    drop(hand);
    drop(s);
    let before = in_the_log(&w, thing);
    let stopped = answers::now();
    let s = serve(&w, &socket, &bucket);
    s.line("listening ", 60);
    std::thread::sleep(Duration::from_secs(3));
    let (copy, _) = served_copy(&w);
    let all = in_the_log(&w, thing);
    println!(
        "roams served: {} walks said by the stop, {} after it",
        walks(&before),
        all.len() - before.len()
    );
    assert_eq!(all[..before.len()], before[..], "the log only grows");
    // The start says nothing of it, and so the copy has the walk it had. Or it says a new one, for a reason of its own: then
    // at the moment it is said it is where it was.
    let t = copy.tree();
    let n = t.node(t.handle(thing).unwrap()).unwrap();
    let on = Moved::of(n.fields()).expect("its walk after a restart");
    let had = before.last().and_then(moved).expect("its walk at the stop");
    let when = all.get(before.len()).map_or(stopped, |s| s.0);
    let now = all
        .get(before.len())
        .map_or(on, |s| moved(s).expect("a walk"));
    let (was, is) = (had.at(when).at, now.at(when).at);
    let off = [is.x - was.x, is.z - was.z].map(i64::abs);
    println!(
        "roams served: at {} ms it is at {is:?}, before the start {was:?}",
        when / 1_000
    );
    assert!(
        off.iter().all(|d| *d < 1_000),
        "{off:?} um off after a restart"
    );
    drop(s);
}
