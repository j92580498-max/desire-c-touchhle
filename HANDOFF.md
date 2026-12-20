# Continuing the HTC Desire C port

Start on [desire-c](https://github.com/j92580498-max/desire-c-touchhle/tree/desire-c). The other branches are development snapshots. Read [installation and device checks](DESIRE-C.md) before installing. This is an experimental 32-bit native port based on n72-linux/touchHLE. Keep the upstream MPL-2.0 notices and third-party credits.

## What works so far

The self-written [Green](android/smoke/green.m) guest ran on [32-bit Android 4.4](https://github.com/j92580498-max/desire-c-touchhle/actions/runs/50608304582). It creates an EAGL ES1 context, clears an offscreen RGB565 target, checks the center pixel and exits. A blank launch screenshot is expected. The low-text loader in 4ee9853 addresses the original Monkey Ball mapping error. Physical Adreno rendering and frame rates are unverified.

[Beacon](android/beacon/main.m) ran from shared storage on stock API 19. [The test](https://github.com/j92580498-max/desire-c-touchhle/actions/runs/50630425205) checks a solved game after three taps. The IPA links at 0x10000. This also provides a reference for original low-memory games.

Monkey Ball 1.0 reached the first course on stock KitKat with APK 4ee9853. Earlier builds required a custom kernel. The fixed __TEXT starts at 0x1000. The loader mirrors its low prefix inside the guest arena and shares __DATA between views. See src/mach_o.rs, src/mem.rs and the ARM signal handler in src/cpu/native.rs. Test with the low_text option in beacon.yml and check the game log for Native low text. Watch for PC-relative reads, low data accesses, nested faults and the cost of crossing the split. Some scenery was black on Goldfish. Check texture formats, depth state and fixed-function lighting on the device. The KitKat guest libraries use compact slides in src/environment.rs. The direct stereo mix, shared OpenSL ES device and preallocation in n72-direct-stereo.patch let the game open its second context without a Bionic checked-copy abort. Keep checked-copy protections enabled. Preserve the existing credit and license for OpenAL Soft.

## ICS findings

[Run 50667155159](https://github.com/j92580498-max/desire-c-touchhle/actions/runs/50667155159) solved Beacon on stock Android 4.0.3 with APK 3a56f6a. The [same APK](https://github.com/j92580498-max/desire-c-touchhle/actions/runs/50666791697) passed the Green framebuffer test on 4.0.4 and 4.4.2 and installation on 2.3.7. For the 4.0.3 regression, dispatch beacon.yml with ics enabled. The original PixelFlinger driver lacks the offscreen framebuffer support that Green tests. Use the Beacon screenshots and move count to check the portrait UI path.

* The API 15 images have different process layouts. The first 4.0.3 image needs its own YAFFS2 userdata and the high-linked Beacon fixture. The 4.0.4 image leaves a low range free before the randomized heap. The physical Snapdragon S1 log from 77f29c6 stops after discovery. Recheck with startup logging and record the actual driver string.
* On 4.0.4, dd69b67 reached the SEGA and Other Ocean logos. The later fault had PC 0x8548 and LR 0x0401960b. This PC lies inside Android's app_process mapping. Inspect indirect guest calls and pointers to low text. Preserve the host mapping. No evidence yet that the game reaches its menu on ICS.
* Keep private game tests separate from public workflows. Only the original fixtures belong in the public tests.

## Next tasks in order

1. **Establish the device baseline.** Record the Android API level, ABI, CPU flags and available memory using the device guide. The API 9 manifest permits Gingerbread installation. Keep API 10 installation separate from API 15 and 19 gameplay checks. For a Gingerbread runtime, handle SDL's missing View listener interfaces and audit AAsset_seek64, AAsset_getLength64, ftruncate64 and utimensat. On ICS compare the startup trace with [the split memory run](https://github.com/j92580498-max/desire-c-touchhle/actions/runs/50663969325). Check that the Android heap remains excluded through picker teardown and guest load. Test the experimental signal and ELF enumeration code on physical hardware before relying on it.
2. **Test visible frames.** Keep Green as a small diagnostic. Add a second original ARMv6 demo with an onscreen CAEAGLLayer, presentRenderbuffer, a moving sprite and touch input. Capture two frames and check that the sprite moves. Exercise pause/resume and confirm that three 60-frame statistics windows appear. Compare memory and input responsiveness with counters disabled on hardware.
3. **Check early executable layouts.** Green links at 0x10000. For a launch failure compare the lowest non-pagezero Mach-O segment with the lowest mapped guest address. Reproduce with a self-built low-address demo. Preserve collision checks and report the required address on failure. Never overwrite host mappings or assume a non-PIE executable can be relocated.
4. **Check game compatibility on a device.** Follow the Super Monkey Ball checklist in DESIRE-C.md with a trusted, compatible copy. Record the first unresolved import, GL error or fault and turn it into a small original regression test. Keep commercial IPAs, saves and firmware out of Git and Actions.
5. **Address remaining coverage.** Test Windows and Android arm64 builds before merging upstream. Android 6–10 needs allow/deny/restart checks for storage. For Android 11+ explore the system document picker and private import. The ARMv7 host requires VFPv3-D16. A pure ARMv6 host or a 32-bit CPU fallback requires a different backend or toolchain. Dynarmic currently needs a 64-bit host. GLES2/3 guests and a GLES1 shader fallback are still open.

## Where to debug

| Symptom | Start here |
| --- | --- |
| Packaging, ABI or SDL error | android/app/build.gradle.kts, android/desire.cmake, .github/workflows/desire-c.yml |
| Missing games | android/app/src/desire/AndroidManifest.xml, MainActivity.java, src/environment/app_picker.rs, src/paths.rs |
| Startup or auto-launch | src/lib.rs, android/smoke/build.sh |
| Guest address failure | src/mach_o.rs, src/mem/host.rs, src/mem.rs |
| SIGILL, timer or import fault | src/cpu/native.rs, src/cpu/bionic.c, src/dyld.rs, src/n72_direct.rs |
| Rendering or audio | src/frameworks/opengles/eagl.rs, src/gles.rs, src/gles/util.rs, src/audio/openal.rs |

The shared touchHLE directory is user-selected content. Keep the one-shot launch request and unattended test IPA private. Other apps may write to shared storage on legacy Android. Guest code runs with the host app's privileges.

## Reproduce on GitHub Actions

Run these from a clone with GitHub CLI authenticated and write access. A contributor without write access can use their own fork with Actions enabled. Substitute the branch you pushed.

```sh
branch=desire-c
gh workflow run desire-a.yml --ref "$branch"
gh workflow run desire-b.yml --ref "$branch"
gh workflow run desire-c.yml --ref "$branch"
gh run list --branch "$branch" --limit 8
```

Stage A checks Linux and cross-builds both ARM targets. It skips the separate SDK-dependent test_app. Stage B runs the native self-test with qemu-arm. Stage C runs automatically on code pushes to desire-c, so skip manual dispatch if it is already running. Use `gh run view RUN_ID --log-failed` for failures. Use `gh run download RUN_ID -n emulator -D evidence` for Android logs and screenshots.

Check picker.png, shared.png and shared.log for discovery. In logcat.txt look for the ARMv6 slice, GLES version and guest exit(0). Green exit codes 1, 2 and 3 indicate context, framebuffer and pixel failures respectively. Inspect logcat.txt for native faults. The legacy private launcher also records native.log and maps.log. Keep symbols.log from the exact same APK for address lookup. For emulator-only changes reuse a successful APK with `gh workflow run desire-c.yml --ref "$branch" -f artifact_run=RUN_ID`. Always build a fresh APK after source changes.
