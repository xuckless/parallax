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
  // Parallax: UIKit refuses a presentation while another is still presenting or dismissing ("presentation in
  // progress"), saying so only in the log; the caller answers then. Asked before presenting: a remote controller
  // (the colour picker, PHPicker) is presented only once its service answers, so right after the call it has no
  // presenting controller yet, refused or not (Wave 22, iPad simulator).
  if (parentViewController.isBeingPresented || parentViewController.transitionCoordinator != nil) {
    return NO;
  }
  [parentViewController presentViewController:controller animated:YES completion:nil];
  return YES;
}

void ParallaxAfterDismissal(UIViewController *controller, void (^then)(void))
{
  id<UIViewControllerTransitionCoordinator> coordinator = controller.transitionCoordinator;
  if (coordinator != nil) {
    [coordinator animateAlongsideTransition:nil
                                 completion:^(__unused id<UIViewControllerTransitionCoordinatorContext> context) {
                                   then();
                                 }];
  } else {
    dispatch_async(dispatch_get_main_queue(), then);
  }
}

bool parallax_native_ui_has_menu_bar(void)
{
  // Only an iPad (and a Mac running the app) shows UIKit's main menu as a bar; an iPhone only lists its
  // shortcuts.
  UIUserInterfaceIdiom idiom = UIDevice.currentDevice.userInterfaceIdiom;
  return idiom == UIUserInterfaceIdiomPad || idiom == UIUserInterfaceIdiomMac;
}
