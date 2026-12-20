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

    @Override
    protected String[] getLibraries() {
        return new String[]{
            "c++_shared",
            "SDL2",
            "touchHLE"
        };
    }
}
