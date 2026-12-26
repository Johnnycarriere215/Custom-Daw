//! The app's icon set, drawn at run time with the egui painter.
//!
//! Every glyph is built on one 24-unit grid with a two-unit stroke and rounded line ends, so the
//! icons read as one family at any size. They are original artwork (MIT OR Apache-2.0): no image
//! files, and nothing traced from another product's icons.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};

/// Draw icon `name` inside `r`, in `color`.
///
/// An unknown name draws a plain ring rather than a box: a missing icon should look like a hole in
/// the toolbar, not like a broken control.
pub fn draw(painter: &Painter, r: Rect, name: &str, color: Color32) {
    let side = r.width().min(r.height());
    if side <= 0.5 {
        return;
    }
    // A square optical box, so a wide or tall rect never stretches the glyph.
    let frame = Rect::from_center_size(r.center(), vec2(side, side));
    let u = side / 24.0;
    let at = |x: f32, y: f32| pos2(frame.min.x + x * u, frame.min.y + y * u);
    let sw = (2.0 * u).clamp(1.0, 2.6);
    let stroke = |w: f32| Stroke::new(w, color);
    // Rounded ends: every stroke gets a cap, which is what makes the set look drawn rather than cut.
    let line = |a: Pos2, b: Pos2| {
        painter.line_segment([a, b], stroke(sw));
        painter.circle_filled(a, sw * 0.5, color);
        painter.circle_filled(b, sw * 0.5, color);
    };
    let path = |pts: &[Pos2]| {
        for pair in pts.windows(2) {
            painter.line_segment([pair[0], pair[1]], stroke(sw));
        }
        for p in pts {
            painter.circle_filled(*p, sw * 0.5, color);
        }
    };
    let fill = |pts: Vec<Pos2>| {
        painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
    };
    let bar = |a: Pos2, b: Pos2, radius: f32| {
        painter.rect_filled(Rect::from_two_pos(a, b), radius * u, color);
    };
    // Strokes stay at least as thick as the straight lines, so a 9-point icon is not a smudge.
    let width = |w: f32| (w * u).max(sw * 0.8);
    let ring = |c: Pos2, radius: f32, w: f32| {
        painter.circle_stroke(c, radius * u, Stroke::new(width(w), color));
    };
    let rounded = |a: Pos2, b: Pos2, radius: f32, w: f32| {
        painter.rect_stroke(Rect::from_two_pos(a, b), radius * u, Stroke::new(width(w), color), StrokeKind::Middle);
    };
    let arc = |c: Pos2, radius: f32, from: f32, to: f32| {
        let n = 14;
        let pts: Vec<Pos2> = (0..=n)
            .map(|i| {
                let a = from + (to - from) * i as f32 / n as f32;
                pos2(c.x + radius * u * a.cos(), c.y + radius * u * a.sin())
            })
            .collect();
        painter.add(Shape::line(pts, stroke(sw)));
    };

    match name {
        // Transport.
        "play" => fill(vec![at(8.5, 4.8), at(19.6, 12.0), at(8.5, 19.2)]),
        "pause" => {
            bar(at(8.0, 5.5), at(10.8, 18.5), 1.0);
            bar(at(13.2, 5.5), at(16.0, 18.5), 1.0);
        }
        "stop" => bar(at(6.6, 6.6), at(17.4, 17.4), 2.6),
        "record" => {
            painter.circle_filled(at(12.0, 12.0), 5.9 * u, color);
        }
        "rtz" => {
            bar(at(4.4, 5.4), at(7.2, 18.6), 1.0);
            fill(vec![at(19.2, 5.4), at(19.2, 18.6), at(8.8, 12.0)]);
        }
        "end" => {
            fill(vec![at(4.8, 5.4), at(4.8, 18.6), at(15.2, 12.0)]);
            bar(at(16.8, 5.4), at(19.6, 18.6), 1.0);
        }
        "rewind" => {
            fill(vec![at(11.4, 5.2), at(4.6, 12.0), at(11.4, 18.8)]);
            fill(vec![at(19.8, 5.2), at(13.0, 12.0), at(19.8, 18.8)]);
        }
        "ffwd" => {
            fill(vec![at(4.2, 5.2), at(11.0, 12.0), at(4.2, 18.8)]);
            fill(vec![at(12.6, 5.2), at(19.4, 12.0), at(12.6, 18.8)]);
        }
        "loop" => {
            // Two curved arrows chasing each other: the standard repeat mark.
            arc(at(12.0, 12.0), 6.6, std::f32::consts::PI * 1.06, std::f32::consts::TAU * 0.96);
            fill(vec![at(20.4, 7.4), at(14.8, 7.6), at(17.8, 12.4)]);
            arc(at(12.0, 12.0), 6.6, std::f32::consts::TAU * 0.06, std::f32::consts::PI * 0.96);
            fill(vec![at(3.6, 16.6), at(9.2, 16.4), at(6.2, 11.6)]);
        }
        // Undo and Redo: a wide circular turn with a filled arrow head, so they read at a glance.
        "undo" => {
            arc(at(12.2, 12.4), 7.2, -0.85, std::f32::consts::PI * 1.02);
            fill(vec![at(2.4, 8.2), at(8.6, 7.4), at(5.2, 13.4)]);
        }
        "redo" => {
            arc(at(11.8, 12.4), 7.2, 3.99, 6.23);
            fill(vec![at(21.6, 8.2), at(15.4, 7.4), at(18.8, 13.4)]);
        }
        // Top-bar panel icons, one clear picture per panel.
        "panel_playlist" => {
            line(at(10.2, 3.2), at(10.2, 20.8));
            fill(vec![at(10.2, 5.4), at(13.6, 7.2), at(10.2, 9.0)]);
            bar(at(3.6, 5.2), at(8.6, 8.6), 1.2);
            bar(at(12.0, 5.2), at(20.4, 8.6), 1.2);
            bar(at(12.0, 11.2), at(18.6, 14.6), 1.2);
            bar(at(3.6, 11.2), at(8.6, 14.6), 1.2);
            bar(at(12.0, 17.2), at(16.8, 20.0), 1.2);
        }
        "panel_piano" => {
            rounded(at(3.2, 5.0), at(20.8, 19.4), 1.8, 1.8);
            line(at(7.7, 5.0), at(7.7, 19.4));
            line(at(12.0, 5.0), at(12.0, 19.4));
            line(at(16.3, 5.0), at(16.3, 19.4));
            bar(at(5.6, 5.2), at(7.4, 12.0), 0.3);
            bar(at(9.8, 5.2), at(11.6, 12.0), 0.3);
            bar(at(14.2, 5.2), at(16.0, 12.0), 0.3);
        }
        "panel_channels" => {
            for y in [6.4f32, 12.0, 17.6] {
                line(at(3.4, y), at(20.6, y));
            }
            for (x, y) in [(6.4f32, 6.4f32), (10.4, 6.4), (6.4, 12.0), (14.4, 12.0), (10.4, 17.6), (18.0, 17.6)] {
                bar(at(x - 1.6, y - 1.6), at(x + 1.6, y + 1.6), 0.8);
            }
        }
        "panel_mixer" => {
            for (x, knob, hi) in [(5.6f32, 8.8f32, 8.8f32), (12.0, 14.8, 3.0), (18.4, 11.2, 19.2)] {
                line(at(x, 4.2), at(x, 19.8));
                bar(at(x - 2.4, knob - 1.8), at(x + 2.4, knob + 1.8), 1.0);
                let _ = hi;
            }
        }
        "panel_browser" => {
            path(&[at(3.4, 8.8), at(3.4, 6.0), at(9.6, 6.0), at(11.8, 8.8)]);
            rounded(at(3.4, 8.8), at(20.6, 19.6), 2.2, 1.8);
            line(at(6.6, 14.4), at(17.4, 14.4));
            line(at(6.6, 12.0), at(6.6, 16.8));
            line(at(10.2, 11.6), at(10.2, 17.2));
            line(at(13.8, 12.6), at(13.8, 16.2));
            line(at(17.4, 11.8), at(17.4, 17.0));
        }
        "panel_collab" => {
            rounded(at(2.8, 4.6), at(12.8, 12.6), 2.4, 1.8);
            path(&[at(6.0, 12.6), at(6.0, 16.2), at(10.2, 12.6)]);
            rounded(at(11.2, 11.4), at(21.2, 19.4), 2.4, 1.8);
            line(at(6.2, 17.4), at(10.8, 17.4));
            line(at(14.4, 15.4), at(17.8, 15.4));
        }
        "screen_home" => {
            path(&[at(3.2, 11.6), at(12.0, 3.8), at(20.8, 11.6)]);
            path(&[at(5.8, 10.4), at(5.8, 20.2), at(18.2, 20.2), at(18.2, 10.4)]);
            bar(at(10.0, 14.6), at(14.0, 20.2), 0.6);
        }
        "screen_studio" => {
            rounded(at(3.0, 4.6), at(21.0, 19.4), 2.2, 1.8);
            line(at(3.0, 8.8), at(21.0, 8.8));
            path(&[at(6.0, 14.6), at(8.4, 12.0), at(10.8, 16.4), at(13.2, 11.0), at(15.6, 15.2), at(18.0, 13.0)]);
        }
        "screen_live" => {
            ring(at(12.0, 12.0), 8.2, 1.7);
            fill(vec![at(9.8, 8.2), at(16.4, 12.0), at(9.8, 15.8)]);
        }
        "help" => {
            ring(at(12.0, 12.0), 8.4, 1.8);
            path(&[at(9.2, 9.6), at(10.4, 7.6), at(13.6, 7.6), at(15.0, 9.8), at(12.8, 12.4), at(12.0, 13.6)]);
            painter.circle_filled(at(12.0, 17.0), 1.3 * u, color);
        }
        // Download: an arrow into a tray, for installing an update.
        "download" => {
            line(at(12.0, 3.6), at(12.0, 14.6));
            path(&[at(7.6, 10.4), at(12.0, 14.8), at(16.4, 10.4)]);
            path(&[at(4.4, 15.8), at(4.4, 19.4), at(19.6, 19.4), at(19.6, 15.8)]);
        }
        // Save: a disk with its shutter and its label, the one shape everyone reads as "save".
        "save" => {
            rounded(at(4.2, 4.2), at(19.8, 19.8), 2.4, 1.8);
            bar(at(8.4, 4.8), at(15.6, 9.0), 0.5);
            rounded(at(7.2, 13.0), at(16.8, 19.2), 1.2, 1.6);
        }
        // Tools.
        "zoom" => {
            ring(at(10.2, 10.2), 5.8, 2.3);
            painter.line_segment([at(14.5, 14.5), at(20.0, 20.0)], stroke(sw * 1.55));
            painter.circle_filled(at(20.0, 20.0), sw * 0.78, color);
        }
        "zoom_toggle" => {
            for corner in [
                [(3.4, 8.6), (3.4, 3.4), (8.6, 3.4)],
                [(15.4, 3.4), (20.6, 3.4), (20.6, 8.6)],
                [(3.4, 15.4), (3.4, 20.6), (8.6, 20.6)],
                [(15.4, 20.6), (20.6, 20.6), (20.6, 15.4)],
            ] {
                path(&corner.map(|(x, y)| at(x, y)));
            }
            ring(at(11.4, 11.4), 3.4, 1.8);
            painter.line_segment([at(13.9, 13.9), at(16.4, 16.4)], stroke(sw * 1.2));
        }
        "trim" => {
            // A razor blade, the cut tool\u2019s own mark.
            path(&[at(7.2, 4.4), at(17.6, 4.4), at(13.8, 19.6), at(4.6, 19.6), at(7.2, 4.4)]);
            line(at(7.2, 10.6), at(15.2, 10.6));
            painter.circle_filled(at(11.2, 15.6), 1.1 * u, color);
        }
        "selector" => {
            // The pointer arrow: the plain select tool.
            fill(vec![at(5.2, 3.2), at(5.2, 18.6), at(9.2, 14.8), at(12.0, 20.8), at(14.8, 19.4), at(12.0, 13.4), at(17.8, 12.8)]);
        }
        "grabber" => {
            for (dx, dy) in [(0.0f32, -1.0f32), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
                let c = at(12.0, 12.0);
                let tx = c.x + dx * 8.0 * u;
                let ty = c.y + dy * 8.0 * u;
                painter.line_segment([c, pos2(tx, ty)], stroke(sw * 1.2));
                let bx = tx - dx * 3.4 * u;
                let by = ty - dy * 3.4 * u;
                let px = -dy * 3.0 * u;
                let py = dx * 3.0 * u;
                fill(vec![pos2(tx, ty), pos2(bx + px, by + py), pos2(bx - px, by - py)]);
            }
        }
        "scrubber" => {
            // A playhead on the right and the sound it drags through: two clean arcs.
            line(at(8.6, 4.0), at(8.6, 20.0));
            fill(vec![at(8.6, 6.4), at(12.2, 8.6), at(8.6, 10.8)]);
            arc(at(8.6, 12.0), 5.2, -0.75, 0.75);
            arc(at(8.6, 12.0), 8.6, -0.7, 0.7);
        }
        "pencil" => {
            painter.line_segment([at(8.0, 16.0), at(18.4, 5.6)], stroke(sw * 2.6));
            fill(vec![at(3.6, 20.4), at(5.2, 14.8), at(9.2, 18.8)]);
            painter.line_segment([at(15.6, 5.0), at(19.0, 8.4)], stroke(sw * 1.4));
        }
        "speaker" => {
            fill(vec![at(3.8, 9.2), at(8.2, 9.2), at(12.8, 4.4), at(12.8, 19.6), at(8.2, 14.8), at(3.8, 14.8)]);
            arc(at(12.8, 12.0), 3.8, -0.95, 0.95);
            arc(at(12.8, 12.0), 7.0, -0.85, 0.85);
        }
        "click" => {
            // A metronome: body, base and swinging arm.
            path(&[at(8.6, 4.2), at(15.4, 4.2), at(19.4, 19.8), at(4.6, 19.8), at(8.6, 4.2)]);
            line(at(3.4, 19.8), at(20.6, 19.8));
            painter.line_segment([at(13.2, 5.4), at(17.6, 15.8)], stroke(sw * 1.3));
            painter.circle_filled(at(16.8, 13.8), 1.5 * u, color);
        }
        // Edit-window marks.
        "tab_transient" => {
            line(at(3.2, 12.0), at(8.6, 12.0));
            fill(vec![at(12.4, 12.0), at(8.8, 8.0), at(8.8, 16.0)]);
            line(at(13.6, 4.4), at(13.6, 19.6));
            line(at(17.4, 9.0), at(17.4, 15.0));
            line(at(20.4, 10.4), at(20.4, 13.6));
        }
        "insertion_follows" => {
            line(at(5.0, 4.0), at(5.0, 20.0));
            line(at(7.2, 12.0), at(11.6, 12.0));
            fill(vec![at(20.6, 8.4), at(20.6, 15.6), at(13.6, 12.0)]);
        }
        "link" => {
            rounded(at(2.8, 8.8), at(13.4, 15.2), 3.2, 2.0);
            rounded(at(10.6, 8.8), at(21.2, 15.2), 3.2, 2.0);
        }
        "link_track" => {
            line(at(3.6, 5.2), at(20.4, 5.2));
            line(at(3.6, 9.0), at(20.4, 9.0));
            rounded(at(4.6, 13.0), at(13.0, 19.8), 3.0, 2.0);
            rounded(at(11.0, 13.0), at(19.4, 19.8), 3.0, 2.0);
        }
        // Interface.
        "home" => {
            path(&[at(3.4, 11.2), at(12.0, 4.0), at(20.6, 11.2)]);
            path(&[at(6.0, 10.0), at(6.0, 20.0), at(18.0, 20.0), at(18.0, 10.0)]);
        }
        "folder" => {
            rounded(at(3.4, 7.4), at(20.6, 19.4), 2.6, 2.0);
            path(&[at(3.4, 8.4), at(3.4, 6.2), at(9.4, 6.2), at(11.4, 8.4)]);
        }
        "import" => {
            line(at(12.0, 3.6), at(12.0, 14.2));
            fill(vec![at(8.4, 10.6), at(15.6, 10.6), at(12.0, 15.4)]);
            path(&[at(4.0, 15.4), at(4.0, 20.0), at(20.0, 20.0), at(20.0, 15.4)]);
        }
        "sliders" => {
            for (y, knob) in [(6.4, 15.2), (12.0, 9.0), (17.6, 17.0)] {
                line(at(3.6, y), at(20.4, y));
                painter.circle_filled(at(knob, y), 2.0 * u, color);
            }
        }
        "plus" => {
            line(at(12.0, 4.8), at(12.0, 19.2));
            line(at(4.8, 12.0), at(19.2, 12.0));
        }
        "trash" => {
            line(at(4.4, 6.8), at(19.6, 6.8));
            path(&[at(9.2, 6.8), at(9.6, 3.8), at(14.4, 3.8), at(14.8, 6.8)]);
            path(&[at(6.4, 6.8), at(7.4, 20.2), at(16.6, 20.2), at(17.6, 6.8)]);
            line(at(10.2, 10.6), at(10.4, 16.6));
            line(at(13.8, 10.6), at(13.6, 16.6));
        }
        "minus" => line(at(4.8, 12.0), at(19.2, 12.0)),
        "triangle_down" => path(&[at(7.8, 9.8), at(12.0, 14.6), at(16.2, 9.8)]),
        "note" => {
            painter.circle_filled(at(7.6, 17.8), 3.4 * u, color);
            painter.line_segment([at(10.8, 17.8), at(10.8, 4.8)], stroke(sw * 1.2));
            path(&[at(10.8, 5.2), at(16.4, 7.0), at(17.2, 11.4)]);
        }
        "gear" => {
            ring(at(12.0, 12.0), 6.0, 2.0);
            painter.circle_filled(at(12.0, 12.0), 2.1 * u, color);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let (s, c) = (a.sin(), a.cos());
                painter.line_segment(
                    [
                        pos2(at(12.0, 12.0).x + s * 7.2 * u, at(12.0, 12.0).y - c * 7.2 * u),
                        pos2(at(12.0, 12.0).x + s * 9.6 * u, at(12.0, 12.0).y - c * 9.6 * u),
                    ],
                    stroke(sw * 1.1),
                );
            }
        }
        "lock" => {
            bar(at(5.0, 10.6), at(19.0, 20.8), 2.6);
            arc(at(12.0, 10.6), 4.8, std::f32::consts::PI, std::f32::consts::TAU);
        }
        "close" => {
            line(at(6.0, 6.0), at(18.0, 18.0));
            line(at(18.0, 6.0), at(6.0, 18.0));
        }
        "wave" => {
            let n = 28;
            let pts: Vec<Pos2> = (0..=n)
                .map(|i| {
                    let t = i as f32 / n as f32;
                    // Clamped: the sine at t = 1 is a hair below zero, whose root is NaN.
                    let taper = (std::f32::consts::PI * t).sin().max(0.0).sqrt();
                    pos2(frame.min.x + (3.0 + 18.0 * t) * u, at(12.0, 12.0).y - (t * std::f32::consts::TAU * 1.5).sin() * 5.0 * u * taper)
                })
                .collect();
            painter.add(Shape::line(pts, stroke(sw * 0.95)));
        }
        _ => ring(at(12.0, 12.0), 7.0, 2.0),
    }
}
