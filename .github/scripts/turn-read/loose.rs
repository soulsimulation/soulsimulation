
// Trial only. Keep one regular loose board and the ordinary ground and bodies.
#[test]
fn first_loose_turn() {
    use worldd::engine::holds_on;
    let mut y = Yard::serve_edited("pivot", 2, |_, facts| {
        let mut f = json::parse(&facts).unwrap();
        let json::Value::Obj(top) = &mut f else { panic!() };
        let Some((_, json::Value::Arr(things))) = top.iter_mut().find(|(k, _)| k == "things")
        else { panic!() };
        things.retain(|thing| {
            let id = thing.get("id").and_then(json::Value::str).unwrap_or("");
            id == "two-by-four"
                || !["deck-", "two-by-four", "plywood-sheet"].iter().any(|&prefix| id.starts_with(prefix))
        });
        f.to_json()
    });
    let stock = y.id("two-by-four");
    let g = y.w.ground;
    let bodies = [0, 1].map(|k| body_of(&y.w, y.w.souls[k]));
    assert_eq!(where_is(&y.w, stock), (Some(g), None, y.at(0, J4_Z)));
    let solid = |w: &Seeded| {
        let (copy, _) = served_copy(w);
        let t = copy.tree();
        let n = t.node(t.handle(stock).unwrap()).unwrap();
        if let Some(Value::Array(rows)) = n.fields().get(&sim::ground::scene::F_SOLIDS) {
            println!("PROOF solidcount [{}]", rows.len());
            for row in rows {
                if let Value::Array(fields) = row {
                    let ns = fields.iter().map(|v| match v {
                        Value::Uint(x) => *x as i64,
                        Value::Nint(x) => -1 - *x as i64,
                        _ => i64::MIN,
                    }).collect::<Vec<i64>>();
                    println!("PROOF solid {ns:?}");
                }
            }
        } else {
            println!("PROOF solidcount [-1]");
        }
    };
    solid(&y.w);
    y.walk(&[(0, (-1082, J4_Z)), (1, (1082, J4_Z))], "at both ends");
    let crew = y.crew(0, &[1]);
    y.ok(0, "part:take", crew, Yard::part(stock), "loose board");
    track_said(&y.w, crew, "souls:lifted");
    solid(&y.w);
    let start = world_tick(&y.w);
    let front = y.at(-82, J4_Z + 200);
    let back = y.at(1918, J4_Z - 600);
    println!("PROOF setup {:?}", [start, g.counter() as i64, stock.counter() as i64,
        crew.counter() as i64, bodies[0].counter() as i64, bodies[1].counter() as i64,
        front.x, front.z, back.x, back.z]);
    let mut got = false;
    for n in 0..=44 {
        let tick = world_tick(&y.w);
        let (copy, _) = served_copy(&y.w);
        let t = copy.tree();
        let board = t.node(t.handle(stock).unwrap()).unwrap();
        if board.parent() != Some(crew) {
            println!("PROOF detached [{tick}]");
            break;
        }
        let p = board.place().unwrap();
        let x = sim::ground::scene::xform_to(t, t.handle(crew).unwrap(), t.handle(g).unwrap()).unwrap();
        let pos = x.pos.plus(x.rot.rotate(p.position).unwrap()).unwrap();
        let rot = x.rot.then(p.orientation).unwrap();
        let axis = rot.rotate(v3(914500, 0, 0)).unwrap();
        let top = rot.rotate(v3(0, 44500, 0)).unwrap();
        let c = pos.plus(top).unwrap();
        let h = holds_on(t, crew).unwrap();
        assert_eq!(h.load, stock);
        println!("PROOF pose {:?}", [tick,c.x,c.y,c.z,axis.x,axis.y,axis.z,top.x,top.y,top.z,
            (h.phase == "souls:carry") as i64,h.holds.len() as i64]);
        let parts = logged_all(&y.w);
        for b in bodies {
            let (f, read) = last_row_in(&parts, b).unwrap();
            let hold = h.of(b).unwrap();
            let at = |u| pos.plus(rot.rotate(u).unwrap()).unwrap();
            let [l,r] = hold.hands.map(at);
            let m = at(hold.at);
            println!("PROOF foot {:?}", [tick,b.counter() as i64,read as i64,f.x,f.y,f.z,
                m.x,m.y,m.z,l.x,l.y,l.z,r.x,r.y,r.z]);
        }
        if n == 4 {
            y.hands[0].send("eden:walk",g,heading_walk(front,back));
            println!("PROOF sent [{tick}]");
        }
        if n > 4 && !got {
            let hand = &y.hands[0];
            let key = (encode(&hand.soul.to_value()).unwrap(), hand.sequence);
            let answered = clock_of(&y.w.dir).unwrap().lock().unwrap().answered.contains(&key);
            if answered {
                let ans = socket_end(&mut y.hands[0].s);
                println!("PROOF reply [{tick}, {}]",ans.kind);
                got = true;
            }
        }
        if n < 44 {
            pass(&y.w,Duration::from_millis(50));
        }
    }
    println!("PROOF end [{}, {}]",world_tick(&y.w),got as i64);
}
