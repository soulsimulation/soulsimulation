//! Trial, never merged: each thing a branch lets a world hold and that no served test of it does yet, done once in a
//! served world, for `goes_back`.
use super::member_bay::{edit_from, place};
use super::*;

fn library(d: &Path, groups: &[&str]) -> PathBuf {
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entries = d.join("entries");
    std::fs::create_dir(&entries).unwrap();
    for group in groups {
        for f in std::fs::read_dir(kinds.join(group)).unwrap().flatten() {
            if f.path().extension().is_some_and(|x| x == "json") {
                std::fs::copy(f.path(), entries.join(f.file_name())).unwrap();
            }
        }
    }
    entries
}

#[test]
fn new_look_over_a_worn_body() {
    let d = scratch("nlook");
    let entries = library(&d, &["body", "seating"]);
    let text = testworld::generate(1, 0).unwrap().text;
    let w = seed_entries(&d, &text, 1, (61, -31), Some(&entries));
    let looks = format!(
        r#"{{"format":"souls/bodies/1","bodies":[{{"preset":"soul-0","hash":"{}","size":"standard","height":1900,"hover":0}}]}}"#,
        "01".repeat(32)
    );
    std::fs::write(w.dir.join("bodies.json"), looks).unwrap();
    let socket = d.join("s");
    let s = serve_clocked_env(&w, &socket, &[]);
    s.line("listening ", 120);
    let mut h = Hand::new(&socket, &w, w.souls[0]);
    h.walk_to(w.ground, v3(61_500_000, 0, -31_000_000));
    assert_eq!(socket_end(&mut h.s).kind, 1);
    wear_preset(&mut h, "soul-0");
    let look = br#"{"hair":"bob","height":1.5}"#.to_vec();
    let mut got = None;
    for _ in 0..10 {
        let one = BTreeMap::from([(1, Value::Bytes(look.clone()))]);
        h.send_to(skills::wear::LOOK_VERB, None, one);
        let g = socket_end(&mut h.s);
        let again = g.reason == "body-change-stale";
        got = Some(g);
        if !again {
            break;
        }
    }
    let got = got.unwrap();
    println!("NEW look over a worn body: {got:?}");
    assert_eq!(got.kind, 1, "{got:?}");
    pass(&w, Duration::from_secs(1));
}

#[test]
fn new_weathered_and_new_kinds() {
    let d = scratch("nkind");
    let entries = library(&d, &["body", "seating", "scenery"]);
    let text = testworld::generate(1, 0).unwrap().text;
    let w = seed_entries(&d, &text, 1, (61, -31), Some(&entries));
    let author = creator(0xe7);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let s = serve_clocked_env(&w, &socket, &[]);
    s.line("listening ", 120);
    let mut h = Hand::new(&socket, &w, w.souls[0]);
    h.walk_to(w.ground, v3(61_500_000, 0, -31_000_000));
    assert_eq!(socket_end(&mut h.s).kind, 1);
    let (_, rules) = served_copy(&w);
    let mut ops = vec![on_ground(&w, &rules, "eden:stool", (65_000_000, -24_000_000))];
    for (k, kind) in ["eden:fallen_branch", "eden:puddle"].iter().enumerate() {
        if rules.kinds.keys().any(|r| r.starts_with(&format!("{kind}@"))) {
            let mut op = on_ground(&w, &rules, kind, (68_000_000 + k as i64 * 3_000_000, -24_000_000));
            if let Op::Place { name, .. } = &mut op {
                *name = k as u64 + 2;
            }
            ops.push(op);
        }
    }
    println!("NEW kinds: {} placed", ops.len() - 1);
    let ids = place(&w, &socket, author, &ops);
    if let Ok(field) = std::env::var("NEW_FIELD") {
        let to = Value::Array(vec![Value::Uint(60), Value::Uint(20)]);
        let set = Op::Set {
            node: Ref::Node(ids[&1]),
            field: field.parse().unwrap(),
            to,
        };
        edit_from(&w, &socket, author, 2, &[set], false);
        println!("NEW field {field} set");
    }
    pass(&w, Duration::from_secs(1));
}

/// A creator's own kinds `texts`, defined in a served world, `each` of the last placed in a row; a Soul walks up to the
/// first and `then` does more. With LIVE_WORLDD, 0.202's program goes on with the world twice, `on` seconds each time.
fn own_kinds(tag: &str, texts: &[&str], each: i64, then: &dyn Fn(&mut Hand, Id, &[Id]), on: u64) {
    use replica::kinds::defined;
    let d = scratch(tag);
    let entries = library(&d, &["body", "seating"]);
    let text = testworld::generate(1, 0).unwrap().text;
    let w = seed_entries(&d, &text, 2, (-40, 30), Some(&entries));
    let author = creator(0xe7);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let s = serve_clocked_env(&w, &socket, &[]);
    s.line("listening ", 120);
    let mut first = 1;
    let mut placed = Vec::new();
    for text in texts {
        let define = Op::Place {
            name: 1,
            kind: Name::new(&defined::kind().0).unwrap(),
            parent: Ref::Node(w.zone),
            at: Spot {
                slot: None,
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::None,
            },
            audience: Audience::Everyone,
            fields: BTreeMap::from([(defined::ENTRY, Value::Bytes(text.as_bytes().to_vec()))]),
        };
        edit_from(&w, &socket, author, first, &[define], false);
        first += 30;
        let full = defined::read(text.as_bytes(), &|_| false).unwrap().full;
        println!("NEW kind {full} defined");
        for _ in 0..each {
            let surface = w.ground;
            let put = Op::Place {
                name: 1,
                kind: Name::new(&full).unwrap(),
                parent: Ref::Node(surface),
                at: Spot {
                    slot: None,
                    position: v3((-42 + 4 * placed.len() as i64) * M, 0, 24 * M),
                    orientation: Quat::IDENTITY,
                    support: Support::Surface { surface, height: 0 },
                },
                audience: Audience::Everyone,
                fields: BTreeMap::new(),
            };
            placed.push(edit_from(&w, &socket, author, first, &[put], false)[&1]);
            first += 30;
        }
    }
    let mut h = Hand::new(&socket, &w, w.souls[0]);
    h.walk_to(w.ground, v3(-42 * M, 0, 25_500_000));
    let got = socket_end(&mut h.s);
    assert_eq!(got.kind, 1, "{got:?}");
    pass(&w, Duration::from_secs(2));
    then(&mut h, w.ground, &placed);
    pass(&w, Duration::from_secs(1));
    let shows = |when: &str| {
        let copy = served_copy(&w).0;
        let t = copy.tree();
        for id in &placed {
            let n = t.node(t.handle(*id).expect("it is there")).unwrap();
            let own: Vec<_> = n.fields().iter().filter(|(n, _)| **n >= 28).collect();
            let timers: Vec<_> = t.timers_on(*id).map(|(_, x)| x.name.as_str().to_owned()).collect();
            println!("NEW {when}: {} holds {own:?}, to come {timers:?}", replica::world_model::plain(n.kind().as_str()));
        }
    };
    shows("on the branch");
    drop((h, s));
    let Some(live) = std::env::var_os("LIVE_WORLDD") else {
        return;
    };
    for name in ["e", "f"] {
        let socket = d.join(name);
        let s = serve_by(Path::new(&live), &w, &socket, None, &[], &[("WORLDD_TEST_CLOCK", "1")]);
        on_test_clock(&w, &socket);
        println!("NEW {name}: 0.202 starts: {}", s.line("listening ", 120));
        for _ in 0..on.div_ceil(100) {
            pass(&w, Duration::from_secs(on.min(100)));
        }
        let mut h = Hand::new(&socket, &w, w.souls[0]);
        h.sequence = if name == "e" { 1000 } else { 2000 };
        h.walk_to(w.ground, v3(-40 * M, 0, if name == "e" { 31 } else { 25 } * M));
        println!("NEW {name}: a Soul walks: {}", socket_end(&mut h.s).kind);
        shows(name);
        drop(h);
        for l in s.lines.try_iter().filter(|l| !l.starts_with("start-up")).take(12) {
            println!("NEW {name} says: {}", l.chars().take(300).collect::<String>());
        }
    }
}

/// L15's day clock, as it stands on #11599.
const CLOCK: &str = r##"{"format":"souls-entry/1","kind":"walls:day_clock","owner":"thing","geometry":{"bounds_mm":[1800,3000,400]},"text":{"card":"a clock that shows the world's time of day"},"card":{"text":"card"},"looks":{"shape":{"shapes":[{"kind":"cyl","at":[0,2000,0],"r":900,"h":100,"pitch":90000,"color":"#f4efe0","segments":32},{"kind":"box","at":[0,550,0],"size":[200,1100,200],"material":"wood"},{"kind":"box","at":[0,2780,64],"size":[90,180,16],"color":"#b02020"},{"kind":"box","at":[390,2675,64],"size":[30,100,16],"color":"#222222","roll":-30000},{"kind":"box","at":[675,2390,64],"size":[30,100,16],"color":"#222222","roll":-60000},{"kind":"box","at":[780,2000,64],"size":[60,180,16],"color":"#222222","roll":-90000},{"kind":"box","at":[675,1610,64],"size":[30,100,16],"color":"#222222","roll":-120000},{"kind":"box","at":[390,1325,64],"size":[30,100,16],"color":"#222222","roll":-150000},{"kind":"box","at":[0,1220,64],"size":[60,180,16],"color":"#222222","roll":-180000},{"kind":"box","at":[-390,1325,64],"size":[30,100,16],"color":"#222222","roll":-210000},{"kind":"box","at":[-675,1610,64],"size":[30,100,16],"color":"#222222","roll":-240000},{"kind":"box","at":[-780,2000,64],"size":[60,180,16],"color":"#222222","roll":-270000},{"kind":"box","at":[-675,2390,64],"size":[30,100,16],"color":"#222222","roll":-300000},{"kind":"box","at":[-390,2675,64],"size":[30,100,16],"color":"#222222","roll":-330000},{"kind":"box","at":[0,2230,84],"size":[80,460,20],"color":"#222222","role":"needle","pivot":[0,2000,84]},{"kind":"box","at":[0,2350,108],"size":[45,700,20],"color":"#1a3a8a","role":"knob","pivot":[0,2000,108]}]},"table":[{"part":"needle","field":"@time_of_day","do":"rotate","axis":"z","range":[0,43200],"to":[0,-360000]},{"part":"knob","field":"@time_of_day","do":"rotate","axis":"z","range":[0,3600],"to":[0,-360000]}]}}"##;

#[test]
fn new_clock_by_the_worlds_hour() {
    own_kinds("nclock", &[CLOCK], 3, &|_, _, _| {}, 2);
}

/// What #11643 lets a kind hold: what it begins by itself, a draw, an `add`, and a wait given with the act.
const FOUNTAIN: &str = r#"{"format":"souls-entry/1","kind":"yard:fountain","owner":"thing","geometry":{"bounds_mm":[1000,1400,1000]},
"state":{"running":{"n":28,"type":"bool","default":false,"audience":{"rule":"everyone"}},
"visited":{"n":29,"type":"bool","default":false,"audience":{"rule":"everyone"}},
"drawn":{"n":30,"type":"int","unit":"count","default":0,"min":0,"max":99,"audience":{"rule":"everyone"}},
"hours":{"n":31,"type":"int","unit":"count","default":0,"min":0,"max":99,"audience":{"rule":"everyone"}}},
"forms":{"falls_silent":{"who":"world","starts":"timer","steps":[],"needs":[{"need":"state","field":"visited","is":false}],
"effects":[{"change":"set","field":"running","to":false,"event":"fell_silent"}]},
"falls":{"who":"world","starts":"timer","steps":[],"effects":[{"change":"draw","outcomes":[
{"name":"low","weight":2,"event":"low","set":[{"field":"drawn","to":1}]},
{"name":"high","weight":3,"event":"high","set":[{"field":"drawn","to":2}]}]}]},
"counts":{"who":"anyone","starts":"act","steps":[],"effects":[{"change":"add","field":"drawn","by":5,"event":"counted"}]},
"winds":{"who":"anyone","starts":"act","takes":{"wait":{"type":"duration"}},"steps":[],
"effects":[{"change":"timer","form":"falls_silent","after_us":{"arg":"wait"},"event":"wound"}]}},
"reactions":{"wakes":{"when":{"on":"body_entered","within_mm":3000},
"do":[{"change":"set","field":"running","to":true},{"change":"set","field":"visited","to":true},{"change":"timer","form":"falls","after_us":500000}]},
"is_left":{"when":{"on":"body_left","within_mm":3000},"do":[{"change":"set","field":"visited","to":false},{"change":"timer","form":"falls_silent","after_us":20000000}]},
"strikes":{"when":{"on":"world","field":"hour"},"do":[{"change":"add","field":"hours","by":1}]}}}"#;

#[test]
fn new_things_that_begin_by_themselves() {
    let then = |h: &mut Hand, ground: Id, placed: &[Id]| {
        let got = h.act("yard:counts", placed[0], BTreeMap::new());
        println!("NEW an act that adds: {got:?}");
        // Off again, so the timer of its silence is still to come as the world stops.
        h.walk_to(ground, v3(-42 * M, 0, 30 * M));
        println!("NEW gone: {}", socket_end(&mut h.s).kind);
    };
    own_kinds("nreact", &[FOUNTAIN], 2, &then, 3700);
}
