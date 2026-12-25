
/// A list beside the uploads, and one inside: what is told, taken, refused and served is what it is without them.
#[tokio::test(flavor = "multi_thread")]
async fn n54_a_list_of_the_past_changes_no_answer() {
    let two = limits_of(&["--uploads-most-files", "2"]);
    let mut answers = Vec::new();
    for with in [false, true] {
        let dir = std::env::temp_dir().join(format!("n54-older-{with}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let beside = dir.with_file_name(format!("n54-older-{with}-{}.past", std::process::id()));
        let mut said = Vec::new();
        let (base, creator, _) = gateway_in(&dir, false, |u| u.with_limits(two)).await;
        let (status, first) = send(&base, &creator, &png_of("one", 1)).await;
        assert_eq!(status, 200, "{first}");
        let hash = field(&first, "hash").unwrap().to_owned();
        if with {
            let list = format!("souls-uploads-past/1 {} 1\n{hash}\n", i64::MAX);
            std::fs::write(&beside, &list).unwrap();
            std::fs::write(dir.join("uploads.past"), &list).unwrap();
        }
        // Started again, as a move back starts it.
        let (base, creator, _) = gateway_in(&dir, false, |u| u.with_limits(two)).await;
        for fill in [2, 3] {
            said.push(send(&base, &creator, &png_of("more", fill)).await);
        }
        let (status, _, list) = http(&base, "GET", "/v2/uploads", Some(creator.reveal()), b"").await;
        said.push((status, String::from_utf8(list).unwrap()));
        let at = format!("/v2/uploads/{hash}");
        let (status, _, body) = http(&base, "GET", &at, None, b"").await;
        said.push((status, format!("{body:?}")));
        let (status, _, body) = http(&base, "DELETE", &at, Some(creator.reveal()), b"").await;
        said.push((status, String::from_utf8(body).unwrap()));
        if with {
            assert!(beside.is_file() && dir.join("uploads.past").is_file(), "left alone");
            let _ = std::fs::remove_file(&beside);
        }
        println!("with a list: {with}");
        for (status, answer) in &said {
            println!("  {status} {answer}");
        }
        answers.push(said);
        let _ = std::fs::remove_dir_all(&dir);
    }
    let took: Vec<u16> = answers[0].iter().map(|(status, _)| *status).collect();
    assert_eq!(took, [200, 422, 200, 200, 503], "no world is asked here");
    assert_eq!(answers[0], answers[1]);
}
