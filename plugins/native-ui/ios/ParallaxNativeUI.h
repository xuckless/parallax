// parallax-native-ui's iOS side: what the Objective-C files share. Rust (src/ios.rs) calls the `parallax_native_ui_*`
// presenters with GPUI's UIView and a token; every presentation answers exactly once through one of the
// `parallax_native_ui_answer_*` functions Rust exports, on the main thread.

#import <UIKit/UIKit.h>

#ifdef __cplusplus
extern "C" {
#endif

// Rust's answers (src/ios.rs). Strings are UTF-8 and only borrowed for the call.
void parallax_native_ui_answer_index(uint64_t token, int64_t index); // -1: dismissed
void parallax_native_ui_answer_shared(uint64_t token, bool completed, const char *_Nullable activity_type);
void parallax_native_ui_answer_date(uint64_t token, bool picked, int64_t year, int64_t month, int64_t day,
                                    int64_t hour, int64_t minute, int64_t second);
void parallax_native_ui_answer_files(uint64_t token, size_t count, const char *_Nonnull const *_Nullable paths,
                                     const char *_Nonnull const *_Nullable names,
                                     const char *_Nullable const *_Nullable mimes);
void parallax_native_ui_answer_colour(uint64_t token, bool picked, double red, double green, double blue,
                                      double alpha);
void parallax_native_ui_answer_failed(uint64_t token, const char *_Nonnull reason);

// ParallaxPresent.m.
// The controller to present from: GPUI's window's root, then whatever it presents (React Native's
// RCTPresentedViewController, from the view's own window rather than the key window).
UIViewController *_Nullable ParallaxPresentedViewController(UIView *_Nonnull view);
// Presents `controller` over `view`'s window. On an iPad it is a popover pointing at `anchor` in `view`, or centred
// with no arrow when `anchor` is empty (React Native's rule: anchors only on iPads, where iOS 26 honours them); on
// a phone it keeps the controller's own style. `dismissed` (may be nil) runs once when the person dismisses it
// without the controller's own answer (a swipe down, a tap outside the popover). NO when there is no window, or when
// UIKit refused to present (another presentation is still presenting or dismissing).
// Answers must wait for a dismissal's completion, so the app's next presentation never meets one in progress.
BOOL ParallaxPresent(UIViewController *_Nonnull controller, UIView *_Nonnull view, CGRect anchor,
                     void (^_Nullable dismissed)(void));
// Runs `then` once `controller`'s dismissal (or presentation) transition has ended, or on the next main-queue turn when
// none runs: where answers go, so the app's next presentation never meets one in progress.
void ParallaxAfterDismissal(UIViewController *_Nonnull controller, void (^_Nonnull then)(void));
// Whether UIKit shows the app's main menu as a menu bar (an iPad): src/route.rs's `AppMenus` probe.
bool parallax_native_ui_has_menu_bar(void);

#ifdef __cplusplus
}
#endif
