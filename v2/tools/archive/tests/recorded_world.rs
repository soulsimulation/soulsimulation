//! Trial only: a recorded world's history made from its log, twice over one store; every object's key and bytes as one
//! SHA-256 after each, and how long each took.
#![allow(clippy::disallowed_methods)]
use archive::Archiver;
use directoryd::directory::store::{Memory, Object, Store, When};
use replica::effects::{Header, Refusal};

/// As `worldd` writes: what is there already is written over.
#[derive(Clone, Copy)]
struct Restarted<'a>(&'a Memory);

impl Store for Restarted<'_> {
    fn get(&self, key: &str) -> Result<Option<Object>, Refusal> {
        self.0.get(key)
    }
    fn put(&self, key: &str, bytes: &[u8], when: When) -> Result<String, Refusal> {
        match (when, self.0.get(key)?) {
            (When::Absent, Some(old)) => self.0.put(key, bytes, When::Is(&old.etag)),
            _ => self.0.put(key, bytes, when),
        }
    }
    fn list(&self, prefix: &str) -> Result<Vec<String>, Refusal> {
        self.0.list(prefix)
    }
    fn delete(&self, key: &str) -> Result<(), Refusal> {
        self.0.delete(key)
    }
}

const PREFIX: &str = "w/";

fn sum(store: &Memory) -> (usize, usize, String) {
    let (mut all, mut n, mut size) = (replica::ids::Sha256::default(), 0, 0);
    for key in store.list(PREFIX).unwrap() {
        let bytes = store.get(&key).unwrap().unwrap().bytes;
        all.update(key.as_bytes());
        all.update(&(bytes.len() as u64).to_le_bytes());
        all.update(&bytes);
        (n, size) = (n + 1, size + bytes.len());
    }
    (n, size, replica::encode::to_hex(&all.finish()))
}

#[test]
#[ignore = "needs a recorded world's folder"]
fn recorded_world_made_twice() {
    let dirs = std::env::var("RECORDED").expect("RECORDED names the folders");
    let every: usize = std::env::var("EVERY").expect("parts between two publishes").parse().unwrap();
    for (at, dir) in dirs.split(':').enumerate() {
        let dir = std::path::Path::new(dir);
        let header = Header::read(&std::fs::read(dir.join("header")).unwrap()).unwrap();
        let log = sim::log::recover(&std::fs::read(dir.join("log")).unwrap()).unwrap();
        assert_eq!(log.first, 0, "a log that was never cut");
        let parts: Vec<&Vec<u8>> = log
            .records
            .iter()
            .filter(|r| !sim::recorder::is_input(r))
            .collect();
        let kind = header.kinds.iter();
        let kind = kind.clone().find(|k| k.as_str().starts_with("souls:place@"));
        let kind = kind.unwrap().clone();
        let store = Memory::default();
        for run in ["as it ran", "started again"] {
            let began = std::time::Instant::now();
            let mut a = Archiver::open(Restarted(&store), PREFIX, &header, header.zone, kind.clone()).unwrap();
            for (n, p) in parts.iter().enumerate() {
                a.push(n as u64, (*p).clone()).unwrap();
                if n % every == every - 1 {
                    a.publish_open().unwrap();
                }
            }
            a.flush().unwrap();
            let took = began.elapsed().as_secs_f64();
            let (n, size, sum) = sum(&store);
            println!(
                "RECORDED {at} {run}: {} parts, {n} objects, {size} bytes, sha256 {sum}, {took:.1} s",
                parts.len()
            );
        }
    }
}
