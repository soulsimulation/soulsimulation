    // Trial (#10112): the same creator makes a second world, placed with a tokens file of its own.
    let ask = json!({"key": "click-2", "name": "second", "template": "hello-hamlet", "label": "Second"});
    let (status, made) = served(&addr, "/v1/worlds", Some("test:Ada"), &ask);
    assert_eq!(status, 200, "{made}");
    let row = &made["world"];
    assert_eq!(row["creator"].as_str().unwrap(), creator);
    let instance2 = format!(
        "{}-{}",
        row["lineage"].as_str().unwrap(),
        row["zone"].as_str().unwrap().replace(':', "-")
    );
    std::fs::create_dir_all(root.join("worlds").join(&instance2)).unwrap();
    std::fs::write(root.join("worlds").join(&instance2).join("tokens"), "").unwrap();
    place(
        json!({"my-mars-lab-2": {"instance": instance, "creator": creator}, "second": {"instance": instance2, "creator": creator}}),
        json!({}),
    );
    let tokens2 =
        || std::fs::read_to_string(root.join("worlds").join(&instance2).join("tokens")).unwrap();
    let line = |token: &str| format!("{grant} {}", to_hex(&sha256(token.as_bytes())));
    let collect = |secret: &str| match p.poll(secret, now() + INTERVAL + 1) {
        Poll::Token { token, .. } => Some(token),
        _ => None,
    };
    let (s1, c1) = request(Some("my-mars-lab-2"), 1);
    assert_eq!(approve("Ada", &c1).0, 200);
    let first = collect(&s1).expect("the first world's token");
    let (s2, c2) = request(Some("second"), 2);
    assert_eq!(approve("Ada", &c2).0, 200);
    let second = collect(&s2).expect("the second world's token");
    println!("SEEN 10112: the first world's file keeps its token after the second is paired: {}; the second's holds its own: {}; neither holds the other's: {}",
        tokens().contains(&line(&first)), tokens2().contains(&line(&second)),
        !tokens().contains(&line(&second)) && !tokens2().contains(&line(&first)));
    // #10094: both approved, the newer collected first.
    let (s3, c3) = request(Some("my-mars-lab-2"), 3);
    assert_eq!(approve("Ada", &c3).0, 200);
    std::thread::sleep(std::time::Duration::from_millis(2100));
    let (s4, c4) = request(Some("second"), 4);
    assert_eq!(approve("Ada", &c4).0, 200);
    println!("SEEN 10094: the newer approval (second world) gives a token: {}; the older (first world) then gives one: {}",
        collect(&s4).is_some(), collect(&s3).is_some());
}
