//! Modelo del documento: formas, conectores y su serialización a JSON.
//!
//! El modelo no depende de egui, así se puede testear y reutilizar
//! (por ejemplo, para exportar o para un futuro servidor de colaboración).

use serde::{Deserialize, Serialize};

/// Versión del formato de archivo.
pub const FORMAT_VERSION: u32 = 1;

pub type Point = [f32; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Id(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShapeKind {
    Rectangle,
    RoundedRect,
    Ellipse,
    Diamond,
    Text,
}

impl ShapeKind {
    pub const ALL: [ShapeKind; 5] = [
        ShapeKind::Rectangle,
        ShapeKind::RoundedRect,
        ShapeKind::Ellipse,
        ShapeKind::Diamond,
        ShapeKind::Text,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ShapeKind::Rectangle => "Rectángulo",
            ShapeKind::RoundedRect => "Redondeado",
            ShapeKind::Ellipse => "Elipse",
            ShapeKind::Diamond => "Decisión",
            ShapeKind::Text => "Texto",
        }
    }

    pub fn default_size(self) -> Point {
        match self {
            ShapeKind::Rectangle | ShapeKind::RoundedRect => [160.0, 80.0],
            ShapeKind::Ellipse => [140.0, 90.0],
            ShapeKind::Diamond => [140.0, 100.0],
            ShapeKind::Text => [160.0, 40.0],
        }
    }
}

/// Color RGBA sin premultiplicar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgba(pub [u8; 4]);

impl Rgba {
    pub const TRANSPARENT: Rgba = Rgba([0, 0, 0, 0]);
    pub const WHITE: Rgba = Rgba([255, 255, 255, 255]);
    pub const INK: Rgba = Rgba([38, 46, 61, 255]);
    pub const TEXT: Rgba = Rgba([25, 28, 33, 255]);

    pub fn to_hex(self) -> String {
        let [r, g, b, _] = self.0;
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    pub fn alpha(self) -> f32 {
        self.0[3] as f32 / 255.0
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub id: Id,
    pub kind: ShapeKind,
    /// Esquina superior izquierda en coordenadas del mundo.
    pub pos: Point,
    pub size: Point,
    #[serde(default)]
    pub text: String,
    pub fill: Rgba,
    pub stroke: Rgba,
    pub text_color: Rgba,
    pub stroke_width: f32,
    pub font_size: f32,
}

impl Shape {
    pub fn new(id: Id, kind: ShapeKind, pos: Point, size: Point) -> Self {
        let (fill, stroke, text) = match kind {
            ShapeKind::Text => (Rgba::TRANSPARENT, Rgba::TRANSPARENT, "Texto".to_owned()),
            _ => (Rgba::WHITE, Rgba::INK, String::new()),
        };
        Self {
            id,
            kind,
            pos,
            size,
            text,
            fill,
            stroke,
            text_color: Rgba::TEXT,
            stroke_width: 2.0,
            font_size: 16.0,
        }
    }

    pub fn min(&self) -> Point {
        self.pos
    }

    pub fn max(&self) -> Point {
        [self.pos[0] + self.size[0], self.pos[1] + self.size[1]]
    }

    pub fn center(&self) -> Point {
        [
            self.pos[0] + self.size[0] / 2.0,
            self.pos[1] + self.size[1] / 2.0,
        ]
    }

    /// ¿El punto (en coordenadas del mundo) cae dentro de la forma?
    pub fn contains(&self, p: Point) -> bool {
        let [cx, cy] = self.center();
        let hw = (self.size[0] / 2.0).max(f32::EPSILON);
        let hh = (self.size[1] / 2.0).max(f32::EPSILON);
        let dx = (p[0] - cx) / hw;
        let dy = (p[1] - cy) / hh;
        match self.kind {
            ShapeKind::Ellipse => dx * dx + dy * dy <= 1.0,
            ShapeKind::Diamond => dx.abs() + dy.abs() <= 1.0,
            _ => dx.abs() <= 1.0 && dy.abs() <= 1.0,
        }
    }

    /// Punto del contorno en la dirección de `target`, usado para anclar conectores.
    pub fn boundary_toward(&self, target: Point) -> Point {
        let [cx, cy] = self.center();
        let dx = target[0] - cx;
        let dy = target[1] - cy;
        if dx.abs() < f32::EPSILON && dy.abs() < f32::EPSILON {
            return [cx, cy];
        }
        let hw = (self.size[0] / 2.0).max(f32::EPSILON);
        let hh = (self.size[1] / 2.0).max(f32::EPSILON);
        let t = match self.kind {
            ShapeKind::Ellipse => 1.0 / ((dx / hw).powi(2) + (dy / hh).powi(2)).sqrt(),
            ShapeKind::Diamond => 1.0 / (dx.abs() / hw + dy.abs() / hh),
            _ => {
                let tx = if dx.abs() > f32::EPSILON {
                    hw / dx.abs()
                } else {
                    f32::INFINITY
                };
                let ty = if dy.abs() > f32::EPSILON {
                    hh / dy.abs()
                } else {
                    f32::INFINITY
                };
                tx.min(ty)
            }
        };
        [cx + dx * t, cy + dy * t]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArrowHead {
    None,
    Arrow,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Connector {
    pub id: Id,
    pub from: Id,
    pub to: Id,
    #[serde(default)]
    pub label: String,
    pub color: Rgba,
    pub width: f32,
    pub end: ArrowHead,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub version: u32,
    pub next_id: u64,
    /// En orden de dibujo: el último queda arriba.
    pub shapes: Vec<Shape>,
    pub connectors: Vec<Connector>,
}

impl Default for Document {
    fn default() -> Self {
        Self {
            version: FORMAT_VERSION,
            next_id: 1,
            shapes: Vec::new(),
            connectors: Vec::new(),
        }
    }
}

impl Document {
    fn alloc_id(&mut self) -> Id {
        let id = Id(self.next_id);
        self.next_id += 1;
        id
    }

    pub fn add_shape(&mut self, kind: ShapeKind, pos: Point, size: Point) -> Id {
        let id = self.alloc_id();
        self.shapes.push(Shape::new(id, kind, pos, size));
        id
    }

    /// Conecta dos formas distintas que existan. Devuelve `None` si no es posible.
    pub fn add_connector(&mut self, from: Id, to: Id) -> Option<Id> {
        if from == to || self.shape(from).is_none() || self.shape(to).is_none() {
            return None;
        }
        let id = self.alloc_id();
        self.connectors.push(Connector {
            id,
            from,
            to,
            label: String::new(),
            color: Rgba::INK,
            width: 2.0,
            end: ArrowHead::Arrow,
        });
        Some(id)
    }

    pub fn shape(&self, id: Id) -> Option<&Shape> {
        self.shapes.iter().find(|s| s.id == id)
    }

    pub fn shape_mut(&mut self, id: Id) -> Option<&mut Shape> {
        self.shapes.iter_mut().find(|s| s.id == id)
    }

    pub fn connector(&self, id: Id) -> Option<&Connector> {
        self.connectors.iter().find(|c| c.id == id)
    }

    pub fn connector_mut(&mut self, id: Id) -> Option<&mut Connector> {
        self.connectors.iter_mut().find(|c| c.id == id)
    }

    /// Forma más alta bajo el punto.
    pub fn hit_test(&self, p: Point) -> Option<Id> {
        self.shapes
            .iter()
            .rev()
            .find(|s| s.contains(p))
            .map(|s| s.id)
    }

    /// Extremos de un conector, anclados al contorno de cada forma.
    pub fn connector_endpoints(&self, c: &Connector) -> Option<(Point, Point)> {
        let a = self.shape(c.from)?;
        let b = self.shape(c.to)?;
        Some((a.boundary_toward(b.center()), b.boundary_toward(a.center())))
    }

    /// Conector más cercano al punto, dentro de `tolerance` unidades del mundo.
    pub fn hit_connector(&self, p: Point, tolerance: f32) -> Option<Id> {
        self.connectors
            .iter()
            .rev()
            .filter_map(|c| {
                let (a, b) = self.connector_endpoints(c)?;
                let d = distance_to_segment(p, a, b);
                (d <= tolerance).then_some((c.id, d))
            })
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .map(|(id, _)| id)
    }

    /// Borra formas y todos los conectores que las tocan.
    pub fn remove_shapes(&mut self, ids: &[Id]) {
        self.shapes.retain(|s| !ids.contains(&s.id));
        self.connectors
            .retain(|c| !ids.contains(&c.from) && !ids.contains(&c.to));
    }

    pub fn remove_connector(&mut self, id: Id) {
        self.connectors.retain(|c| c.id != id);
    }

    /// Duplica formas (y los conectores entre ellas) desplazadas `offset`.
    pub fn duplicate(&mut self, ids: &[Id], offset: Point) -> Vec<Id> {
        let mut mapping = Vec::new();
        let originals: Vec<Shape> = self
            .shapes
            .iter()
            .filter(|s| ids.contains(&s.id))
            .cloned()
            .collect();
        for mut s in originals {
            let new_id = self.alloc_id();
            mapping.push((s.id, new_id));
            s.id = new_id;
            s.pos = [s.pos[0] + offset[0], s.pos[1] + offset[1]];
            self.shapes.push(s);
        }
        let lookup = |id: Id| mapping.iter().find(|(old, _)| *old == id).map(|(_, n)| *n);
        let new_connectors: Vec<Connector> = self
            .connectors
            .iter()
            .filter_map(|c| {
                let from = lookup(c.from)?;
                let to = lookup(c.to)?;
                Some(Connector {
                    from,
                    to,
                    ..c.clone()
                })
            })
            .collect();
        for mut c in new_connectors {
            c.id = self.alloc_id();
            self.connectors.push(c);
        }
        mapping.into_iter().map(|(_, n)| n).collect()
    }

    pub fn bring_to_front(&mut self, ids: &[Id]) {
        let (mut picked, rest): (Vec<_>, Vec<_>) =
            self.shapes.drain(..).partition(|s| ids.contains(&s.id));
        self.shapes = rest;
        self.shapes.append(&mut picked);
    }

    pub fn send_to_back(&mut self, ids: &[Id]) {
        let (mut picked, mut rest): (Vec<_>, Vec<_>) =
            self.shapes.drain(..).partition(|s| ids.contains(&s.id));
        picked.append(&mut rest);
        self.shapes = picked;
    }

    /// Caja que contiene todas las formas, o `None` si el documento está vacío.
    pub fn bounds(&self) -> Option<(Point, Point)> {
        let mut it = self.shapes.iter();
        let first = it.next()?;
        let (mut min, mut max) = (first.min(), first.max());
        for s in it {
            let (a, b) = (s.min(), s.max());
            min = [min[0].min(a[0]), min[1].min(a[1])];
            max = [max[0].max(b[0]), max[1].max(b[1])];
        }
        Some((min, max))
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        let mut doc: Document = serde_json::from_str(text)?;
        // Por si el archivo fue editado a mano: next_id siempre mayor que cualquier id.
        let max_id = doc
            .shapes
            .iter()
            .map(|s| s.id.0)
            .chain(doc.connectors.iter().map(|c| c.id.0))
            .max()
            .unwrap_or(0);
        doc.next_id = doc.next_id.max(max_id + 1);
        Ok(doc)
    }
}

pub fn distance_to_segment(p: Point, a: Point, b: Point) -> f32 {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let ap = [p[0] - a[0], p[1] - a[1]];
    let len2 = ab[0] * ab[0] + ab[1] * ab[1];
    let t = if len2 > 0.0 {
        ((ap[0] * ab[0] + ap[1] * ab[1]) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let closest = [a[0] + ab[0] * t, a[1] + ab[1] * t];
    ((p[0] - closest[0]).powi(2) + (p[1] - closest[1]).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_boxes() -> (Document, Id, Id) {
        let mut doc = Document::default();
        let a = doc.add_shape(ShapeKind::Rectangle, [0.0, 0.0], [100.0, 50.0]);
        let b = doc.add_shape(ShapeKind::Ellipse, [300.0, 0.0], [100.0, 50.0]);
        (doc, a, b)
    }

    #[test]
    fn hit_test_respects_shape_kind() {
        let mut doc = Document::default();
        let d = doc.add_shape(ShapeKind::Diamond, [0.0, 0.0], [100.0, 100.0]);
        assert_eq!(doc.hit_test([50.0, 50.0]), Some(d));
        // La esquina del rectángulo contenedor queda fuera del rombo.
        assert_eq!(doc.hit_test([5.0, 5.0]), None);
    }

    #[test]
    fn topmost_shape_wins() {
        let mut doc = Document::default();
        let _below = doc.add_shape(ShapeKind::Rectangle, [0.0, 0.0], [100.0, 100.0]);
        let above = doc.add_shape(ShapeKind::Rectangle, [50.0, 50.0], [100.0, 100.0]);
        assert_eq!(doc.hit_test([75.0, 75.0]), Some(above));
    }

    #[test]
    fn connector_endpoints_sit_on_outline() {
        let (mut doc, a, b) = two_boxes();
        let c = doc.add_connector(a, b).unwrap();
        let (p, q) = doc.connector_endpoints(doc.connector(c).unwrap()).unwrap();
        assert!((p[0] - 100.0).abs() < 1e-3 && (p[1] - 25.0).abs() < 1e-3);
        assert!((q[0] - 300.0).abs() < 1e-3 && (q[1] - 25.0).abs() < 1e-3);
        assert_eq!(doc.hit_connector([200.0, 27.0], 5.0), Some(c));
        assert_eq!(doc.hit_connector([200.0, 60.0], 5.0), None);
    }

    #[test]
    fn self_connections_are_rejected() {
        let (mut doc, a, _) = two_boxes();
        assert!(doc.add_connector(a, a).is_none());
    }

    #[test]
    fn removing_shape_removes_its_connectors() {
        let (mut doc, a, b) = two_boxes();
        doc.add_connector(a, b);
        doc.remove_shapes(&[a]);
        assert_eq!(doc.shapes.len(), 1);
        assert!(doc.connectors.is_empty());
    }

    #[test]
    fn duplicate_copies_inner_connectors() {
        let (mut doc, a, b) = two_boxes();
        doc.add_connector(a, b);
        let new_ids = doc.duplicate(&[a, b], [10.0, 10.0]);
        assert_eq!(new_ids.len(), 2);
        assert_eq!(doc.shapes.len(), 4);
        assert_eq!(doc.connectors.len(), 2);
        let copy = &doc.connectors[1];
        assert!(new_ids.contains(&copy.from) && new_ids.contains(&copy.to));
    }

    #[test]
    fn json_roundtrip_and_id_repair() {
        let (mut doc, a, b) = two_boxes();
        doc.add_connector(a, b);
        doc.shape_mut(a).unwrap().text = "Inicio".into();
        let json = doc.to_json().unwrap();
        let back = Document::from_json(&json).unwrap();
        assert_eq!(doc, back);

        let mut broken = doc.clone();
        broken.next_id = 1;
        let fixed = Document::from_json(&broken.to_json().unwrap()).unwrap();
        assert!(fixed.next_id > 3);
    }

    #[test]
    fn z_order() {
        let (mut doc, a, b) = two_boxes();
        doc.bring_to_front(&[a]);
        assert_eq!(doc.shapes.last().unwrap().id, a);
        doc.send_to_back(&[a]);
        assert_eq!(doc.shapes[0].id, a);
        assert_eq!(doc.shapes[1].id, b);
    }
}
