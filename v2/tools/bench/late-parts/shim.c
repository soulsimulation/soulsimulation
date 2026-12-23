// What the world asks of the disk, seen from outside the engine (#8092): preloaded under `worldd`, it notes each sync,
// create, rename, link, unlink and mkdir with its thread, when it began and how long it took, and passes it on.
//
//   cc -O2 -shared -fPIC -o shim.so shim.c -ldl
//   LATE_LOG=<file> LD_PRELOAD=./shim.so worldd serve ...
//
// LATE_COMMITS=<file> (one duration in microseconds a line) plants a slow disk instead of syncing: put the world's folder
// in memory and every run waits the same way whatever the machine's disk does. The model is a journal's: one commit at
// a time, each taking the next duration of the file; a sync that finds no commit running starts one and waits for it, a
// sync that finds one running waits for the one after it, with every other sync that came meanwhile.
//
// LATE_SKIP=<text>[,<text>...] does not sync a file whose path holds one of the texts: what those syncs cost, measured
// by their absence. For the bench only: a world run so would lose what it told after a power cut.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <pthread.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>

static int out = -1;
static char skip[400];
static int64_t *commits;
static size_t commits_n, commits_at;
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static int64_t running_until, next_until;

static int64_t now_us(void) {
  struct timespec t;
  clock_gettime(CLOCK_REALTIME, &t);
  return (int64_t)t.tv_sec * 1000000 + t.tv_nsec / 1000;
}

__attribute__((constructor)) static void init(void) {
  const char *log = getenv("LATE_LOG"), *plant = getenv("LATE_COMMITS"), *not = getenv("LATE_SKIP");
  if (not) snprintf(skip, sizeof skip, "%s", not);
  if (log) out = (int)syscall(SYS_openat, AT_FDCWD, log, O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0644);
  if (plant) {
    FILE *f = fopen(plant, "r");
    long long v;
    size_t cap = 0;
    while (f && fscanf(f, "%lld", &v) == 1) {
      if (commits_n == cap) commits = realloc(commits, (cap = cap ? cap * 2 : 256) * sizeof *commits);
      commits[commits_n++] = v;
    }
    if (f) fclose(f);
    if (!commits_n) {
      dprintf(2, "shim: LATE_COMMITS holds no durations\n");
      _exit(9);
    }
  }
}

static void note(const char *op, const char *path, int64_t from) {
  if (out < 0) return;
  int e = errno;
  int64_t took = now_us() - from;
  char comm[17] = {0}, line[600];
  prctl(PR_GET_NAME, comm);
  for (char *c = comm; *c; c++)
    if (*c == ' ') *c = '_';
  int n = snprintf(line, sizeof line, "%lld %lld %ld %s %s %s\n", (long long)from, (long long)took,
                   (long)syscall(SYS_gettid), comm, op, path);
  if (n > 0) (void)!write(out, line, n < (int)sizeof line ? (size_t)n : sizeof line - 1);
  errno = e;
}

static void name_of(int fd, char *path, size_t n) {
  char link[64];
  snprintf(link, sizeof link, "/proc/self/fd/%d", fd);
  ssize_t k = readlink(link, path, n - 1);
  path[k > 0 ? k : 0] = 0;
}

static int64_t draw(void) { return commits[commits_at++ % commits_n]; }

static void planted(void) {
  pthread_mutex_lock(&lock);
  int64_t t = now_us(), until;
  if (t >= next_until) next_until = 0;
  if (next_until && t >= running_until) {
    running_until = next_until;  // the commit after it began as it ended
    next_until = 0;
  }
  if (t >= running_until)
    until = running_until = t + draw();
  else {
    if (!next_until) next_until = running_until + draw();
    until = next_until;
  }
  pthread_mutex_unlock(&lock);
  if (until > t) {
    struct timespec w = {(until - t) / 1000000, ((until - t) % 1000000) * 1000};
    while (nanosleep(&w, &w) && errno == EINTR) {}
  }
}

#define REAL(ret, name, ...) \
  static ret (*real)(__VA_ARGS__); \
  if (!real) real = (ret(*)(__VA_ARGS__))dlsym(RTLD_NEXT, name)

static int skipped(const char *path) {
  char one[400], *rest;
  if (!skip[0]) return 0;
  snprintf(one, sizeof one, "%s", skip);
  for (char *t = strtok_r(one, ",", &rest); t; t = strtok_r(NULL, ",", &rest))
    if (strstr(path, t)) return 1;
  return 0;
}

static int sync_with(const char *op, int fd, int (*real)(int)) {
  char path[400];
  name_of(fd, path, sizeof path);
  int64_t t = now_us();
  int r = 0;
  if (skipped(path)) {}
  else if (commits_n) planted();
  else r = real(fd);
  note(op, path, t);
  return r;
}
int fsync(int fd) { REAL(int, "fsync", int); return sync_with("fsync", fd, real); }
int fdatasync(int fd) { REAL(int, "fdatasync", int); return sync_with("fdatasync", fd, real); }

#define OPENS(fn) \
  int fn(const char *p, int flags, ...) { \
    REAL(int, #fn, const char *, int, ...); \
    va_list a; va_start(a, flags); mode_t m = (flags & (O_CREAT | O_TMPFILE)) ? va_arg(a, mode_t) : 0; va_end(a); \
    if (!(flags & O_CREAT)) return real(p, flags, m); \
    int64_t t = now_us(); int r = real(p, flags, m); note("create", p, t); return r; }
OPENS(open)
OPENS(open64)
int rename(const char *a, const char *b) { REAL(int, "rename", const char *, const char *); int64_t t = now_us(); int r = real(a, b); note("rename", b, t); return r; }
int link(const char *a, const char *b) { REAL(int, "link", const char *, const char *); int64_t t = now_us(); int r = real(a, b); note("link", b, t); return r; }
int linkat(int x, const char *a, int y, const char *b, int f) { REAL(int, "linkat", int, const char *, int, const char *, int); int64_t t = now_us(); int r = real(x, a, y, b, f); note("link", b, t); return r; }
int unlink(const char *a) { REAL(int, "unlink", const char *); int64_t t = now_us(); int r = real(a); note("unlink", a, t); return r; }
int mkdir(const char *a, mode_t m) { REAL(int, "mkdir", const char *, mode_t); int64_t t = now_us(); int r = real(a, m); note("mkdir", a, t); return r; }
