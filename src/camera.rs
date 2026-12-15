//! Camera zoom is in macOS points per world pixel. The UI and viewport scale
//! independently, so a window resize reveals terrain without resizing a building.
use crate::draw::{Layout, Rect, rect};
use iron_harbor::{
    terrain::{DEFAULT_VIEW, HEIGHT, WIDTH},
    world::Point,
};

#[derive(Debug, Clone, Copy)]
pub struct Camera {
    pub center: Point,
    pub zoom: f32,
    pub overview: bool,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            center: DEFAULT_VIEW,
            zoom: 0.85,
            overview: false,
        }
    }
}
impl Camera {
    pub fn unit(&self, l: Layout) -> f32 {
        if self.overview {
            (l.map.w / WIDTH).min(l.map.h / HEIGHT)
        } else {
            self.zoom / l.scale
        }
    }
    pub fn area(&self, l: Layout) -> Rect {
        let s = self.unit(l);
        let c = l.map.mid();
        let focus = if self.overview {
            (WIDTH / 2., HEIGHT / 2.)
        } else {
            self.center
        };
        rect(c.0 - focus.0 * s, c.1 - focus.1 * s, WIDTH * s, HEIGHT * s)
    }
    pub fn screen(&self, l: Layout, q: Point) -> Point {
        let r = self.area(l);
        let s = self.unit(l);
        (r.x + q.0 * s, r.y + q.1 * s)
    }
    pub fn world(&self, l: Layout, p: Point) -> Point {
        let r = self.area(l);
        let s = self.unit(l);
        ((p.0 - r.x) / s, (p.1 - r.y) / s)
    }
    pub fn clamp(&mut self, l: Layout) {
        let s = self.zoom / l.scale;
        let dx = (l.map.w / s * 0.5).min(WIDTH * 0.5);
        let dy = (l.map.h / s * 0.5).min(HEIGHT * 0.5);
        self.center.0 = self.center.0.clamp(dx, WIDTH - dx);
        self.center.1 = self.center.1.clamp(dy, HEIGHT - dy);
    }
    pub fn focus(&mut self, l: Layout, target: Point) {
        self.center = target;
        self.overview = false;
        self.clamp(l);
    }
    pub fn magnify(&mut self, l: Layout, delta: f32, point: Point) {
        let world = self.world(l, point);
        let keep = self.unit(l) * l.scale;
        self.overview = false;
        self.zoom = (keep * delta.exp()).clamp(0.39, 2.6);
        let s = self.unit(l);
        let mid = l.map.mid();
        self.focus(
            l,
            (
                world.0 + (mid.0 - point.0) / s,
                world.1 + (mid.1 - point.1) / s,
            ),
        );
    }
    pub fn radar(l: Layout) -> Rect {
        let w = 186.;
        rect(
            l.map.w - w - 16.,
            l.h - l.bottom - 190.,
            w,
            w * HEIGHT / WIDTH,
        )
    }
    pub fn on_radar(&mut self, l: Layout, p: Point) {
        let r = Self::radar(l);
        self.focus(l, ((p.0 - r.x) * WIDTH / r.w, (p.1 - r.y) * HEIGHT / r.h));
    }
    pub fn footprint(&self, l: Layout) -> Rect {
        let r = Self::radar(l);
        let tl = self.world(l, (0., l.map.y));
        let br = self.world(l, (l.map.w, l.map.y + l.map.h));
        let x = tl.0.max(0.);
        let y = tl.1.max(0.);
        rect(
            r.x + x * r.w / WIDTH,
            r.y + y * r.h / HEIGHT,
            (br.0.min(WIDTH) - x) * r.w / WIDTH,
            (br.1.min(HEIGHT) - y) * r.h / HEIGHT,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resizing_changes_area_not_sprite_scale() {
        let mut cam = Camera::default();
        for (w, h) in [
            (960., 640.),
            (1320., 810.),
            (1440., 900.),
            (1800., 1100.),
            (2560., 1080.),
            (1100., 1350.),
        ] {
            let l = Layout::from_window(w, h);
            for zoom in [0.39, 1., 1.44, 2.6] {
                cam.zoom = zoom;
                cam.clamp(l);
                let a = cam.screen(l, (650., 1300.));
                let b = cam.screen(l, (730., 1380.));
                for d in [b.0 - a.0, b.1 - a.1] {
                    assert!((l.scale * d - 80. * zoom).abs() < 0.001);
                }
                let area = cam.area(l);
                assert!((area.w / area.h - WIDTH / HEIGHT).abs() < 0.0001);
            }
        }
    }
    #[test]
    fn larger_window_reveals_more_of_the_same_map() {
        let cam = Camera::default();
        let a = cam.footprint(Layout::from_window(960., 640.));
        let b = cam.footprint(Layout::from_window(1440., 900.));
        assert!(b.w > a.w && b.h > a.h);
        assert!(
            (b.mid().0
                - Camera::radar(Layout::from_window(1440., 900.)).x
                - DEFAULT_VIEW.0 / WIDTH * 186.)
                .abs()
                < 0.001
        );
    }
    #[test]
    fn zoom_anchors_mouse_and_overview_fits() {
        let l = Layout::from_window(1350., 800.);
        let mut cam = Camera::default();
        let p = (252., 362.);
        let t = cam.world(l, p);
        cam.magnify(l, 0.3, p);
        let after = cam.world(l, p);
        assert!((t.0 - after.0).abs() < 0.001 && (t.1 - after.1).abs() < 0.001);
        cam.overview = true;
        let bounds = cam.area(l);
        assert!(bounds.w <= l.map.w + 0.01 && bounds.h <= l.map.h + 0.01);
    }
}
