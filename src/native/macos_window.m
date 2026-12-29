#import <Cocoa/Cocoa.h>

// Current content area size of a minifb window in points, the coordinate
// space minifb reports mouse positions in. minifb's own get_size() only
// refreshes its cached size when a live drag-resize ends, so the cached size
// stays stale after AppKit clamps an oversized window to the screen or the
// window is zoomed/fullscreened.
void loomtrak_window_content_size(void *ns_window, int *out_width, int *out_height) {
    if (!out_width || !out_height) {
        return;
    }
    NSWindow *window = (__bridge NSWindow *)ns_window;
    if (!window) {
        *out_width = 0;
        *out_height = 0;
        return;
    }
    NSRect frame = [window frame];
    NSRect content = [NSWindow contentRectForFrameRect:frame
                                             styleMask:NSWindowStyleMaskTitled];
    *out_width = (int)(content.size.width + 0.5);
    *out_height = (int)(content.size.height + 0.5);
}
