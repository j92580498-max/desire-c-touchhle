// SPDX-License-Identifier: MPL-2.0
// SDK-free ARMv6 smoke test. A real EAGL context and OES framebuffer must
// produce the expected pixel. No game or Apple frameworks are distributed.
extern void *objc_getClass(const char *);
extern void *sel_registerName(const char *);
extern void *objc_msgSend(void *, void *, ...);
extern void glGenFramebuffersOES(int, unsigned *);
extern void glGenRenderbuffersOES(int, unsigned *);
extern void glBindFramebufferOES(unsigned, unsigned);
extern void glBindRenderbufferOES(unsigned, unsigned);
extern void glRenderbufferStorageOES(unsigned, unsigned, int, int);
extern void glFramebufferRenderbufferOES(unsigned, unsigned, unsigned, unsigned);
extern unsigned glCheckFramebufferStatusOES(unsigned);
extern void glClearColor(float, float, float, float);
extern void glClear(unsigned);
extern void glReadPixels(int, int, int, int, unsigned, unsigned, void *);
extern unsigned glGetError(void);

int main(void) {
    void *cls = objc_getClass("EAGLContext");
    void *ctx = objc_msgSend(cls, sel_registerName("alloc"));
    ctx = objc_msgSend(ctx, sel_registerName("initWithAPI:"), 1);
    if (!ctx || !objc_msgSend(cls, sel_registerName("setCurrentContext:"), ctx)) return 1;

    enum { FB = 0x8d40, RB = 0x8d41, RGB565 = 0x8d62, COLOR = 0x8ce0 };
    unsigned f, r;
    glGenFramebuffersOES(1, &f);
    glBindFramebufferOES(FB, f);
    glGenRenderbuffersOES(1, &r);
    glBindRenderbufferOES(RB, r);
    glRenderbufferStorageOES(RB, RGB565, 16, 16);
    glFramebufferRenderbufferOES(FB, COLOR, RB, r);
    if (glCheckFramebufferStatusOES(FB) != 0x8cd5) return 2;
    glClearColor(0, 1, 0, 1);
    glClear(0x4000);
    unsigned char rgba[4] = {0};
    glReadPixels(8, 8, 1, 1, 0x1908, 0x1401, rgba);
    if (glGetError() || rgba[0] || rgba[1] != 255 || rgba[2]) return 3;
    return 0;
}
