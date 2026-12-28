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
