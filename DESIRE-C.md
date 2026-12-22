# HTC Desire C experiment

Use the [ARMv7 APK from run 50666791697](https://github.com/j92580498-max/desire-c-touchhle/actions/runs/50666791697/artifacts/17382193302) for the Android 4 experiments. Extract `desire.apk` before installing. The older KitKat-only builds require API 19 and can produce a parse error on HTC Sense 4.

The installer minimum is Android 2.3 (API 9). The native build uses the oldest sysroot in NDK r23c (API 16) and packages an ARMv7 compatibility library. On HTC Explorer (Android 2.3.5, API 10, Adreno 200), the picker renders and accepts touch input. Android already occupies addresses required by Super Monkey Ball 1.0 on this device, so the game uses the translated CPU. The APK reaches the game's Mode Select screen on the Android 4.4.2 ARM SDK image with host graphics. Android 2.3.0–2.3.2, HTC Desire C hardware and Android 4.4.4 remain unverified.

The ARMv7 build uses Python with `lief==0.15.1` to add explicit ELF dependencies for the old Android linker. Install it with `python -m pip install lief==0.15.1` before building. Use `-PlegacyPython=/path/to/python` if Gradle needs a specific interpreter.

A failed game load releases the emulator instance so the picker can open again in the same Android process.

On Gingerbread, touchHLE keeps the Android surface in portrait and composites GLES frames through its UI context. On the HTC Explorer, changing the surface orientation distorted back-buffer reads, and direct EAGL presentation left the launch image on screen. With composition enabled, Super Monkey Ball 1.0 displayed the title, Mode Select and Character Select and accepted touch input.

If the main executable's fixed addresses conflict with Android's native mappings, touchHLE reloads the executable and its libraries into an arena at an available host address. Unicorn runs the guest code and returns control to touchHLE for iOS framework calls. This preserves the guest virtual addresses expected by the Mach-O binary.

To package the fallback, build Unicorn 2.0.1 as an ARM-only shared library with NDK r23c (`ANDROID_ABI=armeabi-v7a`, `ANDROID_PLATFORM=android-16`, `UNICORN_ARCH=arm`, `BUILD_SHARED_LIBS=ON`, `UNICORN_BUILD_TESTS=OFF`). Gingerbread needs a SysV ELF hash table. Place the library at `<jni-dir>/armeabi-v7a/libunicorn.so` and add `-PunicornProbeJniDir=<jni-dir>` to the Desire C Gradle build. touchHLE loads Unicorn from the package's native library directory when the translated CPU is needed.

```
adb shell getprop ro.build.version.sdk
adb shell getprop ro.product.cpu.abi
adb shell cat /proc/cpuinfo
```

## Add games with a file manager

On Android 2.3.5 through 10, open the Desire C build once. Allow storage access if prompted. Open the phone’s main shared storage and look for **touchHLE** beside **Download** and **Bluetooth**. Copy a trusted unencrypted `.ipa` file or an extracted `.app` directory directly into **touchHLE**. Close and reopen the emulator and tap the game in the picker. No ADB or extra subfolder is needed.

The shared folder is `/sdcard/touchHLE`. It survives uninstall. Other apps may modify it on older Android, so only launch files you trust. Existing games in the app-specific folder still appear. Options and saves stay in their original locations. If permission was denied, enable storage in Android app settings and reopen. On Android 11 and later use the existing app-specific location. This build does not request all-files access.

## Diagnosing a blank menu on Android 4

Check `Android/data/org.touchhle.android.unofficial/files/touchHLE_log.txt` on shared storage. A line saying `Shared picker count=1` confirms discovery only. Build 3a56f6a logs SDL startup, display size, input, sensors and graphics context creation. Keep the log before reopening because each launch replaces it.

On the API 15 test image, `app_process` starts at 0x8000 and the Android heap sits inside the old guest range. The launcher now reserves two regions around that heap when needed. Look for `Native guest memory excludes Android heap`. A fixed-address game that overlaps a host allocation can still fail. Never lower kernel protections to make it load.

On the 4.0.3 SDK image with Linux 2.6.29, Android uses 0x8000 through the first few MiB. The log says `Low guest addresses occupied by Android`. In that case start with the high-linked Beacon build. Kernel version and memory layout on HTC firmware can differ from the SDK. The original 4.0.3 image also has GLES 1.0 PixelFlinger. The 320×480 portrait UI draws directly to the window and uses client arrays there.

## Play Beacon

[Run 50667155159](https://github.com/j92580498-max/desire-c-touchhle/actions/runs/50667155159) installed 3a56f6a on stock Android 4.0.3 ARM with 512 MiB of RAM and PixelFlinger. [Screenshots and logcat](https://github.com/j92580498-max/desire-c-touchhle/actions/runs/50667155159/artifacts/17382553253) show the picker, the first board and the solved puzzle after three taps. Extract [the matching game](https://github.com/j92580498-max/desire-c-touchhle/actions/runs/50667155159/artifacts/17381549827) into the shared folder. Tap the upper-left, center and lower-right tiles. The last status in the log should be `Beacon state 0 moves 3`.

For the original 4.0.3 image, select **ics** in the [Beacon workflow](https://github.com/j92580498-max/desire-c-touchhle/actions/workflows/beacon.yml) and leave **low_text** off. This links the self-written ARMv6 executable at 0x4000000. Extract `Beacon.ipa` from the **guest** artifact, leave the IPA intact and put it in `/sdcard/touchHLE`.

The [low-address regression](https://github.com/j92580498-max/desire-c-touchhle/actions/runs/50637631276) placed a test entry at 0x5000, below the stock 0x8000 limit, and verified the puzzle was solved in three taps.

[Download the guest artifact](https://github.com/j92580498-max/desire-c-touchhle/actions/runs/50630425205/artifacts/17367342764), extract Beacon.ipa and copy it to the shared touchHLE folder. Leave the IPA zipped. Open touchHLE and choose Beacon. Each tap switches a tile and its horizontal and vertical neighbors. Turn all the lights off, then tap any tile for the next of five puzzles.

[The KitKat run](https://github.com/j92580498-max/desire-c-touchhle/actions/runs/50630425205) used the stock API 19 ARMv7 image and APK 0d9e247. The test taps the top-left, center and bottom-right tiles of puzzle one. The game itself reports state 0 after three moves. See board.png, move1.png, move2.png and solved.png in the [emulator artifact](https://github.com/j92580498-max/desire-c-touchhle/actions/runs/50630425205/artifacts/17368365237). The [Objective-C guest](android/beacon/main.m) uses UIKit and links at 0x10000 to fit the standard image.

## Install and check

1. On a compatible test device, download the **desire-apk** artifact from a successful APK job in [Desire C](https://github.com/j92580498-max/desire-c-touchhle/actions/workflows/desire-c.yml). Extract it and run `adb install -r desire.apk`. Each CI build uses a debug signature. A signature mismatch can prevent replacement. Back up saves before uninstalling anything.
2. Open touchHLE once. Find the package using `adb shell pm list packages | grep touchhle`. Set `pkg` below to the actual package name.
3. Use only trusted, unencrypted ARMv6 apps. Native code runs with the Android app's own permissions. There is no guest security boundary. Start with a self-built GLES1 demo.

```
pkg=org.touchhle.android.unofficial
dir=/sdcard/Android/data/$pkg/files
adb push MyDemo.app /sdcard/touchHLE/
adb pull "$dir/touchHLE_options.txt" .
```

Add a line like `org.example.MyDemo: --layer-stats` to the downloaded options file, with the real bundle identifier. Preserve other settings.

```
adb push touchHLE_options.txt "$dir/"
adb logcat -c
adb shell am force-stop "$pkg"
adb shell am start -n "$pkg/org.touchhle.android.MainActivity"
adb logcat | grep -E 'ARM VFP|Loading arm|Driver info|layer-stats|Panic|guest memory'
```

Select the demo in the picker. Record the OS, CPU features, chosen slice, GLES version and renderer. Check portrait and landscape touch coordinates, correct colors and alpha on PVRTC textures, audio breakup, and suspend/resume. Record several 60-frame windows after warmup and compare with `--skip-present`. Capture `adb shell dumpsys meminfo "$pkg"` before and after repeated level loads. Repeat with counters off for actual playability.

The counters measure GLES imports per requested presentation, mean milliseconds between presentation requests and the fraction of wall time outside guest execution. This includes host work, driver blocking and pacing sleeps. It is not CPU utilization. Instrumentation routes lazy imports through the counted gate and times each guest run. Frame skipping omits every other presentation while retaining the guest's drawing work and pacing.

## Implementation and limits

* Based on [n72-linux/touchHLE bfc4b01](https://github.com/n72-linux/touchHLE/tree/bfc4b01ade58a941c592f95b691bb039daf6fc60) under MPL-2.0. See README.md, dev-docs/building.md, CONTRIBUTING.md and OPTIONS_HELP.txt. Searches covered n72-native, HyperHLE-Reborn branches, Android ARMv7 touchHLE forks, EAGLContext, fixed mappings, EGL ES1 and PVRTC. No drop-in 32-bit Dynarmic backend was found. The existing ARM gates, native GLES and credited PowerVR decompressor were reused.
* The loader prefers ARMv6 in fat files. The host uses Rust armv7-linux-androideabi, including its VFPv3-D16 baseline. Runtime HWCAP reporting cannot lower the host ABI to ARMv6. The app uses VFP d0–d15 in its gate. The profile pins r23c for non-NEON CMake support and Rust 1.93 for the SDL build script. See [Rust Android support](https://doc.rust-lang.org/rustc/platform-support/android.html) and [NDK OS compatibility](https://github.com/android/ndk/wiki/Compatibility).
* The native path reserves an arena below 256 MiB. It tries 4, 8, 32 and 64 KiB bases without overwriting host mappings. On 32-bit Android the loader can run an early fixed-address ARM executable when the initial read-only code spans the mapping floor. It places the low code at a 64 MiB offset inside the arena and shares the data segment using Android ashmem. Branches across the split can incur a signal. If the executable's addresses conflict with the native arena, the loader can retry with the packaged Unicorn backend. The stock Dynarmic host backends require x86_64 or AArch64.
* Android uses SDL's EGL context and GLES 1.1 symbols. Desktop GL 2.1 translation is excluded from the native Android profile. No Vulkan, ANGLE or wgpu renderer is selected. GLES2 and GLES3 EAGL contexts remain unsupported. A working GLES1 driver with OES framebuffer support is required. Some presentation paths still copy the guest framebuffer for iOS composition and rotation.
* PVRTC is uploaded directly when supported. Otherwise one decode per upload gives an RGBA4444 texture on this profile. Expect reduced color and alpha precision. Explicit reuploads are decoded again. OpenAL requests 22.05 kHz and 30 Hz refresh for default contexts and retries driver defaults on failure.
* Build with Gradle 8.11.1, JDK 17 and `gradle -p android -PdesireC :app:assembleRelease` using the tool versions and SDK setup in .github/workflows/desire-c.yml. Omitting the property preserves arm64. The API 10 check verifies installation and package registration. Each API 15 and 19 smoke job places a self-written ARMv6 IPA in the shared folder, checks discovery, then taps its icon. Green clears an offscreen RGB565 framebuffer and checks a pixel. Its success criterion is guest exit code zero. The captured screen is diagnostic and cannot show an offscreen pixel. No emulator timing predicts Adreno 200 performance.

### Android 4.4 results

[Run 50608304582](https://github.com/j92580498-max/desire-c-touchhle/actions/runs/50608304582) installed the APK on API 19 ARMv7, discovered Green and exited successfully after the GLES1 framebuffer check. The KitKat build pins NDK r23c, targets API 19 for SDL and OpenAL, and supplies old Bionic compatibility functions in src/cpu/bionic.c. This is below the official minimum of modern Rust Android toolchains. The 64-bit build still targets API 21. The APK alone cannot change an Android kernel's address policy.

## Super Monkey Ball 1.0 on a test device

**ICS limits.** On stock 4.0.4 build dd69b67 displayed the SEGA and Other Ocean logos, then crashed before the menu. On the stock 4.0.3 emulator Android occupies addresses required by the game. Beacon is the verified 4.0.3 test. HTC hardware may have a different memory layout.

The existing profile for `com.ooi.supermonkeyball` selects landscape left and a 24-degree tilt offset. The fork also has compatibility code for its OpenAL calls, locale comparisons, fonts and repeated URL requests.

**Stock Android 4.4.2 results.** Earlier builds, including 0da2e64, failed to map this game's fixed __TEXT at 0x1000. Use the [tested APK 4ee9853](https://github.com/j92580498-max/desire-c-touchhle/actions/runs/50635665740/artifacts/17370450769). A private test on the stock API 19 ARMv7 emulator with the standard 32768-byte address limit reached the first playable Monkey Island course. The level timer advanced after GO. Parts of the scenery appeared black. Steering, full game completion and Adreno 200 performance remain unverified. The new APK needs no kernel adjustment for this test. Commercial content is excluded from this repository and its public workflows.

On Android 4.4–10, copy a trusted compatible IPA you are entitled to use to `/sdcard/touchHLE/`. Keep the game out of CI. In touchHLE_options.txt add `com.ooi.supermonkeyball: --layer-stats`. Check the ARMv6 slice and GLES driver in logcat. Verify intro sound, menu text, tilt at rest, steering in both directions, and pause/resume. Record three counter lines from one level, then remove the option and compare input responsiveness. If the log shows a segment outside the native mapping, record its required base and the lowest mapping allowed by Android.

## Automated launch

The original Android 5.1 CI launch sequence adapted [HyperHLE Reborn's Android workflow](https://github.com/KlugKlugTG/HyperHLE-Reborn/blob/8556a3ff5ed2609d34b1de34eacdbe2d7b21e2a4/.github/workflows/android-emulator-launch.yml) and [app picker](https://github.com/KlugKlugTG/HyperHLE-Reborn/blob/8556a3ff5ed2609d34b1de34eacdbe2d7b21e2a4/src/environment/app_picker.rs) under MPL-2.0. That workflow packaged the original Green demo as an IPA, started the picker, stopped the activity, wrote the IPA to app-private files/touchHLE_apps and its filename to files/touchHLE_auto_launch.txt, and relaunched. The request is consumed once. No commercial IPA is packaged or uploaded.
