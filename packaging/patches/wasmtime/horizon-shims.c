// Horizon OS shims for the wasmtime custom (min-platform) path plus the few
// POSIX calls devkitA64's newlib does not carry. libnx provides the real thing
// for what it has; these keep the static link closed on a single-process NRO.
#undef _FORTIFY_SOURCE

#include <setjmp.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

/* libnx carries these but its sys/socket.h is not on this include path; the
   ABI is the plain BSD shape, so declare what the shim calls directly. */
#ifndef AF_UNIX
#define AF_UNIX 1
#endif
#ifndef SOCK_STREAM
#define SOCK_STREAM 1
#endif

int socketpair(int domain, int type, int protocol, int sv[2]);

/* signal(), SIG_DFL/SIG_IGN/SIG_ERR and the sigaction flags are not in the
   headers on this include path; the ABI is the plain newlib one. */
typedef void (*bh_handler_t)(int);
bh_handler_t signal(int signo, bh_handler_t handler);
#ifndef SIG_DFL
#define SIG_DFL ((bh_handler_t)0)
#endif
#ifndef SIG_IGN
#define SIG_IGN ((bh_handler_t)1)
#endif
#ifndef SIG_ERR
#define SIG_ERR ((bh_handler_t)-1)
#endif

/* Mirrors the patched libc `sigaction` the Rust side builds (handler first,
   then the SA_SIGINFO view, mask, flags); newlib's own struct orders these
   differently, so the C side reads the Rust layout through this mirror. */
typedef unsigned long bh_sigset_t;

struct bh_sigaction {
  bh_handler_t sa_handler;
  void (*sa_sigaction)(int, void *, void *);
  bh_sigset_t sa_mask;
  int sa_flags;
};

int sigemptyset(bh_sigset_t *set) {
  *set = 0;
  return 0;
}

int sigfillset(bh_sigset_t *set) {
  *set = ~0UL;
  return 0;
}

int sigaddset(bh_sigset_t *set, int signo) {
  *set |= (1UL << signo);
  return 0;
}

int sigdelset(bh_sigset_t *set, int signo) {
  *set &= ~(1UL << signo);
  return 0;
}

/* ---- wasmtime's embedder C API (custom path) ---------------------------- */

/* One slot per thread: the main/render thread and each wasm-host thread keep
   their own store pointer. */
static __thread void *wasmtime_tls_slot;

void *wasmtime_tls_get(void) { return wasmtime_tls_slot; }

void wasmtime_tls_set(void *ptr) { wasmtime_tls_slot = ptr; }

#define WASMTIME_PAGE 4096u

int wasmtime_mmap_new(size_t size, uint32_t prot_flags, void **ret) {
  size_t rounded = (size + (WASMTIME_PAGE - 1)) & ~(size_t)(WASMTIME_PAGE - 1);
  if (rounded == 0)
    rounded = WASMTIME_PAGE;
  void *p = aligned_alloc(WASMTIME_PAGE, rounded);
  if (p == NULL)
    return -1;
  memset(p, 0, rounded);
  *ret = p;
  return 0;
}

/* A blank mapping at the same address == zeroing the region in place. */
int wasmtime_mmap_remap(void *addr, size_t size, uint32_t prot_flags) {
  memset(addr, 0, size);
  return 0;
}

int wasmtime_munmap(void *ptr, size_t size) {
  (void)size;
  free(ptr);
  return 0;
}

/* Horizon maps everything read/write/execute already; the bits are a hint. */
int wasmtime_mprotect(void *ptr, size_t size, uint32_t prot_flags) { return 0; }

size_t wasmtime_page_size(void) { return WASMTIME_PAGE; }

/* Memory images are an optimization (CoW from a shared image); a NULL image
   tells wasmtime to fall back to plain mappings. */
int wasmtime_memory_image_new(const uint8_t *ptr, size_t len, void **ret) {
  *ret = NULL;
  return 0;
}

int wasmtime_memory_image_map_at(void *image, void *addr, size_t len) {
  return -1;
}

void wasmtime_memory_image_free(void *image) {}

/* ---- trap handling ------------------------------------------------------- */

typedef void (*wasmtime_trap_handler)(uintptr_t ip, uintptr_t fp,
                                      bool has_faulting_addr,
                                      uintptr_t faulting_addr);

static wasmtime_trap_handler bh_trap_handler;

void bh_signal_dispatch(int signo) {
  if (bh_trap_handler != NULL) {
    /* One wasm host thread per store; bounds traps read their limits from
       the store itself, so a zero page is fine here. */
    bh_trap_handler(0, 0, false, 0);
  }
}

int wasmtime_init_traps(wasmtime_trap_handler handler) {
  bh_trap_handler = handler;
  signal(4, bh_signal_dispatch);  /* SIGILL */
  signal(8, bh_signal_dispatch);  /* SIGFPE */
  signal(11, bh_signal_dispatch); /* SIGSEGV */
  signal(10, bh_signal_dispatch); /* SIGBUS */
  return 0;
}

bool wasmtime_setjmp(const void **jmp_buf_storage,
                     bool (*callback)(void *, void *), void *payload,
                     void *callee) {
  jmp_buf buf;
  if (setjmp(buf) != 0)
    return false;
  *jmp_buf_storage = (const void *)buf;
  return callback(payload, callee);
}

void wasmtime_longjmp(const void *jmp_buf_storage) {
  jmp_buf *buf = (jmp_buf *)jmp_buf_storage;
  longjmp(*buf, 1);
}

/* ---- libc gaps in devkitA64's newlib ------------------------------------ */

int pipe(int fds[2]) {
  /* newlib here has socketpair but not pipe; a socketpair behaves the same
     for the self-pipe wakers. */
  return socketpair(AF_UNIX, SOCK_STREAM, 0, fds);
}

uid_t geteuid(void) { return 0; }

/* rustix's hard_link/symlink pass absolute paths through these; Horizon's
   filesystem is flat enough that the plain forms cover the callers. */
int linkat(int olddirfd, const char *oldpath, int newdirfd, const char *newpath,
           int flags) {
  (void)olddirfd;
  (void)newdirfd;
  (void)flags;
  return link(oldpath, newpath);
}

int symlinkat(const char *oldpath, int newdirfd, const char *newpath) {
  /* newlib has no symlink(); a hard link covers the few callers that run on
     this target (asset staging uses plain files and directories). */
  (void)newdirfd;
  return link(oldpath, newpath);
}

/* Rust passes the patched-libc layout; read it through the mirror and hand
   the handler to newlib's signal(). SA_SIGINFO's extra args are not used on
   this platform. */
int sigaction(int signo, const struct bh_sigaction *act,
              struct bh_sigaction *old) {
  if (old != NULL)
    memset(old, 0, sizeof(*old));
  if (act == NULL)
    return -1;
  if (act->sa_handler != NULL)
    return signal(signo, act->sa_handler) == SIG_ERR ? -1 : 0;
  if (act->sa_sigaction != NULL)
    return signal(signo, (bh_handler_t)act->sa_sigaction) == SIG_ERR ? -1 : 0;
  return signal(signo, SIG_DFL) == SIG_ERR ? -1 : 0;
}
