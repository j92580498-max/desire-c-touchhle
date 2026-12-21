/* SPDX-License-Identifier: MPL-2.0 */
/* Symbols used by NDK r23 libraries but absent from Android 2.3. */
#include <android/asset_manager.h>
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <jni.h>
#include <limits.h>
#include <stdint.h>
#include <stdlib.h>
#include <sys/system_properties.h>
#include <sys/syscall.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>

int clock_nanosleep(clockid_t clock, int flags, const struct timespec *request,
                    struct timespec *remaining) {
    /* Gingerbread's wrapper returns -1 on EINTR. Rust expects the POSIX
     * convention, which returns the error number itself. */
    return syscall(SYS_clock_nanosleep, clock, flags, request, remaining) == 0 ? 0 : errno;
}

AAssetManager *AAssetManager_fromJava(JNIEnv *env, jobject manager) {
    char sdk[PROP_VALUE_MAX] = {0};
    __system_property_get("ro.build.version.sdk", sdk);
    if (atoi(sdk) > 10) {
        void *android = dlopen("libandroid.so", RTLD_NOW);
        if (android == NULL) return NULL;
        AAssetManager *(*from_java)(JNIEnv *, jobject) =
            dlsym(android, "AAssetManager_fromJava");
        AAssetManager *result = from_java != NULL ? from_java(env, manager) : NULL;
        dlclose(android);
        return result;
    }

    /* Gingerbread's libandroid calls FindClass on the SDL thread and can
     * crash in GetFieldID. Use the class of the supplied AssetManager. */
    if (manager == NULL) return NULL;
    jclass klass = (*env)->GetObjectClass(env, manager);
    if (klass == NULL) return NULL;
    jfieldID field = (*env)->GetFieldID(env, klass, "mObject", "I");
    (*env)->DeleteLocalRef(env, klass);
    if (field == NULL) {
        (*env)->ExceptionClear(env);
        return NULL;
    }
    return (AAssetManager *)(uintptr_t)(uint32_t)(*env)->GetIntField(env, manager, field);
}

off64_t AAsset_seek64(AAsset *asset, off64_t offset, int whence) {
    if (offset > INT_MAX || offset < INT_MIN) {
        errno = EOVERFLOW;
        return -1;
    }
    return AAsset_seek(asset, (off_t)offset, whence);
}

off64_t AAsset_getLength64(AAsset *asset) {
    return AAsset_getLength(asset);
}

int ftruncate64(int fd, off64_t length) {
    if (length > INT_MAX || length < 0) {
        errno = EFBIG;
        return -1;
    }
    return ftruncate(fd, (off_t)length);
}

int utimensat(int dirfd, const char *path, const struct timespec times[2], int flags) {
    if (dirfd != AT_FDCWD || flags != 0) {
        errno = ENOSYS;
        return -1;
    }
    if (times == NULL) return utimes(path, NULL);
    struct timeval tv[2];
    for (int i = 0; i < 2; ++i) {
        tv[i].tv_sec = times[i].tv_sec;
        tv[i].tv_usec = times[i].tv_nsec / 1000;
    }
    return utimes(path, tv);
}
