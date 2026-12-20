# SPDX-License-Identifier: MPL-2.0
function(desire_sdl_window)
  if(NOT TARGET SDL2)
    message(FATAL_ERROR "Missing SDL2 shared target")
  endif()
  foreach(unit IN ITEMS SDL_egl android/SDL_androidwindow ../core/android/SDL_android)
    set(path "${CMAKE_SOURCE_DIR}/src/video/${unit}.c")
    get_filename_component(path "${path}" ABSOLUTE)
    get_filename_component(dir "${path}" DIRECTORY)
    get_filename_component(name "${path}" NAME)
    set(copy "${CMAKE_BINARY_DIR}/s1-${name}")
    file(READ "${path}" code)
    if(unit STREQUAL "SDL_egl")
      # SDL normally promotes 565 requests to 888 even with an exact match.
      string(REPLACE "#define FAVOR_TRUECOLOR 1" "#define FAVOR_TRUECOLOR 0" code "${code}")
      file(READ "${CMAKE_CURRENT_FUNCTION_LIST_DIR}/s1-surface.inc" bridge)
      string(FIND "${code}" "SDL_EGL_CreateSurface(_THIS, NativeWindowType nw)" start)
      string(FIND "${code}" "SDL_EGL_CreateOffscreenSurface(_THIS" end)
      if(start LESS 0 OR end LESS start)
        message(FATAL_ERROR "Pinned SDL EGL functions changed")
      endif()
      string(SUBSTRING "${code}" 0 ${start} prefix)
      string(SUBSTRING "${code}" ${end} -1 suffix)
      set(code "${prefix}SDL_EGL_CreateSurface(_THIS, NativeWindowType nw) {\n${bridge}\n}\nEGLSurface\n${suffix}")
    elseif(unit STREQUAL "../core/android/SDL_android")
      # Surface recreation occurs on the UI thread after a pause.
      string(FIND "${code}" "        data->native_window = Android_JNI_GetNativeWindow();" start)
      string(FIND "${code}" "/* Called from surfaceChanged() */" end)
      if(start LESS 0 OR end LESS start)
        message(FATAL_ERROR "Pinned SDL surface callback changed")
      endif()
      string(SUBSTRING "${code}" 0 ${start} prefix)
      string(SUBSTRING "${code}" ${end} -1 suffix)
      set(code "${prefix}        data->native_window = NULL;\n    }\n    SDL_UnlockMutex(Android_ActivityMutex);\n}\n${suffix}")
    else()
      string(FIND "${code}" "    data->native_window = Android_JNI_GetNativeWindow();" start)
      string(FIND "${code}" "    /* Do not create EGLSurface" end)
      if(start LESS 0 OR end LESS start)
        message(FATAL_ERROR "Pinned SDL window setup changed")
      endif()
      string(SUBSTRING "${code}" 0 ${start} prefix)
      string(SUBSTRING "${code}" ${end} -1 suffix)
      set(code "${prefix}    s1_trace(\"Using Android SurfaceHolder\", 1);\n${suffix}")
      string(REPLACE "            ANativeWindow_release(data->native_window);\n            SDL_free(data);" "            SDL_free(data);" code "${code}")
      string(REPLACE "Android_Window = window;" "Android_Window = window; s1_trace(\"Android window created\", 1);" code "${code}")
    endif()
    file(WRITE "${copy}" "/* Modified for the touchHLE S1 Android build. */\n#include <jni.h>\n#include <stdint.h>\n#include <stdio.h>\n#include \"SDL_system.h\"\n"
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
