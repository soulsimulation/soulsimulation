
/// Trial (#10112, #10094): one creator, two placed worlds, each with a tokens file of its own.
#[test]
fn trial_10112_one_creator_two_placed_worlds() {
    use replica::ids::{Id, Scope};
    use std::sync::{Arc, RwLock};
    let (mut p, _) = store();
    let a = Id::new(Scope([1; 16]), 0).unwrap();
    let owner: Answer = Arc::new(RwLock::new(owned_by(Some(a), 0)));
    let garden = two_worlds(&mut p, owner, None);
    let folders = garden.parent().unwrap().parent().unwrap().to_path_buf();
    let five = format!("{}-", to_hex(&[5; 16]));
    let forest = std::fs::read_dir(&folders)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|d| d.file_name().unwrap().to_str().unwrap().starts_with(&five))
        .unwrap()
        .join("tokens");
    let grant = format!("creator-{}", crate::accounts::principal_text(a).replace(':', "-"));
    p.register(&grant, "acct_first").unwrap();
    let approved = |world: &str, now: u64| {
        let secret = to_hex(&random::<32>());
        let ask = Ask {
            secret_hash: sha256(secret.as_bytes()),
            device: "studio laptop".into(),
            label: "souls-god.mjs".into(),
            soul: Some(grant.clone()),
            scope: "creator".into(),
            force: false,
        };
        let code = p.ask(&ask, now).expect("asked").code;
        p.db.lock().unwrap().execute(
            "INSERT OR REPLACE INTO pair_request_worlds_v1(code, world) VALUES (?1, ?2)",
            params![code, world],
        ).unwrap();
        p.approve("acct_first", &code, now).expect("approved");
        secret
    };
    let token = |secret: &str, now: u64| match p.poll(secret, now) {
        Poll::Token { token, .. } => Ok(token),
        other => Err(format!("{other:?}")),
    };
    let holds = |file: &std::path::Path, token: &str| {
        std::fs::read_to_string(file)
            .unwrap()
            .contains(&format!("{grant} {}", to_hex(&sha256(token.as_bytes()))))
    };
    let first = token(&approved("garden", T0), T0 + 10).expect("the first world's token");
    assert!(holds(&garden, &first), "before the second is paired");
    let second = token(&approved("forest", T0 + 20), T0 + 30).expect("the second world's token");
    println!(
        "SEEN 10112: after the second world is paired, the first world's file holds its token: {}; the second's holds its own: {}; either holds the other's: {}",
        holds(&garden, &first),
        holds(&forest, &second),
        holds(&garden, &second) || holds(&forest, &first)
    );
    // #10094: both approved, and the newer collected first; then the same in the order given.
    let (older, newer) = (approved("garden", T0 + 100), approved("forest", T0 + 110));
    let new = token(&newer, T0 + 120).map(|_| "a token");
    let old = token(&older, T0 + 130).map(|_| "a token");
    println!("SEEN 10094: the newer approval, collected first: {new:?}; then the older, for the other world: {old:?}");
    let (older, newer) = (approved("garden", T0 + 200), approved("forest", T0 + 210));
    let old = token(&older, T0 + 220).map(|_| "a token");
    let new = token(&newer, T0 + 230).map(|_| "a token");
    println!("SEEN 10094: collected in the order given: the older {old:?}, the newer {new:?}");
}
