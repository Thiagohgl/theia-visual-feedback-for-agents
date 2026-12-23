#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[cfg(feature = "demo")]
mod demo;
mod marks;
mod theme;
mod ui;
use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey, Modifiers},
};
use image::RgbaImage;
use marks::{Marks, Tool};
use rune::{AppSpec, Pixels, TextEdit, WindowHandle, WindowOptions, WindowSpec};
use std::{
    sync::{
        OnceLock,
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};
use theia_capture::Mic;
use theia_share::Point;

static WINDOW: OnceLock<WindowHandle> = OnceLock::new();
fn window() -> &'static WindowHandle {
    WINDOW.get().expect("native window")
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Ready,
    Recording,
    Review,
}
enum Event {
    Tick(Instant),
    Start(Result<Mic, String>),
    Frame(Result<RgbaImage, String>, u64, bool, Vec<f32>),
    Note(usize, Result<String, String>),
    Key(u32),
}
struct State {
    page: Page,
    points: Vec<Point>,
    selected: usize,
    editor: TextEdit,
    preview: Option<Pixels>,
    tool: Tool,
    marks: Marks,
    ink: Option<Pixels>,
    size: (u32, u32),
    backdrop: Option<Pixels>,
    mic: Option<Mic>,
    start_time: Instant,
    elapsed: u64,
    pending: usize,
    busy: bool,
    status: String,
    sender: Sender<Event>,
    receiver: Receiver<Event>,
    wake: rune::Waker,
    shortcuts: Option<GlobalHotKeyManager>,
    last_key: Option<(Code, Instant)>,
    keys: Vec<(HotKey, Code)>,
    typing: bool,
    worker_handle: Option<thread::JoinHandle<()>>,
    speech: Option<Sender<(usize, Vec<f32>)>>,
    audio: Vec<f32>,
    eye: Pixels,
}
fn pixels(img: RgbaImage) -> Pixels {
    Pixels::from_rgba(img.width(), img.height(), img.into_raw())
}
fn init() -> State {
    let (sender, receiver) = mpsc::channel();
    State {
        page: Page::Ready,
        points: vec![],
        selected: 0,
        editor: TextEdit::new(""),
        preview: None,
        tool: Tool::Pen,
        marks: Marks::default(),
        ink: None,
        size: (1440, 900),
        backdrop: None,
        mic: None,
        start_time: Instant::now(),
        elapsed: 0,
        pending: 0,
        busy: false,
        status: String::new(),
        sender,
        receiver,
        wake: std::sync::Arc::new(|| {}),
        shortcuts: None,
        last_key: None,
        keys: vec![],
        typing: false,
        worker_handle: None,
        speech: None,
        audio: vec![],
        eye: pixels(
            image::load_from_memory(include_bytes!("../desktop/identity/sight.png"))
                .unwrap()
                .into_rgba8(),
        ),
    }
}
fn setup(s: &mut State, wake: rune::Waker) {
    if std::env::args().any(|a| a == "--snap" || a == "--tree") {
        return;
    }
    s.wake = wake.clone();
    let tx = s.sender.clone();
    GlobalHotKeyEvent::set_event_handler(Some(move |ev: GlobalHotKeyEvent| {
        if ev.state == HotKeyState::Pressed {
            let _ = tx.send(Event::Key(ev.id));
            wake();
        }
    }));
    s.shortcuts = GlobalHotKeyManager::new().ok();
    s.bind();
    let (send, recv) = mpsc::channel::<(usize, Vec<f32>)>();
    s.speech = Some(send);
    let tx = s.sender.clone();
    let wake = s.wake.clone();
    s.worker_handle = Some(thread::spawn(move || {
        while let Ok((i, samples)) = recv.recv() {
            let result = theia_speech::transcribe(&samples);
            if tx.send(Event::Note(i, result)).is_err() {
                break;
            }
            wake();
        }
    }));
}
impl Drop for State {
    fn drop(&mut self) {
        self.mic.take();
        self.speech.take();
        if let Some(worker) = self.worker_handle.take() {
            let _ = worker.join();
        }
    }
}
fn modifiers() -> Modifiers {
    let mut m = Modifiers::SHIFT | Modifiers::CONTROL;
    if cfg!(target_os = "macos") {
        m |= Modifiers::SUPER
    }
    m
}
impl State {
    fn bind(&mut self) {
        use Code::*;
        let Some(manager) = &self.shortcuts else {
            self.status = "Global shortcuts unavailable.".into();
            return;
        };
        for (key, _) in self.keys.drain(..) {
            let _ = manager.unregister(key);
        }
        let mut codes = vec![KeyR];
        if self.page == Page::Recording {
            codes.extend([KeyN, KeyT]);
            if !self.typing {
                codes.extend([KeyA, KeyS, KeyD, KeyF, KeyG, Space, KeyP]);
            }
        }
        for code in codes {
            let key = HotKey::new(matches!(code, KeyR | KeyT | KeyN).then(modifiers), code);
            if manager.register(key).is_ok() {
                self.keys.push((key, code))
            } else {
                self.status = format!("Shortcut unavailable: {code:?}");
            }
        }
    }
    fn worker(&self, task: impl FnOnce() -> Event + Send + 'static) {
        let tx = self.sender.clone();
        let wake = self.wake.clone();
        thread::spawn(move || {
            let _ = tx.send(task());
            wake();
        });
    }
    fn start(&mut self) {
        if self.busy || self.pending > 0 || self.page == Page::Recording {
            return;
        }
        self.busy = true;
        self.status = if theia_speech::is_ready() {
            "Preparing recording…"
        } else {
            "Downloading the speech model…"
        }
        .into();
        self.worker(|| {
            Event::Start((|| {
                theia_speech::prepare()?;
                theia_capture::screen()?;
                let mic = Mic::start()?;
                theia_share::clear()?;
                Ok(mic)
            })())
        });
    }
    fn record(&mut self, mic: Mic) {
        self.points.clear();
        self.preview = None;
        self.editor = TextEdit::new("");
        self.audio.clear();
        self.mic = Some(mic);
        self.page = Page::Recording;
        self.start_time = Instant::now();
        self.elapsed = 0;
        self.status.clear();
        self.selected = 0;
        self.typing = false;
        self.bind();
        self.mode(Tool::Pen);
        window().place(
            rune::DisplayTarget::UnderPointer,
            rune::OverlayPlacement::FullScreen,
        );
        window().set_always_on_top(true);
        window().show();
        window().focus();
        let wake = self.wake.clone();
        let tx = self.sender.clone();
        let start = self.start_time;
        thread::spawn(move || {
            loop {
                thread::sleep(Duration::from_millis(250));
                if tx.send(Event::Tick(start)).is_err() {
                    break;
                }
                wake();
                if !ACTIVE.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
            }
        });
    }
    fn mode(&mut self, tool: Tool) {
        if tool == Tool::Pointer && !self.keys.iter().any(|(_, c)| *c == Code::KeyR) {
            self.status = "Pointer requires a working stop shortcut.".into();
            return;
        }
        match window().set_click_through(tool == Tool::Pointer) {
            Ok(()) => self.tool = tool,
            Err(e) => self.status = e,
        }
    }
    fn shortcut(&mut self, code: Code) {
        if self
            .last_key
            .is_some_and(|(key, time)| key == code && time.elapsed() < Duration::from_millis(150))
        {
            return;
        }
        self.last_key = Some((code, Instant::now()));
        self.command(code);
    }
    fn command(&mut self, c: Code) {
        use Code::*;
        if self.busy {
            return;
        }
        if self.page != Page::Recording {
            if c == KeyR {
                self.start()
            }
            return;
        }
        match c {
            KeyA => self.mode(Tool::Pointer),
            KeyS => self.mode(Tool::Pen),
            KeyD => self.mode(Tool::Arrow),
            KeyF => self.mode(Tool::Box),
            KeyT => {
                self.typing = !self.typing;
                self.bind();
                self.mode(if self.typing {
                    Tool::Pointer
                } else {
                    Tool::Pen
                });
            }
            KeyG => {
                self.marks.undo();
                self.repaint()
            }
            Space | KeyN => self.finish_point(false),
            KeyR | KeyP => self.finish_point(true),
            _ => {}
        }
    }
    fn repaint(&mut self) {
        self.ink = if self.marks.is_empty() {
            None
        } else {
            let mut img = RgbaImage::new(self.size.0, self.size.1);
            self.marks.paint(&mut img);
            Some(pixels(img))
        };
    }
    fn finish_point(&mut self, stop: bool) {
        if self.busy || self.page != Page::Recording {
            return;
        }
        self.busy = true;
        let end = self.start_time.elapsed().as_millis() as u64;
        let audio = self.mic.as_ref().unwrap().take();
        #[cfg(not(target_os = "macos"))]
        window().hide_now();
        self.worker(move || {
            #[cfg(not(target_os = "macos"))]
            thread::sleep(Duration::from_millis(120));
            let result = theia_capture::screen();
            #[cfg(not(target_os = "macos"))]
            window().show();
            Event::Frame(result, end, stop, audio)
        });
    }
    fn save_frame(&mut self, mut img: RgbaImage, end: u64, stop: bool) {
        if !self.marks.is_empty() {
            let mut layer = RgbaImage::new(self.size.0, self.size.1);
            self.marks.paint(&mut layer);
            let layer = image::imageops::resize(
                &layer,
                img.width(),
                img.height(),
                image::imageops::FilterType::Triangle,
            );
            image::imageops::overlay(&mut img, &layer, 0, 0);
        }
        self.ink = None;
        self.marks = Marks::default();
        let i = self.points.len();
        marks::badge(&mut img, i + 1);
        let start = self.points.last().map_or(0, |p| p.end);
        self.points.push(Point {
            start,
            end,
            note: String::new(),
            image: img,
        });
        self.pending += 1;
        let samples = std::mem::take(&mut self.audio);
        if self.speech.as_ref().unwrap().send((i, samples)).is_err() {
            self.pending -= 1;
            self.status = "Speech worker stopped. Enter notes manually.".into();
        }
        if stop {
            self.end_recording();
        }
    }
    fn end_recording(&mut self) {
        self.mic = None;
        ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
        self.audio.clear();
        self.ink = None;
        self.marks = Marks::default();
        if self.points.is_empty() {
            self.page = Page::Ready
        } else {
            self.page = Page::Review;
            self.select(0);
        }
        self.mode(Tool::Pen);
        self.bind();
        window().set_always_on_top(false);
        window().resize_instant(if self.page == Page::Ready {
            READY_SIZE
        } else {
            (1140., 740.)
        });
        window().center();
        window().focus();
    }
    fn select(&mut self, i: usize) {
        if self.page == Page::Review && self.pending == 0 && self.preview.is_some() {
            self.sync()
        }
        self.selected = i;
        self.editor = TextEdit::new(self.points[i].note.clone());
        self.preview = Some(pixels(self.points[i].image.clone()));
    }
    fn sync(&mut self) {
        self.points[self.selected].note = self.editor.text.clone();
    }
    fn share(&mut self, action: &str) {
        if self.pending > 0 || self.busy {
            return;
        }
        self.sync();
        self.status = theia_share::share(&self.points, action).unwrap_or_else(|e| e);
    }
}
static ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn poll(s: &mut State, _: f64, _: &mut rune::Tx) -> bool {
    let mut changed = false;
    while let Ok(event) = s.receiver.try_recv() {
        changed = true;
        match event {
            Event::Tick(t) => {
                if t == s.start_time && s.page == Page::Recording {
                    s.elapsed = t.elapsed().as_millis() as u64
                }
            }
            Event::Key(id) => {
                if let Some(&(_, code)) = s.keys.iter().find(|(k, _)| k.id() == id) {
                    s.shortcut(code)
                }
            }
            Event::Start(result) => {
                s.busy = false;
                match result {
                    Ok(mic) => {
                        ACTIVE.store(true, std::sync::atomic::Ordering::Relaxed);
                        s.record(mic)
                    }
                    Err(e) => s.status = e,
                }
            }
            Event::Frame(result, end, stop, audio) => {
                s.busy = false;
                s.audio.extend(audio);
                match result {
                    Ok(img) => s.save_frame(img, end, stop),
                    Err(e) => {
                        s.status = e;
                        if stop {
                            s.end_recording()
                        }
                    }
                }
            }
            Event::Note(i, result) => {
                s.pending -= 1;
                match result {
                    Ok(note) => {
                        s.points[i].note = note.clone();
                        if s.page == Page::Review && s.selected == i {
                            s.editor = TextEdit::new(note)
                        }
                    }
                    Err(e) => s.status = e,
                }
            }
        }
    }
    changed
}
const READY_SIZE: (f32, f32) = (460., 580.);
fn spec() -> AppSpec<State> {
    AppSpec {
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
        fonts: &[
            include_bytes!("../desktop/identity/fonts/IBMPlexSans.ttf"),
            include_bytes!("../desktop/identity/fonts/IBMPlexMono-Regular.ttf"),
            include_bytes!("../desktop/identity/fonts/CormorantGaramond.ttf"),
        ],
        families: ("IBM Plex Sans", "IBM Plex Mono"),
        #[cfg(feature = "demo")]
        scenes: demo::SCENES,
        ..AppSpec::new("Theia", (1440., 900.), init, ui::view)
    }
}
fn main() {
    if std::env::args().any(|a| a == "--setup") {
        theia_speech::prepare().expect("Speech setup failed");
        return;
    }
    if std::env::args().any(|a| a == "--snap" || a == "--tree") {
        rune::run(spec());
        return;
    }
    rune::run_windows(|_| {
        let mut options = WindowOptions::default();
        options.borderless = true;
        options.transparent = true;
        options.resizable = false;
        let mut app = spec();
        app.size = READY_SIZE;
        vec![
            WindowSpec::new("theia", app)
                .options(options)
                .on_created(|w| {
                    let _ = WINDOW.set(w);
                }),
        ]
    });
}

// Some hosts deliver focused shortcuts as ordinary key events instead of
// routing them through the desktop global shortcut service.
fn on_key(s: &mut State, event: &rune::KeyEvent, _: &mut rune::Tx) -> bool {
    use Code::*;
    let mods = event.mods;
    let code = if mods.ctrl && mods.shift && mods.cmd && !mods.alt {
        if event.is_command('r') {
            KeyR
        } else if event.is_command('n') {
            KeyN
        } else if event.is_command('t') {
            KeyT
        } else {
            return false;
        }
    } else if s.page == Page::Recording && !s.typing && !mods.cmd && !mods.ctrl && !mods.alt {
        let rune::Key::Text(t) = &event.key else {
            return false;
        };
        match t.to_ascii_lowercase().as_str() {
            "a" => KeyA,
            "s" => KeyS,
            "d" => KeyD,
            "f" => KeyF,
            "g" => KeyG,
            " " => Space,
            "p" => KeyP,
            _ => return false,
        }
    } else {
        return false;
    };
    s.shortcut(code);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captures_bind_audio_marks_and_notes_to_the_same_point() {
        let mut s = init();
        let (tx, rx) = mpsc::channel();
        s.speech = Some(tx);
        s.size = (120, 90);
        s.audio = vec![0.2, 0.3];
        s.marks.begin(Tool::Box, 40., 40.);
        s.marks.extend(80., 70.);
        s.save_frame(RgbaImage::new(120, 90), 1234, false);
        assert!(s.marks.is_empty());
        s.audio = vec![0.4];
        s.save_frame(RgbaImage::new(120, 90), 5678, false);
        assert_eq!(rx.try_recv().unwrap(), (0, vec![0.2, 0.3]));
        assert_eq!(rx.try_recv().unwrap(), (1, vec![0.4]));
        assert_eq!(s.points[0].end, s.points[1].start);
        assert_eq!(s.points[1].end, 5678);
        assert_ne!(s.points[0].image[(60, 40)], s.points[1].image[(60, 40)]);
        s.pending = 0;
        s.page = Page::Review;
        s.select(1);
        s.editor.replace_text("Use local time.");
        s.select(0);
        assert_eq!(s.points[1].note, "Use local time.");
        assert_eq!(s.editor.text, "");
    }

    #[test]
    fn duplicate_shortcut_delivery_only_undoes_one_mark() {
        let mut s = init();
        s.page = Page::Recording;
        s.size = (100, 100);
        for x in [20., 60.] {
            s.marks.begin(Tool::Pen, x, 20.);
        }
        s.shortcut(Code::KeyG);
        s.shortcut(Code::KeyG);
        assert!(!s.marks.is_empty());
        s.marks.undo();
        assert!(s.marks.is_empty());
    }
}
