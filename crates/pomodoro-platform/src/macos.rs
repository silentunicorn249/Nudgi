use std::{cell::OnceCell, ptr::NonNull, sync::mpsc::Sender};

use block2::RcBlock;
use objc2::{
    define_class, msg_send, rc::Retained, runtime::NSObject, sel, DefinedClass, MainThreadMarker,
    MainThreadOnly,
};
use objc2_app_kit::{
    NSWorkspace, NSWorkspaceDidWakeNotification, NSWorkspaceWillSleepNotification,
};
use objc2_core_graphics::{CGEventSource, CGEventSourceStateID, CGEventType};
use objc2_foundation::{
    NSDistributedNotificationCenter, NSNotification, NSNotificationCenter,
    NSNotificationSuspensionBehavior, NSOperationQueue, NSString,
};

use crate::Event;

thread_local! {
    static SESSION_OBSERVER: OnceCell<Retained<SessionObserver>> = const { OnceCell::new() };
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements. The selectors each accept one
    // NSNotification argument and return void, as required by the distributed center.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = Sender<Event>]
    struct SessionObserver;

    impl SessionObserver {
        #[unsafe(method(smartPomodoroScreenLocked:))]
        fn screen_locked(&self, _notification: &NSNotification) {
            let _ = self.ivars().send(Event::Locked);
        }

        #[unsafe(method(smartPomodoroScreenUnlocked:))]
        fn screen_unlocked(&self, _notification: &NSNotification) {
            let _ = self.ivars().send(Event::Unlocked);
        }
    }
);

impl SessionObserver {
    fn new(main_thread: MainThreadMarker, sender: Sender<Event>) -> Retained<Self> {
        let this = Self::alloc(main_thread).set_ivars(sender);
        // SAFETY: initialize the allocated object through NSObject's designated initializer.
        unsafe { msg_send![super(this), init] }
    }
}

pub(super) fn elapsed_seconds() -> u64 {
    extern "C" {
        fn clock_gettime_nsec_np(clock: libc::clockid_t) -> u64;
    }
    // SAFETY: CLOCK_MONOTONIC_RAW is a supported macOS clock. It advances during sleep.
    unsafe { clock_gettime_nsec_np(libc::CLOCK_MONOTONIC_RAW) / 1_000_000_000 }
}

pub(super) fn idle_seconds() -> Option<u64> {
    let elapsed = CGEventSource::seconds_since_last_event_type(
        CGEventSourceStateID::CombinedSessionState,
        CGEventType(u32::MAX), // Quartz's kCGAnyInputEventType.
    );
    (elapsed.is_finite() && (0.0..u64::MAX as f64).contains(&elapsed)).then_some(elapsed as u64)
}

fn startup() -> Result<auto_launch::AutoLaunch, String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    if !executable
        .ancestors()
        .any(|parent| parent.extension().and_then(|extension| extension.to_str()) == Some("app"))
    {
        return Err("Sign-in launch requires the packaged macOS app.".into());
    }
    let path = executable
        .to_str()
        .ok_or("The executable path cannot be registered for sign-in launch.")?;
    auto_launch::AutoLaunchBuilder::new()
        .set_app_name("SmartPomodoro")
        .set_app_path(path)
        .set_macos_launch_mode(auto_launch::MacOSLaunchMode::LaunchAgent)
        .set_args(&["--background"])
        .build()
        .map_err(|error| error.to_string())
}

pub(super) fn autostart_enabled() -> Result<bool, String> {
    startup()?.is_enabled().map_err(|error| error.to_string())
}

pub(super) fn set_autostart(enabled: bool) -> Result<(), String> {
    let startup = startup()?;
    if enabled {
        startup.enable()
    } else {
        startup.disable()
    }
    .map_err(|error| error.to_string())
}

pub(super) fn listen(sender: Sender<Event>) -> Result<(), String> {
    let main_thread =
        MainThreadMarker::new().ok_or("Register macOS activity observers on the main thread.")?;
    if SESSION_OBSERVER.with(|observer| observer.get().is_some()) {
        return Err("macOS activity observers are already registered.".into());
    }
    let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
    // SAFETY: AppKit provides constant notification names for the process lifetime.
    unsafe {
        observe(
            &workspace,
            NSWorkspaceWillSleepNotification,
            Event::Suspended,
            &sender,
        );
        observe(
            &workspace,
            NSWorkspaceDidWakeNotification,
            Event::Resumed,
            &sender,
        );
    }
    // Apple treats these notifications as implementation details. An absent notification
    // leaves the timer operating with idle timing and its elapsed-time reminder.
    let distributed = NSDistributedNotificationCenter::defaultCenter();
    let observer = SessionObserver::new(main_thread, sender);
    // SAFETY: the selectors are defined on this observer with the required signature.
    // Distributed notifications are delivered on the main thread. Keep the observer alive.
    unsafe {
        distributed.addObserver_selector_name_object_suspensionBehavior(
            &observer,
            sel!(smartPomodoroScreenLocked:),
            Some(&NSString::from_str("com.apple.screenIsLocked")),
            None,
            NSNotificationSuspensionBehavior::DeliverImmediately,
        );
        distributed.addObserver_selector_name_object_suspensionBehavior(
            &observer,
            sel!(smartPomodoroScreenUnlocked:),
            Some(&NSString::from_str("com.apple.screenIsUnlocked")),
            None,
            NSNotificationSuspensionBehavior::DeliverImmediately,
        );
    }
    SESSION_OBSERVER.with(|slot| {
        let _ = slot.set(observer);
    });
    Ok(())
}

fn observe(center: &NSNotificationCenter, name: &NSString, event: Event, sender: &Sender<Event>) {
    let sender = sender.clone();
    let block = RcBlock::new(move |_: NonNull<NSNotification>| {
        let _ = sender.send(event);
    });
    let queue = NSOperationQueue::mainQueue();
    // SAFETY: the block captures only Send + Sync values, and AppKit runs it on the
    // main queue. The center keeps its own reference for the process lifetime.
    unsafe {
        center.addObserverForName_object_queue_usingBlock(Some(name), None, Some(&queue), &block);
    }
}
