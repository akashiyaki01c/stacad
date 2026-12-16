use eframe::egui;
use stacad_types::point::Point2;
use uom::si::length::meter;

#[derive(Clone, Debug)]
pub struct Viewport {
    pub center_x_m: f64,
    pub center_y_m: f64,
    pub scale_px_per_m: f64,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            center_x_m: 50.0,
            center_y_m: 20.0,
            scale_px_per_m: 4.0,
        }
    }
}

impl Viewport {
    pub fn world_to_screen(&self, rect: egui::Rect, x_m: f64, y_m: f64) -> egui::Pos2 {
        let cx = rect.center().x as f64;
        let cy = rect.center().y as f64;
        egui::pos2(
            (cx + (x_m - self.center_x_m) * self.scale_px_per_m) as f32,
            (cy - (y_m - self.center_y_m) * self.scale_px_per_m) as f32,
        )
    }

    pub fn world_point_to_screen(&self, rect: egui::Rect, p: Point2) -> egui::Pos2 {
        self.world_to_screen(rect, p.x.get::<meter>(), p.y.get::<meter>())
    }

    pub fn screen_to_world(&self, rect: egui::Rect, pos: egui::Pos2) -> (f64, f64) {
        let cx = rect.center().x as f64;
        let cy = rect.center().y as f64;
        let x = self.center_x_m + (pos.x as f64 - cx) / self.scale_px_per_m;
        let y = self.center_y_m - (pos.y as f64 - cy) / self.scale_px_per_m;
        (x, y)
    }

    pub fn zoom_at(&mut self, rect: egui::Rect, mouse: egui::Pos2, factor: f64) {
        let before = self.screen_to_world(rect, mouse);
        self.scale_px_per_m = (self.scale_px_per_m * factor).clamp(0.1, 200.0);
        let after = self.screen_to_world(rect, mouse);
        self.center_x_m += before.0 - after.0;
        self.center_y_m += before.1 - after.1;
    }

    pub fn pan_pixels(&mut self, delta: egui::Vec2) {
        self.center_x_m -= delta.x as f64 / self.scale_px_per_m;
        self.center_y_m += delta.y as f64 / self.scale_px_per_m;
    }

    pub fn fit_bounds(&mut self, rect: egui::Rect, min_x: f64, min_y: f64, max_x: f64, max_y: f64) {
        let w = (max_x - min_x).max(1.0);
        let h = (max_y - min_y).max(1.0);
        let pad = 20.0_f64;
        let sx = ((rect.width() as f64 - pad * 2.0) / w).max(0.1);
        let sy = ((rect.height() as f64 - pad * 2.0) / h).max(0.1);
        self.scale_px_per_m = sx.min(sy).clamp(0.1, 200.0);
        self.center_x_m = (min_x + max_x) / 2.0;
        self.center_y_m = (min_y + max_y) / 2.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_screen_roundtrip() {
        let vp = Viewport {
            center_x_m: 10.0,
            center_y_m: 20.0,
            scale_px_per_m: 2.0,
        };
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let p = vp.world_to_screen(rect, 30.0, 10.0);
        let (x, y) = vp.screen_to_world(rect, p);
        assert!((x - 30.0).abs() < 1e-6);
        assert!((y - 10.0).abs() < 1e-6);
    }
}
