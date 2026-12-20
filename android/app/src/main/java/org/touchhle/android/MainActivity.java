/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Parts of this file are derived from SDL 2's Android project template, which
 * has a different license. Please see vendor/SDL/LICENSE.txt for details.
 */
package org.touchhle.android;

import android.Manifest;
import android.content.pm.PackageManager;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.widget.Toast;
import java.io.File;
import org.libsdl.app.SDLActivity;
import javax.microedition.khronos.egl.*;

/**
 * A wrapper class over SDLActivity
 */

public class MainActivity extends SDLActivity {
    private static final int REQUEST_GAME_FOLDER = 701;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (!BuildConfig.DESIRE_C || Build.VERSION.SDK_INT > 29) return;
        if (Build.VERSION.SDK_INT >= 23 &&
                checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE)
                        != PackageManager.PERMISSION_GRANTED) {
            if (getPreferences(0).getBoolean("askedForStorage", false)) return;
            getPreferences(0).edit().putBoolean("askedForStorage", true).apply();
            requestPermissions(new String[]{Manifest.permission.WRITE_EXTERNAL_STORAGE},
                    REQUEST_GAME_FOLDER);
        } else {
            prepareGameFolder(false);
        }
    }

    @Override
    public void onRequestPermissionsResult(int code, String[] permissions, int[] results) {
        if (code != REQUEST_GAME_FOLDER) {
            super.onRequestPermissionsResult(code, permissions, results);
        } else if (results.length > 0 && results[0] == PackageManager.PERMISSION_GRANTED) {
            prepareGameFolder(true);
        }
    }

    private void prepareGameFolder(boolean grantedNow) {
        File games = new File(Environment.getExternalStorageDirectory(), "touchHLE");
        if (!games.isDirectory() && !games.mkdir()) {
            Toast.makeText(this, "Cannot create shared touchHLE folder", Toast.LENGTH_LONG).show();
        } else if (grantedNow) {
            Toast.makeText(this, "Add games to touchHLE and reopen the app", Toast.LENGTH_LONG).show();
        }
    }

    @Override
    protected org.libsdl.app.SDLSurface createSDLSurface(android.content.Context context) {
        org.libsdl.app.SDLSurface surface = super.createSDLSurface(context);
        if (BuildConfig.DESIRE_C) {
            surface.getHolder().setFormat(android.graphics.PixelFormat.RGB_565);
        }
        return surface;
    }

    // ARMv7 only. Use Android's public SurfaceHolder EGL binding, avoiding
    // the failing ANativeWindow_fromSurface path on the HTC firmware.
    private static native int currentDrawSurface(int stage, int error);

    public int createLegacySurface(int configId) {
        EGL10 egl = (EGL10) EGLContext.getEGL();
        // SDL already initialized the default display. Never terminate it here.
        EGLDisplay display = egl.eglGetDisplay(EGL10.EGL_DEFAULT_DISPLAY);
        EGLConfig[] configs = new EGLConfig[1];
        int[] count = new int[1];
        if (!egl.eglChooseConfig(display,
                new int[]{EGL10.EGL_CONFIG_ID, configId, EGL10.EGL_NONE},
                configs, 1, count) || count[0] == 0) {
            return currentDrawSurface(1, egl.eglGetError());
        }
        android.view.SurfaceHolder holder = mSurface.getHolder();
        if (!holder.getSurface().isValid()) return currentDrawSurface(2, 0);
        currentDrawSurface(3, 0);
        EGLSurface surface = egl.eglCreateWindowSurface(display, configs[0], holder, null);
        if (surface == null || surface == EGL10.EGL_NO_SURFACE) {
            return currentDrawSurface(4, egl.eglGetError());
        }
        // A short-lived ES1 context exposes the native handle via the public
        // eglGetCurrentSurface API without relying on private Java fields.
        EGLContext context = EGL10.EGL_NO_CONTEXT;
        boolean bound = false;
        int result = 0;
        try {
            context = egl.eglCreateContext(display, configs[0], EGL10.EGL_NO_CONTEXT, null);
            if (context == null || context == EGL10.EGL_NO_CONTEXT)
                return currentDrawSurface(5, egl.eglGetError());
            bound = egl.eglMakeCurrent(display, surface, surface, context);
            if (!bound) return currentDrawSurface(6, egl.eglGetError());
            result = currentDrawSurface(7, 0);
        } finally {
            if (bound && !egl.eglMakeCurrent(display, EGL10.EGL_NO_SURFACE,
                    EGL10.EGL_NO_SURFACE, EGL10.EGL_NO_CONTEXT))
                result = currentDrawSurface(8, egl.eglGetError());
            if (context != null && context != EGL10.EGL_NO_CONTEXT)
                egl.eglDestroyContext(display, context);
            if (result == 0) egl.eglDestroySurface(display, surface);
        }
        return result;
    }

    @Override
    protected String[] getLibraries() {
        return new String[]{
            "c++_shared",
            "SDL2",
            "touchHLE"
        };
    }
}
