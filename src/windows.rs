use crate::engine::*;
use std::{
    cell::RefCell,
    collections::HashSet,
    path::PathBuf,
    ptr::{null, null_mut},
};
use windows_reactor::*;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Dwm::*,
    System::{LibraryLoader::*, Threading::*},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

fn settings_path() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("WindowScout/settings-v2")
}
fn key_name(k: u16) -> String {
    unsafe {
        let mut buf = [0u16; 100];
        let n = GetKeyNameTextW(
            (MapVirtualKeyW(k.into(), 0) << 16) as i32,
            buf.as_mut_ptr(),
            100,
        );
        if n > 0 {
            String::from_utf16_lossy(&buf[..n as usize])
        } else {
            format!("Key {k}")
        }
    }
}
fn translate(key: u16, scan: u32, layout: isize) -> Edit {
    unsafe {
        match key {
            27 => Edit::Escape,
            13 => Edit::Return,
            8 => Edit::Back,
            38 => Edit::Up,
            40 | 9 => Edit::Down,
            _ => {
                let mut buf = [0; 8];
                let mut state = [0u8; 256];
                state[144] = 1;
                let n = ToUnicodeEx(
                    key.into(),
                    scan,
                    state.as_ptr(),
                    buf.as_mut_ptr(),
                    8,
                    4,
                    layout as _,
                );
                if n > 0 && buf[0] >= 32 {
                    Edit::Text(String::from_utf16_lossy(&buf[..n as usize]))
                } else {
                    Edit::Ignore
                }
            }
        }
    }
}
#[derive(Default)]
struct Input {
    keys: Keys,
    mods: HashSet<u16>,
    sender: Option<LocalSender<Event>>,
    layout: isize,
}
thread_local! {static INPUT:RefCell<Input>=RefCell::new(Input::default());}
impl Input {
    fn update(&mut self, k: u16, down: bool, scan: u32) -> bool {
        let modifier = matches!(k, 160..=165 | 91 | 92);
        if modifier {
            if down {
                self.mods.insert(k);
            } else {
                self.mods.remove(&k);
            }
        }
        let mut mask = 0;
        for k in &self.mods {
            mask |= match k {
                160 | 161 => SHIFT,
                162 | 163 => CTRL,
                164 | 165 => ALT,
                _ => META,
            }
        }
        if self.mods.contains(&164) && self.mods.contains(&165) {
            mask |= BOTH
        }
        let (consume, action) = if modifier {
            (false, self.keys.flags(mask))
        } else {
            let layout = self.layout;
            self.keys.key(k, down, mask, || translate(k, scan, layout))
        };
        if let Some(a) = action {
            if a == Action::Open {
                unsafe {
                    self.layout = GetKeyboardLayout(GetWindowThreadProcessId(
                        GetForegroundWindow(),
                        null_mut(),
                    )) as isize
                }
            }
            if let Some(s) = &self.sender {
                let _ = s.send(Event::Input(a));
            }
        }
        consume
    }
}
unsafe extern "system" fn hook(code: i32, msg: WPARAM, data: LPARAM) -> LRESULT {
    unsafe {
        if code >= 0 {
            let event = &*(data as *const KBDLLHOOKSTRUCT);
            let k = match event.vkCode {
                18 => {
                    if event.flags & 1 == 1 {
                        165
                    } else {
                        164
                    }
                }
                17 => {
                    if event.flags & 1 == 1 {
                        163
                    } else {
                        162
                    }
                }
                16 => {
                    if event.scanCode == 54 {
                        161
                    } else {
                        160
                    }
                }
                k => k as u16,
            };
            if INPUT.with(|v| {
                v.try_borrow_mut().is_ok_and(|mut i| {
                    i.update(
                        k,
                        matches!(msg as u32, WM_KEYDOWN | WM_SYSKEYDOWN),
                        event.scanCode,
                    )
                })
            }) {
                return 1;
            }
        }
        CallNextHookEx(null_mut(), code, msg, data)
    }
}
unsafe extern "system" fn enumerate(h: HWND, data: LPARAM) -> i32 {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        let style = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        if IsWindowVisible(h) == 0
            || pid == GetCurrentProcessId()
            || style & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0
            || (!GetWindow(h, GW_OWNER).is_null() && style & WS_EX_APPWINDOW == 0)
        {
            return 1;
        }
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(h, DWMWA_CLOAKED as _, (&mut cloaked as *mut u32).cast(), 4);
        if cloaked != 0 {
            return 1;
        }
        let mut buf = [0; 1024];
        let n = GetClassNameW(h, buf.as_mut_ptr(), 1024);
        if matches!(
            String::from_utf16_lossy(&buf[..n as usize]).as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd"
        ) {
            return 1;
        }
        let n = GetWindowTextW(h, buf.as_mut_ptr(), 1024);
        if n <= 0 {
            return 1;
        }
        let title = String::from_utf16_lossy(&buf[..n as usize]);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        let mut size = 1024;
        let mut app = String::new();
        if !process.is_null() {
            if QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut size) != 0 {
                app = String::from_utf16_lossy(&buf[..size as usize])
                    .rsplit('\\')
                    .next()
                    .unwrap_or("")
                    .trim_end_matches(".exe")
                    .to_string();
                if app.eq_ignore_ascii_case("explorer") {
                    app = "File Explorer".into()
                }
            }
            CloseHandle(process);
        }
        (*(data as *mut Vec<Target<isize>>)).push(Target {
            handle: h as isize,
            title,
            app,
            minimized: IsIconic(h) != 0,
        });
        1
    }
}
fn targets() -> Vec<Target<isize>> {
    let mut v = vec![];
    unsafe {
        EnumWindows(
            Some(enumerate),
            (&mut v as *mut Vec<Target<isize>>) as isize,
        );
    }
    v
}
fn focus(h: isize) {
    unsafe {
        let w = h as HWND;
        if IsWindow(w) == 0 {
            return;
        }
        if IsIconic(w) != 0 {
            ShowWindowAsync(w, SW_RESTORE);
        }
        SetForegroundWindow(w);
    }
}
struct Overlay;
impl Drop for Overlay {
    fn drop(&mut self) {
        // The native close button may dismiss the window before the user releases the shortcut.
        let _ = INPUT.try_with(|v| {
            if let Ok(mut i) = v.try_borrow_mut() {
                if i.keys.active || i.keys.recording {
                    i.keys.reset();
                    if let Some(s) = &i.sender {
                        let _ = s.send(Event::Input(Action::Cancel));
                    }
                }
            }
        });
    }
}
impl Component for Overlay {
    type Input = Panel;
    type Message = ();
    fn create(_: &Panel, _: &ComponentContext<Self>) -> Self {
        Self
    }
    fn view(&self, p: &Panel, c: &mut ViewContext<Self>) -> View {
        c.window_title("WindowScout");
        c.window_visuals(
            WindowVisuals::new()
                .theme(WindowTheme::Dark)
                .client_size(565., 145. + p.rows.len().max(1) as f64 * 62.)
                .minimizable(false)
                .maximizable(false)
                .always_on_top(true),
        );
        let mut parts: Vec<View> = vec![TextBlock::new().text(&p.query).font_size(23.).into()];
        if p.rows.is_empty() {
            parts.push(TextBlock::new().text("No matching windows").into())
        }
        for (title, app, selected) in &p.rows {
            let content = StackPanel::new().children((
                TextBlock::new().text(title).font_size(15.),
                TextBlock::new()
                    .text(app)
                    .font_size(12.)
                    .foreground(Color::rgb(192, 211, 241)),
            ));
            parts.push(
                Border::new()
                    .corner_radius(8.)
                    .padding(8.)
                    .background(if *selected {
                        Color::rgb(34, 77, 140)
                    } else {
                        Color::rgb(29, 39, 58)
                    })
                    .content(content)
                    .into(),
            );
        }
        parts.push(TextBlock::new().text(&p.footer).font_size(13.).into());
        Border::new()
            .background(Color::rgb(17, 25, 39))
            .padding(16.)
            .content(StackPanel::new().spacing(6.).children(parts))
            .into()
    }
}
#[derive(Clone)]
enum Event {
    Input(Action),
    Menu(Key),
}
struct Scout {
    settings: Settings,
    picker: Picker<isize>,
    panel: Option<Panel>,
    previous: isize,
    hook: isize,
}
impl Drop for Scout {
    fn drop(&mut self) {
        unsafe {
            UnhookWindowsHookEx(self.hook as _);
        }
    }
}
impl Application for Scout {
    type Input = ();
    type Message = Event;
    fn create(_: &(), c: &ApplicationContext<Self>) -> Self {
        let settings = Settings::load(&settings_path());
        INPUT.with(|v| {
            let mut i = v.borrow_mut();
            i.sender = Some(c.sender());
            i.keys.settings = settings.clone()
        });
        let h =
            unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), GetModuleHandleW(null()), 0) };
        assert!(!h.is_null(), "Could not attach keyboard shortcut");
        Self {
            settings,
            picker: Picker::new(vec![]),
            panel: None,
            previous: 0,
            hook: h as isize,
        }
    }
    fn update(&mut self, event: Event, c: &ApplicationContext<Self>) {
        match event {
            Event::Input(Action::Open) => {
                self.previous = unsafe { GetForegroundWindow() } as isize;
                self.picker = Picker::new(targets());
                self.panel = Some(self.picker.panel(self.settings.toggle));
                c.show_window("search");
            }
            Event::Input(Action::Edit(e)) => {
                self.picker.edit(e);
                self.panel = Some(self.picker.panel(self.settings.toggle));
            }
            Event::Input(a @ (Action::Commit | Action::Cancel)) => {
                let target = if a == Action::Commit {
                    self.picker.selected().copied().unwrap_or(self.previous)
                } else {
                    self.previous
                };
                focus(target);
                self.panel = None;
                self.picker = Picker::new(vec![]);
            }
            Event::Input(Action::Preview(b)) => self.panel = Some(preview(b, key_name)),
            Event::Menu(ref k) if k.as_str() == Some("record") => {
                INPUT.with(|v| v.borrow_mut().keys.record());
                self.panel = Some(preview(None, key_name));
                c.show_window("search");
            }
            other => {
                match other {
                    Event::Input(Action::Save(b)) => {
                        self.settings.custom = Some(b);
                        self.settings.use_custom = true
                    }
                    Event::Menu(k) => match k.as_str() {
                        Some("quit") => {
                            c.exit();
                            return;
                        }
                        Some("both") => self.settings.use_custom = false,
                        Some("custom") => self.settings.use_custom = true,
                        Some("toggle") => self.settings.toggle = true,
                        Some("hold") => self.settings.toggle = false,
                        _ => return,
                    },
                    _ => return,
                }
                self.panel = None;
                let _ = self.settings.save(&settings_path());
                INPUT.with(|v| {
                    let mut i = v.borrow_mut();
                    i.keys.reset();
                    i.keys.settings = self.settings.clone()
                });
            }
        }
    }
    fn view(&self, _: &(), c: &ApplicationViewContext<Self>) -> ApplicationView {
        let opt = |id: &str, text: &str, checked: bool| {
            MenuItem::item(id, format!("{}{}", if checked { "✓  " } else { "" }, text))
        };
        let mut items = vec![opt("both", "Both Alt keys", !self.settings.use_custom)];
        if let Some(b) = self.settings.custom {
            items.push(opt("custom", &b.label(key_name), self.settings.use_custom))
        }
        items.extend([
            MenuItem::item("record", "Record custom shortcut…"),
            MenuItem::separator("s1"),
            opt("hold", "Spring-loaded", !self.settings.toggle),
            opt("toggle", "Toggle", self.settings.toggle),
            MenuItem::separator("s2"),
            MenuItem::item("quit", "Quit WindowScout"),
        ]);
        let ico = std::env::current_exe()
            .unwrap()
            .with_file_name("WindowScout.ico");
        let icon = NotifyIcon::new(ico)
            .tooltip(format!(
                "WindowScout · {}",
                self.settings.binding().label(key_name)
            ))
            .menu(Menu::new(items, c.callback(Event::Menu)));
        let v = ApplicationView::new().notify_icon("tray", icon);
        if let Some(p) = &self.panel {
            v.window::<Overlay>("search", p.clone())
        } else {
            v
        }
    }
}
pub fn run() {
    let name: Vec<u16> = "Local\\WindowScoutRust\0".encode_utf16().collect();
    let _instance = unsafe {
        let h = CreateMutexW(null(), 0, name.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        h
    };
    if let Err(e) = App::run_application::<Scout>(()) {
        let s: Vec<u16> = format!("WindowScout: {e}\0").encode_utf16().collect();
        unsafe {
            MessageBoxW(null_mut(), s.as_ptr(), null(), MB_ICONERROR);
        }
    }
}
