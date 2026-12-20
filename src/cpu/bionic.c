// SPDX-License-Identifier: MPL-2.0
#include <sys/ucontext.h>
#include <signal.h>
#include <time.h>
#include <unistd.h>

// Rust libc keeps bionic's ARM register extension area private.
unsigned long *desire_regspace(ucontext_t *uc) {
    return uc->uc_regspace;
}

// Target the SDL guest thread only. A process timer can hit a Java thread.
int desire_timer(int sig, long ns) {
    struct sigevent ev = {0};
    ev.sigev_notify = SIGEV_THREAD_ID;
    ev.sigev_signo = sig;
    ev.sigev_notify_thread_id = gettid();
    timer_t timer;
    if (timer_create(CLOCK_MONOTONIC, &ev, &timer)) return -1;
    struct itimerspec period = {{0, ns}, {0, ns}};
    return timer_settime(timer, 0, &period, NULL);
}

// Rust's prebuilt Android std targets newer Bionic. Resolve signal helpers
// through the KitKat NDK inline implementations instead of API 21 imports.
#include <stdlib.h>
#include <dlfcn.h>
int __wrap_sigemptyset(sigset_t *set) { return sigemptyset(set); }
int __wrap_sigaddset(sigset_t *set, int sig) { return sigaddset(set, sig); }
typedef void (*handler_t)(int);
handler_t __wrap_signal(int sig, handler_t handler) { return signal(sig, handler); }
float __wrap_strtof(const char *s, char **end) { return (float)strtod(s, end); }
int __wrap___libc_current_sigrtmin(void) {
    int (*current)(void) = (int (*)(void))dlsym(RTLD_DEFAULT, "__libc_current_sigrtmin");
    return current ? current() : 32;
}
