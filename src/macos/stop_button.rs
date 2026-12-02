//! Explicit turn interruption control. The hover expands left without moving
//! the work caption or changing the row's height.
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained,
};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::cell::Cell;
#[derive(Default, Debug)]
pub(super) struct StopState {
    hovered: Cell<bool>,
    busy: Cell<bool>,
}
define_class!(
    // SAFETY: This native control and its hover state stay on the AppKit thread.
    #[unsafe(super(NSButton))]
    #[thread_kind=MainThreadOnly]
    #[ivars=StopState]
    #[derive(Debug)]
    pub(super) struct StopButton;
    unsafe impl NSObjectProtocol for StopButton {}
    impl StopButton {
        #[unsafe(method(resetCursorRects))]
        fn reset_cursors(&self) { if self.isEnabled() { self.addCursorRect_cursor(self.bounds(), &NSCursor::pointingHandCursor()); } }
        #[unsafe(method(drawRect:))]
        fn draw(&self,_dirty:NSRect) {
            let hover=self.ivars().hovered.get() && self.isEnabled();
            let busy=self.ivars().busy.get();
            let bounds=self.bounds();
            let path=NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(NSInsetRect(bounds,1.0,1.0),bounds.size.height/2.0,bounds.size.height/2.0);
            if hover { super::visual::hover_fill_color().setFill();path.fill(); }
            else { super::visual::appearance_color([140.0,126.0,163.0],[117.0,103.0,143.0],0.35).setStroke();path.setLineWidth(2.0);path.stroke(); }
            let color=if hover {super::visual::appearance_color([196.0,20.0,39.0],[255.0,70.0,88.0],1.0)}else{super::visual::appearance_color([178.0,50.0,60.0],[237.0,146.0,154.0],if busy {0.55}else{1.0})};
            color.setFill();
            NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(NSRect::new(NSPoint::new(bounds.size.width-18.0,10.0),NSSize::new(8.0,8.0)),1.0,1.0).fill();
            if hover || busy {
                let text=NSString::from_str(if busy {"Stopping…"}else{"Stop"});
                let value=NSMutableAttributedString::initWithString(NSMutableAttributedString::alloc(),&text);
                let range=NSRange::new(0,text.length());
                unsafe {
                    value.addAttribute_value_range(NSForegroundColorAttributeName,&color,range);
                    value.addAttribute_value_range(NSFontAttributeName,&NSFont::systemFontOfSize_weight(11.0,0.35),range);
                }
                value.drawAtPoint(NSPoint::new(10.0,7.0));
            }
        }
    }
);
impl StopButton {
    pub(super) fn new(mtm: MainThreadMarker, right: f64, busy: bool) -> Retained<Self> {
        let width = if busy { 92.0 } else { 28.0 };
        let this: Retained<Self> = unsafe {
            msg_send![super(Self::alloc(mtm).set_ivars(StopState{busy:Cell::new(busy),..Default::default()})),initWithFrame:NSRect::new(NSPoint::new(right-width,0.0),NSSize::new(width,28.0))]
        };
        this.setTitle(ns_string!(""));
        this.setBordered(false);
        this.setEnabled(!busy);
        this.setToolTip(Some(ns_string!("Interrupt current turn")));
        unsafe {
            let _: () =
                msg_send![&*this, setAccessibilityLabel: ns_string!("Interrupt current turn")];
        }
        this
    }
    pub(super) fn hover_at(&self, window_point: NSPoint) {
        let p = self.convertPoint_fromView(window_point, None);
        let b = self.bounds();
        let hovered = self.isEnabled()
            && p.x >= 0.0
            && p.y >= 0.0
            && p.x <= b.size.width
            && p.y <= b.size.height;
        if self.ivars().hovered.replace(hovered) != hovered {
            let frame = self.frame();
            let width = if hovered {
                66.0
            } else if self.ivars().busy.get() {
                92.0
            } else {
                28.0
            };
            self.setFrame(NSRect::new(
                NSPoint::new(frame.origin.x + frame.size.width - width, frame.origin.y),
                NSSize::new(width, frame.size.height),
            ));
            NSView::setNeedsDisplay(self, true);
            if let Some(window) = self.window() {
                window.invalidateCursorRectsForView(self);
            }
        }
    }
}
