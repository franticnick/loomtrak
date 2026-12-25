#import <Cocoa/Cocoa.h>

static void (*g_loomtrak_drop_cb)(const char *) = NULL;

static NSArray<NSString *> *loomtrak_file_paths(NSPasteboard *pboard) {
    NSMutableArray<NSString *> *paths = [NSMutableArray array];
    if (@available(macOS 10.13, *)) {
        NSArray<NSURL *> *urls = [pboard
            readObjectsForClasses:@[[NSURL class]]
                          options:@{NSPasteboardURLReadingFileURLsOnlyKey : @YES}];
        if ([urls isKindOfClass:[NSArray class]]) {
            for (NSURL *url in urls) {
                NSString *path = [url path];
                if (path) {
                    [paths addObject:path];
                }
            }
        }
    }
    if (paths.count == 0) {
        NSArray *legacy = [pboard propertyListForType:NSFilenamesPboardType];
        if ([legacy isKindOfClass:[NSArray class]]) {
            for (id item in legacy) {
                if ([item isKindOfClass:[NSString class]]) {
                    [paths addObject:item];
                }
            }
        }
    }
    return paths;
}

@interface LoomTrakDropView : NSView
@end

@implementation LoomTrakDropView

- (NSView *)hitTest:(NSPoint)point {
    // Pass all mouse events through to the underlying minifb content view.
    (void)point;
    return nil;
}

- (NSDragOperation)draggingEntered:(id<NSDraggingInfo>)sender {
    NSArray<NSString *> *files = loomtrak_file_paths([sender draggingPasteboard]);
    return files.count > 0 ? NSDragOperationCopy : NSDragOperationNone;
}

- (NSDragOperation)draggingUpdated:(id<NSDraggingInfo>)sender {
    return [self draggingEntered:sender];
}

- (BOOL)prepareForDragOperation:(id<NSDraggingInfo>)sender {
    return [self draggingEntered:sender] != NSDragOperationNone;
}

- (BOOL)performDragOperation:(id<NSDraggingInfo>)sender {
    NSArray<NSString *> *files = loomtrak_file_paths([sender draggingPasteboard]);
    if (files.count == 0 || g_loomtrak_drop_cb == NULL) {
        return NO;
    }
    for (NSString *path in files) {
        const char *utf8 = [path fileSystemRepresentation];
        if (utf8) {
            g_loomtrak_drop_cb(utf8);
        }
    }
    return YES;
}

- (void)draggingExited:(id<NSDraggingInfo>)sender {
    (void)sender;
}

@end

void loomtrak_install_drop(void *ns_window, void (*cb)(const char *)) {
    g_loomtrak_drop_cb = cb;
    NSWindow *window = (__bridge NSWindow *)ns_window;
    if (!window) {
        return;
    }
    NSView *root = [window contentView];
    if (!root) {
        return;
    }
    // Avoid installing duplicate overlays when windows are recreated/reused.
    for (NSView *sub in root.subviews) {
        if ([sub isKindOfClass:[LoomTrakDropView class]]) {
            return;
        }
    }
    LoomTrakDropView *overlay = [[LoomTrakDropView alloc] initWithFrame:root.bounds];
    overlay.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    if (@available(macOS 10.13, *)) {
        [overlay registerForDraggedTypes:@[NSPasteboardTypeFileURL, NSFilenamesPboardType]];
    } else {
        [overlay registerForDraggedTypes:@[NSFilenamesPboardType]];
    }
    [root addSubview:overlay positioned:NSWindowAbove relativeTo:nil];
}
