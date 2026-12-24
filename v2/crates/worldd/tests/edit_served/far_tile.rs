//! A measure, not a test of a rule: one flat tile added to a small ground, `FAR_M` metres off on both axes, in one
//! edit: the edit's answer and time, a wall's edit after it, the clock's lag, and the world served again.
use super::*;

#[test]
#[ignore = "a measure"]
fn one_far_tile_edit_wall_and_restart() {
    let far: i64 = std::env::var("FAR_M").unwrap().parse().unwrap();
    let d = scratch(&format!("fartile{far}"));
    let w = seed(&d, &super::edge_walk::passage_world(), 1, (15, 8));
    let (c, creator) = creator(0xc0);
    static_creator(&w, c);
    let socket = d.join("s");
    let t = Instant::now();
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 300);
    println!("FAR {far} m: listening after {} ms", t.elapsed().as_millis());
    let mut edits = connect_socket(&socket);
    edits
        .set_read_timeout(Some(Duration::from_secs(400)))
        .unwrap();
    let lag = |what: &str| {
        std::thread::sleep(Duration::from_secs(3));
        let h = std::fs::read_to_string(w.dir.join("health.json")).unwrap();
        let h = json::parse(&h).unwrap();
        for k in ["tick_lag", "edit_check"] {
            println!("FAR {far} m: {what}: {k} {:?}", h.get(k).map(|v| v.to_json()));
        }
    };
    let mut send = |what: &str, sequence, version, op| {
        let bytes = edit_intent(&w, creator, sequence, version, op);
        let t = Instant::now();
        edits
            .write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
            .unwrap();
        edits.write_all(&bytes).unwrap();
        let got = socket_answer(&mut edits);
        println!(
            "FAR {far} m: {what}: {} ms, kind {} {} {}",
            t.elapsed().as_millis(),
            got.kind,
            got.reason,
            got.detail
        );
        lag(what);
        got.version
    };
    let v = send("a wall before", 1, 0, wall(&w, -20 * M, -20 * M));
    let k = far / 32;
    let tile = Value::Array(vec![
        int(k),
        int(k),
        Value::Bytes(vec![0; 16]),
        Value::Bytes(vec![0]),
    ]);
    let rows = Op::Rows {
        node: Ref::Node(w.ground),
        field: sim::ground::scene::F_TILES,
        rows: vec![tile],
    };
    let v = send("the far tile", 2, v, rows);
    send("a wall after", 3, v, wall(&w, -20 * M, -10 * M));
    drop(edits);
    drop(s);
    let t = Instant::now();
    let s = serve_with(&w, &socket, None);
    println!("FAR {far} m: serving again");
    s.line("listening ", 600);
    println!("FAR {far} m: served again after {} ms", t.elapsed().as_millis());
    let mem = std::fs::read_to_string(format!("/proc/{}/status", s.child.id())).unwrap_or_default();
    for l in mem.lines().filter(|l| l.starts_with("VmHWM")) {
        println!("FAR {far} m: {l}");
    }
}
