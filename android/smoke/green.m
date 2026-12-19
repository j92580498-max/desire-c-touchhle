// SPDX-License-Identifier: MPL-2.0
// SDK-free ARMv6 smoke test. A real EAGL context and OES framebuffer must
// produce the expected pixel. No game or Apple frameworks are distributed.
// Emit a normal Objective-C class reference for dyld to resolve at load.
@interface EAGLContext
+ (id)alloc;
- (id)initWithAPI:(unsigned)api;
+ (signed char)setCurrentContext:(id)ctx;
@end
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
    id ctx = [[EAGLContext alloc] initWithAPI:1];
    if (!ctx || ![EAGLContext setCurrentContext:ctx]) return 1;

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
