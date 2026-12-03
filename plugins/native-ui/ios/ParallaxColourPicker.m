// The colour picker: UIColorPickerViewController (iOS 14+). Parallax's glue; no React Native or Expo module
// presents it (Apple's documentation is the source). UIKit has no cancel in this picker: closing it, by its close
// button or a swipe, finishes with the colour shown, so every close answers that colour.

#import <objc/runtime.h>

#import "ParallaxNativeUI.h"

@interface ParallaxColourPicker : NSObject <UIColorPickerViewControllerDelegate>
@property (nonatomic, assign) uint64_t token;
@property (nonatomic, assign) BOOL answered;
@end

@implementation ParallaxColourPicker

- (void)answer:(UIColor *)colour
{
  if (self.answered) {
    return;
  }
  self.answered = YES;
  CGFloat red = 0, green = 0, blue = 0, alpha = 0;
  // sRGB components; an extended-range colour reports values outside 0…1, which Rust clamps.
  if (![colour getRed:&red green:&green blue:&blue alpha:&alpha]) {
    parallax_native_ui_answer_failed(self.token, "the picked colour has no RGB components");
    return;
  }
  parallax_native_ui_answer_colour(self.token, true, red, green, blue, alpha);
}

- (void)colorPickerViewControllerDidFinish:(UIColorPickerViewController *)viewController
{
  UIColor *colour = viewController.selectedColor;
  ParallaxAfterDismissal(viewController, ^{
    [self answer:colour];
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
  __weak UIColorPickerViewController *weakPicker = picker;
  return ParallaxPresent(picker, view, anchor, ^{
    [delegate answer:weakPicker.selectedColor];
  });
}
