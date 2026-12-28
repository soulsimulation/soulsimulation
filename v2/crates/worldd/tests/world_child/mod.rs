//! #5631: a test's world ends with its test process. A test ends its world when it drops it, but a test process that is
//! itself killed drops nothing, and its worlds ran on for days. On Linux a world started by [`SpawnWorld::spawn_world`]
//! is sent SIGKILL when its test process ends, however that ends; it needs nothing of the world, whose own answer to
//! SIGTERM may be what a test is about. Elsewhere (macOS) it is a plain `spawn`: a killed test process leaves its worlds.
//!
//! A world started here must read every test switch it is given: see [`switches_are_read`]. `KEEP_WORLDS` keeps its
//! folder after the test (Linux; `kept.rs`).
//!
//! Only the process started here is covered. A world a shell, another namespace or another program starts is that
//! program's: start the program with `spawn`.

use std::io;
use std::process::{Child, Command};
use std::sync::mpsc::Receiver;

#[cfg(target_os = "linux")]
mod kept;

pub trait SpawnWorld {
    /// `spawn`, and the child ends with this process (Linux).
    /// Each call adds another `pre_exec` closure (Linux), so a `Command` is not used twice.
    fn spawn_world(&mut self) -> io::Result<Child>;
}

/// A test's switches (`WORLDD_TEST_…`) are a debug build's only, but for the test's clock, `WORLDD_TEST_CLOCK`. A
/// release build ignores the others, so a test that sets one there would fail for no reason it could say, or pass by
/// luck (#9510): it stops here, naming the switch.
fn switches_are_read(world: &Command) {
    if cfg!(debug_assertions) {
        return;
    }
    let unread = (world.get_envs())
        .filter(|(_, value)| value.is_some())
        .filter_map(|(name, _)| name.to_str())
        .find(|name| name.starts_with("WORLDD_TEST_") && *name != "WORLDD_TEST_CLOCK");
    if let Some(name) = unread {
        panic!("{name} is read by a debug build's world only: run this test in a debug build");
    }
}

#[cfg(not(target_os = "linux"))]
impl SpawnWorld for Command {
    fn spawn_world(&mut self) -> io::Result<Child> {
        switches_are_read(self);
        self.spawn()
    }
}

#[cfg(target_os = "linux")]
impl SpawnWorld for Command {
    fn spawn_world(&mut self) -> io::Result<Child> {
        use std::os::unix::process::CommandExt;
        switches_are_read(self);
        let test = std::process::id();
        // SAFETY: prctl, getppid and _exit are async-signal-safe and touch only the child, between fork and exec.
        unsafe {
            self.pre_exec(move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0 {
                    return Err(io::Error::last_os_error());
                }
                // Its test process ended before the signal was set, so none comes: the child has another parent.
                if libc::getppid() as u32 != test {
                    libc::_exit(1);
                }
                Ok(())
            });
        }
        kept::before(self);
        let child = starter::spawn(self)?;
        kept::while_it_runs(self, child.id());
        Ok(child)
    }
}

/// The signal comes when the thread that started the child ends, not its process, and a test's thread ends with its
/// test: so one thread starts every child, and lives as long as the process.
#[cfg(target_os = "linux")]
mod starter {
    use std::io;
    use std::process::{Child, Command};
    use std::sync::OnceLock;
    use std::sync::mpsc::{Sender, channel};

    type Started = (Command, io::Result<Child>);

    static STARTER: OnceLock<Sender<(Command, Sender<Started>)>> = OnceLock::new();

    /// `command.spawn()` on the starter's thread.
    pub fn spawn(command: &mut Command) -> io::Result<Child> {
        let starter = STARTER.get_or_init(|| {
            let (asks, asked) = channel::<(Command, Sender<Started>)>();
            std::thread::Builder::new()
                .name("world-starter".into())
                .spawn(move || {
                    for (mut command, started) in asked {
                        let child = command.spawn();
                        let _ = started.send((command, child));
                    }
                })
                .expect("the starter's thread");
            asks
        });
        let (started, child) = channel();
        let own = std::mem::replace(command, Command::new(""));
        starter.send((own, started)).expect("the starter runs");
        let (own, child) = child.recv().expect("the starter answers");
        *command = own;
        child
    }
}

/// A folder for a test world's Unix sockets, `souls-<tag>` in the system's temporary folder (#7515): never under the
/// checkout or the build folder, whose paths run as long as the folder they sit in and can pass the socket-path limit
/// (104 bytes on macOS, 108 on Linux; `views-socket` then refuses the world's start). `tag` names one run, so it is
/// unique to the test process. A served world binds `s` here and its views `s.views` beside it.
#[allow(dead_code)]
pub fn socket_dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("souls-{tag}"));
    std::fs::create_dir_all(&d).expect("a folder for the test's sockets");
    let views = d.join("s.views");
    assert!(
        views.as_os_str().len() < 104,
        "socket-path-too-long: {} passes the socket-path limit; set TMPDIR to a shorter folder",
        views.display()
    );
    d
}

/// Both of a served world's streams as one list of lines, each shown to `seen` first. A line of stderr stands before
/// every line of stdout the world wrote after it: what a start says of itself on stderr is there once the test reads
/// `listening`. Two threads, one for each pipe, do not keep that order (#9548).
// A real process on the real clock.
#[allow(dead_code, clippy::disallowed_methods)]
pub fn lines(
    out: std::process::ChildStdout,
    err: std::process::ChildStderr,
    seen: impl Fn(&str) + Send + 'static,
) -> Receiver<String> {
    use std::io::Read;
    use std::os::fd::{AsRawFd, RawFd};
    /// Whether a read of any of `fds` gives something now, its end included; -1 is one that has ended. Waits for it if
    /// `wait`.
    fn ready(fds: [RawFd; 2], wait: bool) -> [bool; 2] {
        let mut p = fds.map(|fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        });
        // SAFETY: `p` is two valid pollfds for the length of the call; poll passes over a negative descriptor.
        let n = unsafe { libc::poll(p.as_mut_ptr(), 2, if wait { -1 } else { 0 }) };
        p.map(|p| n > 0 && p.revents != 0)
    }
    /// One read of `from` onto `held`; false at its end.
    fn read(from: &mut impl Read, held: &mut Vec<u8>) -> bool {
        let mut some = [0; 8192];
        loop {
            match from.read(&mut some) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Ok(n) if n > 0 => {
                    held.extend_from_slice(&some[..n]);
                    return true;
                }
                _ => return false,
            }
        }
    }
    let (tx, lines) = std::sync::mpsc::channel();
    // The whole lines of `held`, and with `ended` what is left after them.
    let tell = move |held: &mut Vec<u8>, ended: bool| {
        let whole = match held.iter().rposition(|b| *b == b'\n') {
            _ if ended => held.len(),
            Some(at) => at + 1,
            None => 0,
        };
        let told: Vec<u8> = held.drain(..whole).collect();
        for l in String::from_utf8_lossy(&told).lines() {
            seen(l);
            let _ = tx.send(l.to_owned());
        }
    };
    std::thread::spawn(move || {
        let (mut out, mut err) = (out, err);
        let mut fds = [out.as_raw_fd(), err.as_raw_fd()];
        let (mut of_out, mut of_err) = (Vec::new(), Vec::new());
        while fds != [-1, -1] {
            // Stdout is read first and told last: all that stderr held by then is told before it.
            if ready(fds, true)[0] && !read(&mut out, &mut of_out) {
                fds[0] = -1;
            }
            while ready([-1, fds[1]], false)[1] {
                if !read(&mut err, &mut of_err) {
                    fds[1] = -1;
                }
            }
            tell(&mut of_err, fds[1] == -1);
            tell(&mut of_out, fds[0] == -1);
        }
    });
    lines
}

/// The first of a served world's `lines` that starts with `prefix`, within `secs`. With none, the test fails with how
/// the process `pid` ended, or that it still runs, and the last lines it printed: a world that refuses its start says
/// why and ends, and the test's failure is then all there is to read (#9548).
// A real process on the real clock.
#[allow(dead_code, clippy::disallowed_methods)]
pub fn line(lines: &Receiver<String>, pid: u32, prefix: &str, secs: u64) -> String {
    const LAST: usize = 40;
    let end = std::time::Instant::now() + std::time::Duration::from_secs(secs);
    let mut said: Vec<String> = Vec::new();
    while let Some(left) = end.checked_duration_since(std::time::Instant::now()) {
        match lines.recv_timeout(left) {
            Ok(l) if l.starts_with(prefix) => return l,
            Ok(l) => said.push(l),
            Err(_) => break,
        }
    }
    let last = said[said.len().saturating_sub(LAST)..].join("\n");
    let ended = ended(pid);
    panic!("no line {prefix:?}; the process {ended}; its last lines:\n{last}")
}

/// How the child `pid` ended, read without reaping it (its `Drop` still waits for it): an exit code or a signal, or
/// that it is still running. Its pipes close as it exits, so the end is looked for a little while.
// A real process on the real clock.
#[allow(dead_code, clippy::disallowed_methods)]
pub fn ended(pid: u32) -> String {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        // SAFETY: `info` is a zeroed siginfo_t that waitid fills; WNOWAIT leaves the child to be reaped by its owner.
        let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
        let r = unsafe {
            libc::waitid(
                libc::P_PID,
                pid as libc::id_t,
                &mut info,
                libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
            )
        };
        // SAFETY: si_pid and si_status are set by waitid for a child that changed state.
        let (who, status) = unsafe { (info.si_pid(), info.si_status()) };
        if r == 0 && who != 0 {
            return match info.si_code {
                libc::CLD_EXITED => format!("exited with code {status}"),
                libc::CLD_KILLED | libc::CLD_DUMPED => format!("was ended by signal {status}"),
                c => format!("ended ({c}, {status})"),
            };
        }
        if r != 0 || std::time::Instant::now() > until {
            return "is still running".to_owned();
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}
