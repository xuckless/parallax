// Ported from flutter/flutter engine/src/flutter/shell/platform/darwin/ios/framework/Source/TextInputSemanticsObject.mm
// @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.
// Dropped: `setSemanticsNode:`'s hand-over of the element to the text input view (`backingTextInputAccessibilityObject`,
// its 1×1 frame): GPUI's text input view sits inside GPUI's view, whose elements are the tree's, so VoiceOver never
// focuses it; and `FlutterTextRange`/`FlutterTextPosition`, replaced by the two small classes below.

//! A text field's element. VoiceOver reads and edits a text field through `UITextInput`, so a text field node's
//! element is a `TextInputNode`, which answers it through a surrogate: GPUI's text input view while the field has
//! focus (it is the field GPUI is editing), else an `InactiveTextInput` holding the field's value. The surrogate's
//! traits make VoiceOver call it a text field.

use accesskit::Role;
use objc2::{
    ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send,
    rc::{Allocated, Retained, Weak as WeakId},
    runtime::{AnyObject, Sel},
    sel,
};
use objc2_core_foundation::{CGPoint, CGRect};
use objc2_foundation::{NSArray, NSObjectProtocol, NSRange, NSString};
use objc2_ui_kit::{
    UIAccessibilityElement, UIAccessibilityTraits, UIKeyInput, UIResponder, UITextInput,
    UITextInputTraits, UITextPosition, UITextRange, UIView,
};
use std::cell::{Cell, RefCell};

use crate::node::PlatformNode;

const K_UI_ACCESSIBILITY_TRAIT_UNDOCUMENTED_EMPTY_LINE: UIAccessibilityTraits = 0x800000000000;

define_class!(
    // SAFETY: UITextPosition has no subclassing requirements; the class has no `Drop`.
    #[unsafe(super(UITextPosition, objc2_foundation::NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ParallaxInactiveTextPosition"]
    #[ivars = usize]
    struct InactiveTextPosition;

    unsafe impl NSObjectProtocol for InactiveTextPosition {}
);

define_class!(
    // SAFETY: UITextRange has no subclassing requirements; the class has no `Drop`.
    #[unsafe(super(UITextRange, objc2_foundation::NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ParallaxInactiveTextRange"]
    #[ivars = NSRange]
    struct InactiveTextRange;

    unsafe impl NSObjectProtocol for InactiveTextRange {}

    impl InactiveTextRange {
        #[unsafe(method_id(start))]
        fn start(&self) -> Retained<InactiveTextPosition> {
            InactiveTextPosition::new(self.ivars().location, self.mtm())
        }

        #[unsafe(method_id(end))]
        fn end(&self) -> Retained<InactiveTextPosition> {
            InactiveTextPosition::new(self.ivars().end(), self.mtm())
        }

        #[unsafe(method(isEmpty))]
        fn is_empty(&self) -> bool {
            self.ivars().length == 0
        }
    }
);

impl InactiveTextPosition {
    fn new(index: usize, mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(index);
        // SAFETY: NSObject's `init`, after the ivars are set.
        unsafe { msg_send![super(this), init] }
    }
}

impl InactiveTextRange {
    fn new(range: NSRange, mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(range);
        // SAFETY: NSObject's `init`, after the ivars are set.
        unsafe { msg_send![super(this), init] }
    }
}

#[derive(Default)]
pub(crate) struct InactiveTextInputIvars {
    text: RefCell<Option<Retained<NSString>>>,
    /// The field is a password (`Role::PasswordInput`): VoiceOver reads it as secure entry (Parallax's addition).
    secure: Cell<bool>,
    // UITextInput's properties, which Flutter synthesizes: stored, never read by this class.
    selected_text_range: RefCell<Option<Retained<UITextRange>>>,
    marked_text_style: RefCell<Option<Retained<AnyObject>>>,
    input_delegate: RefCell<Option<WeakId<AnyObject>>>,
}

define_class!(
    /// An implementation of `UITextInput` used for text fields that do not currently
    /// have input focus.
    ///
    /// This class is used by `TextInputNode`.
    // SAFETY: UIView has no subclassing requirements; the class has no `Drop`.
    #[unsafe(super(UIView, UIResponder, objc2_foundation::NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ParallaxInactiveTextInput"]
    #[ivars = InactiveTextInputIvars]
    pub(crate) struct InactiveTextInput;

    unsafe impl NSObjectProtocol for InactiveTextInput {}

    unsafe impl UITextInputTraits for InactiveTextInput {
        #[unsafe(method(isSecureTextEntry))]
        fn is_secure_text_entry(&self) -> bool {
            self.ivars().secure.get()
        }
    }

    unsafe impl UIKeyInput for InactiveTextInput {
        #[unsafe(method(hasText))]
        fn has_text(&self) -> bool {
            self.ivars()
                .text
                .borrow()
                .as_ref()
                .is_some_and(|text| text.length() > 0)
        }

        // This method is required but not called by accessibility API for
        // features we are using it for. It may need to be implemented if
        // requirements change.
        #[unsafe(method(insertText:))]
        fn insert_text(&self, _text: &NSString) {}

        // This method is required but not called by accessibility API for
        // features we are using it for. It may need to be implemented if
        // requirements change.
        #[unsafe(method(deleteBackward))]
        fn delete_backward(&self) {}
    }

    unsafe impl UITextInput for InactiveTextInput {
        #[unsafe(method_id(textInRange:))]
        fn text_in_range(&self, range: Option<&AnyObject>) -> Option<Retained<NSString>> {
            let range = range.and_then(|range| range.downcast_ref::<InactiveTextRange>());
            let text = self.ivars().text.borrow().clone();
            range.zip(text).and_then(|(range, text)| {
                let range = *range.ivars();
                // Avoids crashes (flutter/flutter#138464) from a range past the text or overflowing (NSNotFound).
                range
                    .location
                    .checked_add(range.length)
                    .is_some_and(|end| end <= text.length())
                    .then(|| text.substringWithRange(range))
            })
        }

        // This method is required but not called by accessibility API for
        // features we are using it for. It may need to be implemented if
        // requirements change.
        #[unsafe(method(replaceRange:withText:))]
        fn replace_range(&self, _range: &AnyObject, _text: &NSString) {}

        #[unsafe(method_id(selectedTextRange))]
        fn selected_text_range(&self) -> Option<Retained<UITextRange>> {
            self.ivars().selected_text_range.borrow().clone()
        }

        #[unsafe(method(setSelectedTextRange:))]
        fn set_selected_text_range(&self, range: Option<&UITextRange>) {
            *self.ivars().selected_text_range.borrow_mut() = range.map(UITextRange::retain);
        }

        #[unsafe(method_id(markedTextRange))]
        fn marked_text_range(&self) -> Option<Retained<UITextRange>> {
            None
        }

        #[unsafe(method_id(markedTextStyle))]
        fn marked_text_style(&self) -> Option<Retained<AnyObject>> {
            self.ivars().marked_text_style.borrow().clone()
        }

        #[unsafe(method(setMarkedTextStyle:))]
        fn set_marked_text_style(&self, style: Option<&AnyObject>) {
            *self.ivars().marked_text_style.borrow_mut() = style.map(AnyObject::retain);
        }

        // This method is required but not called by accessibility API for
        // features we are using it for. It may need to be implemented if
        // requirements change.
        #[unsafe(method(setMarkedText:selectedRange:))]
        fn set_marked_text(&self, _text: Option<&NSString>, _selected_range: NSRange) {}

        // This method is required but not called by accessibility API for
        // features we are using it for. It may need to be implemented if
        // requirements change.
        #[unsafe(method(unmarkText))]
        fn unmark_text(&self) {}

        #[unsafe(method_id(beginningOfDocument))]
        fn beginning_of_document(&self) -> Option<Retained<UITextPosition>> {
            None
        }

        #[unsafe(method_id(endOfDocument))]
        fn end_of_document(&self) -> Option<Retained<UITextPosition>> {
            None
        }

        #[unsafe(method_id(textRangeFromPosition:toPosition:))]
        fn text_range(
            &self,
            from: &AnyObject,
            to: &AnyObject,
        ) -> Option<Retained<InactiveTextRange>> {
            let from = from
                .downcast_ref::<InactiveTextPosition>()
                .map(|from| *from.ivars());
            let to = to
                .downcast_ref::<InactiveTextPosition>()
                .map(|to| *to.ivars());
            from.zip(to).map(|(from, to)| {
                let (start, end) = (from.min(to), from.max(to));
                InactiveTextRange::new(NSRange::new(start, end - start), self.mtm())
            })
        }

        // This method is required but not called by accessibility API for
        // features we are using it for. It may need to be implemented if
        // requirements change.
        #[unsafe(method_id(positionFromPosition:offset:))]
        fn position_offset(
            &self,
            _position: &AnyObject,
            _offset: isize,
        ) -> Option<Retained<UITextPosition>> {
            None
        }

        // This method is required but not called by accessibility API for
        // features we are using it for. It may need to be implemented if
        // requirements change.
        #[unsafe(method_id(positionFromPosition:inDirection:offset:))]
        fn position_direction(
            &self,
            _position: &AnyObject,
            _direction: isize,
            _offset: isize,
        ) -> Option<Retained<UITextPosition>> {
            None
        }

        // This method is required but not called by accessibility API for
        // features we are using it for. It may need to be implemented if
        // requirements change.
        #[unsafe(method(comparePosition:toPosition:))]
        fn compare_position(&self, _position: &AnyObject, _other: &AnyObject) -> isize {
            0 // NSOrderedSame
        }

        // This method is required but not called by accessibility API for
        // features we are using it for. It may need to be implemented if
        // requirements change.
        #[unsafe(method(offsetFromPosition:toPosition:))]
        fn offset_from_position(&self, _from: &AnyObject, _to: &AnyObject) -> isize {
            0
        }

        #[unsafe(method_id(inputDelegate))]
        fn input_delegate(&self) -> Option<Retained<AnyObject>> {
            self.ivars()
                .input_delegate
                .borrow()
                .as_ref()
                .and_then(WeakId::load)
        }

        #[unsafe(method(setInputDelegate:))]
        fn set_input_delegate(&self, delegate: Option<&AnyObject>) {
            *self.ivars().input_delegate.borrow_mut() = delegate.map(WeakId::new);
        }

        #[unsafe(method_id(tokenizer))]
        fn tokenizer(&self) -> Option<Retained<AnyObject>> {
            None
        }

        // This method is required but not called by accessibility API for
        // features we are using it for. It may need to be implemented if
        // requirements change.
        #[unsafe(method_id(positionWithinRange:farthestInDirection:))]
        fn farthest_position(
            &self,
            _range: &AnyObject,
            _direction: isize,
        ) -> Option<Retained<UITextPosition>> {
            None
        }

        // This method is required but not called by accessibility API for
        // features we are using it for. It may need to be implemented if
        // requirements change.
        #[unsafe(method_id(characterRangeByExtendingPosition:inDirection:))]
        fn extending_range(
            &self,
            _position: &AnyObject,
            _direction: isize,
        ) -> Option<Retained<UITextRange>> {
            None
        }

        // Not editable. Does not apply.
        #[unsafe(method(baseWritingDirectionForPosition:inDirection:))]
        fn base_writing_direction(&self, _position: &AnyObject, _direction: isize) -> isize {
            -1 // NSWritingDirectionNatural
        }

        // Not editable. Does not apply.
        #[unsafe(method(setBaseWritingDirection:forRange:))]
        fn set_base_writing_direction(&self, _direction: isize, _range: &AnyObject) {}

        // This method is required but not called by accessibility API for
        // features we are using it for. It may need to be implemented if
        // requirements change.
        #[unsafe(method(firstRectForRange:))]
        fn first_rect(&self, _range: &AnyObject) -> CGRect {
            CGRect::ZERO
        }

        // This method is required but not called by accessibility API for
        // features we are using it for. It may need to be implemented if
        // requirements change.
        #[unsafe(method(caretRectForPosition:))]
        fn caret_rect(&self, _position: &AnyObject) -> CGRect {
            CGRect::ZERO
        }

        // This method is required but not called by accessibility API for
        // features we are using it for. It may need to be implemented if
        // requirements change.
        #[unsafe(method_id(closestPositionToPoint:))]
        fn closest_position(&self, _point: CGPoint) -> Option<Retained<UITextPosition>> {
            None
        }

        // This method is required but not called by accessibility API for
        // features we are using it for. It may need to be implemented if
        // requirements change.
        #[unsafe(method_id(closestPositionToPoint:withinRange:))]
        fn closest_position_within(
            &self,
            _point: CGPoint,
            _range: &AnyObject,
        ) -> Option<Retained<UITextPosition>> {
            None
        }

        // This method is required but not called by accessibility API for
        // features we are using it for. It may need to be implemented if
        // requirements change.
        #[unsafe(method_id(selectionRectsForRange:))]
        fn selection_rects(&self, _range: &AnyObject) -> Retained<NSArray<AnyObject>> {
            NSArray::new()
        }

        // This method is required but not called by accessibility API for
        // features we are using it for. It may need to be implemented if
        // requirements change.
        #[unsafe(method_id(characterRangeAtPoint:))]
        fn character_range_at_point(&self, _point: CGPoint) -> Option<Retained<UITextRange>> {
            None
        }
    }
);

impl InactiveTextInput {
    pub(crate) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(InactiveTextInputIvars::default());
        // SAFETY: UIView's `init`, after the ivars are set.
        unsafe { msg_send![super(this), init] }
    }

    /// The unfocused field it stands in for: its value, and whether it is a password.
    fn set_field(&self, text: Option<&str>, secure: bool) {
        *self.ivars().text.borrow_mut() = text.map(NSString::from_str);
        self.ivars().secure.set(secure);
    }
}

define_class!(
    // SAFETY: PlatformNode has no subclassing requirements beyond its ivars, which `alloc_node` leaves for
    // `PlatformNode::new` to set; this class adds none and has no `Drop`.
    #[unsafe(super(PlatformNode, UIAccessibilityElement, UIResponder, objc2_foundation::NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ParallaxAccessKitTextInputNode"]
    pub(crate) struct TextInputNode;

    unsafe impl NSObjectProtocol for TextInputNode {}

    // UIAccessibility overrides. Each answers nothing once the adapter is gone (Flutter's dead bridge).

    impl TextInputNode {
        #[unsafe(method(accessibilityElementDidBecomeFocused))]
        fn element_did_become_focused(&self) {
            if let Some(surrogate) = self.text_input_surrogate() {
                // SAFETY: every NSObject answers UIAccessibilityFocus's informal protocol; then PlatformNode's own.
                unsafe {
                    let _: () = msg_send![&*surrogate, accessibilityElementDidBecomeFocused];
                    let _: () = msg_send![super(self), accessibilityElementDidBecomeFocused];
                }
            }
        }

        #[unsafe(method(accessibilityElementDidLoseFocus))]
        fn element_did_lose_focus(&self) {
            if let Some(surrogate) = self.text_input_surrogate() {
                // SAFETY: as above.
                unsafe {
                    let _: () = msg_send![&*surrogate, accessibilityElementDidLoseFocus];
                    let _: () = msg_send![super(self), accessibilityElementDidLoseFocus];
                }
            }
        }

        #[unsafe(method(accessibilityElementIsFocused))]
        fn element_is_focused(&self) -> bool {
            self.resolve(|node| node.is_focused()).unwrap_or(false)
        }

        #[unsafe(method(accessibilityActivate))]
        fn activate(&self) -> bool {
            // SAFETY: every NSObject answers `accessibilityActivate`.
            self.text_input_surrogate()
                .is_some_and(|surrogate| unsafe { msg_send![&*surrogate, accessibilityActivate] })
        }

        #[unsafe(method_id(accessibilityLabel))]
        fn label(&self) -> Option<Retained<NSString>> {
            self.text_input_surrogate().and_then(|surrogate| {
                // SAFETY: PlatformNode's `accessibilityLabel`, then the surrogate's (every NSObject answers it).
                let label: Option<Retained<NSString>> = unsafe { msg_send![super(self), accessibilityLabel] };
                label.or_else(|| unsafe { msg_send![&*surrogate, accessibilityLabel] })
            })
        }

        #[unsafe(method_id(accessibilityHint))]
        fn hint(&self) -> Option<Retained<NSString>> {
            self.text_input_surrogate().and_then(|surrogate| {
                // SAFETY: as above.
                let hint: Option<Retained<NSString>> = unsafe { msg_send![super(self), accessibilityHint] };
                hint.or_else(|| unsafe { msg_send![&*surrogate, accessibilityHint] })
            })
        }

        #[unsafe(method_id(accessibilityValue))]
        fn value(&self) -> Option<Retained<NSString>> {
            self.text_input_surrogate().and_then(|surrogate| {
                // SAFETY: as above.
                let value: Option<Retained<NSString>> = unsafe { msg_send![super(self), accessibilityValue] };
                value.or_else(|| unsafe { msg_send![&*surrogate, accessibilityValue] })
            })
        }

        #[unsafe(method(accessibilityTraits))]
        fn traits(&self) -> UIAccessibilityTraits {
            self.text_input_surrogate().map_or(0, |surrogate| {
                // SAFETY: as above.
                let own: UIAccessibilityTraits = unsafe { msg_send![super(self), accessibilityTraits] };
                let surrogate: UIAccessibilityTraits = unsafe { msg_send![&*surrogate, accessibilityTraits] };
                // We remove an undocumented flag to get rid of a bug where single-tapping
                // a text input field incorrectly says "empty line".
                // See also: https://github.com/flutter/flutter/issues/52487
                (own | surrogate) & !K_UI_ACCESSIBILITY_TRAIT_UNDOCUMENTED_EMPTY_LINE
            })
        }

        #[unsafe(method_id(textInputView))]
        fn text_input_view(&self) -> Option<Retained<UIView>> {
            self.text_input_surrogate()
        }

        // UIResponder overrides

        // SAFETY (every `forward` in this class): the surrogate answers the selector (checked); arguments pass
        // through unchanged.
        #[unsafe(method(cut:))]
        fn cut(&self, sender: Option<&AnyObject>) {
            self.forward::<()>(sel!(cut:), |surrogate| unsafe { msg_send![surrogate, cut: sender] });
        }

        #[unsafe(method(copy:))]
        fn copy(&self, sender: Option<&AnyObject>) {
            self.forward::<()>(sel!(copy:), |surrogate| unsafe { msg_send![surrogate, copy: sender] });
        }

        #[unsafe(method(paste:))]
        fn paste(&self, sender: Option<&AnyObject>) {
            self.forward::<()>(sel!(paste:), |surrogate| unsafe { msg_send![surrogate, paste: sender] });
        }

        // TODO(hellohuanlin): should also support `select:`, which is not implemented by the surrogate yet.
        // See: https://github.com/flutter/flutter/issues/107578.
        #[unsafe(method(selectAll:))]
        fn select_all(&self, sender: Option<&AnyObject>) {
            self.forward::<()>(sel!(selectAll:), |surrogate| unsafe { msg_send![surrogate, selectAll: sender] });
        }

        #[unsafe(method(delete:))]
        fn delete(&self, sender: Option<&AnyObject>) {
            self.forward::<()>(sel!(delete:), |surrogate| unsafe { msg_send![surrogate, delete: sender] });
        }

        #[unsafe(method(canPerformAction:withSender:))]
        fn can_perform_action(&self, action: Sel, sender: Option<&AnyObject>) -> bool {
            self.forward(sel!(canPerformAction:withSender:), |surrogate| unsafe {
                msg_send![surrogate, canPerformAction: action, withSender: sender]
            })
            .unwrap_or(false)
        }
    }

    unsafe impl UITextInputTraits for TextInputNode {
        // Parallax's addition: VoiceOver reads a password field as secure entry, focused (GPUI's text input view says
        // so) or not (the inactive input).
        #[unsafe(method(isSecureTextEntry))]
        fn is_secure_text_entry(&self) -> bool {
            self.forward(sel!(isSecureTextEntry), |surrogate| unsafe { msg_send![surrogate, isSecureTextEntry] })
                .unwrap_or(false)
        }
    }

    // UIKeyInput overrides

    unsafe impl UIKeyInput for TextInputNode {
        #[unsafe(method(hasText))]
        fn has_text(&self) -> bool {
            self.forward(sel!(hasText), |surrogate| unsafe { msg_send![surrogate, hasText] })
                .unwrap_or(false)
        }

        #[unsafe(method(insertText:))]
        fn insert_text(&self, text: &NSString) {
            self.forward::<()>(sel!(insertText:), |surrogate| unsafe { msg_send![surrogate, insertText: text] });
        }

        #[unsafe(method(deleteBackward))]
        fn delete_backward(&self) {
            self.forward::<()>(sel!(deleteBackward), |surrogate| unsafe { msg_send![surrogate, deleteBackward] });
        }
    }

    // UITextInput overrides. A surrogate that lacks one of UIKit's optional methods gives UIKit's empty answer.

    unsafe impl UITextInput for TextInputNode {
        #[unsafe(method_id(textInRange:))]
        fn text_in_range(&self, range: Option<&AnyObject>) -> Option<Retained<NSString>> {
            self.forward(sel!(textInRange:), |surrogate| unsafe { msg_send![surrogate, textInRange: range] })
                .flatten()
        }

        #[unsafe(method(replaceRange:withText:))]
        fn replace_range(&self, range: &AnyObject, text: &NSString) {
            self.forward::<()>(sel!(replaceRange:withText:), |surrogate| unsafe {
                msg_send![surrogate, replaceRange: range, withText: text]
            });
        }

        #[unsafe(method(shouldChangeTextInRange:replacementText:))]
        fn should_change_text(&self, range: &AnyObject, text: &NSString) -> bool {
            self.forward(sel!(shouldChangeTextInRange:replacementText:), |surrogate| unsafe {
                msg_send![surrogate, shouldChangeTextInRange: range, replacementText: text]
            })
            .unwrap_or(true)
        }

        #[unsafe(method_id(selectedTextRange))]
        fn selected_text_range(&self) -> Option<Retained<AnyObject>> {
            self.forward(sel!(selectedTextRange), |surrogate| unsafe { msg_send![surrogate, selectedTextRange] })
                .flatten()
        }

        #[unsafe(method(setSelectedTextRange:))]
        fn set_selected_text_range(&self, range: Option<&AnyObject>) {
            self.forward::<()>(sel!(setSelectedTextRange:), |surrogate| unsafe {
                msg_send![surrogate, setSelectedTextRange: range]
            });
        }

        #[unsafe(method_id(markedTextRange))]
        fn marked_text_range(&self) -> Option<Retained<AnyObject>> {
            self.forward(sel!(markedTextRange), |surrogate| unsafe { msg_send![surrogate, markedTextRange] })
                .flatten()
        }

        #[unsafe(method_id(markedTextStyle))]
        fn marked_text_style(&self) -> Option<Retained<AnyObject>> {
            self.forward(sel!(markedTextStyle), |surrogate| unsafe { msg_send![surrogate, markedTextStyle] })
                .flatten()
        }

        #[unsafe(method(setMarkedTextStyle:))]
        fn set_marked_text_style(&self, style: Option<&AnyObject>) {
            self.forward::<()>(sel!(setMarkedTextStyle:), |surrogate| unsafe {
                msg_send![surrogate, setMarkedTextStyle: style]
            });
        }

        #[unsafe(method(setMarkedText:selectedRange:))]
        fn set_marked_text(&self, text: Option<&NSString>, selected_range: NSRange) {
            self.forward::<()>(sel!(setMarkedText:selectedRange:), |surrogate| unsafe {
                msg_send![surrogate, setMarkedText: text, selectedRange: selected_range]
            });
        }

        #[unsafe(method(unmarkText))]
        fn unmark_text(&self) {
            self.forward::<()>(sel!(unmarkText), |surrogate| unsafe { msg_send![surrogate, unmarkText] });
        }

        #[unsafe(method(selectionAffinity))]
        fn selection_affinity(&self) -> isize {
            self.forward(sel!(selectionAffinity), |surrogate| unsafe { msg_send![surrogate, selectionAffinity] })
                .unwrap_or(0) // UITextStorageDirectionForward
        }

        #[unsafe(method_id(beginningOfDocument))]
        fn beginning_of_document(&self) -> Option<Retained<AnyObject>> {
            self.forward(sel!(beginningOfDocument), |surrogate| unsafe {
                msg_send![surrogate, beginningOfDocument]
            })
            .flatten()
        }

        #[unsafe(method_id(endOfDocument))]
        fn end_of_document(&self) -> Option<Retained<AnyObject>> {
            self.forward(sel!(endOfDocument), |surrogate| unsafe { msg_send![surrogate, endOfDocument] })
                .flatten()
        }

        #[unsafe(method_id(inputDelegate))]
        fn input_delegate(&self) -> Option<Retained<AnyObject>> {
            self.forward(sel!(inputDelegate), |surrogate| unsafe { msg_send![surrogate, inputDelegate] })
                .flatten()
        }

        #[unsafe(method(setInputDelegate:))]
        fn set_input_delegate(&self, delegate: Option<&AnyObject>) {
            self.forward::<()>(sel!(setInputDelegate:), |surrogate| unsafe {
                msg_send![surrogate, setInputDelegate: delegate]
            });
        }

        #[unsafe(method_id(tokenizer))]
        fn tokenizer(&self) -> Option<Retained<AnyObject>> {
            self.forward(sel!(tokenizer), |surrogate| unsafe { msg_send![surrogate, tokenizer] })
                .flatten()
        }

        #[unsafe(method_id(textRangeFromPosition:toPosition:))]
        fn text_range(&self, from: &AnyObject, to: &AnyObject) -> Option<Retained<AnyObject>> {
            self.forward(sel!(textRangeFromPosition:toPosition:), |surrogate| unsafe {
                msg_send![surrogate, textRangeFromPosition: from, toPosition: to]
            })
            .flatten()
        }

        #[unsafe(method_id(positionFromPosition:offset:))]
        fn position_offset(&self, position: &AnyObject, offset: isize) -> Option<Retained<AnyObject>> {
            self.forward(sel!(positionFromPosition:offset:), |surrogate| unsafe {
                msg_send![surrogate, positionFromPosition: position, offset: offset]
            })
            .flatten()
        }

        #[unsafe(method_id(positionFromPosition:inDirection:offset:))]
        fn position_direction(
            &self,
            position: &AnyObject,
            direction: isize,
            offset: isize,
        ) -> Option<Retained<AnyObject>> {
            self.forward(sel!(positionFromPosition:inDirection:offset:), |surrogate| unsafe {
                msg_send![surrogate, positionFromPosition: position, inDirection: direction, offset: offset]
            })
            .flatten()
        }

        #[unsafe(method(comparePosition:toPosition:))]
        fn compare_position(&self, position: &AnyObject, other: &AnyObject) -> isize {
            self.forward(sel!(comparePosition:toPosition:), |surrogate| unsafe {
                msg_send![surrogate, comparePosition: position, toPosition: other]
            })
            .unwrap_or(0) // NSOrderedSame
        }

        #[unsafe(method(offsetFromPosition:toPosition:))]
        fn offset_from_position(&self, from: &AnyObject, to: &AnyObject) -> isize {
            self.forward(sel!(offsetFromPosition:toPosition:), |surrogate| unsafe {
                msg_send![surrogate, offsetFromPosition: from, toPosition: to]
            })
            .unwrap_or(0)
        }

        #[unsafe(method_id(positionWithinRange:farthestInDirection:))]
        fn farthest_position(&self, range: &AnyObject, direction: isize) -> Option<Retained<AnyObject>> {
            self.forward(sel!(positionWithinRange:farthestInDirection:), |surrogate| unsafe {
                msg_send![surrogate, positionWithinRange: range, farthestInDirection: direction]
            })
            .flatten()
        }

        #[unsafe(method_id(characterRangeByExtendingPosition:inDirection:))]
        fn extending_range(&self, position: &AnyObject, direction: isize) -> Option<Retained<AnyObject>> {
            self.forward(sel!(characterRangeByExtendingPosition:inDirection:), |surrogate| unsafe {
                msg_send![surrogate, characterRangeByExtendingPosition: position, inDirection: direction]
            })
            .flatten()
        }

        #[unsafe(method(baseWritingDirectionForPosition:inDirection:))]
        fn base_writing_direction(&self, position: &AnyObject, direction: isize) -> isize {
            self.forward(sel!(baseWritingDirectionForPosition:inDirection:), |surrogate| unsafe {
                msg_send![surrogate, baseWritingDirectionForPosition: position, inDirection: direction]
            })
            .unwrap_or(-1) // NSWritingDirectionNatural
        }

        #[unsafe(method(setBaseWritingDirection:forRange:))]
        fn set_base_writing_direction(&self, direction: isize, range: &AnyObject) {
            self.forward::<()>(sel!(setBaseWritingDirection:forRange:), |surrogate| unsafe {
                msg_send![surrogate, setBaseWritingDirection: direction, forRange: range]
            });
        }

        #[unsafe(method(firstRectForRange:))]
        fn first_rect(&self, range: &AnyObject) -> CGRect {
            self.forward(sel!(firstRectForRange:), |surrogate| unsafe {
                msg_send![surrogate, firstRectForRange: range]
            })
            .unwrap_or(CGRect::ZERO)
        }

        #[unsafe(method(caretRectForPosition:))]
        fn caret_rect(&self, position: &AnyObject) -> CGRect {
            self.forward(sel!(caretRectForPosition:), |surrogate| unsafe {
                msg_send![surrogate, caretRectForPosition: position]
            })
            .unwrap_or(CGRect::ZERO)
        }

        #[unsafe(method_id(closestPositionToPoint:))]
        fn closest_position(&self, point: CGPoint) -> Option<Retained<AnyObject>> {
            self.forward(sel!(closestPositionToPoint:), |surrogate| unsafe {
                msg_send![surrogate, closestPositionToPoint: point]
            })
            .flatten()
        }

        #[unsafe(method_id(closestPositionToPoint:withinRange:))]
        fn closest_position_within(&self, point: CGPoint, range: &AnyObject) -> Option<Retained<AnyObject>> {
            self.forward(sel!(closestPositionToPoint:withinRange:), |surrogate| unsafe {
                msg_send![surrogate, closestPositionToPoint: point, withinRange: range]
            })
            .flatten()
        }

        #[unsafe(method_id(selectionRectsForRange:))]
        fn selection_rects(&self, range: &AnyObject) -> Retained<NSArray<AnyObject>> {
            self.forward(sel!(selectionRectsForRange:), |surrogate| unsafe {
                msg_send![surrogate, selectionRectsForRange: range]
            })
            .flatten()
            .unwrap_or_default()
        }

        #[unsafe(method_id(characterRangeAtPoint:))]
        fn character_range_at_point(&self, point: CGPoint) -> Option<Retained<AnyObject>> {
            self.forward(sel!(characterRangeAtPoint:), |surrogate| unsafe {
                msg_send![surrogate, characterRangeAtPoint: point]
            })
            .flatten()
        }
    }
);

impl TextInputNode {
    /// A `TextInputNode` allocated as a `PlatformNode`, so `PlatformNode::new` sets its ivars and initializes it.
    pub(crate) fn alloc_node(mtm: MainThreadMarker) -> Allocated<PlatformNode> {
        let _ = mtm;
        // SAFETY: `alloc` on a class that descends from PlatformNode gives an object PlatformNode's ivars fit, on the
        // main thread (`mtm`); the subclass adds no ivars of its own.
        unsafe { msg_send![Self::class(), alloc] }
    }

    /// The UITextInput whose accessibility properties we present to UIKit as
    /// substitutes for the text field's properties.
    ///
    /// When the field is currently focused (i.e. it is being edited), we use
    /// GPUI's text input view. Otherwise, we use an `InactiveTextInput`.
    /// `None` once the adapter is gone (Flutter's dead bridge).
    fn text_input_surrogate(&self) -> Option<Retained<UIView>> {
        self.resolve_with_context(|node, _, context| {
            let embedded = &context.embedded;
            let active = node
                .is_focused()
                .then(|| {
                    embedded
                        .text_input_view
                        .borrow()
                        .as_ref()
                        .and_then(WeakId::load)
                })
                .flatten();
            active.unwrap_or_else(|| {
                embedded
                    .inactive_text_input
                    .set_field(node.value().as_deref(), node.role() == Role::PasswordInput);
                Retained::into_super(embedded.inactive_text_input.clone())
            })
        })
    }

    /// Sends one message to the surrogate when it answers `selector`; `None` when it does not (or is gone).
    fn forward<R>(&self, selector: Sel, send: impl FnOnce(&UIView) -> R) -> Option<R> {
        self.text_input_surrogate()
            .filter(|surrogate| surrogate.respondsToSelector(selector))
            .map(|surrogate| send(&surrogate))
    }
}
