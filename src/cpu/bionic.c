// SPDX-License-Identifier: MPL-2.0
#include <sys/ucontext.h>
#include <errno.h>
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

int __real_clock_nanosleep(clockid_t clock, int flags,
                          const struct timespec *request, struct timespec *remainder);

// Old Bionic returns -1 and sets errno. Rust std expects the POSIX error code.
int __wrap_clock_nanosleep(clockid_t clock, int flags,
                          const struct timespec *request, struct timespec *remainder) {
    int result = __real_clock_nanosleep(clock, flags, request, remainder);
    return result == -1 ? errno : result;
}

// KitKat has no dl_iterate_phdr. Supply the original 32-bit ABI prefix
// from file-backed ELF mappings for Rust backtraces on this platform.
#include <elf.h>
#include <stdio.h>
#include <string.h>
struct module_info {
    Elf32_Addr bias;
    const char *name;
    const Elf32_Phdr *headers;
    Elf32_Half count;
};
typedef int (*visitor)(struct module_info *, size_t, void *);
int __wrap_dl_iterate_phdr(visitor visit, void *arg) {
    int (*system_iterate)(visitor, void *) = dlsym(RTLD_DEFAULT, "dl_iterate_phdr");
    if (system_iterate) return system_iterate(visit, arg);

    FILE *maps = fopen("/proc/self/maps", "r");
    if (!maps) return -1;
    char line[1024], perms[5];
    int result = 0;
    while (fgets(line, sizeof line, maps)) {
        unsigned base, end, offset;
        int path = 0;
        if (sscanf(line, "%x-%x %4s %x %*s %*s %n", &base, &end,
                   perms, &offset, &path) != 4 || !path || line[path] != '/' ||
            perms[0] != 'r' || offset || end <= base || end-base < sizeof(Elf32_Ehdr))
            continue;
        char *name = line + path;
        name[strcspn(name, "\n")] = 0;
        // Skip non-library mappings such as APKs, ashmem and device files.
        if (!strstr(name, ".so") && strncmp(name, "/system/bin/", 12)) continue;
        const Elf32_Ehdr *elf = (const Elf32_Ehdr *)base;
        if (memcmp(elf->e_ident, ELFMAG, SELFMAG) ||
            elf->e_ident[EI_CLASS] != ELFCLASS32 ||
            elf->e_phentsize != sizeof(Elf32_Phdr) || elf->e_phoff > end-base ||
            elf->e_phnum > (end-base-elf->e_phoff)/sizeof(Elf32_Phdr)) continue;
        const Elf32_Phdr *ph = (const Elf32_Phdr *)(base + elf->e_phoff);
        for (unsigned i = 0; i < elf->e_phnum; ++i) {
            if (ph[i].p_type != PT_LOAD || ph[i].p_offset) continue;
            struct module_info info = {base - ph[i].p_vaddr, name, ph, elf->e_phnum};
            result = visit(&info, sizeof info, arg);
            break;
        }
        if (result) break;
    }
    fclose(maps);
    return result;
}

// Rust std and the CPU feature probe use functions added after ICS.
// Read the same kernel-provided auxiliary vector on older bionic.
#include <malloc.h>
#include <math.h>
unsigned long __wrap_getauxval(unsigned long key) {
    typedef unsigned long (*lookup_t)(unsigned long);
    lookup_t lookup = (lookup_t)dlsym(RTLD_DEFAULT, "getauxval");
    if (lookup) return lookup(key);
    FILE *file = fopen("/proc/self/auxv", "rb");
    if (!file) return 0;
    unsigned long entry[2];
    while (fread(entry, sizeof(entry), 1, file) == 1 && entry[0]) {
        if (entry[0] == key) {
            fclose(file);
            return entry[1];
        }
    }
    fclose(file);
    errno = ENOENT;
    return 0;
}

int __wrap_posix_memalign(void **ptr, size_t alignment, size_t size) {
    if (alignment < sizeof(void *) || (alignment & (alignment - 1))) return EINVAL;
    int saved = errno;
    void *allocation = memalign(alignment, size);
    errno = saved;
    if (!allocation) return ENOMEM;
    *ptr = allocation;
    return 0;
}

double __wrap_log2(double x) { return log(x) * 1.4426950408889634; }
float __wrap_log2f(float x) { return (float)__wrap_log2(x); }
