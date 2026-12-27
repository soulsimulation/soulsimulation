
#[test]
fn l18_walk_probe() {
    let kinds = parse_kinds(
        r#"{1: "t:ground", 2: "place", 11: ["body", "thing"]}
        {1: "t:body", 2: "family"}
        {1: "t:chair", 2: "thing", 11: ["thing"]}"#,
    )
    .expect("kinds");
    const N: usize = 100_000;
    let mut nodes = vec![r#"{1: 1, 2: "t:ground"}"#.to_owned()];
    let mut links = Vec::new();
    for k in 0..N {
        let up = if k < 1_000 { 1 } else { 2 + k % 1_000 };
        nodes.push(format!(r#"{{1: {}, 2: "t:chair", 3: {up}}}"#, k + 2));
    }
    nodes.push(format!(r#"{{1: {}, 2: "t:body", 3: 1}}"#, N + 2));
    for k in 0..N {
        let ty = if k % 20_000 == 0 { "souls:reserves" } else { "souls:owns" };
        links.push(format!(r#"{{1: {}, 2: "{ty}", 3: [{}, {}], 4: 1, 5: "everyone"}}"#, N + 10 + k, N + 2, k + 2));
    }
    let text = format!("{{1: [], 2: {{}}, 3: [{}], 4: [{}]}}", nodes.join(","), links.join(","));
    let tree = Tree::load(&parse_world(&kinds, &text).expect("a world")).expect("loads").0;
    for _ in 0..3 {
        let t0 = std::time::Instant::now();
        let left = super::reserved(&tree);
        println!("WALK {} things, {} links: {} ms, {} found", N, N, t0.elapsed().as_millis(), left.len());
    }
}
