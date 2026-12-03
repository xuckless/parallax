// `RNDateTimePicker` is ported from react-native-datetimepicker/datetimepicker ios/RNDateTimePicker.m @ v9.3.0
// (1b015af0b88364fdab494060df249659ebfc4e5e), and the mode and style table from ios/RNDateTimePickerManager.m.
// Copyright (c) Facebook, Inc. and its affiliates. MIT, see third_party/react-native-community/LICENSE-DATETIMEPICKER.
// Kept: the minute interval re-applied after the mode (it is lost otherwise in time mode), `setDate` without a
// change event. Dropped: the React event blocks (onChange, onPickerDismiss: a Done button answers instead), the
// shadow view and view manager, locale, time zone, colours, theme variant, countdown mode. Added: the sheet or
// popover around it (ParallaxDatePickerController), answers to Rust by token.

#import "ParallaxNativeUI.h"

@interface RNDateTimePicker : UIDatePicker
@end

@interface RNDateTimePicker ()

@property (nonatomic, assign) NSInteger reactMinuteInterval;

@end

@implementation RNDateTimePicker

- (instancetype)initWithFrame:(CGRect)frame
{
  if ((self = [super initWithFrame:frame])) {
    _reactMinuteInterval = 1;
  }
  return self;
}

- (void)setDatePickerMode:(UIDatePickerMode)datePickerMode
{
  [super setDatePickerMode:datePickerMode];
  // We need to set minuteInterval after setting datePickerMode, otherwise minuteInterval is invalid in time mode.
  self.minuteInterval = _reactMinuteInterval;
}

- (void)setMinuteInterval:(NSInteger)minuteInterval
{
  [super setMinuteInterval:minuteInterval];
  _reactMinuteInterval = minuteInterval;
}

- (void)setDate:(NSDate *)date {
    // Need to avoid the case where values coming back through the bridge trigger a new valueChanged event
    if (![self.date isEqualToDate:date]) {
        [super setDate:date animated:NO];
    }
}

@end

/// src/date.rs's `DateMode` → UIKit's mode and style (datetimepicker's `mode` and `display` converters). To add a
/// mode: a row, and its number in src/ios.rs.
static const struct {
  UIDatePickerMode mode;
  UIDatePickerStyle style;
} ParallaxDateModes[] = {
    {UIDatePickerModeDate, UIDatePickerStyleInline},        // 0: Date, the calendar
    {UIDatePickerModeTime, UIDatePickerStyleWheels},        // 1: Time, wheels (their minutes step by the interval)
    {UIDatePickerModeDateAndTime, UIDatePickerStyleInline}, // 2: DateTime, calendar with a time row
};

/// A civil date-time from Rust: a Gregorian date and time of day in the person's time zone.
typedef struct {
  int64_t year, month, day, hour, minute, second;
} ParallaxCivil;

/// Rust's dates are Gregorian (jiff's civil dates), whatever calendar the person uses (Buddhist, Japanese, Hebrew):
/// both directions go through this one, in the local time zone.
static NSCalendar *ParallaxCalendar(void)
{
  NSCalendar *calendar = [NSCalendar calendarWithIdentifier:NSCalendarIdentifierGregorian];
  calendar.timeZone = NSTimeZone.localTimeZone;
  return calendar;
}

static NSDate *ParallaxDate(ParallaxCivil civil)
{
  NSDateComponents *components = [NSDateComponents new];
  components.year = civil.year;
  components.month = civil.month;
  components.day = civil.day;
  components.hour = civil.hour;
  components.minute = civil.minute;
  components.second = civil.second;
  return [ParallaxCalendar() dateFromComponents:components];
}

/// The picker with Cancel and Done: Done answers its date, Cancel or a dismissal answers none.
@interface ParallaxDatePickerController : UIViewController
@property (nonatomic, strong) RNDateTimePicker *picker;
@property (nonatomic, assign) uint64_t token;
@property (nonatomic, assign) BOOL answered;
@end

@implementation ParallaxDatePickerController

- (void)viewDidLoad
{
  [super viewDidLoad];
  self.view.backgroundColor = UIColor.systemBackgroundColor;
  UINavigationBar *bar = [UINavigationBar new];
  UINavigationItem *item = [UINavigationItem new];
  item.leftBarButtonItem = [[UIBarButtonItem alloc] initWithBarButtonSystemItem:UIBarButtonSystemItemCancel
                                                                          target:self
                                                                          action:@selector(cancel)];
  item.rightBarButtonItem = [[UIBarButtonItem alloc] initWithBarButtonSystemItem:UIBarButtonSystemItemDone
                                                                           target:self
                                                                           action:@selector(done)];
  bar.items = @[ item ];
  bar.translatesAutoresizingMaskIntoConstraints = NO;
  self.picker.translatesAutoresizingMaskIntoConstraints = NO;
  [self.view addSubview:bar];
  [self.view addSubview:self.picker];
  UILayoutGuide *safe = self.view.safeAreaLayoutGuide;
  [NSLayoutConstraint activateConstraints:@[
    [bar.topAnchor constraintEqualToAnchor:safe.topAnchor],
    [bar.leadingAnchor constraintEqualToAnchor:safe.leadingAnchor],
    [bar.trailingAnchor constraintEqualToAnchor:safe.trailingAnchor],
    [self.picker.topAnchor constraintEqualToAnchor:bar.bottomAnchor],
    [self.picker.centerXAnchor constraintEqualToAnchor:safe.centerXAnchor],
    [self.picker.leadingAnchor constraintGreaterThanOrEqualToAnchor:safe.leadingAnchor],
    [self.picker.bottomAnchor constraintLessThanOrEqualToAnchor:safe.bottomAnchor],
  ]];
  // The popover's size on an iPad: the picker's own, under the bar.
  CGSize picker = [self.picker sizeThatFits:CGSizeMake(360, CGFLOAT_MAX)];
  self.preferredContentSize = CGSizeMake(MAX(picker.width, 320), picker.height + 56);
}

- (void)answer:(BOOL)picked
{
  if (self.answered) {
    return;
  }
  self.answered = YES;
  if (!picked) {
    parallax_native_ui_answer_date(self.token, false, 0, 0, 0, 0, 0, 0);
    return;
  }
  NSCalendarUnit units = NSCalendarUnitYear | NSCalendarUnitMonth | NSCalendarUnitDay | NSCalendarUnitHour |
      NSCalendarUnitMinute | NSCalendarUnitSecond;
  NSDateComponents *c = [ParallaxCalendar() components:units fromDate:self.picker.date];
  parallax_native_ui_answer_date(self.token, true, c.year, c.month, c.day, c.hour, c.minute, c.second);
}

// Answered once the sheet is gone, so the app may present the next thing at once.
- (void)cancel
{
  [self dismissViewControllerAnimated:YES
                           completion:^{
                             [self answer:NO];
                           }];
}

- (void)done
{
  [self dismissViewControllerAnimated:YES
                           completion:^{
                             [self answer:YES];
                           }];
}

@end

/// Shows a date picker over `view`: `mode` is a ParallaxDateModes row; `min` / `max` apply when their flag is set.
extern bool parallax_native_ui_pick_date(
    uint64_t token,
    UIView *view,
    uint8_t mode,
    ParallaxCivil initial,
    bool hasMin,
    ParallaxCivil min,
    bool hasMax,
    ParallaxCivil max,
    int64_t minuteInterval,
    CGRect anchor)
{
  if (mode >= sizeof(ParallaxDateModes) / sizeof(ParallaxDateModes[0])) {
    parallax_native_ui_answer_failed(token, "unknown date picker mode");
    return true;
  }
  RNDateTimePicker *picker = [RNDateTimePicker new];
  picker.minuteInterval = minuteInterval;
  picker.preferredDatePickerStyle = ParallaxDateModes[mode].style;
  picker.datePickerMode = ParallaxDateModes[mode].mode;
  picker.minimumDate = hasMin ? ParallaxDate(min) : nil;
  picker.maximumDate = hasMax ? ParallaxDate(max) : nil;
  picker.date = ParallaxDate(initial);

  ParallaxDatePickerController *controller = [ParallaxDatePickerController new];
  controller.picker = picker;
  controller.token = token;
  // A phone gets a half-height sheet; an iPad a popover (ParallaxPresent), so the sheet is set up only on phones.
  if ([UIDevice.currentDevice userInterfaceIdiom] != UIUserInterfaceIdiomPad) {
    controller.modalPresentationStyle = UIModalPresentationPageSheet;
    UISheetPresentationController *sheet = controller.sheetPresentationController;
    sheet.detents =
        @[ UISheetPresentationControllerDetent.mediumDetent, UISheetPresentationControllerDetent.largeDetent ];
    sheet.prefersGrabberVisible = YES;
  }
  __weak ParallaxDatePickerController *weakController = controller;
  return ParallaxPresent(controller, view, anchor, ^{
    [weakController answer:NO];
  });
}
