//! Annotations use the screenshot's pixel coordinates for both preview and export.

use image::{Pixel, Rgba, RgbaImage};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tool {
    Pointer,
    Pen,
    Arrow,
    Box,
}

type Point = (f32, f32);

#[derive(Clone)]
enum Stroke {
    Pen(Vec<Point>),
    Arrow(Point, Point),
    Box(Point, Point),
}

#[derive(Clone, Default)]
pub struct Marks {
    strokes: Vec<Stroke>,
    drawing: bool,
}

impl Marks {
    pub fn is_empty(&self) -> bool {
        self.strokes.is_empty()
    }

    pub fn begin(&mut self, tool: Tool, x: f32, y: f32) {
        self.drawing = false;
        if !x.is_finite() || !y.is_finite() {
            return;
        }
        let p = (x, y);
        self.strokes.push(match tool {
            Tool::Pointer => return,
            Tool::Pen => Stroke::Pen(vec![p]),
            Tool::Arrow => Stroke::Arrow(p, p),
            Tool::Box => Stroke::Box(p, p),
        });
        self.drawing = true;
    }

    pub fn extend(&mut self, x: f32, y: f32) {
        if !self.drawing || !x.is_finite() || !y.is_finite() {
            return;
        }
        let p = (x, y);
        match self.strokes.last_mut() {
            Some(Stroke::Pen(path)) => {
                if path.last() != Some(&p) {
                    path.push(p);
                }
            }
            Some(Stroke::Arrow(_, end) | Stroke::Box(_, end)) => *end = p,
            None => {}
        }
    }

    pub fn undo(&mut self) {
        self.strokes.pop();
        self.drawing = false;
    }

    pub fn paint(&self, img: &mut RgbaImage) {
        let width = (img.width().min(img.height()) as f32 * 0.004).max(3.);
        for stroke in &self.strokes {
            // Complete the outline before drawing the ink so the joins keep their color.
            let ink = if matches!(stroke, Stroke::Arrow(..)) {
                [35, 83, 171, 255]
            } else {
                [239, 40, 59, 255]
            };
            for (radius, color) in [(0.8 * width, [255; 4]), (0.5 * width, ink)] {
                let mut line = |a, b| segment(img, a, b, radius, Rgba(color));
                match *stroke {
                    Stroke::Pen(ref path) => {
                        if path.len() == 1 {
                            line(path[0], path[0]);
                        }
                        for pair in path.windows(2) {
                            line(pair[0], pair[1]);
                        }
                    }
                    Stroke::Box(a, b) => {
                        let c = (b.0, a.1);
                        let d = (a.0, b.1);
                        line(a, c);
                        line(c, b);
                        line(b, d);
                        line(d, a);
                    }
                    Stroke::Arrow(a, b) => {
                        line(a, b);
                        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                        let length = (0.45 * dx.hypot(dy)).min(5. * width);
                        for angle in [dy.atan2(dx) - 0.5, dy.atan2(dx) + 0.5] {
                            line(b, (b.0 - length * angle.cos(), b.1 - length * angle.sin()));
                        }
                    }
                }
            }
        }
    }
}

// Scan along the longer axis to keep work proportional to the stroke length.
// Distance to the nearest point on the segment gives round caps and a soft edge.
fn segment(img: &mut RgbaImage, a: Point, b: Point, radius: f32, color: Rgba<u8>) {
    let steep = (b.1 - a.1).abs() > (b.0 - a.0).abs();
    let ((x, y), (u, v), w, h) = if steep {
        ((a.1, a.0), (b.1, b.0), img.height(), img.width())
    } else {
        (a, b, img.width(), img.height())
    };
    let (dx, dy) = (u - x, v - y);
    let inverse = 1. / (dx * dx + dy * dy).max(f32::EPSILON);
    let slope = if dx == 0. { 0. } else { dy / dx };
    let edge = radius + 0.5;
    let extent = edge * (1. + slope * slope).sqrt();
    for i in (x.min(u) - edge) as u32..((x.max(u) + edge).ceil() as u32).min(w) {
        let px = i as f32 + 0.5 - x;
        let center = y + px * slope;
        for j in (center - extent) as u32..((center + extent).ceil() as u32).min(h) {
            let py = j as f32 + 0.5 - y;
            let t = ((px * dx + py * dy) * inverse).clamp(0., 1.);
            let distance = ((px - t * dx).powi(2) + (py - t * dy).powi(2)).sqrt();
            if distance >= edge {
                continue;
            }
            let (ix, iy) = if steep { (j, i) } else { (i, j) };
            let pixel = img.get_pixel_mut(ix, iy);
            if distance <= edge - 1. {
                *pixel = color;
            } else {
                let mut src = color;
                src[3] = ((edge - distance) * 255.).round() as u8;
                pixel.blend(&src);
            }
        }
    }
}

/// Embed the point number so images still match after the recipient renames attachments.
pub fn badge(img: &mut RgbaImage, index: usize) {
    const FONT: [[u8; 5]; 10] = [
        [7, 5, 5, 5, 7],
        [2, 6, 2, 2, 7],
        [7, 1, 7, 4, 7],
        [7, 1, 7, 1, 7],
        [5, 5, 7, 1, 1],
        [7, 4, 7, 1, 7],
        [7, 4, 7, 5, 7],
        [7, 1, 1, 1, 1],
        [7, 5, 7, 5, 7],
        [7, 5, 7, 1, 7],
    ];
    let digits = index.to_string();
    let scale = (img.width() / 400).clamp(2, 10);
    let w = digits.len() as u32 * 4 + 5;
    for y in 0..9 * scale {
        for x in 0..w * scale {
            let (a, b) = (x / scale, y / scale);
            let white = a >= 3
                && (2..7).contains(&b)
                && digits
                    .as_bytes()
                    .get(((a - 3) / 4) as usize)
                    .is_some_and(|d| {
                        FONT[(d - b'0') as usize][(b - 2) as usize] & (8 >> ((a - 3) % 4 + 1)) != 0
                    });
            if let Some(pixel) = img.get_pixel_mut_checked(x + 4 * scale, y + 4 * scale) {
                *pixel = if white {
                    Rgba([255; 4])
                } else {
                    Rgba([156, 42, 55, 255])
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgba<u8> = Rgba([239, 40, 59, 255]);
    const CLEAR: Rgba<u8> = Rgba([0; 4]);

    fn render(marks: &Marks) -> RgbaImage {
        let mut img = RgbaImage::new(100, 100);
        marks.paint(&mut img);
        img
    }

    #[test]
    fn pen_preserves_path_and_pointer_leaves_it_alone() {
        let mut marks = Marks::default();
        marks.begin(Tool::Pen, -20., 25.);
        marks.extend(35., 25.);
        marks.extend(35., 150.);
        marks.begin(Tool::Pointer, 45., 45.);
        marks.extend(90., 90.);
        let img = render(&marks);
        assert_eq!(img[(0, 25)], RED);
        assert_eq!(img[(35, 25)], RED);
        assert_eq!(img[(35, 99)], RED);
        assert_eq!(img[(90, 90)], CLEAR);
        marks.undo();
        assert!(marks.is_empty());
    }

    #[test]
    fn reverse_box_tracks_only_last_endpoint_and_has_a_white_border() {
        let mut marks = Marks::default();
        marks.begin(Tool::Box, 80.5, 65.5);
        marks.extend(5., 5.);
        marks.extend(20.5, 30.5);
        let img = render(&marks);
        assert_eq!(img[(20, 50)], RED);
        assert_eq!(img[(40, 65)], RED);
        assert_eq!(img[(40, 63)][0], 255);
        assert_eq!(img[(40, 63)][1], 255);
        assert_eq!(img[(40, 50)], CLEAR);
        assert_eq!(img[(5, 5)], CLEAR);
    }

    #[test]
    fn arrow_has_two_wings_and_undo_restores_the_underlying_image() {
        let mut marks = Marks::default();
        marks.begin(Tool::Pen, 11., 11.);
        let original = render(&marks);
        assert_eq!(original[(11, 11)], RED);
        marks.begin(Tool::Arrow, 20., 50.);
        marks.extend(80., 50.);
        let img = render(&marks);
        assert_eq!(img[(68, 43)], Rgba([35, 83, 171, 255]));
        assert_eq!(img[(68, 56)], Rgba([35, 83, 171, 255]));
        assert_eq!(img[(80, 50)], Rgba([35, 83, 171, 255]));
        marks.undo();
        assert_eq!(render(&marks), original);
    }
}
