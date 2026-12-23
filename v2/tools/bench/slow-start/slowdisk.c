// #8398: a slow disk for one program, made without root: each fsync, fdatasync and rename of `worldd serve` waits a set
// time first. Loaded with LD_PRELOAD; any other program that loads it is left alone.
//   SD_SYNC_MS, SD_RENAME_MS  the wait before each sync and each rename (0: none)
//   SD_TAIL=<seed>            each wait drawn from a long-tailed law whose median is that time, the same for the same
//                             seed, world folder, call, file name and count, so two builds meet the same stalls
//   SD_SIGMA                  the law's spread (log-normal), 1.3 unless given
//   SD_ONE=<file>             one waiting call at a time across all processes that name the file (a disk that queues)
//   SD_START_UNTIL=1          no wait once the world has opened its own socket: only its start is slow
//   SD_LOG=<file>             one line a call: pid, thread, start and end (us, monotonic), call, path
//   SD_KILL=<before|after>:<call>:<path end>   SIGKILL at that call
//   SD_CUT=1                  at the kill, each file renamed into place without a sync since is emptied, as a power cut
//                             may leave it
#define _GNU_SOURCE
#include <dlfcn.h>
#include <fcntl.h>
#include <limits.h>
#include <math.h>
#include <pthread.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/file.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/un.h>
#include <time.h>
#include <unistd.h>

static int on, quiet, logfd = -1;
static long sync_ms, rename_ms;
static double sigma = 1.3;
static const char *tail, *one, *killat, *until;
static int cut;
static pthread_mutex_t m = PTHREAD_MUTEX_INITIALIZER;
static char *loose[256];
static int nloose;
static ino_t synced[4096];
static int nsynced;
static unsigned seen[65536];

static void said(const char *op, const char *path, long long from);
static long long us(void);
static long envl(const char *n) { const char *v = getenv(n); return v ? atol(v) : 0; }

__attribute__((constructor)) static void begin(void) {
  char b[4096] = {0};
  int f = open("/proc/self/cmdline", O_RDONLY | O_CLOEXEC);
  if (f < 0) return;
  ssize_t n = read(f, b, sizeof b - 2);
  close(f);
  if (n <= 0) return;
  const char *slash = strrchr(b, '/');
  const char *name = slash ? slash + 1 : b;
  const char *a1 = b + strlen(b) + 1;
  if (strcmp(name, "worldd") || strcmp(a1, "serve")) return;
  on = 1;
  sync_ms = envl("SD_SYNC_MS");
  rename_ms = envl("SD_RENAME_MS");
  tail = getenv("SD_TAIL");
  one = getenv("SD_ONE");
  killat = getenv("SD_KILL");
  until = getenv("SD_START_UNTIL");
  cut = getenv("SD_CUT") != NULL;
  if (getenv("SD_SIGMA")) sigma = atof(getenv("SD_SIGMA"));
  const char *l = getenv("SD_LOG");
  if (l) logfd = open(l, O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0644);
  // The folder it serves: `worldd serve --dir <folder>`.
  const char *a2 = a1 + strlen(a1) + 1, *a3 = a2 + strlen(a2) + 1;
  said("launch", a3, us());
}

static long long us(void) {
  struct timespec t;
  clock_gettime(CLOCK_MONOTONIC, &t);
  return t.tv_sec * 1000000LL + t.tv_nsec / 1000;
}

static uint64_t mix(uint64_t h, const char *s) {
  for (; *s; s++) h = (h ^ (unsigned char)*s) * 1099511628211ULL;
  return h;
}

// The path without the process ids and folders a test names itself by: the world folder's parent's name up to its
// last '-', and the file's name.
static uint64_t key(const char *op, const char *path) {
  char p[PATH_MAX];
  snprintf(p, sizeof p, "%s", path);
  char *parts[64];
  int n = 0;
  char *at = NULL;
  for (char *s = strtok_r(p, "/", &at); s && n < 64; s = strtok_r(NULL, "/", &at)) parts[n++] = s;
  uint64_t h = mix(mix(1469598103934665603ULL, tail ? tail : ""), op);
  for (int i = n > 3 ? n - 3 : 0; i < n; i++) {
    // digits runs of five and more (a process id) are left out
    char q[PATH_MAX];
    int k = 0;
    for (char *c = parts[i]; *c;) {
      int d = 0;
      while (c[d] >= '0' && c[d] <= '9') d++;
      if (d >= 5) { c += d; continue; }
      if (d == 0) d = 1;
      while (d--) q[k++] = *c++;
    }
    q[k] = 0;
    h = mix(h, q);
    h = mix(h, "/");
  }
  return h;
}

static double unit(uint64_t h) {
  h ^= h >> 33; h *= 0xff51afd7ed558ccdULL; h ^= h >> 33; h *= 0xc4ceb9fe1a85ec53ULL; h ^= h >> 33;
  return ((h >> 11) + 0.5) / 9007199254740992.0;
}

static void slow(long ms, const char *op, const char *path) {
  if (ms <= 0 || quiet) return;
  double w = ms;
  if (tail) {
    uint64_t h = key(op, path);
    pthread_mutex_lock(&m);
    unsigned c = seen[h & 65535]++;
    pthread_mutex_unlock(&m);
    h += c * 0x9E3779B97F4A7C15ULL;
    double z = sqrt(-2 * log(unit(h))) * cos(6.283185307179586 * unit(h ^ 0xA5A5A5A5A5A5A5A5ULL));
    w = ms * exp(sigma * z);
  }
  int f = -1;
  if (one && (f = open(one, O_RDWR | O_CREAT | O_CLOEXEC, 0644)) >= 0) flock(f, LOCK_EX);
  struct timespec t = {(time_t)(w / 1000), (long)(fmod(w, 1000) * 1e6)};
  while (nanosleep(&t, &t)) {}
  if (f >= 0) close(f);
}

static void said(const char *op, const char *path, long long from) {
  if (logfd < 0) return;
  char l[PATH_MAX + 128];
  int n = snprintf(l, sizeof l, "%d %ld %lld %lld %s %s\n", getpid(), syscall(SYS_gettid), from, us(), op, path);
  if (write(logfd, l, n) < 0) {}
}

static void die(const char *when, const char *op, const char *path) {
  if (!killat) return;
  char want[PATH_MAX];
  snprintf(want, sizeof want, "%s:%s:", when, op);
  size_t n = strlen(want);
  if (strncmp(killat, want, n)) return;
  const char *end = killat + n;
  size_t a = strlen(path), b = strlen(end);
  if (a < b || strcmp(path + a - b, end)) return;
  if (cut) for (int i = 0; i < nloose; i++) if (truncate(loose[i], 0)) {}
  said("killed", path, us());
  kill(getpid(), SIGKILL);
  pause();
}

static void named(int fd, char *out, size_t n) {
  char p[64];
  snprintf(p, sizeof p, "/proc/self/fd/%d", fd);
  ssize_t k = readlink(p, out, n - 1);
  out[k < 0 ? 0 : k] = 0;
}

static int synced_one(const char *op, int fd) {
  static int (*real_f)(int), (*real_d)(int);
  if (!real_f) real_f = dlsym(RTLD_NEXT, "fsync");
  if (!real_d) real_d = dlsym(RTLD_NEXT, "fdatasync");
  int (*real)(int) = op[1] == 'd' ? real_d : real_f;
  if (!on) return real(fd);
  char path[PATH_MAX];
  named(fd, path, sizeof path);
  die("before", op, path);
  long long from = us();
  slow(sync_ms, "sync", path);
  int r = real(fd);
  struct stat s;
  if (!r && !fstat(fd, &s)) {
    pthread_mutex_lock(&m);
    if (nsynced < 4096) synced[nsynced++] = s.st_ino;
    pthread_mutex_unlock(&m);
  }
  said(op, path, from);
  die("after", op, path);
  return r;
}
int fsync(int fd) { return synced_one("fsync", fd); }
int fdatasync(int fd) { return synced_one("fdatasync", fd); }

int rename(const char *a, const char *b) {
  static int (*real)(const char *, const char *);
  if (!real) real = dlsym(RTLD_NEXT, "rename");
  if (!on) return real(a, b);
  die("before", "rename", b);
  struct stat s;
  int kept = 0;
  if (!stat(a, &s)) {
    pthread_mutex_lock(&m);
    for (int i = 0; i < nsynced; i++) kept |= synced[i] == s.st_ino;
    if (!kept && nloose < 256) loose[nloose++] = strdup(b);
    pthread_mutex_unlock(&m);
  }
  long long from = us();
  slow(rename_ms, "rename", b);
  int r = real(a, b);
  said("rename", b, from);
  die("after", "rename", b);
  return r;
}

int bind(int fd, const struct sockaddr *a, socklen_t n) {
  static int (*real)(int, const struct sockaddr *, socklen_t);
  if (!real) real = dlsym(RTLD_NEXT, "bind");
  int r = real(fd, a, n);
  if (on && !r && a->sa_family == AF_UNIX) {
    const char *p = ((const struct sockaddr_un *)a)->sun_path;
    long long now = us();
    said("bind", p, now);
    size_t k = strlen(p);
    // The world's own socket: not its views' or its test clock's.
    int own = !(k > 6 && !strcmp(p + k - 6, ".views")) && !(k > 6 && !strcmp(p + k - 6, ".clock"));
    if (own && until) quiet = 1;
    if (own) die("after", "bind", "listening");
  }
  return r;
}
