//! Exportación del documento a SVG.

use std::fmt::Write as _;

use crate::model::{ArrowHead, Document, Rgba, Shape, ShapeKind};

const MARGIN: f32 = 24.0;

fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn paint(color: Rgba) -> String {
    if color.0[3] == 0 {
        "none".to_owned()
    } else {
        color.to_hex()
    }
}

fn opacity(attr: &str, color: Rgba) -> String {
    if color.0[3] == 0 || color.0[3] == 255 {
        String::new()
    } else {
        format!(" {attr}-opacity=\"{:.3}\"", color.alpha())
    }
}

fn shape_svg(out: &mut String, s: &Shape) {
    let [x, y] = s.pos;
    let [w, h] = s.size;
    let style = format!(
        "fill=\"{}\"{} stroke=\"{}\"{} stroke-width=\"{}\"",
        paint(s.fill),
        opacity("fill", s.fill),
        paint(s.stroke),
        opacity("stroke", s.stroke),
        s.stroke_width
    );
    match s.kind {
        ShapeKind::Rectangle => {
            let _ = writeln!(
                out,
                r#"  <rect x="{x}" y="{y}" width="{w}" height="{h}" {style}/>"#
            );
        }
        ShapeKind::RoundedRect => {
            let _ = writeln!(
                out,
                r#"  <rect x="{x}" y="{y}" width="{w}" height="{h}" rx="12" {style}/>"#
            );
        }
        ShapeKind::Ellipse => {
            let [cx, cy] = s.center();
            let _ = writeln!(
                out,
                r#"  <ellipse cx="{cx}" cy="{cy}" rx="{}" ry="{}" {style}/>"#,
                w / 2.0,
                h / 2.0
            );
        }
        ShapeKind::Diamond => {
            let [cx, cy] = s.center();
            let _ = writeln!(
                out,
                r#"  <polygon points="{cx},{y} {},{cy} {cx},{} {x},{cy}" {style}/>"#,
                x + w,
                y + h
            );
        }
        ShapeKind::Text => {}
    }

    if !s.text.is_empty() {
        let [cx, cy] = s.center();
        let lines: Vec<&str> = s.text.lines().collect();
        let line_h = s.font_size * 1.25;
        let first_y = cy - line_h * (lines.len() as f32 - 1.0) / 2.0;
        let _ = writeln!(
            out,
            r#"  <text x="{cx}" text-anchor="middle" dominant-baseline="central" font-family="sans-serif" font-size="{}" fill="{}">"#,
            s.font_size,
            s.text_color.to_hex()
        );
        for (i, line) in lines.iter().enumerate() {
            let _ = writeln!(
                out,
                r#"    <tspan x="{cx}" y="{}">{}</tspan>"#,
                first_y + i as f32 * line_h,
                esc(line)
            );
        }
        let _ = writeln!(out, "  </text>");
    }
}

/// Devuelve el documento como SVG autocontenido.
pub fn to_svg(doc: &Document) -> String {
    let (min, max) = doc.bounds().unwrap_or(([0.0, 0.0], [100.0, 100.0]));
    let (x0, y0) = (min[0] - MARGIN, min[1] - MARGIN);
    let (w, h) = (
        max[0] - min[0] + 2.0 * MARGIN,
        max[1] - min[1] + 2.0 * MARGIN,
    );

    let mut out = String::new();
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x0} {y0} {w} {h}" width="{w}" height="{h}">"#
    );
    let _ = writeln!(
        out,
        r#"  <rect x="{x0}" y="{y0}" width="{w}" height="{h}" fill="white"/>"#
    );

    // Un marcador de flecha por color usado.
    let mut colors: Vec<Rgba> = doc
        .connectors
        .iter()
        .filter(|c| c.end == ArrowHead::Arrow)
        .map(|c| c.color)
        .collect();
    colors.dedup();
    colors.sort_by_key(|c| c.0);
    colors.dedup();
    if !colors.is_empty() {
        let _ = writeln!(out, "  <defs>");
        for c in &colors {
            let _ = writeln!(
                out,
                r#"    <marker id="arrow-{}" viewBox="0 0 10 10" refX="10" refY="5" markerWidth="8" markerHeight="8" orient="auto-start-reverse"><path d="M0,0 L10,5 L0,10 z" fill="{}"/></marker>"#,
                &c.to_hex()[1..],
                c.to_hex()
            );
        }
        let _ = writeln!(out, "  </defs>");
    }

    for c in &doc.connectors {
        let Some((a, b)) = doc.connector_endpoints(c) else {
            continue;
        };
        let marker = match c.end {
            ArrowHead::Arrow => format!(r#" marker-end="url(#arrow-{})""#, &c.color.to_hex()[1..]),
            ArrowHead::None => String::new(),
        };
        let _ = writeln!(
            out,
            r#"  <line x1="{}" y1="{}" x2="{}" y2="{}" stroke="{}" stroke-width="{}"{marker}/>"#,
            a[0],
            a[1],
            b[0],
            b[1],
            c.color.to_hex(),
            c.width
        );
        if !c.label.is_empty() {
            let (mx, my) = ((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0);
            let _ = writeln!(
                out,
                r#"  <text x="{mx}" y="{my}" text-anchor="middle" dominant-baseline="central" font-family="sans-serif" font-size="13" fill="{}" stroke="white" stroke-width="4" paint-order="stroke">{}</text>"#,
                c.color.to_hex(),
                esc(&c.label)
            );
        }
    }

    for s in &doc.shapes {
        shape_svg(&mut out, s);
    }

    out.push_str("</svg>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_contains_shapes_connectors_and_escaped_text() {
        let mut doc = Document::default();
        let a = doc.add_shape(ShapeKind::Rectangle, [0.0, 0.0], [100.0, 50.0]);
        let b = doc.add_shape(ShapeKind::Diamond, [200.0, 0.0], [100.0, 50.0]);
        doc.shape_mut(a).unwrap().text = "A < B & C".into();
        let c = doc.add_connector(a, b).unwrap();
        doc.connector_mut(c).unwrap().label = "sí".into();

        let svg = to_svg(&doc);
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("<rect x=\"0\""));
        assert!(svg.contains("<polygon"));
        assert!(svg.contains("<line"));
        assert!(svg.contains("marker-end"));
        assert!(svg.contains("A &lt; B &amp; C"));
        assert!(svg.contains(">sí<"));
        assert!(svg.trim_end().ends_with("</svg>"));
    }

    #[test]
    fn empty_document_is_valid_svg() {
        let svg = to_svg(&Document::default());
        assert!(svg.contains("viewBox"));
    }
}
