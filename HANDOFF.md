# Continuing the HTC Desire C port

Start on [desire-c](https://github.com/j92580498-max/desire-c-touchhle/tree/desire-c). The other branches are development snapshots. Read [installation and device checks](DESIRE-C.md) before installing. This is an experimental 32-bit native port based on n72-linux/touchHLE. Keep the upstream MPL-2.0 notices and third-party credits.

## What works so far

The self-written [Green](android/smoke/green.m) guest ran on [32-bit Android 5.1](https://github.com/j92580498-max/desire-c-touchhle/actions/runs/50603926607). It creates an EAGL ES1 context, clears an offscreen RGB565 target, checks the center pixel and exits. A blank launch screenshot is expected. No one has verified an actual game, physical Adreno rendering or frame rates in this experiment.

## Next tasks in order

1. **Establish the device baseline.** Record the Android API level, ABI, CPU flags and available memory using the device guide. The current APK requires API 21. For stock Android 4.x, start a separate toolchain experiment. Inventory imported Bionic symbols in every packaged library with NDK llvm-readelf, check them against the target API stubs, and audit Rust std, SDL and Java API use. Changing minSdk alone cannot provide missing symbols. Require install, picker and Green readback on an image matching the phone before claiming support.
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

Check picker.png, shared.png and shared.log for discovery. In logcat.txt look for the ARMv6 slice, GLES version and guest exit(0). Green exit codes 1, 2 and 3 indicate context, framebuffer and pixel failures respectively. Inspect native.log and maps.log for native faults. Keep symbols.log from the exact same APK for address lookup. For emulator-only changes reuse a successful APK with `gh workflow run desire-c.yml --ref "$branch" -f artifact_run=RUN_ID`. Always build a fresh APK after source changes.
