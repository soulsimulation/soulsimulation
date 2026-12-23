//! Trial only (#9127, point 4): what an edit costs a served Eden with the whole-body check off and on (the trial's build
//! reads `WHOLE_BODY` from its environment), with a body of every class there: the answer's time, the checker's stages
//! and the ticks meanwhile. Here: the most things one edit can move or take away, all over Eden.
use super::*;

/// `health.json` once it is written anew.
async fn shot(w: &Seeded, arm: &str, what: &str) {
    tokio::time::sleep(Duration::from_millis(4_500)).await;
    let text = std::fs::read_to_string(w.dir.join("health.json")).unwrap();
    let h = json::parse(&text).unwrap();
    let of = |k: &str| h.get(k).map_or("none".to_owned(), json::Value::to_json);
    let commit = h.get("phases").and_then(|p| p.get("commit"));
    println!(
        "HEALTH {arm} {what}: ticks {} over_budget {} commit {} tick_lag {} edit_check {}",
        of("ticks"),
        of("over_budget"),
        commit.map_or("none".to_owned(), json::Value::to_json),
        of("tick_lag"),
        of("edit_check")
    );
}

/// The nodes under `root`, each with its parent.
fn all_nodes(t: &replica::tree::Tree) -> Vec<Id> {
    let mut out = Vec::new();
    let mut stack = vec![t.root()];
    while let Some(h) = stack.pop() {
        stack.extend(t.children(h).unwrap_or(&[]).iter().copied());
        out.extend(t.node(h).map(|n| n.id()));
    }
    out
}

fn moved(t: &replica::tree::Tree, node: Id, dx: i64) -> Op {
    let n = t.node(t.handle(node).unwrap()).unwrap();
    let p = n.place().unwrap();
    Op::Move {
        node: Ref::Node(node),
        at: Spot {
            slot: n.slot(),
            position: Vec3::new(p.position.x + dx, p.position.y, p.position.z),
            orientation: p.orientation,
            support: p.support,
        },
    }
}

fn whole(v: &Value) -> i64 {
    match v {
        Value::Uint(v) => *v as i64,
        Value::Nint(v) => -1 - *v as i64,
        _ => 0,
    }
}

async fn arm(text: &str, on: bool) {
    let arm = if on { "on" } else { "off" };
    let im = import_eden::load(text).unwrap();
    let t = &im.tree;
    let (x0, z0) = clear_row(text);
    let d = scratch(&format!("i9127-batch-{arm}"));
    let w = seed(&d, text, 4, (x0, z0));
    let preset = |name: &str, size: &str, n: u8| {
        format!(
            r#"{{"preset":"{name}","hash":"{}","size":"{size}","height":1500,"hover":0}}"#,
            format!("{n:02x}").repeat(32)
        )
    };
    let catalogue = format!(
        r#"{{"format":"souls/bodies/1","bodies":[{},{},{}]}}"#,
        preset("medium", "medium", 1),
        preset("large", "large", 2),
        preset("giant", "giant", 3)
    );
    std::fs::write(w.dir.join("bodies.json"), catalogue).unwrap();
    let (c, creator) = creator(0xc0);
    static_creator(&w, c);
    let socket = d.join("s");
    let s = serve_env(&w, &socket, None, &[("WHOLE_BODY", if on { "1" } else { "0" })]);
    loop {
        let l = s.lines.recv_timeout(Duration::from_secs(600)).expect("it starts");
        if l.starts_with("start-up: ") || l.contains("crossings are open") {
            println!("START {arm}: {}", l.chars().take(900).collect::<String>());
        }
        if l.starts_with("listening ") {
            break;
        }
    }
    match std::fs::read_to_string(w.dir.join("crossings.kept")) {
        Ok(list) => {
            println!("LIST served {arm}: {} lines", list.lines().count());
            for l in list.lines().take(30) {
                println!("LIST served {arm}: {l}");
            }
        }
        Err(e) => println!("LIST served {arm}: {e}"),
    }
    let (url, tokens) = gateway(&socket, &[creator]).await;
    let mut ws = sign_in(&url, &tokens[0]).await;
    let mut souls = connect_socket(&socket);
    souls.set_read_timeout(Some(Duration::from_secs(120))).unwrap();
    for (k, &body) in w.souls.iter().enumerate() {
        walk(&mut souls, &w, body, 1, (x0 + 10 * k as i64) * M, z0 * M);
        let got = socket_end(&mut souls);
        assert_eq!(got.kind, 1, "Soul {k} stands: {got:?}");
    }
    for (&body, name) in w.souls.iter().skip(1).zip(["medium", "large", "giant"]) {
        wear(&mut souls, &w, body, 2, name);
        let got = socket_end(&mut souls);
        assert_eq!(got.kind, 1, "a {name} body: {got:?}");
    }

    // Small things nothing stands on, on a floor or on the open ground.
    let slab = |n: Id| -> bool {
        let n = t.node(t.handle(n).unwrap()).unwrap();
        let Some(Value::Array(rows)) = n.fields().get(&import_eden::F_SOLIDS) else {
            return false;
        };
        let small = |r: &Value| match r {
            Value::Array(r) if r.len() > 3 => {
                whole(&r[0]).abs() + whole(&r[2]) <= 2_000 && whole(&r[1]).abs() + whole(&r[3]) <= 2_000
            }
            _ => false,
        };
        !rows.is_empty() && rows.iter().all(small)
    };
    let mut things = Vec::new();
    for id in all_nodes(t) {
        let h = t.handle(id).unwrap();
        let n = t.node(h).unwrap();
        let bare = t.children(h).unwrap_or(&[]).is_empty();
        if let (true, None, Some(_), Some(on)) = (bare, n.slot(), n.place(), n.parent()) {
            let floor = t.node(t.handle(on).unwrap()).unwrap();
            let on_floor = replica::world_model::plain(floor.kind().as_str()) == import_eden::FLOOR;
            if (on == w.ground || on_floor) && slab(id) {
                things.push(id);
            }
        }
    }
    things.sort();
    println!("THINGS {arm}: {} small things all over", things.len());
    shot(&w, arm, "standing by").await;

    // A wall on open ground first: its answer says the version the next edits are planned on.
    let first = edit_batch_intent(&w, creator, 1, 0, vec![wall(&w, x0 * M, (z0 + 30) * M)]);
    let (got, _) = send(&mut ws, first).await;
    assert_eq!(got.kind, 1, "a wall on open ground: {got:?}");
    let (mut sequence, mut version) = (1, got.version);
    let mut used: std::collections::BTreeSet<Id> = Default::default();
    for (what, sets, most) in [
        ("one moved 5 cm", 4, 1),
        ("moved 5 cm", 3, 256),
        ("taken away", 2, 10),
        ("taken away", 2, 50),
        ("taken away", 2, 256),
    ] {
        for set in 0..sets {
            let op = |n: Id| match what {
                "taken away" => Op::Remove { node: Ref::Node(n) },
                _ => moved(t, n, 50_000),
            };
            // As many as one intent holds (4096 bytes, 256 operations), all over the world.
            let free: Vec<Id> = things.iter().copied().filter(|n| !used.contains(n)).collect();
            let pick = |n: usize| -> Vec<Id> {
                let step = (free.len() / n).max(1);
                free.iter().copied().skip(set * 7 % step).step_by(step).take(n).collect()
            };
            let fits = |ids: &[Id]| {
                edit_batch_intent(&w, creator, 99, 99_999, ids.iter().map(|&n| op(n)).collect()).len() <= 4_000
            };
            let mut n = most;
            while !fits(&pick(n)) {
                n -= 1;
            }
            let mut ids = pick(n);
            for attempt in 0..40 {
                sequence += 1;
                let ops: Vec<Op> = ids.iter().map(|&n| op(n)).collect();
                let bytes = edit_batch_intent(&w, creator, sequence, version, ops);
                let size = bytes.len();
                let (got, took) = send(&mut ws, bytes).await;
                if got.kind == 1 {
                    version = got.version;
                    used.extend(ids.iter().copied());
                    println!(
                        "SERVED {arm} {what}: {} things, {size} bytes, taken in {} ms at attempt {attempt}",
                        ids.len(),
                        took.as_millis()
                    );
                    break;
                }
                let bad = ids.iter().copied().find(|&n| {
                    let name = replica::world_model::show(n);
                    got.detail.split(|c: char| !(c.is_alphanumeric() || c == ':')).any(|w| w == name)
                });
                println!(
                    "REFUSED {arm} {what}: {} things in {} ms: {} {}",
                    ids.len(),
                    took.as_millis(),
                    got.reason,
                    got.detail.chars().take(160).collect::<String>()
                );
                if got.reason == "act.timed-out" {
                    tokio::time::sleep(Duration::from_secs(40)).await;
                }
                let Some(bad) = bad else { break };
                used.insert(bad);
                ids.retain(|&n| n != bad);
                if ids.is_empty() {
                    break;
                }
            }
            shot(&w, arm, &format!("{what}, set {set}")).await;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "trial only"]
async fn i9127_batch_served() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../.local/import-eden/eden-2026.facts.json");
    let text = std::fs::read_to_string(path).unwrap();
    arm(&text, false).await;
    arm(&text, true).await;
}
