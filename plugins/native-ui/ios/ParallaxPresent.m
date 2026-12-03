// Where parallax-native-ui's controllers present from. `ParallaxPresentedViewController` is ported from
// facebook/react-native packages/react-native/React/Base/RCTUtils.mm (`RCTPresentedViewController`) @ v0.88.1, and
// `ParallaxPresent` from React/CoreModules/RCTActionSheetManager.mm (`presentViewController:onParentViewController:
// anchorViewTag:`) @ v0.88.1. Copyright (c) Meta Platforms, Inc. and affiliates. MIT, see
// third_party/react-native/LICENSE. Dropped: RCTUtilsUIOverride, RCTKeyWindow (the GPUI view's own window is the
// one to present in), the React view registry (the anchor is a rectangle in GPUI's view).

#import <objc/runtime.h>

#import "ParallaxNativeUI.h"

UIViewController *ParallaxPresentedViewController(UIView *view)
{
  UIViewController *controller = view.window.rootViewController;
  UIViewController *presentedController = controller.presentedViewController;
  while (presentedController && ![presentedController isBeingDismissed]) {
    controller = presentedController;
    presentedController = controller.presentedViewController;
  }

  return controller;
}

// Parallax: one presentation's dismissal, as a presentation controller delegate kept alive by its controller.
@interface ParallaxDismissal : NSObject <UIPopoverPresentationControllerDelegate>
@property (nonatomic, copy) void (^dismissed)(void);
@end

@implementation ParallaxDismissal
- (void)presentationControllerDidDismiss:(UIPresentationController *)presentationController
{
  void (^dismissed)(void) = self.dismissed;
  self.dismissed = nil;
  if (dismissed != nil) {
    dismissed();
  }
}
@end

static char ParallaxDismissalKey;

BOOL ParallaxPresent(UIViewController *controller, UIView *view, CGRect anchor, void (^dismissed)(void))
{
  UIViewController *parentViewController = ParallaxPresentedViewController(view);
  if (parentViewController == nil) {
    return NO;
  }

  if ([UIDevice.currentDevice userInterfaceIdiom] == UIUserInterfaceIdiomPad) {
    // These information only make sense for iPad, where the action sheet needs
    // to be presented from a specific anchor point.
    // Before iOS 26, if these information were passed on an iOS app, the action sheet
    // was ignoring them. after iOS 26, they are took into consideration and the
    // sheet behavior changes, for example the user can interact with the background
    // By applying these informations only to the iPad use case, we revert to the previous
    // behavior.
    controller.modalPresentationStyle = UIModalPresentationPopover;
    UIPopoverPresentationController *popover = controller.popoverPresentationController;
    popover.sourceView = view;
    if (CGRectIsEmpty(anchor)) {
      popover.sourceRect = CGRectMake(CGRectGetMidX(view.bounds), CGRectGetMidY(view.bounds), 0, 0);
      popover.permittedArrowDirections = 0;
    } else {
      popover.sourceRect = anchor;
    }
  }

  if (dismissed != nil) {
    ParallaxDismissal *dismissal = [ParallaxDismissal new];
    dismissal.dismissed = dismissed;
    objc_setAssociatedObject(controller, &ParallaxDismissalKey, dismissal, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
    controller.presentationController.delegate = dismissal;
  }
  [parentViewController presentViewController:controller animated:YES completion:nil];
  return YES;
}
