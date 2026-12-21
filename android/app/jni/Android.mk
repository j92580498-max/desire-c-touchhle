LOCAL_PATH := $(call my-dir)

include $(CLEAR_VARS)
ifeq ($(TARGET_ARCH_ABI),armeabi-v7a)
LOCAL_MODULE := touchhle_legacy_compat
LOCAL_SRC_FILES := legacy_compat.c
LOCAL_LDLIBS := -landroid -ldl
include $(BUILD_SHARED_LIBRARY)
endif
