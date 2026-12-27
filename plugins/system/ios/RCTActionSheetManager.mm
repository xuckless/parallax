// Ported from facebook/react-native packages/react-native/React/CoreModules/RCTActionSheetManager.mm @ v0.88.1.
// Copyright (c) Meta Platforms, Inc. and affiliates. MIT, see third_party/react-native/LICENSE.
// Kept: `showActionSheetWithOptions` (button styles from the cancel index and destructive indices, the
// once-only callback guard) and `showShareActionSheetWithOptions` (message and URL items, data: URLs read,
// completion → success or failure). Dropped: the TurboModule and bridge plumbing, the app-extension check, tint and
// cancel/disabled tint colours, disabled indices, `userInterfaceStyle`, `subject`, `excludedActivityTypes`,
// `dismissActionSheet` and `_alertControllers` (one presentation at a time, src/pending.rs). Added: share files
// (file URLs, as expo-sharing's `SharingModule.swift` shares one), a dismissal answer for an iPad popover closed by
// a tap outside, answers to Rust by token. Presenting is ParallaxPresent.m.

#import "ParallaxSystem.h"

/// The role of each button, as src/ios.rs writes it.
enum ParallaxButtonRole : uint8_t { ParallaxButtonDefault = 0, ParallaxButtonCancel = 1, ParallaxButtonDestructive = 2 };

static NSString *ParallaxString(const char *text)
{
  return text == nullptr ? nil : [NSString stringWithUTF8String:text];
}

/// Shows an action sheet of `count` buttons over `view`; the chosen index (or -1) goes to Rust with `token`.
extern "C" bool parallax_system_action_sheet(
    uint64_t token,
    UIView *view,
    const char *titleText,
    const char *messageText,
    const char *const *labels,
    const uint8_t *roles,
    size_t count,
    CGRect anchor)
{
  NSString *title = ParallaxString(titleText);
  NSString *message = ParallaxString(messageText);
  NSMutableArray<NSString *> *buttons = [NSMutableArray arrayWithCapacity:count];
  NSInteger cancelButtonIndex = -1;
  NSMutableArray<NSNumber *> *destructiveButtonIndices = [NSMutableArray array];
  for (size_t i = 0; i < count; i++) {
    [buttons addObject:ParallaxString(labels[i]) ?: @""];
    if (roles[i] == ParallaxButtonCancel && cancelButtonIndex == -1) {
      cancelButtonIndex = (NSInteger)i;
    } else if (roles[i] == ParallaxButtonDestructive) {
      [destructiveButtonIndices addObject:@(i)];
    }
  }

  UIAlertController *alertController = [UIAlertController alertControllerWithTitle:title
                                                                           message:message
                                                                    preferredStyle:UIAlertControllerStyleActionSheet];

  NSInteger index = 0;
  __weak UIAlertController *weakController = alertController;
  // The handler for a button might get called more than once when tapping outside
  // the action sheet on iPad. RCTResponseSenderBlock can only be called once so
  // keep track of callback invocation here.
  __block bool callbackInvoked = false;
  for (NSString *option in buttons) {
    UIAlertActionStyle style = UIAlertActionStyleDefault;
    if ([destructiveButtonIndices containsObject:@(index)]) {
      style = UIAlertActionStyleDestructive;
    } else if (index == cancelButtonIndex) {
      style = UIAlertActionStyleCancel;
    }

    NSInteger localIndex = index;
    UIAlertAction *actionButton = [UIAlertAction actionWithTitle:option
                                                           style:style
                                                         handler:^(__unused UIAlertAction *action) {
                                                           if (!callbackInvoked) {
                                                             callbackInvoked = true;
                                                             // Parallax: answered once the sheet is gone.
                                                             UIAlertController *controller = weakController;
                                                             if (controller == nil) {
                                                               parallax_system_answer_index(token, localIndex);
                                                               return;
                                                             }
                                                             ParallaxAfterDismissal(controller, ^{
                                                               parallax_system_answer_index(token, localIndex);
                                                             });
                                                           }
                                                         }];
    [alertController addAction:actionButton];

    index++;
  }

  return ParallaxPresent(alertController, view, anchor, ^{
    if (!callbackInvoked) {
      callbackInvoked = true;
      parallax_system_answer_index(token, -1);
    }
  });
}

/// Shows the share sheet for `messageText`, `urlText` and `count` files over `view`; the outcome goes to Rust.
extern "C" bool parallax_system_share(
    uint64_t token,
    UIView *view,
    const char *messageText,
    const char *urlText,
    const char *const *files,
    size_t count,
    CGRect anchor)
{
  NSMutableArray<id> *items = [NSMutableArray array];
  NSString *message = ParallaxString(messageText);
  NSString *urlString = ParallaxString(urlText);
  NSURL *URL = urlString == nil ? nil : [NSURL URLWithString:urlString];

  if (message != nullptr) {
    [items addObject:message];
  }
  if (URL != nullptr) {
    if ([URL.scheme.lowercaseString isEqualToString:@"data"]) {
      NSError *error;
      NSData *data = [NSData dataWithContentsOfURL:URL options:(NSDataReadingOptions)0 error:&error];
      if (data == nullptr) {
        parallax_system_answer_failed(token, error.localizedDescription.UTF8String ?: "unreadable data: URL");
        return true;
      }
      [items addObject:data];
    } else {
      [items addObject:URL];
    }
  }
  for (size_t i = 0; i < count; i++) {
    NSString *path = ParallaxString(files[i]);
    if (path != nil) {
      [items addObject:[NSURL fileURLWithPath:path]];
    }
  }
  if (items.count == 0) {
    parallax_system_answer_failed(token, "No `url` or `message` to share");
    return true;
  }

  UIActivityViewController *shareController = [[UIActivityViewController alloc] initWithActivityItems:items
                                                                                applicationActivities:nil];

  __weak UIActivityViewController *weakShare = shareController;
  shareController.completionWithItemsHandler =
      ^(NSString *activityType, BOOL completed, __unused NSArray *returnedItems, NSError *activityError) {
        // Parallax: cancelling an activity's own screen arrives as this error; it is no failure, as on macOS.
        BOOL cancelled =
            activityError.code == NSUserCancelledError && [activityError.domain isEqualToString:NSCocoaErrorDomain];
        if (activityError != nullptr && !cancelled) {
          parallax_system_answer_failed(token, activityError.localizedDescription.UTF8String ?: "share failed");
        } else if (completed || activityType == nil) {
          parallax_system_answer_shared(token, completed, completed ? activityType.UTF8String : nullptr);
        } else {
          // An activity the person backed out of usually keeps the sheet up (completed NO with its type): no answer
          // yet. Parallax: UIKit sometimes closes the sheet then with no later nil-type call, so once the activity's
          // own transition ends, a sheet no longer shown answers the dismissal (a stale answer is dropped in Rust).
          UIActivityViewController *controller = weakShare;
          void (^check)(void) = ^{
            UIActivityViewController *shown = weakShare;
            if (shown == nil || shown.presentingViewController == nil || shown.isBeingDismissed) {
              parallax_system_answer_shared(token, false, nullptr);
            }
          };
          if (controller == nil) {
            check();
          } else {
            ParallaxAfterDismissal(controller, check);
          }
        }
      };

  return ParallaxPresent(shareController, view, anchor, nil);
}
