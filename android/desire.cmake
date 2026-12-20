# SPDX-License-Identifier: MPL-2.0
# cmake-rs otherwise passes "arm", which CMake's Android detection rejects.
set(ANDROID_ABI armeabi-v7a)
set(ANDROID_PLATFORM android-16)
set(ANDROID_ARM_NEON OFF)
set(ANDROID_STL c++_shared)
set(ALSOFT_CPUEXT_NEON OFF CACHE BOOL "")
set(ALSOFT_EMBED_HRTF_DATA OFF CACHE BOOL "")
include("$ENV{ANDROID_NDK_HOME}/build/cmake/android.toolchain.cmake")
