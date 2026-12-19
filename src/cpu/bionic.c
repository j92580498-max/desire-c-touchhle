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
