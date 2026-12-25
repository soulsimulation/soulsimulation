
// ---- trial, never merged: where `here` puts a thing for a body that faces a wall or a counter
fn rdt_solid(e: &mut Eden, at: Vec3, rows: &[[u64; 7]]) -> Id {
    let (kind, g) = (e.names[3].clone(), e.ground);
    let rows = rows.iter().map(|r| Value::Array(r.map(Value::Uint).to_vec())).collect();
    let fields = BTreeMap::from([(crate::ground::scene::F_SOLIDS, Value::Array(rows))]);
    e.create_with(kind, g, at, g, fields)
}

#[test]
fn rdt_wall() {
    // (name, half depth mm, height mm)
    for (name, half, high) in [("wall", 50u64, 2_500u64), ("counter", 300, 900), ("fence", 20, 1_000)] {
        for face in [300i64, 350, 400, 500, 600, 700, 800, 900, 1_000] {
            for small in [true, false] {
                let mut e = built();
                e.reach = true;
                let spot = far_from(&e, lawn());
                let body = e.on_ground(spot);
                let mid = spot.x + (face + half as i64) * 1_000;
                rdt_solid(&mut e, Vec3::new(mid, 0, spot.z), &[[0, 0, half, 4_000, 0, 0, high]]);
                let w = if small {
                    let (kind, g) = (e.names[4].clone(), e.ground);
                    let row = [0u64, 0, 45, 42, 0, 0, 90].map(Value::Uint).to_vec();
                    let f = BTreeMap::from([(crate::ground::scene::F_SOLIDS, Value::Array(vec![Value::Array(row)]))]);
                    let w = e.create_with(kind, g, spot, g, f);
                    e.take(body, w);
                    w
                } else {
                    e.weight_for(body)
                };
                let what = if small { "small" } else { "weight" };
                match e.plan(body, What::Held(w), Word::Here, None, Facing::AsItWas) {
                    Ok((sd, _)) => {
                        let at = e.pos(sd.chosen.parent).plus(sd.chosen.pose.position).unwrap();
                        let (dx, dz) = ((at.x - spot.x) / 1_000, (at.z - spot.z) / 1_000);
                        let past = dx > face;
                        println!("RDT {name} face {face} {what}: at ({dx}, {dz}) ring {}{}", sd.chosen.ring, if past { "  PAST IT" } else { "" });
                    }
                    Err(r) => println!("RDT {name} face {face} {what}: {}: {}", r.name, r.detail),
                }
            }
        }
    }
}

#[test]
fn rdt_says() {
    // All ground within reach under a sheet; a larger thing round it from 1.95 m on, out of reach.
    let mut e = built();
    e.reach = true;
    let spot = far_from(&e, lawn());
    let body = e.on_ground(spot);
    let w = e.weight_for(body);
    let near = rdt_solid(&mut e, spot, &[[0, 0, 1_900, 1_900, 0, 0, 10]]);
    let far = Vec3::new(spot.x - 5_000_000, 0, spot.z - 5_000_000);
    let far = rdt_solid(&mut e, far, &[[2_000, 5_000, 1_050, 5_000, 0, 0, 500], [8_000, 5_000, 1_050, 5_000, 0, 0, 500], [5_000, 2_000, 5_000, 1_050, 0, 0, 500], [5_000, 8_000, 5_000, 1_050, 0, 0, 500]]);
    match e.plan(body, What::Held(w), Word::Here, None, Facing::AsItWas) {
        Ok((sd, _)) => println!("RDT says: placed ring {}", sd.chosen.ring),
        Err(r) => println!("RDT says near {} far {}: {}: {}", show(near), show(far), r.name, r.detail),
    }
    // Eleven people round it, no thing: what is said to be in the way.
    let mut e = built();
    e.reach = true;
    let body = e.on_ground(spot);
    for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)] {
        e.on_ground(Vec3::new(spot.x + x * 900_000, 0, spot.z + z * 900_000));
    }
    for k in [2usize, 1] {
        let kind = e.names[k].clone();
        match e.plan(body, What::Make(kind), Word::Here, None, Facing::AsItWas) {
            Ok((sd, _)) => println!("RDT people {k}: placed ring {}", sd.chosen.ring),
            Err(r) => println!("RDT people {k}: {}: {}", r.name, r.detail),
        }
    }
}

fn rdt_goes(small: bool, things: &[(Vec3, i64, &[[u64; 7]])]) -> Result<[i64; 2], String> {
    let mut e = built();
    e.reach = true;
    let spot = far_from(&e, lawn());
    let body = e.on_ground(spot);
    let g = e.ground;
    for (off, yaw, rows) in things {
        let kind = e.names[3].clone();
        let rows = rows.iter().map(|r| Value::Array(r.map(Value::Uint).to_vec())).collect();
        let fields = BTreeMap::from([(crate::ground::scene::F_SOLIDS, Value::Array(rows))]);
        let at = Vec3::new(spot.x + off.x * 1_000, 0, spot.z + off.z * 1_000);
        e.create_turned(kind, g, (at, Quat::from_yaw_mdeg(*yaw).unwrap()), g, fields);
    }
    let w = if small {
        let row = [0u64, 0, 45, 42, 0, 0, 90].map(Value::Uint).to_vec();
        let f = BTreeMap::from([(crate::ground::scene::F_SOLIDS, Value::Array(vec![Value::Array(row)]))]);
        let k = e.names[4].clone();
        let w = e.create_with(k, g, spot, g, f);
        e.take(body, w);
        w
    } else { e.weight_for(body) };
    let (sd, _) = e.plan(body, What::Held(w), Word::Here, None, Facing::AsItWas).map_err(|r| format!("{}: {}", r.name, r.detail))?;
    let at = e.pos(sd.chosen.parent).plus(sd.chosen.pose.position).unwrap();
    Ok([(at.x - spot.x) / 1_000, (at.z - spot.z) / 1_000])
}

/// Turned walls, and a wall of two pieces that meet right before the body.
#[test]
fn rdt_more() {
    for small in [true, false] {
        for face in [300i64, 400, 500, 600, 700] {
            for yaw in [15_000i64, 30_000, 45_000, -20_000, -40_000] {
                let q = Quat::from_yaw_mdeg(yaw).unwrap();
                let n = q.rotate(Vec3::new(1_000, 0, 0)).unwrap();
                let mid = Vec3::new(n.x * (face + 50) / 1_000, 0, n.z * (face + 50) / 1_000);
                let r = rdt_goes(small, &[(mid, yaw, &[[0, 0, 50, 4_000, 0, 0, 2_500]])]);
                let past = r.as_ref().is_ok_and(|p| (p[0] * n.x + p[1] * n.z) / 1_000 > face);
                println!("RDT turned {yaw} face {face} small {small}: {r:?}{}", if past { "  PAST IT" } else { "" });
            }
            for shift in [0i64, 25, 50, 51, -26] {
                let at = |z: i64| Vec3::new(face + 50, 0, z + shift);
                let rows: &[[u64; 7]] = &[[0, 0, 50, 2_000, 0, 0, 2_500]];
                let r = rdt_goes(small, &[(at(2_000), 0, rows), (at(-2_000), 0, rows)]);
                let past = r.as_ref().is_ok_and(|p| p[0] > face);
                println!("RDT seam at {shift} face {face} small {small}: {r:?}{}", if past { "  PAST IT" } else { "" });
            }
        }
    }
}
