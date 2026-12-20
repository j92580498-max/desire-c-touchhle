# SPDX-License-Identifier: MPL-2.0
function(desire_sdl_window)
  if(NOT TARGET SDL2)
    message(FATAL_ERROR "Missing SDL2 shared target")
  endif()
  foreach(unit IN ITEMS SDL_egl android/SDL_androidwindow)
    set(path "${CMAKE_SOURCE_DIR}/src/video/${unit}.c")
    get_filename_component(dir "${path}" DIRECTORY)
    get_filename_component(name "${path}" NAME)
    set(copy "${CMAKE_BINARY_DIR}/s1-${name}")
    file(READ "${path}" code)
    if(unit STREQUAL "SDL_egl")
      # SDL normally promotes 565 requests to 888 even with an exact match.
      string(REPLACE "#define FAVOR_TRUECOLOR 1" "#define FAVOR_TRUECOLOR 0" code "${code}")
      string(REPLACE "EGLint format_wanted;" "EGLint format_wanted = 0;" code "${code}")
      string(REPLACE "if (SDL_EGL_ChooseConfig(_this)" "s1_trace(\"Choosing EGL config\", 0); if (SDL_EGL_ChooseConfig(_this)" code "${code}")
      string(REPLACE "ANativeWindow_setBuffersGeometry(nw, 0, 0, format_wanted);"
        "s1_trace(\"EGL native visual\", format_wanted);
    if (format_wanted > 0 && ANativeWindow_getFormat(nw) != format_wanted) {
        s1_trace(\"Changing native buffers\", format_wanted);
        s1_trace(\"Buffer result\", ANativeWindow_setBuffersGeometry(nw, 0, 0, format_wanted));
    }" code "${code}")
      string(REPLACE "surface = _this->egl_data->eglCreateWindowSurface("
        "s1_trace(\"Creating EGL window surface\", ANativeWindow_getFormat(nw)); surface = _this->egl_data->eglCreateWindowSurface(" code "${code}")
    else()
      string(REPLACE "Android_ActivityMutex_Lock_Running();" "s1_trace(\"Waiting for Android activity\", 0); Android_ActivityMutex_Lock_Running(); s1_trace(\"Activity running\", 1);" code "${code}")
      string(REPLACE "data->native_window = Android_JNI_GetNativeWindow();" "s1_trace(\"Getting native window\", 0); data->native_window = Android_JNI_GetNativeWindow(); s1_trace(\"Native window available\", data->native_window != NULL);" code "${code}")
      string(REPLACE "Android_Window = window;" "Android_Window = window; s1_trace(\"Android window created\", 1);" code "${code}")
    endif()
    file(WRITE "${copy}" "/* Modified for the touchHLE S1 Android build. */\n#include <stdio.h>\n#include \"SDL_system.h\"\n"
      [=[
static void s1_trace(const char *step, int value) {
    const char *root = SDL_AndroidGetExternalStoragePath();
    char path[1024];
    FILE *out;
    if (!root) return;
    if (snprintf(path, sizeof(path), "%s/touchHLE_log.txt", root) >= (int)sizeof(path)) return;
    out = fopen(path, "a");
    if (out) {
        fprintf(out, "SDL %s (%d)\n", step, value);
        fclose(out);
    }
}
]=] "${code}")
    set_source_files_properties("${path}" PROPERTIES HEADER_FILE_ONLY TRUE)
    set_source_files_properties("${copy}" PROPERTIES INCLUDE_DIRECTORIES "${dir}")
    target_sources(SDL2 PRIVATE "${copy}")
  endforeach()
endfunction()
