//! Trial only (#9127, point 4): what an edit costs a served Eden with the whole-body check off and on (the trial's build
//! reads `WHOLE_BODY` from its environment), with a body of every class there: the answer's time, the checker's stages
//! and the ticks meanwhile.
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
    let d = scratch(&format!("i9127-numbers-{arm}"));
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

    // Small things on a house's floor, the fullest houses first; and houses with a flight, on the open ground.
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
    let mut by: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
    for id in all_nodes(t) {
        let h = t.handle(id).unwrap();
        let n = t.node(h).unwrap();
        let bare = t.children(h).unwrap_or(&[]).is_empty();
        if let (true, None, Some(_), Some(on)) = (bare, n.slot(), n.place(), n.parent()) {
            let floor = t.node(t.handle(on).unwrap()).unwrap();
            if replica::world_model::plain(floor.kind().as_str()) == import_eden::FLOOR && slab(id) {
                by.entry(floor.parent().unwrap()).or_default().push(id);
            }
        }
    }
    let mut full: Vec<(Id, Vec<Id>)> = by.into_iter().collect();
    full.sort_by_key(|(id, v)| (std::cmp::Reverse(v.len()), *id));
    let held: Vec<usize> = full.iter().take(6).map(|(_, v)| v.len()).collect();
    println!("THINGS {arm}: {} houses with small things on a floor, the fullest {held:?}", full.len());
    let inside: Vec<Id> = full.iter().flat_map(|(_, v)| v.iter().copied()).collect();

    shot(&w, arm, "standing by").await;
    let (mut sequence, mut version) = (0, 0);
    let mut series: Vec<(&str, Vec<Vec<Op>>)> = Vec::new();
    let walls = (0..12).map(|k| vec![wall(&w, (x0 + 3 * k) * M, (z0 + 30) * M)]);
    series.push(("a wall on open ground", walls.collect()));
    let step = (inside.len() / 24).max(1);
    let one = inside.iter().step_by(step).take(24).map(|&n| vec![moved(t, n, 60_000)]);
    series.push(("one thing in a house moved 6 cm", one.collect()));
    let batch = full.iter().take(4).map(|(_, v)| v.iter().take(24).map(|&n| moved(t, n, -60_000)).collect::<Vec<Op>>());
    series.push(("up to 24 things in one house moved", batch.collect()));
    let far = (0..4).map(|k| {
        let step = (inside.len() / 24).max(1);
        inside.iter().skip(k + 1).step_by(step).take(24).map(|&n| moved(t, n, 120_000)).collect::<Vec<Op>>()
    });
    series.push(("24 things in many houses moved", far.collect()));
    let houses = full.iter().take(4).filter(|(h, _)| {
        let n = t.node(t.handle(*h).unwrap()).unwrap();
        n.slot().is_none() && n.parent() == Some(w.ground)
    });
    series.push(("a house moved 20 cm", houses.map(|(h, _)| vec![moved(t, *h, 200_000)]).collect()));
    for (what, edits) in series {
        let (mut times, mut ends) = (Vec::new(), BTreeMap::<String, usize>::new());
        for ops in edits {
            sequence += 1;
            let (got, took) = send(&mut ws, edit_batch_intent(&w, creator, sequence, version, ops)).await;
            times.push(took.as_millis());
            let end = if got.kind == 1 { "taken".to_owned() } else { got.reason.clone() };
            if got.kind == 1 {
                version = got.version;
            } else {
                println!("REFUSED {arm} {what}: {} {}", got.reason, got.detail.chars().take(260).collect::<String>());
            }
            *ends.entry(end).or_default() += 1;
        }
        times.sort();
        let (middle, worst) = (times.get(times.len() / 2), times.last());
        println!("SERVED {arm} {what}: {} edits, middle {middle:?} ms, worst {worst:?} ms, {ends:?}", times.len());
        shot(&w, arm, what).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "trial only"]
async fn i9127_numbers_served() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../.local/import-eden/eden-2026.facts.json");
    let text = std::fs::read_to_string(path).unwrap();
    arm(&text, false).await;
    arm(&text, true).await;
}
