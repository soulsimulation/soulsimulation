#[test]
fn records() {
    let mut bad = 0;
    for f in std::fs::read_dir(std::env::var("OWN_RECORDS").unwrap()).unwrap() {
        let p = f.unwrap().path();
        match replica::kinds::defined::read_new(&std::fs::read(&p).unwrap(), &|_| false) {
            Ok(d) => println!("{p:?}: taken, {} parts, building {}", replica::kinds::building::parts(&d.entry), replica::kinds::building::has(&d.entry)),
            Err(e) => { bad += 1; println!("{p:?}: REFUSED {e:?}") }
        }
    }
    assert_eq!(bad, 0);
}
