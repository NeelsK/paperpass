//! Rendering a card as plain text, SVG or PDF.
//!
//! SVG and PDF share one drawing: [`scene`] builds a list of filled shapes and
//! text runs in millimetres (origin top-left), and each backend writes them out.
//! The page is A4 with the card's front and back side by side at credit-card
//! size: cut around the outline, fold on the dashed line, glue.

use crate::card::Card;

/// Plain-text card, rows staggered like a keyboard.
/// `label` is the date for the "card #NNN · date" line, or `None` to leave it off.
pub fn text(card: &Card, index: usize, label: Option<&str>) -> String {
    const CELL: usize = 3;
    let mut out = format!("=== PaperPass card #{index:03} ===\n\n");
    for (row, offset) in card.layout.rows().iter().zip(card.layout.offsets()) {
        let indent = " ".repeat((offset * CELL as f32).round() as usize);
        let keys: String = row
            .iter()
            .map(|k| format!("{:^CELL$}", k.to_ascii_uppercase()))
            .collect();
        let printed: String = row
            .iter()
            .map(|k| format!("{:^CELL$}", card.get(*k)))
            .collect();
        out.push_str(&format!(
            "key  {indent}{}\ncard {indent}{}\n\n",
            keys.trim_end(),
            printed.trim_end()
        ));
    }
    out.push_str(&format!("Space bar: {}\n\n", card.space_code));
    out.push_str("Password = space-bar code + your secret + site name,\n");
    out.push_str("typing your secret and the site name through the card.\n");
    if let Some(date) = label {
        out.push_str(&format!("\ncard #{index:03} · {date}\n"));
    }
    out
}

// ---------------------------------------------------------------------------
// Scene

/// Grey level, 0.0 = black, 1.0 = white.
type Grey = f32;
const BLACK: Grey = 0.0;
const WHITE: Grey = 1.0;
const MID: Grey = 0.55;

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Anchor {
    Start,
    Middle,
    End,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// Filled polygon.
    Poly { pts: Vec<(f32, f32)>, fill: Grey },
    /// Bold monospace text; `y` is the baseline, `size` the font size in mm.
    Text {
        x: f32,
        y: f32,
        size: f32,
        anchor: Anchor,
        fill: Grey,
        text: String,
    },
}

/// Colours for one card design.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// Card background.
    card: Grey,
    /// Thin line around the card's edge (a cutting guide on light cards).
    edge: Option<Grey>,
    /// Key and space-bar outlines.
    outline: Grey,
    /// Top-left half of a key, behind the key letter.
    key_top: Grey,
    /// Bottom-right half of a key, behind the card's character.
    key_bottom: Grey,
    /// Space bar fill.
    space: Grey,
    /// Key letters and the back's main text.
    ink: Grey,
    /// Characters on the key's bottom half and the space bar.
    ink_on_bottom: Grey,
    /// Secondary text.
    muted: Grey,
}

impl Theme {
    /// White keys on a black card.
    pub fn dark() -> Self {
        Theme {
            card: BLACK,
            edge: None,
            outline: WHITE,
            key_top: BLACK,
            key_bottom: WHITE,
            space: WHITE,
            ink: WHITE,
            ink_on_bottom: BLACK,
            muted: MID,
        }
    }

    /// Black keys on a white card (the default): far less ink, and no white
    /// border problem on direct-to-card printers.
    pub fn light() -> Self {
        Theme {
            card: WHITE,
            edge: Some(0.75),
            outline: BLACK,
            key_top: 0.85,
            key_bottom: WHITE,
            space: WHITE,
            ink: BLACK,
            ink_on_bottom: BLACK,
            muted: 0.4,
        }
    }
}

/// Card outline and background.
fn card_blank(shapes: &mut Vec<Shape>, t: &Theme, ox: f32, oy: f32) {
    let inset = match t.edge {
        Some(edge) => {
            shapes.push(Shape::Poly {
                pts: rounded_rect(ox, oy, CARD_W, CARD_H, CARD_R),
                fill: edge,
            });
            0.25
        }
        None => 0.0,
    };
    shapes.push(Shape::Poly {
        pts: rounded_rect(
            ox + inset,
            oy + inset,
            CARD_W - 2.0 * inset,
            CARD_H - 2.0 * inset,
            CARD_R - inset,
        ),
        fill: t.card,
    });
}

pub const PAGE_W: f32 = 210.0;
pub const PAGE_H: f32 = 297.0;
/// ISO/IEC 7810 ID-1 (bank card) size.
const CARD_W: f32 = 85.6;
const CARD_H: f32 = 53.98;
const CARD_R: f32 = 3.18;
/// Top-left of the front; the back sits directly to its right.
const ORIGIN: (f32, f32) = ((PAGE_W - 2.0 * CARD_W) / 2.0, 30.0);

fn label(x: f32, y: f32, size: f32, anchor: Anchor, fill: Grey, s: impl Into<String>) -> Shape {
    Shape::Text {
        x,
        y,
        size,
        anchor,
        fill,
        text: s.into(),
    }
}

/// Rounded rectangle as a polygon (corners sampled as arcs), clockwise on screen.
fn rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<(f32, f32)> {
    const STEPS: usize = 8;
    let r = r.min(w / 2.0).min(h / 2.0);
    // Corner centres and the start angle of each quarter arc (y grows downward).
    let corners = [
        (x + w - r, y + r, -90.0_f32), // top-right
        (x + w - r, y + h - r, 0.0),   // bottom-right
        (x + r, y + h - r, 90.0),      // bottom-left
        (x + r, y + r, 180.0),         // top-left
    ];
    let mut pts = Vec::with_capacity(4 * (STEPS + 1));
    for (cx, cy, start) in corners {
        for i in 0..=STEPS {
            let a = (start + 90.0 * i as f32 / STEPS as f32).to_radians();
            pts.push((cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    pts
}

/// Keep the part of `poly` on the side of line a→b where `side > 0`
/// (Sutherland–Hodgman against one half-plane).
fn clip_half_plane(poly: &[(f32, f32)], a: (f32, f32), b: (f32, f32)) -> Vec<(f32, f32)> {
    let side = |p: (f32, f32)| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
    let mut out = Vec::new();
    for i in 0..poly.len() {
        let cur = poly[i];
        let next = poly[(i + 1) % poly.len()];
        let (sc, sn) = (side(cur), side(next));
        if sc >= 0.0 {
            out.push(cur);
        }
        if (sc > 0.0 && sn < 0.0) || (sc < 0.0 && sn > 0.0) {
            let t = sc / (sc - sn);
            out.push((cur.0 + t * (next.0 - cur.0), cur.1 + t * (next.1 - cur.1)));
        }
    }
    out
}

/// One key: white outline, black top-left half with the key letter in white,
/// white bottom-right half with the card's character in black.
fn key(
    shapes: &mut Vec<Shape>,
    t: &Theme,
    (x, y, w, h): (f32, f32, f32, f32),
    key_char: char,
    printed: char,
) {
    let r = w * 0.2;
    let border = w * 0.06;
    shapes.push(Shape::Poly {
        pts: rounded_rect(x, y, w, h, r),
        fill: t.outline,
    });
    let (ix, iy, iw, ih) = (x + border, y + border, w - 2.0 * border, h - 2.0 * border);
    let inner = rounded_rect(ix, iy, iw, ih, r - border);
    shapes.push(Shape::Poly {
        pts: inner.clone(),
        fill: t.key_top,
    });
    // Diagonal from bottom-left to top-right; keep the bottom-right half.
    shapes.push(Shape::Poly {
        pts: clip_half_plane(&inner, (ix, iy + ih), (ix + iw, iy)),
        fill: t.key_bottom,
    });

    let size = w * 0.6;
    let pad = w * 0.08;
    shapes.push(label(
        ix + pad,
        iy + pad * 0.4 + size * 0.76,
        size,
        Anchor::Start,
        t.ink,
        key_char.to_ascii_uppercase().to_string(),
    ));
    shapes.push(label(
        ix + iw - pad,
        iy + ih - pad * 0.9,
        size,
        Anchor::End,
        t.ink_on_bottom,
        printed.to_string(),
    ));
}

fn front(shapes: &mut Vec<Shape>, t: &Theme, card: &Card, ox: f32, oy: f32) {
    card_blank(shapes, t, ox, oy);

    let rows = card.layout.rows();
    let offsets = card.layout.offsets();

    // Fit the keys: the widest row (offset + keys) sets the pitch.
    const MARGIN_X: f32 = 3.5;
    const KEY_RATIO: f32 = 0.94; // key width / pitch
    let extent = rows
        .iter()
        .zip(offsets)
        .map(|(r, o)| o + r.len() as f32 - 1.0 + KEY_RATIO)
        .fold(0.0, f32::max);
    let pitch = ((CARD_W - 2.0 * MARGIN_X) / extent).min(8.0);
    let key_w = pitch * KEY_RATIO;

    // Vertical: keys above, space bar at the bottom.
    const TOP: f32 = 5.0;
    const SPACE_H: f32 = 6.0;
    const BOTTOM: f32 = 3.6;
    let space_y = CARD_H - BOTTOM - SPACE_H;
    let rows_bottom = space_y - 3.0;
    let n = rows.len() as f32;
    let key_h = (key_w * 1.24).min((rows_bottom - TOP) / n * 0.92);
    let row_pitch = if rows.len() > 1 {
        ((rows_bottom - TOP - key_h) / (n - 1.0)).min(13.0)
    } else {
        0.0
    };
    let block_h = key_h + row_pitch * (n - 1.0);
    let top = oy + TOP + (rows_bottom - TOP - block_h) / 2.0;
    let left = ox + (CARD_W - extent * pitch) / 2.0;

    for (r, (row, offset)) in rows.iter().zip(offsets).enumerate() {
        for (i, k) in row.iter().enumerate() {
            let x = left + (offset + i as f32) * pitch;
            let y = top + r as f32 * row_pitch;
            key(shapes, t, (x, y, key_w, key_h), *k, card.get(*k));
        }
    }

    // Space bar: white bar with the code in black.
    let sw = CARD_W * 0.46;
    let sx = ox + (CARD_W - sw) / 2.0;
    let sy = oy + space_y;
    shapes.push(Shape::Poly {
        pts: rounded_rect(sx, sy, sw, SPACE_H, 1.2),
        fill: t.outline,
    });
    let b = 0.3;
    shapes.push(Shape::Poly {
        pts: rounded_rect(sx + b, sy + b, sw - 2.0 * b, SPACE_H - 2.0 * b, 1.2 - b),
        fill: t.space,
    });
    shapes.push(label(
        sx + sw / 2.0,
        sy + SPACE_H * 0.78,
        5.0,
        Anchor::Middle,
        t.ink_on_bottom,
        card.space_code.clone(),
    ));
}

fn back(
    shapes: &mut Vec<Shape>,
    t: &Theme,
    index: usize,
    label_date: Option<&str>,
    ox: f32,
    oy: f32,
) {
    card_blank(shapes, t, ox, oy);

    // "CODE + SECRET + SITE" centred, with what each part means underneath.
    // Widths are in characters (monospace), so the gaps around "+" are equal.
    const BIG: f32 = 4.6;
    const ADVANCE: f32 = 0.6; // monospace glyph width / font size
    const GAP: f32 = 1.5; // characters either side of "+"
    let cy = oy + CARD_H * 0.42;
    let columns = [
        ("CODE", "space bar"),
        ("SECRET", "yours"),
        ("SITE", "its name"),
    ];
    let total: f32 = columns.iter().map(|(w, _)| w.len() as f32).sum::<f32>()
        + (columns.len() - 1) as f32 * (1.0 + 2.0 * GAP);
    let ch = BIG * ADVANCE;
    let mut x = ox + (CARD_W - total * ch) / 2.0;
    for (i, (big, small)) in columns.iter().enumerate() {
        if i > 0 {
            x += GAP * ch;
            shapes.push(label(x + ch / 2.0, cy, BIG, Anchor::Middle, t.ink, "+"));
            x += (1.0 + GAP) * ch;
        }
        let w = big.len() as f32 * ch;
        shapes.push(label(x + w / 2.0, cy, BIG, Anchor::Middle, t.ink, *big));
        shapes.push(label(
            x + w / 2.0,
            cy + 4.6,
            2.6,
            Anchor::Middle,
            t.muted,
            *small,
        ));
        x += w;
    }
    shapes.push(label(
        ox + CARD_W / 2.0,
        cy + 12.0,
        2.4,
        Anchor::Middle,
        t.muted,
        "type secret and site name through the card",
    ));

    if let Some(date) = label_date {
        shapes.push(label(
            ox + CARD_W - 5.0,
            oy + CARD_H - 4.5,
            2.4,
            Anchor::End,
            t.muted,
            format!("card #{index:03}  {date}"),
        ));
    }
}

/// The full A4 page: front and back side by side, a fold mark between them,
/// and cutting instructions underneath.
pub fn scene(card: &Card, index: usize, date: Option<&str>, t: &Theme) -> Vec<Shape> {
    let (ox, oy) = ORIGIN;
    let mut shapes = Vec::new();

    shapes.push(label(
        ox,
        oy - 12.0,
        5.0,
        Anchor::Start,
        BLACK,
        format!("PaperPass card #{index:03}"),
    ));

    front(&mut shapes, t, card, ox, oy);
    back(&mut shapes, t, index, date, ox + CARD_W, oy);

    // Dashed fold mark above and below the cards.
    let fx = ox + CARD_W;
    for (from, to) in [(oy - 8.0, oy - 1.5), (oy + CARD_H + 1.5, oy + CARD_H + 8.0)] {
        let mut y = from;
        while y < to {
            let end = (y + 1.2).min(to);
            shapes.push(Shape::Poly {
                pts: vec![
                    (fx - 0.15, y),
                    (fx + 0.15, y),
                    (fx + 0.15, end),
                    (fx - 0.15, end),
                ],
                fill: MID,
            });
            y += 2.2;
        }
    }

    let note_y = oy + CARD_H + 16.0;
    for (i, line) in [
        "Cut around both sides as one piece, fold on the dashed line,",
        "and glue the halves together. Delete this file after printing.",
    ]
    .iter()
    .enumerate()
    {
        shapes.push(label(
            ox,
            note_y + i as f32 * 5.0,
            3.2,
            Anchor::Start,
            MID,
            *line,
        ));
    }
    shapes
}

// ---------------------------------------------------------------------------
// SVG

/// Escape a string for use in SVG/XML text.
pub fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

fn svg_grey(g: Grey) -> String {
    let v = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{v:02x}{v:02x}{v:02x}")
}

pub fn svg(card: &Card, index: usize, date: Option<&str>, t: &Theme) -> String {
    let mut s = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{PAGE_W}mm\" height=\"{PAGE_H}mm\" \
         viewBox=\"0 0 {PAGE_W} {PAGE_H}\" font-family=\"DejaVu Sans Mono, Menlo, Consolas, Courier New, monospace\" \
         font-weight=\"bold\">\n"
    );
    for shape in scene(card, index, date, t) {
        match shape {
            Shape::Poly { pts, fill } => {
                let points: Vec<String> =
                    pts.iter().map(|(x, y)| format!("{x:.3},{y:.3}")).collect();
                s.push_str(&format!(
                    "<polygon points=\"{}\" fill=\"{}\"/>\n",
                    points.join(" "),
                    svg_grey(fill)
                ));
            }
            Shape::Text {
                x,
                y,
                size,
                anchor,
                fill,
                text,
            } => {
                let anchor = match anchor {
                    Anchor::Start => "start",
                    Anchor::Middle => "middle",
                    Anchor::End => "end",
                };
                s.push_str(&format!(
                    "<text x=\"{x:.3}\" y=\"{y:.3}\" font-size=\"{size:.2}\" text-anchor=\"{anchor}\" \
                     fill=\"{}\" xml:space=\"preserve\">{}</text>\n",
                    svg_grey(fill),
                    xml_escape(&text)
                ));
            }
        }
    }
    s.push_str("</svg>\n");
    s
}

// ---------------------------------------------------------------------------
// PDF

/// PDF with the same drawing, using the built-in Courier Bold font (no font
/// file needed).
#[cfg(feature = "pdf")]
pub fn pdf(card: &Card, index: usize, date: Option<&str>, t: &Theme) -> anyhow::Result<Vec<u8>> {
    use printpdf::{BuiltinFont, Color, Greyscale, Mm, PdfDocument, Point, Polygon};

    const PT_PER_MM: f32 = 72.0 / 25.4;
    /// Courier glyph width as a fraction of the font size.
    const MONO_ADVANCE: f32 = 0.6;

    let (doc, page, layer) = PdfDocument::new(
        format!("PaperPass card #{index:03}"),
        Mm(PAGE_W),
        Mm(PAGE_H),
        "Card",
    );
    let layer = doc.get_page(page).get_layer(layer);
    let font = doc.add_builtin_font(BuiltinFont::CourierBold)?;

    // PDF measures y from the bottom of the page.
    let pt = |x: f32, y: f32| Point::new(Mm(x), Mm(PAGE_H - y));
    let grey = |g: Grey| Color::Greyscale(Greyscale::new(g, None));

    for shape in scene(card, index, date, t) {
        match shape {
            Shape::Poly { pts, fill } => {
                layer.set_fill_color(grey(fill));
                layer.add_polygon(
                    pts.iter()
                        .map(|&(x, y)| (pt(x, y), false))
                        .collect::<Polygon>(),
                );
            }
            Shape::Text {
                x,
                y,
                size,
                anchor,
                fill,
                text,
            } => {
                let width = text.chars().count() as f32 * size * MONO_ADVANCE;
                let x = match anchor {
                    Anchor::Start => x,
                    Anchor::Middle => x - width / 2.0,
                    Anchor::End => x - width,
                };
                layer.set_fill_color(grey(fill));
                layer.use_text(text, size * PT_PER_MM, Mm(x), Mm(PAGE_H - y), &font);
            }
        }
    }

    Ok(doc.save_to_bytes()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::{Layout, charset, generate};
    use rand::{SeedableRng, rngs::StdRng};

    fn sample(layout: Layout) -> Card {
        generate(&mut StdRng::seed_from_u64(7), &charset(true), layout)
    }

    fn inside_page(shapes: &[Shape]) {
        for s in shapes {
            let pts: Vec<(f32, f32)> = match s {
                Shape::Poly { pts, .. } => pts.clone(),
                Shape::Text { x, y, .. } => vec![(*x, *y)],
            };
            for (x, y) in pts {
                assert!((0.0..=PAGE_W).contains(&x) && (0.0..=PAGE_H).contains(&y));
            }
        }
    }

    #[test]
    fn escapes_xml_specials() {
        assert_eq!(
            xml_escape(r#"<a & "b" 'c'>"#),
            "&lt;a &amp; &quot;b&quot; &apos;c&apos;&gt;"
        );
        assert_eq!(xml_escape("plain"), "plain");
    }

    #[test]
    fn text_contains_every_printed_character_and_space_code() {
        for layout in [Layout::Letters, Layout::Full] {
            let card = sample(layout);
            let t = text(&card, 3, Some("2026-01-01"));
            assert!(t.starts_with("=== PaperPass card #003 ==="));
            assert!(t.contains(&format!("Space bar: {}", card.space_code)));
            for k in layout.keys() {
                assert!(t.contains(card.get(k)));
            }
        }
    }

    #[test]
    fn label_is_optional() {
        let card = sample(Layout::Letters);
        assert!(text(&card, 4, Some("2026-01-01")).contains("card #004 · 2026-01-01"));
        assert!(!text(&card, 4, None).contains("card #004 ·"));
        let has_label = |date| {
            scene(&card, 4, date, &Theme::light())
                .iter()
                .any(|s| matches!(s, Shape::Text { text, .. } if text.starts_with("card #")))
        };
        assert!(has_label(Some("2026-01-01")));
        assert!(!has_label(None));
    }

    #[test]
    fn rounded_rect_stays_in_bounds() {
        let pts = rounded_rect(10.0, 20.0, 30.0, 15.0, 3.0);
        assert!(pts.iter().all(|&(x, y)| {
            (10.0 - 1e-4..=40.0 + 1e-4).contains(&x) && (20.0 - 1e-4..=35.0 + 1e-4).contains(&y)
        }));
    }

    #[test]
    fn clip_keeps_bottom_right_half_of_a_square() {
        let sq = vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        let half = clip_half_plane(&sq, (0.0, 1.0), (1.0, 0.0));
        assert!(half.contains(&(1.0, 1.0)));
        assert!(!half.contains(&(0.0, 0.0)));
        assert_eq!(half.len(), 3);
    }

    #[test]
    fn keys_fit_on_the_card_for_both_layouts() {
        for layout in [Layout::Letters, Layout::Full] {
            let card = sample(layout);
            let mut shapes = Vec::new();
            front(&mut shapes, &Theme::dark(), &card, 0.0, 0.0);
            for s in &shapes {
                if let Shape::Poly { pts, .. } = s {
                    for &(x, y) in pts {
                        assert!((-1e-3..=CARD_W + 1e-3).contains(&x), "{layout:?}: x {x}");
                        assert!((-1e-3..=CARD_H + 1e-3).contains(&y), "{layout:?}: y {y}");
                    }
                }
            }
            let texts = shapes
                .iter()
                .filter(|s| matches!(s, Shape::Text { .. }))
                .count();
            assert_eq!(texts, layout.keys().count() * 2 + 1);
            inside_page(&scene(&card, 1, Some("2026-01-01"), &Theme::dark()));
            inside_page(&scene(&card, 1, Some("2026-01-01"), &Theme::light()));
        }
    }

    #[test]
    fn svg_is_well_formed_for_every_character() {
        // Full character set, including < & " ' which must be escaped.
        let s = svg(
            &sample(Layout::Full),
            1,
            Some("2026-01-01"),
            &Theme::light(),
        );
        for (i, _) in s.match_indices('<') {
            let rest = &s[i + 1..];
            assert!(
                ["?xml", "svg", "/svg", "text", "/text", "polygon"]
                    .iter()
                    .any(|t| rest.starts_with(t)),
                "unescaped '<' at byte {i}"
            );
        }
        for (i, _) in s.match_indices('&') {
            let rest = &s[i + 1..];
            assert!(
                ["amp;", "lt;", "gt;", "quot;", "apos;"]
                    .iter()
                    .any(|t| rest.starts_with(t)),
                "unescaped '&' at byte {i}"
            );
        }
    }

    #[cfg(feature = "pdf")]
    #[test]
    fn pdf_renders() {
        for layout in [Layout::Letters, Layout::Full] {
            let bytes = pdf(&sample(layout), 1, Some("2026-01-01"), &Theme::dark()).unwrap();
            assert!(bytes.starts_with(b"%PDF"));
        }
    }
}
