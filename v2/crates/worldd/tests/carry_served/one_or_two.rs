//! #12181: what one alone carries or pushes, two carry together, on a served world by their own intents through a real
//! gateway. A bench is one alone's to carry in two hands, a sofa, a table or a desk to push; each stands before the
//! hall.
//!
//! - One alone takes it in hand and puts it down again, as before.
//! - While one alone has it, a lift of the two is refused, whoever of them asks: who has it, and to set it down first.
//!   Set down, the same two lift it.
//! - The front walks them round the hall's corner, and they set it down beside the hall.
//! - One of the two leaves under way: the carry breaks off as any of two does, the thing rests on the ground, and one alone
//!   may take it again.

use super::*;

/// Where the thing stands at first, its long side along x: on the open ground before the hall, west of the hall's corner.
const BEFORE: Vec3 = Vec3 {
    x: 12 * M,
    y: 0,
    z: 36 * M,
};
/// Beside the hall, round that corner: the straight way there goes through the hall.
const BESIDE: Vec3 = Vec3 {
    x: 18 * M,
    y: 0,
    z: 54 * M,
};

/// What differs between the two: the entry's file (under `content/kinds`) and kind, how one alone takes it, and the two bodies' heights.
struct Piece {
    file: &'static str,
    kind: &'static str,
    alone: &'static str,
    heights: Option<[i64; 2]>,
}

fn entry_path(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../content/kinds")
        .join(file)
}

/// N2's test world ([`world`]) with one such piece at [`BEFORE`].
fn with_piece(d: &Path, piece: &Piece) -> String {
    const DEF: &str = "testworld-piece@1";
    let mut f = json::parse(&world(d)).unwrap();
    std::fs::copy(entry_path(piece.file), d.join("entries").join("piece.json")).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    let s = |v: &str| json::Value::s(v);
    let num = |v: i64| json::Value::Int(i128::from(v));
    for (k, v) in top.iter_mut() {
        let row = match k.as_str() {
            "kinds" => vec![
                ("ref".into(), s(DEF)),
                ("hash".into(), s(&"8c".repeat(32))),
                ("name".into(), s(piece.kind)),
                ("form".into(), s("point")),
            ],
            "things" => vec![
                ("id".into(), s("piece")),
                ("def".into(), s(DEF)),
                ("ref".into(), s(DEF)),
                ("parent".into(), json::Value::Null),
                (
                    "pose".into(),
                    json::Value::Arr([BEFORE.x / 1000, 0, BEFORE.z / 1000, 0].map(num).to_vec()),
                ),
                ("scale_ppm".into(), num(1_000_000)),
                ("name".into(), s("a piece to move")),
            ],
            _ => continue,
        };
        let json::Value::Arr(a) = v else {
            panic!("{k}: a list")
        };
        a.push(json::Value::Obj(row));
    }
    f.to_json()
}

/// Gives the world's two Souls bodies of these heights, mm.
fn tall_and_short(dir: &Path, heights: [i64; 2]) {
    let body = |k: usize| {
        format!(
            r#"{{"preset":"body-{k}","hash":"{}","size":"medium","height":{},"hover":0}}"#,
            format!("{}{}", k + 2, k + 2).repeat(32),
            heights[k]
        )
    };
    let presets = format!(
        r#"{{"format":"souls/bodies/1","bodies":[{},{}]}}"#,
        body(0),
        body(1)
    );
    std::fs::write(dir.join("bodies.json"), presets).unwrap();
    let path = dir.join("world.json");
    let mut meta = json::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let json::Value::Obj(top) = &mut meta else {
        panic!("world")
    };
    let rows = top.iter_mut().find(|(k, _)| k == "souls").unwrap();
    let json::Value::Arr(rows) = &mut rows.1 else {
        panic!("souls")
    };
    for (k, row) in rows.iter_mut().enumerate() {
        let json::Value::Arr(a) = row else {
            panic!("Soul")
        };
        a.push(json::Value::s(&format!("body-{k}")));
    }
    std::fs::write(path, meta.to_json()).unwrap();
}

/// Waits until the piece's last change of parent is `done`, and gives it.
async fn comes_to(dir: &Path, piece: Id, what: &str, done: impl Fn(&Pose) -> bool) -> Pose {
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        let last = moves_of(dir, piece).last().copied();
        if let Some(p) = last.filter(|p| done(p)) {
            return p;
        }
        assert!(Instant::now() < end, "{what}: {last:?}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// One alone takes the piece in hand with its own form.
async fn takes_alone(a: &mut Soul, dir: &Path, piece: Id, verb: &str) {
    let me = body_of(dir, a.id);
    let thing = Value::Array(vec![Value::Bytes(b"thing".to_vec()), piece.to_value()]);
    let args = BTreeMap::from([(1, Value::Array(vec![thing]))]);
    a.act(verb, me, args)
        .await
        .expect("one alone takes it in hand");
    comes_to(dir, piece, "in its hand", |p| p.frame.node == me).await;
}

/// The two places at the ends of the piece as it stands at `at`: `[back, front]`.
fn at_ends(load: &Load, at: &Pose) -> [Vec3; 2] {
    load.places().map(|d| {
        let along = at.orientation.rotate(Vec3::new(d, 0, 0)).unwrap();
        Vec3::new(at.position.x + along.x, 0, at.position.z + along.z)
    })
}

async fn one_or_two(tag: &str, piece: Piece) {
    let d = scratch(tag);
    let facts = with_piece(&d, &piece);
    let socket = d.join("s");
    let (dir, souls, served) = seed_with_presets(&d, &facts, (12, 32), &socket, 2, |dir| {
        if let Some(h) = piece.heights {
            tall_and_short(dir, h);
        }
    });
    served.line("listening ", 180);
    let im = import_eden::load(&facts).unwrap();
    let (ground, thing) = (im.nodes["ground"], im.nodes["piece"]);
    let lineage = im.nodes["world"].scope();
    let (url, tokens) = gateway(&socket, &souls).await;
    let mut a = Soul::connect(&url, souls[0], lineage, &tokens[0]).await;
    let mut b = Soul::connect(&url, souls[1], lineage, &tokens[1]).await;
    let text = std::fs::read_to_string(entry_path(piece.file)).unwrap();
    let load = Load::of(&json::parse(&text).unwrap()).expect("its entry states a load");
    let down = BTreeMap::from([(1, Value::Text(Name::new("place:here").unwrap()))]);
    let lift = BTreeMap::from([(1, thing.to_value())]);

    // One alone, as before: in hand, 4 m on.
    let by = Vec3::new(BEFORE.x, 0, BEFORE.z - 1_200_000);
    a.act("eden:walk", ground, point(by)).await.expect("born");
    b.act("eden:walk", ground, point(east(by, -2 * M)))
        .await
        .expect("born");
    takes_alone(&mut a, &dir, thing, piece.alone).await;
    a.act("eden:walk", ground, point(east(by, -4 * M)))
        .await
        .expect("one alone moves it");

    // While Soul 1 has it, the lift of the two is refused, whoever asks.
    let (one, two) = (body_of(&dir, a.id), body_of(&dir, b.id));
    let offered = a
        .act(
            "activity:offer",
            ground,
            BTreeMap::from([
                (1, carry_kind(&dir)),
                (2, Value::Text(Name::new(FRONT).unwrap())),
                (3, Value::Array(vec![two.to_value()])),
            ]),
        )
        .await
        .expect("offered");
    let carry = carry_made(&dir, &offered);
    b.act("activity:accept", carry, BTreeMap::new())
        .await
        .expect("accepted");
    for s in [&mut a, &mut b] {
        let got = s.act_told_at("carry:lift", carry, lift.clone()).await;
        println!("{}: a lift of what one has in hand: {got:?}", piece.kind);
        let (name, words, _) = got.expect_err("one thing is carried one way at a time");
        assert_eq!(name, "carry-held-by-one", "{words}");
        let shown = replica::world_model::show;
        let who = format!("{} has {} in hand alone", shown(one), shown(thing));
        assert!(words.starts_with(&who), "{words}");
        assert!(words.contains("sets it down first"), "{words}");
    }

    // It does as the words say, and the same two lift it.
    a.act("hands:set-down", thing, down.clone())
        .await
        .expect("set down by the one");
    let rest = comes_to(&dir, thing, "on the ground", |p| p.frame.node == ground).await;
    let [back, front] = at_ends(&load, &rest);
    a.send("eden:walk", ground, point(front)).await;
    b.send("eden:walk", ground, point(back)).await;
    let (wa, wb) = (a.answer().await, b.answer().await);
    wa.expect("to its front");
    wb.expect("to its back");
    a.act_told_at("carry:lift", carry, lift.clone())
        .await
        .expect("the two lift it");

    // Round the hall's corner, and down beside the hall.
    a.act_told_at("eden:walk", ground, point(BESIDE))
        .await
        .expect("round the corner");
    b.act_told_at("carry:set-down", carry, BTreeMap::new())
        .await
        .expect("set down by the two");
    let rest = comes_to(&dir, thing, "beside the hall", |p| p.frame.node == ground).await;
    println!("{}: beside the hall: {rest:?}", piece.kind);
    let far = (rest.position.x - BESIDE.x)
        .abs()
        .max((rest.position.z - BESIDE.z).abs());
    assert!(far < 3 * M, "where its front went: {:?}", rest.position);
    assert!(rest.position.y.abs() < 50_000, "{:?}", rest.position);

    // Lifted again; the second leaves under way: the carry breaks off and the piece rests on the ground.
    a.act_told_at("carry:lift", carry, lift)
        .await
        .expect("lifted again");
    let on = Vec3::new(BESIDE.x, 0, BESIDE.z + 20 * M);
    a.send("eden:walk", ground, point(on)).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    b.act("activity:leave", carry, BTreeMap::new())
        .await
        .expect("a leave is always accepted");
    assert_eq!(
        a.answer().await,
        Err("souls:partner-left".to_owned()),
        "the front's walk stops with the carry"
    );
    let rest = comes_to(&dir, thing, "down again", |p| p.frame.node == ground).await;
    println!("{}: the second left: {rest:?}", piece.kind);
    assert!(rest.position.y.abs() < 50_000, "{:?}", rest.position);
    let _ = a.act("activity:leave", carry, BTreeMap::new()).await;

    // And one alone takes it again.
    takes_alone(&mut a, &dir, thing, piece.alone).await;
    a.act("hands:set-down", thing, down)
        .await
        .expect("set down by the one");
    comes_to(&dir, thing, "on the ground", |p| p.frame.node == ground).await;
    drop(served);
    assert_eq!(broke(&dir), ["souls:partner-left"]);
    assert_eq!(open_follows(&dir), 0, "every carrier's follow order ended");
}

fn east(p: Vec3, by: i64) -> Vec3 {
    Vec3::new(p.x + by, p.y, p.z)
}

#[tokio::test(flavor = "multi_thread")]
async fn i12181_a_bench_is_carried_by_one_or_by_two() {
    let piece = Piece {
        file: "seating/bench_seat.json",
        kind: "eden:bench_seat",
        alone: "eden:pick_up",
        heights: None,
    };
    one_or_two("i12181a", piece).await;
}

/// The front is tall, the back short.
#[tokio::test(flavor = "multi_thread")]
async fn i12181_a_sofa_is_pushed_by_one_or_carried_by_two() {
    let piece = Piece {
        file: "seating/sofa.json",
        kind: "eden:sofa",
        alone: "eden:push",
        heights: Some([1_900, 1_400]),
    };
    one_or_two("i12181b", piece).await;
}

/// The shortest of them: 1.15 m between a tall front's hands and a short back's.
#[tokio::test(flavor = "multi_thread")]
async fn i12181_a_table_is_pushed_by_one_or_carried_by_two() {
    let piece = Piece {
        file: "furniture/table.json",
        kind: "eden:table",
        alone: "eden:push",
        heights: Some([1_900, 1_400]),
    };
    one_or_two("i12181c", piece).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn i12181_a_desk_is_pushed_by_one_or_carried_by_two() {
    let piece = Piece {
        file: "furniture/desk.json",
        kind: "eden:desk",
        alone: "eden:push",
        heights: None,
    };
    one_or_two("i12181d", piece).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn i12181_a_camp_bench_is_carried_by_one_or_by_two() {
    let piece = Piece {
        file: "containers/camp_bench.json",
        kind: "eden:camp_bench",
        alone: "eden:pick_up",
        heights: None,
    };
    one_or_two("i12181e", piece).await;
}
