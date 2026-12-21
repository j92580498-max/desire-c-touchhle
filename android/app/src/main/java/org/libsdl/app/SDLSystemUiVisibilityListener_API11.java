package org.libsdl.app;

import android.view.View;

/** Keeps the API 11 listener type out of SDLActivity's class signature on Gingerbread. */
final class SDLSystemUiVisibilityListener_API11 implements View.OnSystemUiVisibilityChangeListener {
    private final SDLActivity activity;

    private SDLSystemUiVisibilityListener_API11(SDLActivity activity) {
        this.activity = activity;
    }

    static void register(SDLActivity activity) {
        activity.getWindow().getDecorView().setOnSystemUiVisibilityChangeListener(
                new SDLSystemUiVisibilityListener_API11(activity));
    }

    @Override
    public void onSystemUiVisibilityChange(int visibility) {
        activity.onSystemUiVisibilityChange(visibility);
    }
}
