//! Custom geometric vector icons drawn on `egui::Painter`: consistent stroke width and
//! optical alignment without external icon fonts or Unicode glyph fallbacks.

use eframe::egui::{Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug)]
pub enum Icon {
    Refresh(f32),
    Pin(bool),
    Minimize,
    Close,
    Search,
    Code,
    Terminal,
    Folder,
    External,
    GitBranch,
    Upload,
    Download,
    Alert,
    Check,
    Bell,
    BellOff,
    EyeOff,
    Sliders,
    Plus,
    Status,
    Diff,
    Sun,
    Moon,
}

/// Draws the RepoDeck brand mark adapted to the active theme (Catppuccin Mocha / Latte).
pub fn draw_logo(p: &Painter, rect: Rect, dark: bool) {
    let (paper, ink, accent, dot_cut) = if dark {
        (
            Color32::from_rgb(49, 50, 68),   // Mocha Surface0
            Color32::from_rgb(205, 214, 244), // Mocha Text
            Color32::from_rgb(203, 166, 247), // Mocha Mauve
            Color32::from_rgb(30, 30, 46),   // Mocha Base
        )
    } else {
        (
            Color32::from_rgb(255, 255, 255), // Latte elevated
            Color32::from_rgb(76, 79, 105),   // Latte Text
            Color32::from_rgb(136, 57, 239),  // Latte Mauve
            Color32::from_rgb(239, 241, 245), // Latte Base
        )
    };
    let s = rect.width().min(rect.height());
    let card = Rect::from_center_size(rect.center(), Vec2::splat(s * 0.88));
    let r = (s * 0.22).round().clamp(3.0, 8.0) as u8;

    p.rect_filled(card, CornerRadius::same(r), paper);
    p.rect_stroke(card, CornerRadius::same(r), Stroke::new((s * 0.08).clamp(1.2, 2.0), ink), StrokeKind::Inside);

    let lx = card.left() + card.width() * 0.23;
    let stroke_h = (s * 0.085).clamp(1.2, 2.0);
    for (fy, frac) in [(0.34, 0.54), (0.52, 0.54), (0.70, 0.36)] {
        let y = (card.top() + card.height() * fy).round();
        let w = card.width() * frac;
        p.line_segment([Pos2::new(lx, y), Pos2::new(lx + w, y)], Stroke::new(stroke_h, ink));
    }

    let dot_c = Pos2::new(card.right() - s * 0.08, card.top() + s * 0.08);
    let dot_r = (s * 0.20).clamp(3.0, 5.5);
    p.circle_filled(dot_c, dot_r + 1.2, dot_cut);
    p.circle_filled(dot_c, dot_r, accent);
}

/// Draws a vector icon centered inside `rect` with stroke scaled to size.
pub fn draw(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height());
    let sw = if s <= 13.0 { 1.35 } else if s <= 17.0 { 1.5 } else { 1.7 };
    let st = Stroke::new(sw, color);
    let c = rect.center();
    let pt = |nx: f32, ny: f32| Pos2::new(c.x + nx * s * 0.5, c.y + ny * s * 0.5);

    match icon {
        Icon::Refresh(angle) => {
            let r = s * 0.36;
            let start = -0.35 + angle;
            let sweep = 1.65 * PI;
            let segs = 18;
            let pts: Vec<Pos2> = (0..=segs)
                .map(|i| {
                    let a = start + sweep * (i as f32 / segs as f32);
                    Pos2::new(c.x + r * a.cos(), c.y + r * a.sin())
                })
                .collect();
            p.add(Shape::line(pts, st));
            // Punta de flecha al final del arco.
            let tip_a = start + sweep;
            let tip = Pos2::new(c.x + r * tip_a.cos(), c.y + r * tip_a.sin());
            let tang = tip_a + PI * 0.5;
            let head = s * 0.22;
            let p1 = Pos2::new(tip.x - head * (tang - 0.55).cos(), tip.y - head * (tang - 0.55).sin());
            let p2 = Pos2::new(tip.x - head * (tang + 0.55).cos(), tip.y - head * (tang + 0.55).sin());
            p.line_segment([p1, tip], st);
            p.line_segment([p2, tip], st);
        }

        Icon::Pin(filled) => {
            // Chincheta inclinada 45° hacia arriba a la derecha.
            let body = vec![
                pt(0.18, -0.70),
                pt(0.70, -0.18),
                pt(0.42, 0.04),
                pt(0.30, 0.38),
                pt(-0.38, -0.30),
                pt(-0.04, -0.42),
            ];
            if filled {
                p.add(Shape::convex_polygon(body, color, Stroke::NONE));
            } else {
                let mut closed = body;
                closed.push(closed[0]);
                p.add(Shape::line(closed, st));
            }
            // Aguja hacia abajo a la izquierda.
            p.line_segment([pt(-0.06, 0.06), pt(-0.66, 0.66)], st);
        }

        Icon::Minimize => {
            let y = (c.y + s * 0.12).round();
            p.line_segment([Pos2::new((c.x - s * 0.34).round(), y), Pos2::new((c.x + s * 0.34).round(), y)], st);
        }

        Icon::Close => {
            let d = s * 0.30;
            p.line_segment([Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)], st);
            p.line_segment([Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)], st);
        }

        Icon::Search => {
            let lc = pt(-0.14, -0.14);
            let r = s * 0.29;
            p.circle_stroke(lc, r, st);
            let handle_start = Pos2::new(lc.x + r * 0.72, lc.y + r * 0.72);
            p.line_segment([handle_start, pt(0.68, 0.68)], st);
        }

        Icon::Code => {
            // < / >
            p.add(Shape::line(vec![pt(-0.34, -0.36), pt(-0.74, 0.0), pt(-0.34, 0.36)], st));
            p.add(Shape::line(vec![pt(0.34, -0.36), pt(0.74, 0.0), pt(0.34, 0.36)], st));
            p.line_segment([pt(0.12, -0.48), pt(-0.12, 0.48)], st);
        }

        Icon::Terminal => {
            let box_r = Rect::from_center_size(c, Vec2::new(s * 0.86, s * 0.72));
            p.rect_stroke(box_r, CornerRadius::same(2), st, StrokeKind::Inside);
            p.add(Shape::line(vec![pt(-0.44, -0.22), pt(-0.16, 0.0), pt(-0.44, 0.22)], st));
            p.line_segment([pt(0.06, 0.22), pt(0.44, 0.22)], st);
        }

        Icon::Folder => {
            let pts = vec![
                pt(-0.74, -0.46),
                pt(-0.16, -0.46),
                pt(0.02, -0.24),
                pt(0.74, -0.24),
                pt(0.74, 0.56),
                pt(-0.74, 0.56),
                pt(-0.74, -0.46),
            ];
            p.add(Shape::line(pts, st));
        }

        Icon::External => {
            // Caja abierta arriba a la derecha + flecha diagonal.
            let box_pts = vec![
                pt(-0.08, -0.58),
                pt(-0.62, -0.58),
                pt(-0.62, 0.62),
                pt(0.58, 0.62),
                pt(0.58, 0.08),
            ];
            p.add(Shape::line(box_pts, st));
            p.line_segment([pt(-0.10, 0.10), pt(0.62, -0.62)], st);
            p.add(Shape::line(vec![pt(0.16, -0.62), pt(0.62, -0.62), pt(0.62, -0.16)], st));
        }

        Icon::GitBranch => {
            let nr = s * 0.13;
            let top_l = pt(-0.36, -0.50);
            let bot_l = pt(-0.36, 0.50);
            let top_r = pt(0.42, -0.22);
            p.circle_stroke(top_l, nr, st);
            p.circle_stroke(bot_l, nr, st);
            p.circle_stroke(top_r, nr, st);
            p.line_segment([Pos2::new(top_l.x, top_l.y + nr), Pos2::new(bot_l.x, bot_l.y - nr)], st);
            p.add(Shape::line(
                vec![
                    Pos2::new(top_r.x, top_r.y + nr),
                    pt(0.42, 0.12),
                    pt(-0.02, 0.36),
                    Pos2::new(bot_l.x + nr * 0.7, bot_l.y - nr * 0.4),
                ],
                st,
            ));
        }

        Icon::Upload => {
            p.line_segment([pt(0.0, 0.32), pt(0.0, -0.60)], st);
            p.add(Shape::line(vec![pt(-0.38, -0.20), pt(0.0, -0.60), pt(0.38, -0.20)], st));
            p.add(Shape::line(vec![pt(-0.62, 0.34), pt(-0.62, 0.64), pt(0.62, 0.64), pt(0.62, 0.34)], st));
        }

        Icon::Download => {
            p.line_segment([pt(0.0, -0.62), pt(0.0, 0.30)], st);
            p.add(Shape::line(vec![pt(-0.38, -0.10), pt(0.0, 0.30), pt(0.38, -0.10)], st));
            p.add(Shape::line(vec![pt(-0.62, 0.34), pt(-0.62, 0.64), pt(0.62, 0.64), pt(0.62, 0.34)], st));
        }

        Icon::Alert => {
            let tri = vec![pt(0.0, -0.64), pt(0.72, 0.58), pt(-0.72, 0.58), pt(0.0, -0.64)];
            p.add(Shape::line(tri, st));
            p.line_segment([pt(0.0, -0.20), pt(0.0, 0.16)], st);
            p.circle_filled(pt(0.0, 0.38), (sw * 0.62).max(1.0), color);
        }

        Icon::Check => {
            p.add(Shape::line(vec![pt(-0.56, 0.04), pt(-0.14, 0.46), pt(0.60, -0.44)], st));
        }

        Icon::Bell | Icon::BellOff => {
            let bell = vec![
                pt(-0.58, 0.38),
                pt(-0.42, 0.20),
                pt(-0.42, -0.20),
                pt(-0.24, -0.52),
                pt(0.0, -0.60),
                pt(0.24, -0.52),
                pt(0.42, -0.20),
                pt(0.42, 0.20),
                pt(0.58, 0.38),
                pt(-0.58, 0.38),
            ];
            p.add(Shape::line(bell, st));
            p.line_segment([pt(-0.16, 0.62), pt(0.16, 0.62)], st);
            if matches!(icon, Icon::BellOff) {
                p.line_segment([pt(-0.68, -0.60), pt(0.68, 0.64)], st);
            }
        }

        Icon::EyeOff => {
            let top = vec![pt(-0.74, 0.0), pt(-0.34, -0.42), pt(0.0, -0.48), pt(0.34, -0.42), pt(0.74, 0.0)];
            let bot = vec![pt(-0.74, 0.0), pt(-0.34, 0.42), pt(0.0, 0.48), pt(0.34, 0.42), pt(0.74, 0.0)];
            p.add(Shape::line(top, st));
            p.add(Shape::line(bot, st));
            p.circle_stroke(c, s * 0.16, st);
            p.line_segment([pt(-0.68, -0.60), pt(0.68, 0.60)], st);
        }

        Icon::Sliders => {
            let y1 = -0.34;
            let y2 = 0.34;
            let r = s * 0.13;
            p.line_segment([pt(-0.72, y1), pt(-0.30, y1)], st);
            p.line_segment([pt(0.02, y1), pt(0.72, y1)], st);
            p.circle_stroke(pt(-0.14, y1), r, st);

            p.line_segment([pt(-0.72, y2), pt(0.06, y2)], st);
            p.line_segment([pt(0.38, y2), pt(0.72, y2)], st);
            p.circle_stroke(pt(0.22, y2), r, st);
        }

        Icon::Plus => {
            let d = s * 0.34;
            p.line_segment([Pos2::new(c.x - d, c.y), Pos2::new(c.x + d, c.y)], st);
            p.line_segment([Pos2::new(c.x, c.y - d), Pos2::new(c.x, c.y + d)], st);
        }

        Icon::Status => {
            for fy in [-0.40, 0.0, 0.40] {
                p.circle_filled(pt(-0.56, fy), (sw * 0.65).max(1.0), color);
                p.line_segment([pt(-0.22, fy), pt(0.68, fy)], st);
            }
        }

        Icon::Diff => {
            // + arriba, - abajo.
            p.line_segment([pt(0.0, -0.62), pt(0.0, -0.02)], st);
            p.line_segment([pt(-0.32, -0.32), pt(0.32, -0.32)], st);
            p.line_segment([pt(-0.32, 0.44), pt(0.32, 0.44)], st);
        }

        Icon::Sun => {
            let r = s * 0.20;
            p.circle_stroke(c, r, st);
            for i in 0..8 {
                let a = i as f32 * PI * 0.25;
                let r1 = s * 0.31;
                let r2 = s * 0.43;
                p.line_segment(
                    [Pos2::new(c.x + r1 * a.cos(), c.y + r1 * a.sin()), Pos2::new(c.x + r2 * a.cos(), c.y + r2 * a.sin())],
                    st,
                );
            }
        }

        Icon::Moon => {
            // Media luna limpia usando arco exterior e interior.
            let r = s * 0.36;
            let mut pts = Vec::with_capacity(28);
            // Arco exterior (de -60° a +150°)
            for i in 0..=16 {
                let a = -1.05 + 3.70 * (i as f32 / 16.0);
                pts.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
            }
            // Arco interior desplazado hacia arriba-derecha
            let ic = Pos2::new(c.x + s * 0.16, c.y - s * 0.14);
            let ir = s * 0.29;
            for i in (0..=12).rev() {
                let a = -0.35 + 2.35 * (i as f32 / 12.0);
                pts.push(Pos2::new(ic.x + ir * a.cos(), ic.y + ir * a.sin()));
            }
            if let Some(first) = pts.first().copied() {
                pts.push(first);
            }
            p.add(Shape::line(pts, st));
        }
    }
}
