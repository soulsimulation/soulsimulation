//! What N threads cost that each wait in one file sync: this process's memory, its kernel stacks and page tables.
use std::io::Write;
use std::sync::{Arc, Barrier};
#[global_allocator]
static A: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;
fn status(key: &str) -> i64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap();
    let l = s.lines().find(|l| l.starts_with(key)).unwrap();
    l.split_whitespace().nth(1).unwrap().parse().unwrap()
}
fn group(key: &str) -> i64 {
    let own = std::fs::read_to_string("/proc/self/cgroup").unwrap();
    let p = own.lines().find_map(|l| l.strip_prefix("0::")).unwrap();
    let s = std::fs::read_to_string(format!("/sys/fs/cgroup{p}/memory.stat")).unwrap();
    s.lines().find_map(|l| l.strip_prefix(&format!("{key} "))).unwrap().parse::<i64>().unwrap() / 1024
}
fn read() -> [i64; 8] {
    [status("Threads"), status("VmSize"), status("VmRSS"), status("VmPTE"), group("anon"), group("kernel_stack"), group("pagetables"), group("slab")]
}
fn main() {
    let dir = std::env::args().nth(1).unwrap();
    for n in [31usize, 127, 31, 127] {
        let before = read();
        let (up, go) = (Arc::new(Barrier::new(n + 1)), Arc::new(Barrier::new(n + 1)));
        let most = std::thread::scope(|s| {
            for i in 0..n {
                let (up, go, dir) = (up.clone(), go.clone(), dir.clone());
                s.spawn(move || {
                    let path = format!("{dir}/f{i}");
                    let mut f = std::fs::File::create(&path).unwrap();
                    f.write_all(&vec![7u8; 4096]).unwrap();
                    f.sync_all().unwrap();
                    drop(path);
                    up.wait();
                    go.wait();
                });
            }
            up.wait();
            std::thread::sleep(std::time::Duration::from_millis(500));
            let most = read();
            go.wait();
            most
        });
        std::thread::sleep(std::time::Duration::from_secs(2));
        let after = read();
        let d = |a: [i64; 8]| (0..8).map(|k| a[k] - before[k]).collect::<Vec<_>>();
        println!("{n} threads, more than before, KiB [threads, VmSize, VmRSS, VmPTE, group anon, group kernel_stack, group pagetables, group slab]: while they wait {:?}; 2 s after they ended {:?}", d(most), d(after));
    }
}
