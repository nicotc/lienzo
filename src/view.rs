//! Cámara del lienzo: traduce entre coordenadas del mundo y de pantalla.

use egui::{Pos2, Rect, Vec2};

pub const MIN_ZOOM: f32 = 0.1;
pub const MAX_ZOOM: f32 = 8.0;

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    /// Desplazamiento (en píxeles) del origen del mundo respecto del área visible.
    pub pan: Vec2,
    pub zoom: f32,
    /// Área de pantalla del lienzo; se actualiza en cada frame.
    pub viewport: Rect,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            pan: Vec2::new(80.0, 80.0),
            zoom: 1.0,
            viewport: Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0)),
        }
    }
}

impl Camera {
    pub fn w2s(&self, p: Pos2) -> Pos2 {
        self.viewport.min + self.pan + p.to_vec2() * self.zoom
    }

    pub fn s2w(&self, p: Pos2) -> Pos2 {
        ((p - self.viewport.min - self.pan) / self.zoom).to_pos2()
    }

    pub fn rect_w2s(&self, r: Rect) -> Rect {
        Rect::from_min_max(self.w2s(r.min), self.w2s(r.max))
    }

    pub fn rect_s2w(&self, r: Rect) -> Rect {
        Rect::from_min_max(self.s2w(r.min), self.s2w(r.max))
    }

    /// Zoom manteniendo fijo el punto de pantalla `anchor`.
    pub fn zoom_at(&mut self, anchor: Pos2, factor: f32) {
        let world = self.s2w(anchor);
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        self.pan = (anchor - self.viewport.min) - world.to_vec2() * self.zoom;
    }

    pub fn reset_zoom(&mut self) {
        let center = self.viewport.center();
        self.zoom_at(center, 1.0 / self.zoom);
    }

    /// Encuadra el rectángulo del mundo `bounds` en el área visible.
    pub fn fit(&mut self, bounds: Rect) {
        let size = self.viewport.size();
        let bw = bounds.width().max(1.0);
        let bh = bounds.height().max(1.0);
        self.zoom = ((size.x / bw).min(size.y / bh) * 0.85).clamp(MIN_ZOOM, MAX_ZOOM);
        self.pan = size / 2.0 - bounds.center().to_vec2() * self.zoom;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_anchored_zoom() {
        let mut cam = Camera {
            pan: Vec2::new(13.0, -7.0),
            zoom: 1.5,
            viewport: Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(800.0, 600.0)),
        };
        let w = Pos2::new(42.0, -3.0);
        assert!((cam.s2w(cam.w2s(w)) - w).length() < 1e-4);

        let anchor = Pos2::new(400.0, 300.0);
        let before = cam.s2w(anchor);
        cam.zoom_at(anchor, 2.0);
        assert!((cam.s2w(anchor) - before).length() < 1e-3);
        assert!((cam.zoom - 3.0).abs() < 1e-6);
    }

    #[test]
    fn fit_centers_bounds() {
        let mut cam = Camera::default();
        let bounds = Rect::from_min_max(Pos2::new(1000.0, 1000.0), Pos2::new(1200.0, 1100.0));
        cam.fit(bounds);
        let c = cam.w2s(bounds.center());
        assert!((c - cam.viewport.center()).length() < 1e-3);
    }
}
