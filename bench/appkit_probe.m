#import <Cocoa/Cocoa.h>
#include <mach/mach_time.h>
#include <stdio.h>

static uint64_t g_start_ns = 0;
static BOOL g_printed = NO;

static uint64_t now_ns(void) {
    return clock_gettime_nsec_np(CLOCK_MONOTONIC_RAW);
}

@interface ProbeView : NSView
@end

@implementation ProbeView
- (void)drawRect:(NSRect)dirtyRect {
    [[NSColor whiteColor] setFill];
    NSRectFill(dirtyRect);
    [[NSColor colorWithSRGBRed:0.17 green:0.42 blue:0.69 alpha:1.0] setFill];
    NSRectFill(NSMakeRect(20, 20, 200, 100));
    if (!g_printed) {
        g_printed = YES;
        double ms = (double)(now_ns() - g_start_ns) / 1e6;
        printf("appkit_first_frame_ms=%.2f\n", ms);
        fflush(stdout);
        [NSApp terminate:nil];
    }
}
@end

int main(void) {
    g_start_ns = now_ns();
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
        NSWindow *win = [[NSWindow alloc]
            initWithContentRect:NSMakeRect(100, 100, 1280, 720)
                      styleMask:(NSWindowStyleMaskTitled | NSWindowStyleMaskClosable)
                        backing:NSBackingStoreBuffered
                          defer:NO];
        ProbeView *view = [[ProbeView alloc] initWithFrame:NSMakeRect(0, 0, 1280, 720)];
        [win setContentView:view];
        [win makeKeyAndOrderFront:nil];
        [win displayIfNeeded];
        [NSApp run];
    }
    return 0;
}
