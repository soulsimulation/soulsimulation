// #8109, #9252: a load held on a slope is walked round, and nobody comes into it.

/// `text`'s world with a hill about the crate, level elsewhere: up to the east at 100 mm a metre, from 12 m west of the
/// crate to 12 m east of it. With `walls`, one stands 2 m either side of the crate's middle, so nobody passes between
/// them and its crew.
fn hillside(text: &str, walls: bool) -> String {
    let mut f = json::parse(text).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    let pose = |z: i64| json::parse(&format!("[-36000,1200,{z},0]")).unwrap();
    for (key, value) in top.iter_mut() {
        let json::Value::Arr(rows) = value else {
            continue;
        };
        if key == "kinds" && walls {
            let kind = format!(
                r#"{{"ref":"core-wall@1","hash":"{}","name":"core:wall","form":"point","layer":"solid","door":false,"mesh":false,"slots":0}}"#,
                "cd".repeat(32)
            );
            rows.push(json::parse(&kind).unwrap());
        }
        if key == "things" {
            for row in rows.iter_mut() {
                let json::Value::Obj(row) = row else { continue };
                if row.contains(&("id".into(), json::Value::s("crate"))) {
                    row.iter_mut().find(|(k, _)| k == "pose").unwrap().1 = pose(38_000);
                }
            }
            for z in [36_000, 40_000].into_iter().filter(|_| walls) {
                let at = pose(z).to_json();
                let wall = format!(
                    r#"{{"id":"wall{z}","def":"core-wall@1","ref":"core-wall@1","parent":null,"pose":{at},"world":{at},"scale_ppm":1000000,"name":"wall","solids":[[0,0,2000,100,0,-500,2400,1,0]]}}"#
                );
                rows.push(json::parse(&wall).unwrap());
            }
        }
    }
    // Tiles 8 m a side, one cell each: four heights (little-endian i32 mm) in base64.
    let height = |x: i32, z: i32| match (3..=7).contains(&z) {
        true => (800 * (x + 6)).min(-800 * x).max(0),
        false => 0,
    };
    let b64 = |bytes: &[u8]| -> String {
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let digits = |c: &[u8]| {
            let n = c.iter().fold(0, |n, b| n << 8 | usize::from(*b)) << (8 * (3 - c.len()));
            let digit = |k| match k <= c.len() {
                true => char::from(A[(n >> (18 - 6 * k)) & 63]),
                false => '=',
            };
            [0, 1, 2, 3].map(digit)
        };
        bytes.chunks(3).flat_map(digits).collect()
    };
    let tiles: Vec<String> = (-12..12)
        .flat_map(|x| (-12..12).map(move |z| (x, z)))
        .map(|(x, z)| {
            let corners = [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)];
            let heights = b64(&corners.map(|(x, z)| height(x, z).to_le_bytes()).concat());
            format!(r#"{{"tx":{x},"tz":{z},"heights":"{heights}","classes":"AA=="}}"#)
        })
        .collect();
    let ground = format!(r#"{{"tileM":8,"tiles":[{}]}}"#, tiles.join(","));
    top.push(("ground".into(), json::parse(&ground).unwrap()));
    f.to_json()
}

/// Two hold the crate across the slope and a third, of that size class and height (mm), is sent past it, up the slope
/// and down again. Whether it arrived each time, and the nearest its middle came to the crate, µm.
fn past_the_crate(size: &str, height: i64, walls: bool) -> ([bool; 2], i64) {
    let mut c = Case::setup_built(
        &format!("slope-{size}-{walls}"),
        |_, text| hillside(&text, walls),
        3,
        &[],
        |w| built_walkers(w, &[2], (size, height)),
    );
    c.walk(2, p(-4 * M, 8 * M));
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    let stand = [c.at(0), c.at(1)];
    let first = logged(&c.w).len();
    let arrived = [4 * M, -4 * M].map(|x| {
        let got = c.aim(2, p(x, 8 * M));
        c.settle();
        got.kind == 1 && distance(c.at(2), p(x, 8 * M)) < 50_000
    });
    assert_eq!([c.at(0), c.at(1)], stand, "its crew stood still");
    // The crew's own x axis runs along the crate, from one of the two to the other.
    let near = nearest(&c, first, [M, 300_000], axes_of(&c.w, crew));
    println!("I8109 {size}, {height} mm, walls {walls}: arrived {arrived:?}, {near} um from it");
    (arrived, near)
}

/// In the open, one 2 m tall and a wide one arrive, up the slope and down.
#[test]
fn i8109_a_crate_held_on_a_slope_is_walked_round() {
    for (size, height) in [("standard", 2_000), ("medium", 1_700)] {
        let (arrived, _) = past_the_crate(size, height, false);
        assert_eq!(arrived, [true; 2], "{size}, {height} mm");
    }
}

/// Between walls that leave no room beside the crew, a body tries every way it has and never comes into the crate: its
/// middle stays its own radius from it.
#[test]
fn i8109_nobody_comes_into_a_crate_held_on_a_slope() {
    use replica::kinds::sizes::Size;
    for size in [Size::Standard, Size::Medium] {
        let (_, near) = past_the_crate(size.name(), 1_700, true);
        assert!(near >= size.radius_mm() * 1000, "{size:?}: {near} um");
    }
}
