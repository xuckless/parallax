// The colour picker: UIColorPickerViewController (iOS 14+). Parallax's glue; no React Native or Expo module
// presents it (Apple's documentation is the source). UIKit has no cancel in this picker: closing it, by its close
// button (`colorPickerViewControllerDidFinish:`) or a swipe or a tap outside (the presentation's dismissal), answers
// the colour the person chose, or a cancel when they chose none: the web colour input's rule (web.rs: a closing
// picker answers its value only if it changed).

#import <objc/runtime.h>

#import "ParallaxNativeUI.h"

@interface ParallaxColourPicker : NSObject <UIColorPickerViewControllerDelegate>
@property (nonatomic, assign) uint64_t token;
@property (nonatomic, assign) BOOL answered;
// The person's last choice (`colorPickerViewController:didSelectColor:continuously:`); nil until they make one.
@property (nonatomic, strong) UIColor *chosen;
@end

@implementation ParallaxColourPicker

- (void)closed
{
  if (self.answered) {
    return;
  }
  self.answered = YES;
  UIColor *colour = self.chosen;
  if (colour == nil) {
    parallax_native_ui_answer_colour(self.token, false, 0, 0, 0, 0);
    return;
  }
  CGFloat red = 0, green = 0, blue = 0, alpha = 0;
  // sRGB components; an extended-range colour reports values outside 0…1, which Rust clamps.
  if (![colour getRed:&red green:&green blue:&blue alpha:&alpha]) {
    parallax_native_ui_answer_failed(self.token, "the picked colour has no RGB components");
    return;
  }
  parallax_native_ui_answer_colour(self.token, true, red, green, blue, alpha);
}

- (void)colorPickerViewController:(UIColorPickerViewController *)viewController
                  didSelectColor:(UIColor *)color
                    continuously:(BOOL)continuously
{
  self.chosen = color;
}

- (void)colorPickerViewControllerDidFinish:(UIColorPickerViewController *)viewController
{
  ParallaxAfterDismissal(viewController, ^{
    [self closed];
  });
}

@end

static char ParallaxColourPickerKey;

/// Shows the colour picker over `view` starting at the sRGB colour given; `alpha` offers the opacity slider.
bool parallax_native_ui_pick_colour(uint64_t token, UIView *view, double red, double green, double blue,
                                    double alpha, bool supportsAlpha, CGRect anchor)
{
  ParallaxColourPicker *delegate = [ParallaxColourPicker new];
  delegate.token = token;
  UIColorPickerViewController *picker = [UIColorPickerViewController new];
  picker.supportsAlpha = supportsAlpha;
  picker.selectedColor = [UIColor colorWithRed:red green:green blue:blue alpha:alpha];
  picker.delegate = delegate;
  // The picker holds its delegate weakly: it keeps this one alive.
  objc_setAssociatedObject(picker, &ParallaxColourPickerKey, delegate, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
  return ParallaxPresent(picker, view, anchor, ^{
    [delegate closed];
  });
}
