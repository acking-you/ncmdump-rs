// The login view owns a new, memory-only WebKit store. Rust validates the
// resulting account and handles persistence, including switching accounts.
#import <AppKit/AppKit.h>
#import <WebKit/WebKit.h>

enum { Cancelled = 1, TimedOut, PageError, InvalidResponse };

@interface NCMLogin : NSObject <NSWindowDelegate, WKNavigationDelegate, WKHTTPCookieStoreObserver>
@property(nonatomic, strong) WKWebView *page;
@property(nonatomic, strong) NSWindow *window;
@property(nonatomic, strong) NSData *value;
@property(nonatomic) BOOL presented;
@property(nonatomic) BOOL finished;
@property(nonatomic) NSInteger result;
@end

@implementation NCMLogin

- (void)updateScanPrompt:(NSUInteger)remaining {
    if (self.finished || remaining == 0) return;
    // Report only the presence of the public sign-in prompt. No page data or
    // QR contents pass through this channel.
    [self.page evaluateJavaScript:
        @"location.origin === 'https://music.163.com' && "
         "Array.from(document.querySelectorAll('div,span,h2,h3')).some(e => "
         "e.offsetWidth && e.childElementCount === 0 && e.textContent.trim() === '扫码登录')"
        completionHandler:^(id visible, NSError *error) {
        if (self.finished || error) return;
        if ([visible boolValue]) {
            fprintf(stderr, "网易云扫码登录窗口已就绪，请用手机确认。\n");
        } else if (remaining == 1) {
            fprintf(stderr, "如果只显示首页，请点页面右上角的「登录」。\n");
        } else {
            dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC),
                dispatch_get_main_queue(), ^{ [self updateScanPrompt:remaining-1]; });
        }
    }];
}

- (void)finish:(NSInteger)status {
    if (self.finished) return;
    self.finished = YES;
    self.result = status;
    [NSApp stop:nil];
    // A timeout or cookie update can arrive outside the normal event dispatch.
    [NSApp postEvent:[NSEvent otherEventWithType:NSEventTypeApplicationDefined
        location:NSZeroPoint modifierFlags:0 timestamp:0 windowNumber:0
        context:nil subtype:0 data1:0 data2:0] atStart:NO];
}

- (void)windowWillClose:(NSNotification *)note {
    [self finish:Cancelled];
}

- (void)cookiesDidChangeInCookieStore:(WKHTTPCookieStore *)store {
    if (self.finished) return;
    [store getAllCookies:^(NSArray<NSHTTPCookie *> *cookies) {
        if (self.finished) return;
        for (NSHTTPCookie *cookie in cookies) {
            if (![cookie.name isEqualToString:@"MUSIC_U"] || cookie.value.length == 0) continue;
            if (![cookie.domain isEqualToString:@"music.163.com"] &&
                ![cookie.domain isEqualToString:@".music.163.com"]) continue;
            if (cookie.expiresDate && cookie.expiresDate.timeIntervalSinceNow <= 0) continue;
            self.value = [cookie.value dataUsingEncoding:NSUTF8StringEncoding];
            [self finish:0];
            return;
        }
    }];
}

- (void)webView:(WKWebView *)page decidePolicyForNavigationAction:(WKNavigationAction *)action
        decisionHandler:(void (^)(WKNavigationActionPolicy))decide {
    NSURL *url = action.request.URL;
    if (action.targetFrame.isMainFrame) {
        BOOL allowed = [url.scheme isEqualToString:@"https"] && !url.user && !url.password &&
            (!url.port || url.port.intValue == 443) && ([url.host isEqualToString:@"music.163.com"] ||
             [url.host hasSuffix:@".music.163.com"] || [url.host isEqualToString:@"captcha.163.com"] ||
             [url.host isEqualToString:@"reg.163.com"]);
        if (!allowed) {
            decide(WKNavigationActionPolicyCancel);
            return;
        }
        self.window.title = [@"网易云音乐扫码登录  ·  https://" stringByAppendingString:url.host];
    }
    decide(WKNavigationActionPolicyAllow);
}

- (void)webView:(WKWebView *)page didFinishNavigation:(WKNavigation *)nav {
    if (self.presented || ![page.URL.host isEqualToString:@"music.163.com"] ||
        ![page.URL.path isEqualToString:@"/"]) return;
    self.presented = YES;
    // Present only the public sign-in link. The account, QR confirmation and
    // any verification steps stay entirely under the user's control.
    [page evaluateJavaScript:
        @"if (location.origin === 'https://music.163.com' && location.pathname === '/') {"
         "  const login = Array.from(document.links).find(a => a.textContent.trim() === '登录' && a.offsetWidth);"
         "  if (login) login.click();"
         "}"
        completionHandler:^(id result, NSError *error) {
            (void)result;
            if (!error) [self updateScanPrompt:8];
        }];
}

- (void)webView:(WKWebView *)page didFailProvisionalNavigation:(WKNavigation *)nav
      withError:(NSError *)error {
    if (error.code != NSURLErrorCancelled) [self finish:PageError];
}

- (void)webView:(WKWebView *)page didFailNavigation:(WKNavigation *)nav withError:(NSError *)error {
    if (error.code != NSURLErrorCancelled) [self finish:PageError];
}

- (void)webViewWebContentProcessDidTerminate:(WKWebView *)page {
    [self finish:PageError];
}

- (void)runForSeconds:(unsigned int)seconds {
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
    WKWebViewConfiguration *config = [WKWebViewConfiguration new];
    config.websiteDataStore = WKWebsiteDataStore.nonPersistentDataStore;
    WKHTTPCookieStore *store = config.websiteDataStore.httpCookieStore;
    if (!NSScreen.mainScreen) {
        self.result = PageError;
        return;
    }
    NSRect screen = NSScreen.mainScreen.visibleFrame;
    NSRect rect = NSMakeRect(0, 0, MIN(screen.size.width-40, 1200), MIN(screen.size.height-72, 820));
    self.window = [[NSWindow alloc] initWithContentRect:rect
        styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable | NSWindowStyleMaskResizable
        backing:NSBackingStoreBuffered defer:NO];
    self.window.releasedWhenClosed = NO;
    self.window.delegate = self;
    self.window.title = @"ncmdump-cli  ·  网易云音乐扫码登录";
    NSTextField *label = [NSTextField wrappingLabelWithString:
        @"请用网易云音乐 App 扫码，按官网提示完成验证。若没有二维码，请点页面右上角的「登录」。\n本次授权仅用于本机 ncmdump-cli，确认后窗口自动关闭。"];
    label.frame = NSMakeRect(12, rect.size.height-56, rect.size.width-24, 48);
    label.alignment = NSTextAlignmentCenter;
    label.font = [NSFont systemFontOfSize:14 weight:NSFontWeightMedium];
    label.autoresizingMask = NSViewWidthSizable | NSViewMinYMargin;
    [self.window.contentView addSubview:label];
    rect.size.height -= 60;
    self.page = [[WKWebView alloc] initWithFrame:rect configuration:config];
    self.page.navigationDelegate = self;
    self.page.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    if (@available(macOS 11.0, *)) self.page.pageZoom = MIN(1.0,rect.size.width/1150.0);
    [self.window.contentView addSubview:self.page];
    [store addObserver:self];
    [self.window center];
    [self.window makeKeyAndOrderFront:nil];
    if (@available(macOS 14.0, *)) {
        [NSApp activate];
    } else {
        [NSApp activateIgnoringOtherApps:YES];
    }
    [self.page loadRequest:[NSURLRequest requestWithURL:[NSURL URLWithString:@"https://music.163.com/"]]];
    NSTimer *timer = [NSTimer scheduledTimerWithTimeInterval:seconds repeats:NO block:^(NSTimer *t) {
        (void)t;
        [self finish:TimedOut];
    }];
    [NSApp run];
    [timer invalidate];
    [store removeObserver:self];
    self.page.navigationDelegate = nil;
    [self.page stopLoading];
    self.window.delegate = nil;
    [self.window close];
}
@end

// Synchronous, main-thread-only. The caller owns the buffer for the duration
// of this call. No pointer into it is retained by the WebKit callbacks.
int ncm_login(unsigned int seconds, unsigned char *output, size_t capacity) {
    @autoreleasepool {
        NCMLogin *login = [NCMLogin new];
        [login runForSeconds:seconds];
        if (login.result) return -(int)login.result;
        size_t size = login.value.length;
        if (!size || size > capacity || size > INT_MAX) return -InvalidResponse;
        [login.value getBytes:output length:size];
        return (int)size;
    }
}
