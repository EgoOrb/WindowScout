use crate::engine::*;
use accessibility_sys::*;
use core_foundation::{
    array::CFArray,
    base::{CFType, TCFType},
    boolean::CFBoolean,
    dictionary::CFDictionary,
    string::CFString,
};
use dispatch2::DispatchQueue;
use objc2::{MainThreadOnly, define_class, msg_send, rc::Retained, sel};
use objc2_app_kit::*;
use objc2_foundation::{
    MainThreadMarker, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, NSTimer,
};
use std::{
    cell::RefCell,
    ffi::c_void,
    path::PathBuf,
    ptr::{null, null_mut},
};

type Ptr = *mut c_void;
#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn CGEventTapCreate(
        place: u32,
        order: u32,
        options: u32,
        mask: u64,
        callback: unsafe extern "C" fn(Ptr, u32, Ptr, Ptr) -> Ptr,
        context: Ptr,
    ) -> Ptr;
    fn CGEventTapEnable(tap: Ptr, enable: bool);
    fn CGEventGetFlags(event: Ptr) -> u64;
    fn CGEventGetIntegerValueField(event: Ptr, field: u32) -> i64;
    fn CFMachPortCreateRunLoopSource(allocator: Ptr, port: Ptr, order: isize) -> Ptr;
    fn CFRunLoopGetMain() -> Ptr;
    fn CFRunLoopAddSource(loop_: Ptr, source: Ptr, mode: Ptr);
    static kCFRunLoopCommonModes: Ptr;
    fn CFRelease(value: Ptr);
}
#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn TISCopyCurrentKeyboardLayoutInputSource() -> Ptr;
    fn TISGetInputSourceProperty(source: Ptr, key: Ptr) -> Ptr;
    static kTISPropertyUnicodeKeyLayoutData: Ptr;
    fn CFDataGetBytePtr(data: Ptr) -> *const u8;
    fn LMGetKbdType() -> u8;
    fn UCKeyTranslate(
        layout: *const u8,
        code: u16,
        action: u16,
        modifiers: u32,
        keyboard: u32,
        options: u32,
        state: *mut u32,
        max: usize,
        len: *mut usize,
        chars: *mut u16,
    ) -> i32;
}
fn key_text(k: u16) -> String {
    unsafe {
        let src = TISCopyCurrentKeyboardLayoutInputSource();
        if src.is_null() {
            return String::new();
        }
        let data = TISGetInputSourceProperty(src, kTISPropertyUnicodeKeyLayoutData);
        let mut buf = [0; 8];
        let mut len = 0;
        if !data.is_null()
            && UCKeyTranslate(
                CFDataGetBytePtr(data),
                k,
                0,
                0,
                LMGetKbdType() as u32,
                1,
                &mut 0,
                8,
                &mut len,
                buf.as_mut_ptr(),
            ) != 0
        {
            len = 0
        }
        CFRelease(src);
        String::from_utf16_lossy(&buf[..len])
            .chars()
            .filter(|&c| !c.is_control() && !('\u{f700}'..='\u{f8ff}').contains(&c))
            .collect()
    }
}
fn key_name(k: u16) -> String {
    match k {
        49 => "Space".into(),
        36 => "Return".into(),
        53 => "Esc".into(),
        48 => "Tab".into(),
        51 => "Delete".into(),
        123 => "←".into(),
        124 => "→".into(),
        125 => "↓".into(),
        126 => "↑".into(),
        _ => {
            if let Some(n) = [
                122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111, 105, 107, 113, 106, 64, 79,
                80, 90,
            ]
            .iter()
            .position(|&c| c == k)
            {
                return format!("F{}", n + 1);
            }
            let s = key_text(k);
            if s.is_empty() {
                format!("Key {k}")
            } else {
                s.to_uppercase()
            }
        }
    }
}
fn edit(k: u16) -> Edit {
    match k {
        53 => Edit::Escape,
        36 | 76 => Edit::Return,
        51 => Edit::Back,
        126 => Edit::Up,
        125 | 48 => Edit::Down,
        _ => {
            let t = key_text(k);
            if t.is_empty() {
                Edit::Ignore
            } else {
                Edit::Text(t)
            }
        }
    }
}
fn path() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap())
        .join("Library/Application Support/WindowScout/settings-v2")
}

struct Handle {
    pid: i32,
    element: CFType,
}
// The worker transfers exclusive ownership of a retained AXUIElement to the main queue.
unsafe impl Send for Handle {}
fn attr(e: AXUIElementRef, key: &str) -> Option<CFType> {
    unsafe {
        let mut v = null();
        let name = CFString::new(key);
        if AXUIElementCopyAttributeValue(e, name.as_concrete_TypeRef(), &mut v) != 0 || v.is_null()
        {
            None
        } else {
            Some(CFType::wrap_under_create_rule(v))
        }
    }
}
fn targets(apps: Vec<(i32, String)>) -> Vec<Target<Handle>> {
    unsafe {
        let mut out = vec![];
        for (pid, name) in apps {
            let ax = AXUIElementCreateApplication(pid);
            if ax.is_null() {
                continue;
            }
            let _keep = CFType::wrap_under_create_rule(ax.cast());
            AXUIElementSetMessagingTimeout(ax, 0.18);
            let Some(wins) = attr(ax, "AXWindows").and_then(|a| a.downcast_into::<CFArray>())
            else {
                continue;
            };
            for item in wins.iter() {
                let w = (*item) as AXUIElementRef;
                if w.is_null() {
                    continue;
                }
                AXUIElementSetMessagingTimeout(w, 0.15);
                let string = |key| {
                    attr(w, key)
                        .and_then(|a| a.downcast_into::<CFString>())
                        .map(|s| s.to_string())
                        .unwrap_or_default()
                };
                if matches!(
                    string("AXSubrole").as_str(),
                    "AXFloatingWindow" | "AXSystemFloatingWindow"
                ) {
                    continue;
                }
                let mut title = string("AXTitle");
                if title.is_empty() {
                    title = name.clone()
                }
                let minimized = attr(w, "AXMinimized")
                    .and_then(|a| a.downcast_into::<CFBoolean>())
                    .is_some_and(bool::from);
                out.push(Target {
                    handle: Handle {
                        pid,
                        element: CFType::wrap_under_get_rule(*item),
                    },
                    app: name.clone(),
                    title,
                    minimized,
                })
            }
        }
        out
    }
}
fn focus(h: &Handle) {
    unsafe {
        let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(h.pid) else {
            return;
        };
        let w = h.element.as_CFTypeRef() as AXUIElementRef;
        if app.isHidden() {
            app.unhide();
        }
        let set = |name: &str, value: bool| {
            AXUIElementSetAttributeValue(
                w,
                CFString::new(name).as_concrete_TypeRef(),
                CFBoolean::from(value).as_CFTypeRef(),
            )
        };
        set("AXMinimized", false);
        set("AXMain", true);
        let raise = || AXUIElementPerformAction(w, CFString::new("AXRaise").as_concrete_TypeRef());
        raise();
        if objc2::available!(macos = 14.0) {
            NSApplication::sharedApplication(MainThreadMarker::new().unwrap())
                .yieldActivationToApplication(&app);
        }
        app.activateWithOptions(NSApplicationActivationOptions::from_bits_retain(2));
        raise();
    }
}
thread_local! {
 static KEYS:RefCell<Keys>=RefCell::new(Keys::default());
 static UI:RefCell<Option<Ui>>=const{RefCell::new(None)};
 static TAP:std::cell::Cell<Ptr>=const{std::cell::Cell::new(null_mut())};
}
fn ui(f: impl FnOnce(&mut Ui)) {
    UI.with(|u| {
        if let Some(u) = u.borrow_mut().as_mut() {
            f(u)
        }
    })
}
unsafe extern "C" fn event(_: Ptr, t: u32, e: Ptr, _: Ptr) -> Ptr {
    unsafe {
        if t >= 0xfffffffe {
            KEYS.with(|v| v.borrow_mut().reset());
            TAP.with(|p| CGEventTapEnable(p.get(), true));
            DispatchQueue::main().exec_async(|| ui(|u| u.close()));
            return e;
        }
        let f = CGEventGetFlags(e);
        let mut m = 0;
        for (bit, mask) in [
            (CTRL, 1 << 18),
            (ALT, 1 << 19),
            (SHIFT, 1 << 17),
            (META, 1 << 20),
            (BOTH, 0x60),
        ] {
            if f & mask == mask {
                m |= bit
            }
        }
        let (eat, a) = KEYS.with(|v| {
            let mut keys = v.borrow_mut();
            if t == 12 {
                (false, keys.flags(m))
            } else {
                let k = CGEventGetIntegerValueField(e, 9) as u16;
                keys.key(k, t == 10, m, || edit(k))
            }
        });
        if let Some(a) = a {
            DispatchQueue::main().exec_async(move || ui(|u| u.input(a)))
        }
        if eat { null_mut() } else { e }
    }
}
fn enable() -> bool {
    unsafe {
        if !AXIsProcessTrusted() {
            return false;
        }
        TAP.with(|tap| {
            if !tap.get().is_null() {
                return true;
            }
            let port = CGEventTapCreate(
                1,
                0,
                0,
                (1 << 10) | (1 << 11) | (1 << 12),
                event,
                null_mut(),
            );
            if port.is_null() {
                return false;
            }
            let source = CFMachPortCreateRunLoopSource(null_mut(), port, 0);
            if source.is_null() {
                CFRelease(port);
                return false;
            }
            CFRunLoopAddSource(CFRunLoopGetMain(), source, kCFRunLoopCommonModes);
            CFRelease(source);
            tap.set(port);
            CGEventTapEnable(port, true);
            true
        })
    }
}
fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}
fn string(s: &str) -> Retained<NSString> {
    NSString::from_str(s)
}
fn draw(panel: &NSPanel, p: Panel, mt: MainThreadMarker) {
    let Some(screen) = NSScreen::mainScreen(mt) else {
        return;
    };
    let area = screen.visibleFrame();
    let width = 580.;
    let height = 106. + 56. * p.rows.len().max(1) as f64;
    let top = (area.origin.y + area.size.height * 0.73).max(area.origin.y + height);
    panel.setFrame_display(
        rect(
            area.origin.x + (area.size.width - width) / 2.,
            top - height,
            width,
            height,
        ),
        true,
    );
    let view = NSView::initWithFrame(NSView::alloc(mt), rect(0., 0., width, height));
    let label = |text: &str, x: f64, y: f64, w: f64, h: f64, size: f64, color: &NSColor| {
        let field = NSTextField::labelWithString(&string(text), mt);
        field.setFrame(rect(x, height - y - h, w, h));
        field.setFont(Some(&NSFont::systemFontOfSize(size)));
        field.setTextColor(Some(color));
        view.addSubview(&field);
    };
    label(&p.query, 22., 15., 538., 35., 24., &NSColor::labelColor());
    if p.rows.is_empty() {
        label(
            "No matching windows",
            24.,
            75.,
            500.,
            26.,
            16.,
            &NSColor::secondaryLabelColor(),
        );
    }
    for (i, (title, app, on)) in p.rows.iter().enumerate() {
        let y = 58. + i as f64 * 56.;
        if *on {
            let bg = NSTextField::labelWithString(&string(""), mt);
            bg.setFrame(rect(12., height - y - 52., 556., 52.));
            bg.setDrawsBackground(true);
            bg.setBackgroundColor(Some(&NSColor::controlAccentColor()));
            view.addSubview(&bg);
        }
        let fg = if *on {
            NSColor::whiteColor()
        } else {
            NSColor::labelColor()
        };
        let dim = if *on {
            NSColor::whiteColor()
        } else {
            NSColor::secondaryLabelColor()
        };
        label(title, 26., y + 5., 525., 22., 16., &fg);
        label(app, 26., y + 28., 525., 20., 13., &dim);
    }
    label(
        &p.footer,
        22.,
        height - 30.,
        536.,
        23.,
        13.,
        &NSColor::secondaryLabelColor(),
    );
    panel.setContentView(Some(&view));
    panel.orderFrontRegardless();
}
struct Ui {
    mt: MainThreadMarker,
    settings: Settings,
    panel: Retained<NSPanel>,
    status: Retained<NSStatusItem>,
    items: Vec<Retained<NSMenuItem>>,
    picker: Picker<Handle>,
    generation: u64,
    waiting: bool,
    queued: Vec<Edit>,
    pending: Option<std::time::Instant>,
    ready: bool,
}
impl Ui {
    fn refresh(&self) {
        let b = self.settings.binding();
        let hint = if self.ready {
            format!(
                "{} {} to search",
                if self.settings.toggle { "Tap" } else { "Hold" },
                b.label(key_name)
            )
        } else {
            "Accessibility permission needed".into()
        };
        self.items[0].setTitle(&string(&hint));
        self.items[1].setState((!self.settings.use_custom) as isize);
        self.items[2].setHidden(self.settings.custom.is_none());
        if let Some(custom) = self.settings.custom {
            self.items[2].setTitle(&string(&custom.label(key_name)))
        }
        self.items[2].setState(self.settings.use_custom as isize);
        self.items[3].setEnabled(self.ready);
        self.items[4].setState((!self.settings.toggle) as isize);
        self.items[5].setState(self.settings.toggle as isize);
        if let Some(button) = self.status.button(self.mt) {
            button.setToolTip(Some(&string(&hint)))
        }
    }
    fn close(&mut self) {
        self.panel.orderOut(None);
        self.generation += 1;
        self.waiting = false;
        self.pending = None;
        self.queued.clear();
        self.picker = Picker::new(vec![]);
    }
    fn save(&self) {
        KEYS.with(|v| {
            let mut k = v.borrow_mut();
            k.reset();
            k.settings = self.settings.clone();
        });
        if let Err(e) = self.settings.save(&path()) {
            eprintln!("Settings: {e}")
        }
        self.refresh()
    }
    fn choose(&mut self, n: isize) {
        self.close();
        KEYS.with(|v| v.borrow_mut().reset());
        match n {
            1 => self.settings.use_custom = false,
            2 => self.settings.use_custom = true,
            3 => {
                KEYS.with(|v| v.borrow_mut().record());
                draw(&self.panel, preview(None, key_name), self.mt);
                return;
            }
            4 | 5 => self.settings.toggle = n == 5,
            6 => {
                let _=std::process::Command::new("open").arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility").spawn();
                return;
            }
            7 => {
                NSApplication::sharedApplication(self.mt).terminate(None);
                return;
            }
            _ => return,
        }
        self.save()
    }
    fn commit(&mut self) {
        self.panel.orderOut(None);
        if let Some(h) = self.picker.selected() {
            focus(h)
        }
        self.close()
    }
    fn show(&self) {
        draw(
            &self.panel,
            self.picker.panel(self.settings.toggle),
            self.mt,
        )
    }
    fn input(&mut self, a: Action) {
        match a {
            Action::Open => {
                self.close();
                self.waiting = true;
                let gen_id = self.generation;
                let space = NSWorkspace::sharedWorkspace();
                let front = space.frontmostApplication().map(|a| a.processIdentifier());
                let mut apps: Vec<_> = space
                    .runningApplications()
                    .iter()
                    .filter(|a| a.activationPolicy() == NSApplicationActivationPolicy::Regular)
                    .map(|a| {
                        (
                            a.processIdentifier(),
                            a.localizedName().map(|s| s.to_string()).unwrap_or_default(),
                        )
                    })
                    .collect();
                apps.sort_by_key(|a| Some(a.0) != front);
                draw(
                    &self.panel,
                    Panel {
                        query: "Find a window".into(),
                        footer: "Looking for windows…".into(),
                        rows: vec![("Searching…".into(), "".into(), false)],
                    },
                    self.mt,
                );
                std::thread::spawn(move || {
                    let windows = targets(apps);
                    DispatchQueue::main().exec_async(move || {
                        ui(move |u| {
                            if u.generation != gen_id {
                                return;
                            }
                            u.waiting = false;
                            u.picker = Picker::new(windows);
                            for e in u.queued.drain(..) {
                                u.picker.edit(e)
                            }
                            if let Some(t) = u.pending {
                                if t.elapsed().as_secs() < 1 {
                                    u.commit()
                                } else {
                                    u.close()
                                }
                            } else {
                                u.show()
                            }
                        })
                    });
                });
            }
            Action::Edit(e) => {
                if self.waiting {
                    self.queued.push(e.clone())
                }
                self.picker.edit(e);
                self.show()
            }
            Action::Commit => {
                if !self.waiting {
                    self.commit()
                } else if self.queued.is_empty() {
                    self.close()
                } else {
                    self.panel.orderOut(None);
                    self.pending = Some(std::time::Instant::now())
                }
            }
            Action::Cancel => self.close(),
            Action::Preview(b) => draw(&self.panel, preview(b, key_name), self.mt),
            Action::Save(b) => {
                self.close();
                self.settings.custom = Some(b);
                self.settings.use_custom = true;
                self.save()
            }
        }
    }
}
define_class!(
 #[unsafe(super=NSObject)]
 #[thread_kind=MainThreadOnly]
 struct Controller;
 unsafe impl NSObjectProtocol for Controller {}
 impl Controller{
 #[unsafe(method(choose:))]
 fn choose(&self,item:&NSMenuItem){let n=item.tag();DispatchQueue::main().exec_async(move||ui(|u|u.choose(n)));}
 #[unsafe(method(check:))]
 fn check(&self,_:&NSTimer){ui(|u|{let ok=enable();if ok!=u.ready{u.ready=ok;u.close();KEYS.with(|v|v.borrow_mut().reset());u.refresh()}});}
 }
);
pub fn run() {
    let mt = MainThreadMarker::new().unwrap();
    let app = NSApplication::sharedApplication(mt);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let controller: Retained<Controller> = unsafe { msg_send![Controller::alloc(mt), init] };
    let status = NSStatusBar::systemStatusBar().statusItemWithLength(-1.);
    if let Some(button) = status.button(mt) {
        if let Some(img) = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            &string("macwindow"),
            Some(&string("WindowScout")),
        ) {
            button.setImage(Some(&img))
        } else {
            button.setTitle(&string("WS"))
        }
    }
    let menu = NSMenu::new(mt);
    menu.setAutoenablesItems(false);
    let prefs = NSMenu::new(mt);
    prefs.setAutoenablesItems(false);
    let mut items = vec![];
    for (idx, title) in [
        "WindowScout",
        "Both Option Keys",
        "Custom",
        "Record Custom Shortcut…",
        "Spring-Loaded",
        "Toggle",
        "Open Accessibility Settings…",
        "Quit WindowScout",
    ]
    .iter()
    .enumerate()
    {
        let parent = if (1..=5).contains(&idx) {
            &prefs
        } else {
            &menu
        };
        if idx == 1 {
            let root = NSMenuItem::new(mt);
            root.setTitle(&string("Settings"));
            root.setSubmenu(Some(&prefs));
            menu.addItem(&root)
        }
        if idx == 4 || idx == 7 {
            parent.addItem(&NSMenuItem::separatorItem(mt))
        }
        let item = NSMenuItem::new(mt);
        item.setTitle(&string(title));
        item.setTag(idx as isize);
        item.setEnabled(idx != 0);
        unsafe {
            item.setTarget(Some(&controller));
            item.setAction(Some(sel!(choose:)));
        }
        parent.addItem(&item);
        items.push(item);
    }
    status.setMenu(Some(&menu));
    let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(mt),
        rect(0., 0., 580., 180.),
        NSWindowStyleMask::NonactivatingPanel,
        NSBackingStoreType::Buffered,
        false,
    );
    panel.setLevel(101);
    panel.setHidesOnDeactivate(false);
    panel.setIgnoresMouseEvents(true);
    panel.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::Transient,
    );
    let settings = Settings::load(&path());
    KEYS.with(|v| v.borrow_mut().settings = settings.clone());
    if std::env::args().any(|a| a == "--smoke-test") {
        draw(&panel, preview(None, key_name), mt);
        panel.orderOut(None);
        return;
    }
    let u = Ui {
        mt,
        settings,
        panel,
        status,
        items,
        picker: Picker::new(vec![]),
        generation: 0,
        waiting: false,
        queued: vec![],
        pending: None,
        ready: enable(),
    };
    u.refresh();
    UI.with(|v| *v.borrow_mut() = Some(u));
    unsafe {
        if !AXIsProcessTrusted() {
            let key = CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt);
            let opts = CFDictionary::from_CFType_pairs(&[(key, CFBoolean::from(true))]);
            AXIsProcessTrustedWithOptions(opts.as_concrete_TypeRef());
        }
        let _timer = NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
            1.,
            &controller,
            sel!(check:),
            None,
            true,
        );
        app.run()
    }
}
