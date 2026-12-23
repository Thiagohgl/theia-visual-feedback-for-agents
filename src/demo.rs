//! Offline Rune scenes for the walkthrough. No microphone, clipboard or desktop access.
use super::*;
fn background() -> RgbaImage {
    image::load_from_memory(include_bytes!("../design/demo.png"))
        .unwrap()
        .into_rgba8()
}
fn draw(tool: Tool) -> Marks {
    let mut marks = Marks::default();
    let (x, y, a, b) = if tool == Tool::Box {
        (1157., 430., 1313., 499.)
    } else {
        (906., 502., 1036., 578.)
    };
    marks.begin(tool, x, y);
    marks.extend(a, b);
    marks
}
fn recording(s: &mut State, tool: Tool, time: u64, done: bool) {
    s.page = Page::Recording;
    s.tool = tool;
    s.elapsed = time;
    s.backdrop = Some(pixels(background()));
    if done {
        s.marks = draw(tool);
        s.repaint()
    }
}
fn review(s: &mut State, i: usize) {
    s.page = Page::Review;
    for (tool, start, note) in [
        (Tool::Box, 0, "Rename Invite to Invite People."),
        (
            Tool::Arrow,
            5000,
            "Show the time zone next to the digest schedule.",
        ),
    ] {
        let mut image = background();
        draw(tool).paint(&mut image);
        marks::badge(&mut image, s.points.len() + 1);
        s.points.push(Point {
            image,
            start,
            end: start + 5000,
            note: note.into(),
        });
    }
    s.select(i)
}
type Scene = (&'static str, fn(&mut State));
pub(super) const SCENES: &[Scene] = &[
    ("ready", |_| {}),
    ("pen", |s| recording(s, Tool::Pen, 0, false)),
    ("rect", |s| recording(s, Tool::Box, 1000, false)),
    ("rect_done", |s| recording(s, Tool::Box, 3000, true)),
    ("arrow", |s| recording(s, Tool::Arrow, 5000, false)),
    ("arrow_done", |s| recording(s, Tool::Arrow, 8000, true)),
    ("review1", |s| review(s, 0)),
    ("review2", |s| review(s, 1)),
    ("copied", |s| {
        review(s, 1);
        s.status = "Feedback copied.".into()
    }),
];
