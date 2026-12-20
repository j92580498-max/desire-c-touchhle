/* SPDX-License-Identifier: MPL-2.0
 * Inserted in the ARMv7 copy of SDL_egl.c. Pass the config ID to
 * Android's EGL10 binding. SDL retains ownership of the EGL surface.
 */
    EGLint config_id = 0;
    JNIEnv *env;
    jobject activity;
    jclass cls;
    jmethodID create;
    jint handle = 0;
    (void)nw;
    s1_trace("Selecting surface config", 0);
    if (SDL_EGL_ChooseConfig(_this) != 0 ||
        !_this->egl_data->eglGetConfigAttrib(_this->egl_data->egl_display,
             _this->egl_data->egl_config, EGL_CONFIG_ID, &config_id)) {
        SDL_SetError("No compatible EGL config");
        return EGL_NO_SURFACE;
    }
    s1_trace("Android EGL10 config", config_id);
    env = SDL_AndroidGetJNIEnv();
    if (!env) {
        SDL_SetError("Missing Android JNI environment");
        return EGL_NO_SURFACE;
    }
    activity = SDL_AndroidGetActivity();
    cls = activity ? (*env)->GetObjectClass(env, activity) : NULL;
    create = cls ? (*env)->GetMethodID(env, cls, "createLegacySurface", "(I)I") : NULL;
    if (create) handle = (*env)->CallIntMethod(env, activity, create, config_id);
    if ((*env)->ExceptionCheck(env)) {
        (*env)->ExceptionDescribe(env);
        (*env)->ExceptionClear(env);
        handle = 0;
    }
    if (cls) (*env)->DeleteLocalRef(env, cls);
    if (activity) (*env)->DeleteLocalRef(env, activity);
    s1_trace("Android EGL10 surface ready", handle != 0);
    if (!handle) SDL_SetError("Android EGL10 could not create the window surface");
    return (EGLSurface *)(uintptr_t)handle;
