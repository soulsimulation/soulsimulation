
/// Trial only: a boxed tray worn out, its log written to $GONE_OUT.
#[test]
fn trial_gone_log_out() {
    let mut w = Laid::from(worn_tray(true), Mem::with(Vec::new()));
    let got = w.one(1, 200, w1(), "test:wear_out", id(160), none());
    let state = replica::ids::sha256(format!("{:?}", w.now().tree().to_state()).as_bytes());
    println!("XLOG out {got:?} {:?} state {:02x?}", runs(&w.run), &state[..6]);
    let bytes = w.run.store.0.lock().unwrap().bytes.clone();
    std::fs::write(std::env::var("GONE_OUT").unwrap(), bytes).unwrap();
    w.run.stop();
}

/// Trial only: the log at $GONE_IN read by this build, and the world going on from it.
#[test]
fn trial_gone_log_in() {
    let bytes = std::fs::read(std::env::var("GONE_IN").unwrap()).unwrap();
    let mut w = Laid::from(worn_tray(true), Mem::with(bytes));
    let state = replica::ids::sha256(format!("{:?}", w.now().tree().to_state()).as_bytes());
    println!("XLOG in  {:?} state {:02x?}", runs(&w.run), &state[..6]);
    let again = w.one(401, 600, w2(), "test:take", tags()[1], none());
    let there = w.now().tree().handle(id(160)).is_some();
    println!("XLOG on  take {again:?}; {:?}; tray there {there}", runs(&w.run));
    assert!(again.is_ok() && !there);
    w.run.stop();
}
