// AppKit owns playback. This small bridge is called exclusively from GPUI's UI thread.
#import <AppKit/AppKit.h>
enum { ClipCount = 16 };
static NSSound *clips[ClipCount];

void harbor_preload(size_t index, const void *bytes, size_t length) {
    if (index >= ClipCount) return;
    NSData *audio = [NSData dataWithBytes:bytes length:length];
    clips[index] = [[NSSound alloc] initWithData:audio];
    clips[index].volume = 0.25;
    if (!clips[index]) NSLog(@"Unable to decode harbor cue %zu", index);
}

void harbor_play(size_t index) {
    if (index >= ClipCount || clips[index].isPlaying) return;
    clips[index].currentTime = 0;
    [clips[index] play];
}
