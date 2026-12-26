
/// With a list beside the uploads that names it, a file no kind names is removed as before, and one a kind names stays.
#[tokio::test(flavor = "multi_thread")]
async fn n54_a_list_of_the_past_changes_no_removal() {
    let dir = uploads_dir("n54-older");
    let (used, spare) = (
        format!("1220{}", "cd".repeat(32)),
        format!("1220{}", "ef".repeat(32)),
    );
    for h in [&used, &spare] {
        std::fs::write(dir.join(h), b"glTF a model").unwrap();
    }
    let name = dir.file_name().unwrap().to_string_lossy().into_owned();
    let list = format!("souls-uploads-past/1 {} 2\n{used}\n{spare}\n", i64::MAX);
    let beside = dir.with_file_name(format!("{name}.past"));
    std::fs::write(&beside, list).unwrap();
    let (mut c, creator, root, base, token) = world_with("n54-older", &dir, |u| u).await;
    let model = format!("upload:{used}");
    let got = send(&mut c, edit_intent(creator, 1, 0, &[define(root, &model)])).await;
    assert_eq!(got.kind, 1, "{got:?}");
    for (h, want) in [(&used, 409), (&spare, 200)] {
        let (status, said) = http(&base, "DELETE", &format!("/v2/uploads/{h}"), &token, b"").await;
        println!("{status} {said}");
        assert_eq!(status, want, "{said}");
    }
    assert!(beside.is_file(), "left alone");
    let _ = std::fs::remove_file(&beside);
    let _ = std::fs::remove_dir_all(&dir);
}
