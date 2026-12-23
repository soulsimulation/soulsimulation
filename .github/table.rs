
/// Trial only: #9479's `clear_away`, asked alone.
#[test]
fn trial_gone_table() {
    let mut g = Game::from(vec![start_of(0)]);
    let a = g.all_said(vec![(0, "test:clear_away", Some(wheel()), BTreeMap::new())], 60);
    println!("XTABLE clear_away {a:?}; the table there {}", g.now().tree().handle(wheel()).is_some());
    g.world.stop();
}
