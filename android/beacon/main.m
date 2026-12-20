// SPDX-License-Identifier: MPL-2.0
// Beacon, an original iPhone OS 3 puzzle. Uses the n72 test app's ABI declarations.
#include "../../n72/mediatest/decls.h"

@interface UIView (Board)
- (void)addSubview:(UIView *)child;
- (void)setUserInteractionEnabled:(BOOL)enabled;
@end
@interface UIColor (Board)
+ (UIColor *)colorWithRed:(float)r green:(float)g blue:(float)b alpha:(float)a;
@end
@interface UIFont : NSObject
+ (UIFont *)boldSystemFontOfSize:(float)size;
@end
@interface UILabel : UIView
- (void)setFont:(UIFont *)font;
- (void)setTextAlignment:(int)alignment;
- (void)setTextColor:(UIColor *)color;
- (void)setText:(NSString *)text;
@end
@interface NSString (Board)
+ (NSString *)stringWithFormat:(NSString *)format, ...;
@end

static UIWindow *window;
static UIView *cells[9], *cores[9];
static UILabel *heading, *hint, *status;
static unsigned board, moves, level;
static const unsigned patterns[] = {0x111, 0x0aa, 0x151, 0x063, 0x19c};

static UIColor *color(unsigned rgb) {
    return [UIColor colorWithRed:(rgb >> 16)/255.f green:((rgb >> 8)&255)/255.f
                           blue:(rgb&255)/255.f alpha:1];
}
static UILabel *line(int y, int h, int size, unsigned tint) {
    CGRect frame = {{0,y},{320,h}};
    UILabel *label = [[UILabel alloc] initWithFrame:frame];
    [label setBackgroundColor:color(0x101b31)];
    [label setTextColor:color(tint)];
    [label setFont:[UIFont boldSystemFontOfSize:size]];
    [label setTextAlignment:1];
    [window addSubview:label];
    return label;
}
static void flip(unsigned i) {
    board ^= 1u << i;
    if (i >= 3) board ^= 1u << (i-3);
    if (i < 6) board ^= 1u << (i+3);
    if (i%3) board ^= 1u << (i-1);
    if (i%3 != 2) board ^= 1u << (i+1);
}
static void refresh(void) {
    for (int i=0; i<9; i++) {
        BOOL lit = (board >> i)&1;
        [cells[i] setBackgroundColor:color(lit ? 0xffb64c : 0x213556)];
        [cores[i] setBackgroundColor:color(lit ? 0xfff4c8 : 0x395072)];
    }
    [heading setText:board ? @"BEACON" : @"SOLVED!"];
    [hint setText:board ? @"Turn off all nine lights" : @"Tap a tile for the next puzzle"];
    [status setText:[NSString stringWithFormat:@"PUZZLE  %d     /     MOVES  %d",level+1,moves]];
    NSLog(@"Beacon state %d moves %d",board,moves);
}
static void reset(void) {
    board = moves = 0;
    // Scramble from the solved state, so every board is solvable.
    for(int i=0; i<9; ++i) if(patterns[level] & (1u<<i)) flip(i);
    refresh();
}

@interface Tile : UIView
@end
@implementation Tile
- (void)touchesBegan:(id)touches withEvent:(id)event {
    if (!board) {
        level = (level+1)%5;
        reset();
        return;
    }
    for(int i=0; i<9; ++i) if(cells[i]==self) {
        flip(i);
        moves++;
        refresh();
        return;
    }
}
@end

@interface BeaconDelegate : NSObject
@end
@implementation BeaconDelegate
- (void)applicationDidFinishLaunching:(UIApplication *)app {
    window = [[UIWindow alloc] initWithFrame:[[UIScreen mainScreen] bounds]];
    [window setBackgroundColor:color(0x101b31)];
    heading = line(24,48,34,0xfaffff);
    hint = line(71,26,16,0x94e6dc);
    for(int i=0; i<9; ++i) {
        CGRect frame = {{27+92*(i%3),116+92*(i/3)},{82,82}};
        cells[i] = [[Tile alloc] initWithFrame:frame];
        CGRect square = {{30,30},{22,22}};
        cores[i] = [[UIView alloc] initWithFrame:square];
        [cores[i] setUserInteractionEnabled:NO];
        [cells[i] addSubview:cores[i]];
        [window addSubview:cells[i]];
    }
    status = line(395,30,15,0xffc45a);
    [line(429,28,13,0xb2c6df) setText:@"Tap to flip a tile and its neighbors"];
    reset();
    [window makeKeyAndVisible];
}
@end

int main(int argc, char **argv) {
    NSAutoreleasePool *pool = [NSAutoreleasePool new];
    int result = UIApplicationMain(argc, argv, nil, @"BeaconDelegate");
    [pool release];
    return result;
}
