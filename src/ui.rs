use super::*;
use rune::{
    Color, Cursor, Cx, El, Family, Phase, SurfaceFit, TextStyle, col, el, row, text, text_input,
};
use theme::*;
fn c(value: &str) -> Color {
    rune::hex(value).unwrap()
}
fn label(value: impl Into<String>, size: f32, color: &str) -> El {
    text(value.into())
        .font(TextStyle::new(size, 500.))
        .color(c(color))
}
fn title(value: &str, size: f32) -> El {
    text(value.to_owned())
        .font(TextStyle::new(size, 600.).family(Family::Named("Cormorant Garamond")))
        .color(c(INK))
}
fn button(name: &'static str, primary: bool, action: impl Fn(&mut State) + 'static) -> El {
    el().role("button")
        .label(name)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .center()
        .px(16.)
        .h(CONTROL_HEIGHT)
        .radius(11.)
        .fill(c(if primary { ACCENT } else { PANEL }))
        .border(1., c(if primary { ACCENT } else { LINE }))
        .hover(c(if primary { MUTED } else { SOFT }))
        .child(label(name, BODY_SIZE, if primary { PANEL } else { INK }))
        .on_press(action)
}
fn clock(ms: u64) -> String {
    format!("{:02}:{:02}", ms / 60000, ms / 1000 % 60)
}
static POINTER: rune::Icon = rune::Icon {
    name: "theia-pointer",
    view: 24.,
    body: r#"<path d="M4 3l15 10-7 1-3 7z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static PEN: rune::Icon = rune::Icon {
    name: "theia-pen",
    view: 24.,
    body: r#"<path d="M4 16L16 4l4 4L8 20H4z M14 6l4 4" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static ARROW: rune::Icon = rune::Icon {
    name: "theia-arrow",
    view: 24.,
    body: r#"<path d="M4 20L20 4 M7 4h13v13" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static RECTANGLE: rune::Icon = rune::Icon {
    name: "theia-rectangle",
    view: 24.,
    body: r#"<path d="M3 5h18v14H3z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static UNDO: rune::Icon = rune::Icon {
    name: "theia-undo",
    view: 24.,
    body: r#"<path d="M9 5l-6 6 6 6M4 11h10q6 0 6 6v2" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static KEYBOARD: rune::Icon = rune::Icon {
    name: "theia-keyboard",
    view: 24.,
    body: r#"<path d="M2 5h20v14H2z M6 10h1m4 0h1m4 0h1M8 14h8" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static CLOSE: rune::Icon = rune::Icon {
    name: "theia-close",
    view: 24.,
    body: r#"<path d="M6 6L18 18 M6 18L18 6" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
fn tool_button(
    name: &'static str,
    glyph: &'static rune::Icon,
    key: Code,
    shortcut: &str,
    active: bool,
) -> El {
    let color = if active { PANEL } else { INK };
    let mut b = row()
        .role("button")
        .label(name)
        .focusable(true)
        .cursor(Cursor::Pointer)
        .center()
        .gap(7.)
        .h(CONTROL_HEIGHT)
        .px(11.)
        .radius(11.)
        .fill(c(if active { ACCENT } else { PANEL }))
        .border(1., c(if active { ACCENT } else { LINE }))
        .hover(c(if active { MUTED } else { SOFT }))
        .child(rune::icon(glyph, 22.).color(c(color)))
        .on_press(move |s: &mut State| s.command(key));
    if !shortcut.is_empty() {
        b = b.child(
            text(shortcut.to_owned())
                .font(TextStyle::new(12., 500.).family(Family::Mono))
                .color(c(color)),
        );
    }
    b
}
fn close() -> El {
    el().role("button")
        .label("Close")
        .size(32., 32.)
        .radius(16.)
        .center()
        .cursor(Cursor::Pointer)
        .hover(c(SOFT))
        .child(rune::icon(&CLOSE, 18.).color(c(MUTED)))
        .on_press(|_: &mut State| window().close())
}
fn ready(s: &State, h: f32) -> El {
    let size = (h * 0.41).min(255.);
    let shortcut = if cfg!(target_os = "macos") {
        "Control + Shift + Command + R"
    } else {
        "Control + Shift + R"
    };
    col()
        .w_full()
        .h_full()
        .center()
        .gap(11.)
        .radius(20.)
        .border(1., c(LINE))
        .window_drag()
        .fill(c(BG))
        .child(el().pixels(&s.eye).size(size, size).radius(size / 2.))
        .child(title("Theia", 62.))
        .child(el().size(56., 2.).fill(c(GOLD)))
        .child(label("Show your coding agent what you mean.", 17., INK))
        .child(el().h(6.))
        .child(
            button(START, true, State::start)
                .key("start")
                .w(244.)
                .h(52.),
        )
        .child(label(shortcut, 14., MUTED))
        .child(label(
            &s.status,
            BODY_SIZE,
            if s.busy { MUTED } else { DANGER },
        ))
        .child(close().pin(None, Some(14.), Some(14.), None))
}
fn recording(s: &State, w: f32, h: f32) -> El {
    let mut layer = el().w_full().h_full();
    if let Some(bg) = &s.backdrop {
        layer = layer.pixels(bg)
    }
    let mut surface = el().w_full().h_full().absolute(0., 0.);
    if let Some(ink) = &s.ink {
        surface = surface.pixels(ink)
    }
    surface = surface.on_drag(move |s: &mut State, d, _| {
        if s.busy {
            return;
        }
        s.size = (w.round() as u32, h.round() as u32);
        if matches!(d.phase, Phase::Down) {
            s.marks.begin(s.tool, d.x, d.y)
        } else {
            s.marks.extend(d.x, d.y)
        }
        s.repaint()
    });
    let mut bar = row()
        .items_center()
        .gap(TOOLBAR_GAP)
        .padding(10.)
        .radius(RADIUS)
        .fill(c(BG))
        .border(1., c(LINE))
        .child(el().size(10., 10.).radius(5.).fill(c(DANGER)))
        .child(label(clock(s.elapsed), 16., INK).w(58.));
    if s.typing {
        bar = bar.child(label(
            if cfg!(target_os = "macos") {
                "Control + Shift + Command + T to resume"
            } else {
                "Control + Shift + T to resume"
            },
            16.,
            INK,
        ));
    } else {
        for (name, glyph, key, shortcut, tool) in [
            ("Pointer", &POINTER, Code::KeyA, "A", Tool::Pointer),
            ("Pen", &PEN, Code::KeyS, "S", Tool::Pen),
            ("Arrow", &ARROW, Code::KeyD, "D", Tool::Arrow),
            ("Rectangle", &RECTANGLE, Code::KeyF, "F", Tool::Box),
        ] {
            bar = bar.child(tool_button(name, glyph, key, shortcut, s.tool == tool));
        }
        bar = bar
            .child(tool_button("Undo", &UNDO, Code::KeyG, "G", false))
            .child(tool_button("Typing mode", &KEYBOARD, Code::KeyT, "", false))
            .child(el().size(1., 26.).fill(c(LINE)));
        for (name, key) in [
            ("Next point   Space", Code::Space),
            ("Stop   P", Code::KeyP),
        ] {
            bar = bar.child(button(name, key == Code::KeyP, move |s| s.command(key)))
        }
    }
    let mut controls = col()
        .items_center()
        .gap(8.)
        .pin(Some(0.), None, Some(0.), Some(64.));
    if !s.status.is_empty() {
        controls = controls.child(label(&s.status, 15., DANGER).fill(c(BG)).padding(8.))
    }
    layer.child(surface).child(controls.child(bar))
}
fn review(s: &State, h: f32) -> El {
    let mut nav = row()
        .w_full()
        .items_center()
        .gap(10.)
        .child(title("Review feedback", 32.).grow(1.).window_drag());
    nav = nav.child(button(NEW, false, State::start));
    for (name, action) in [
        (EXPORT, "export"),
        (NOTES, "notes"),
        (IMAGES, "images"),
        (FEEDBACK, "feedback"),
    ] {
        nav = nav.child(button(name, action == "feedback", move |s| s.share(action)));
    }
    nav = nav.child(close());
    let mut list = col()
        .key("points")
        .h((h - 180.).max(200.))
        .scroll(rune::ScrollSpec {
            stick_bottom: false,
        })
        .w(SIDEBAR_WIDTH)
        .gap(10.)
        .child(label(
            format!(
                "{} point{}",
                s.points.len(),
                if s.points.len() == 1 { "" } else { "s" }
            ),
            17.,
            MUTED,
        ));
    for (i, p) in s.points.iter().enumerate() {
        let active = i == s.selected;
        list = list.child(
            col()
                .w_full()
                .padding(16.)
                .gap(7.)
                .radius(RADIUS)
                .fill(c(if active { SOFT } else { PANEL }))
                .border(1., c(if active { INK } else { LINE }))
                .child(label(format!("Point {:02}", i + 1), 19., INK))
                .child(label(
                    format!("{} – {}", clock(p.start), clock(p.end)),
                    14.,
                    MUTED,
                ))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut State| s.select(i)),
        );
    }
    let editor = if s.pending > 0 {
        label("Transcribing speech…", 16., MUTED).h(84.)
    } else {
        text_input(&s.editor, TextStyle::new(18., 400.))
            .key("note")
            .label("Feedback note")
            .placeholder("Add a note…", c(MUTED))
            .return_inserts_newline(true)
            .color(c(INK))
            .w_full()
            .h(84.)
            .padding(14.)
            .radius(10.)
            .fill(c(PANEL))
            .border(1., c(LINE))
            .on_edit(|s: &mut State| &mut s.editor)
    };
    let detail = col()
        .grow(1.)
        .gap(12.)
        .child(label(format!("point-{:03}.png", s.selected + 1), 16., INK))
        .child(
            el().w_full()
                .h((h - 342.).max(180.))
                .pixels_fit(s.preview.as_ref().unwrap(), SurfaceFit::Fit)
                .fill(c(SOFT))
                .radius(RADIUS),
        )
        .child(label("Feedback note", 15., MUTED))
        .child(editor);
    col()
        .w_full()
        .h_full()
        .padding(28.)
        .radius(18.)
        .border(1., c(LINE))
        .gap(24.)
        .fill(c(BG))
        .child(nav)
        .child(row().w_full().grow(1.).gap(26.).child(list).child(detail))
        .child(label(
            if s.status.is_empty() {
                "Export files to keep this review. A new recording clears temporary files."
            } else {
                &s.status
            },
            16.,
            if s.status.is_empty() { MUTED } else { INK },
        ))
}
pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let (w, h) = cx.window_size();
    match s.page {
        Page::Ready => ready(s, h),
        Page::Recording => recording(s, w, h),
        Page::Review => review(s, h),
    }
}
