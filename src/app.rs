//! egui front end: phantom view with the moving source, "current scan" and
//! "results" images, plus a few controls.

use eframe::egui;
use egui::{Color32, Pos2, Rect, Sense, Stroke, Vec2};

use crate::sim::{self, Phantom, Shape, Tomograph};

const DEFAULT_POINTS: usize = 128;
const DEFAULT_TAKES: usize = 720;
/// World half-extent shown in every view (body radius is 1, like the LabVIEW graph).
const VIEW_EXTENT: f32 = 1.1;

pub struct TomoApp {
    sim: Tomograph,
    /// Selected test object (Christmas tree by default).
    phantom: Phantom,
    points: usize,
    takes: usize,
    /// Takes acquired per second.
    speed: f32,
    running: bool,
    looping: bool,
    show_rays: bool,
    /// Show the ramp-filtered (FBP) result instead of the plain sum.
    filtered: bool,
    /// Exponent of the |f|^a filter: 0 = plain sum, 1 = full ramp.
    filter_strength: f32,
    /// Fractional takes left over from previous frames.
    pending: f32,
    textures_dirty: bool,
    scan_tex: Option<egui::TextureHandle>,
    result_tex: Option<egui::TextureHandle>,
    sino_tex: Option<egui::TextureHandle>,
}

impl Default for TomoApp {
    fn default() -> Self {
        Self {
            sim: Tomograph::new(DEFAULT_POINTS, DEFAULT_TAKES),
            phantom: Phantom::default(),
            points: DEFAULT_POINTS,
            takes: DEFAULT_TAKES,
            speed: 80.0,
            running: true,
            looping: false,
            show_rays: true,
            filtered: false,
            filter_strength: sim::DEFAULT_FILTER_STRENGTH,
            pending: 0.0,
            textures_dirty: true,
            scan_tex: None,
            result_tex: None,
            sino_tex: None,
        }
    }
}

impl eframe::App for TomoApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.advance(ui);
        self.update_textures(ui);

        egui::CentralPanel::default().show(ui, |ui| {
            self.controls(ui);
            ui.separator();
            self.views(ui);
        });
    }
}

impl TomoApp {
    /// Run the simulation forward according to elapsed time.
    fn advance(&mut self, ui: &egui::Ui) {
        if !self.running {
            return;
        }
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        self.pending += dt * self.speed;
        while self.pending >= 1.0 {
            self.pending -= 1.0;
            if self.sim.finished() {
                if self.looping {
                    self.sim.reset();
                } else {
                    self.running = false;
                    self.pending = 0.0;
                    break;
                }
            }
            self.sim.step();
            self.textures_dirty = true;
        }
        ui.ctx().request_repaint();
    }

    fn restart(&mut self) {
        self.sim = Tomograph::with_phantom(self.points, self.takes, self.phantom);
        self.sim.set_filter_strength(self.filter_strength);
        self.pending = 0.0;
        self.textures_dirty = true;
    }

    fn update_textures(&mut self, ui: &egui::Ui) {
        if !self.textures_dirty {
            return;
        }
        self.textures_dirty = false;
        let n = self.sim.n;
        upload(&mut self.scan_tex, ui.ctx(), "scan", [n, n], &self.sim.scan);
        let result = if self.filtered { &self.sim.result_filtered } else { &self.sim.result };
        upload(&mut self.result_tex, ui.ctx(), "result", [n, n], result);
        let sino_size = [self.sim.detectors, self.sim.takes];
        upload(&mut self.sino_tex, ui.ctx(), "sinogram", sino_size, &self.sim.sinogram);
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        ui.heading("Simple Tomography Simulator");
        let hidden = match self.phantom {
            Phantom::ChristmasTree => "a hidden Christmas tree",
            Phantom::Snowflake => "a hidden snowflake",
            Phantom::ClassicFlaws => "3 hidden flaws",
        };
        ui.label(format!(
            "A source circles a body with {hidden}. Each projection back-projects the \
             object shadows (current scan); summing all projections reconstructs the interior (results)."
        ));
        ui.add_space(4.0);

        ui.horizontal_wrapped(|ui| {
            ui.label("test object:");
            let mut changed = false;
            for ph in Phantom::ALL {
                changed |= ui.radio_value(&mut self.phantom, ph, ph.label()).changed();
            }
            if changed {
                self.restart();
                self.running = true;
            }
        });

        ui.horizontal_wrapped(|ui| {
            let label = if self.running { "Pause" } else { "Run" };
            if ui.button(label).clicked() {
                if !self.running && self.sim.finished() {
                    self.sim.reset();
                    self.textures_dirty = true;
                }
                self.running = !self.running;
            }
            if ui.button("Step").clicked() {
                self.running = false;
                if self.sim.finished() {
                    self.sim.reset();
                }
                self.sim.step();
                self.textures_dirty = true;
            }
            if ui.button("Reset").clicked() {
                self.restart();
            }
            ui.checkbox(&mut self.looping, "Loop");
            ui.checkbox(&mut self.show_rays, "Show beam");
            ui.separator();

            // Controls are grouped in compact columns (captions above the
            // sliders) so the row stays narrow and rarely wraps on resize.

            // Column: ramp filter checkbox with its strength right below.
            ui.vertical(|ui| {
                if ui
                    .checkbox(&mut self.filtered, "Ramp filter (sharper)")
                    .on_hover_text(
                        "Filtered back-projection with the strength below; \
                         off = plain sum as in the LabVIEW demo",
                    )
                    .changed()
                {
                    self.textures_dirty = true;
                }
                ui.add_enabled_ui(self.filtered, |ui| {
                    ui.label("filter strength");
                    let slider =
                        egui::Slider::new(&mut self.filter_strength, 0.0..=1.0).step_by(0.05);
                    if ui
                        .add(slider)
                        .on_hover_text("0 = plain sum, 1 = full ramp filter; changing restarts the scan")
                        .changed()
                    {
                        self.restart();
                    }
                });
            });
            ui.separator();

            let mut changed = false;
            // Column: number of projections.
            ui.vertical(|ui| {
                ui.label("number of projections");
                changed |= ui.add(egui::Slider::new(&mut self.takes, 4..=1440)).changed();
            });
            // Column: DDA size with the animation speed right below.
            ui.vertical(|ui| {
                ui.label("size of the DDA");
                changed |= ui.add(egui::Slider::new(&mut self.points, 16..=256)).changed();
                ui.label("shots/s");
                ui.add(egui::Slider::new(&mut self.speed, 1.0..=400.0));
            });
            if changed {
                self.restart();
            }
        });

        let shown = self.sim.take.saturating_sub(1);
        ui.label(format!(
            "projection {} / {}    source angle {:.0}\u{00B0}",
            self.sim.take,
            self.sim.takes,
            self.sim.angle(shown).to_degrees()
        ));
    }

    fn views(&mut self, ui: &mut egui::Ui) {
        let gap = ui.spacing().item_spacing.x;
        let avail = ui.available_size();
        // Big square on the left, two half-size squares stacked in the middle,
        // and the tall sinogram (half as wide as the big square) on the right.
        let big = (avail.y).min((avail.x - 2.0 * gap) / 2.0).max(150.0);
        let small = (big - gap) / 2.0;

        ui.horizontal_top(|ui| {
            self.phantom_view(ui, big);
            ui.vertical(|ui| {
                self.image_view(ui, small, "current scan", true);
                let title = if self.filtered { "results (filtered)" } else { "results" };
                self.image_view(ui, small, title, false);
            });
            self.sinogram_view(ui, Vec2::new(small, big));
        });
    }

    /// "real situation": body, test objects, moving source and its beam.
    fn phantom_view(&self, ui: &mut egui::Ui, size: f32) {
        let (response, painter) = ui.allocate_painter(Vec2::splat(size), Sense::hover());
        let view = View::new(response.rect);

        painter.rect_filled(view.rect, 4.0, Color32::from_gray(245));
        // light grid every 0.5 units
        let grid = Stroke::new(1.0_f32, Color32::from_gray(215));
        for k in -2..=2 {
            let v = k as f32 * 0.5;
            painter.line_segment(
                [view.pos(v, -VIEW_EXTENT), view.pos(v, VIEW_EXTENT)],
                grid,
            );
            painter.line_segment(
                [view.pos(-VIEW_EXTENT, v), view.pos(VIEW_EXTENT, v)],
                grid,
            );
        }

        // objects (in order, so baubles are painted over the foliage)
        for o in &self.sim.objects {
            let color = Color32::from_rgb(o.color[0], o.color[1], o.color[2]);
            match &o.shape {
                Shape::Circle(c) => {
                    painter.circle_filled(view.pos(c.x, c.y), view.len(c.r), color);
                }
                Shape::Polygon(pts) => {
                    // egui only fills convex paths, so triangulate.
                    let mut mesh = egui::Mesh::default();
                    for &(x, y) in pts {
                        mesh.colored_vertex(view.pos(x, y), color);
                    }
                    for [a, b, c] in sim::triangulate(pts) {
                        mesh.add_triangle(a as u32, b as u32, c as u32);
                    }
                    painter.add(egui::Shape::mesh(mesh));
                }
            }
        }
        // body
        painter.circle_stroke(
            view.pos(0.0, 0.0),
            view.len(1.0),
            Stroke::new(1.5_f32, Color32::from_rgb(220, 90, 50)),
        );

        // beam: for every object the two edge rays from the source, i.e. the
        // edges of the shadow that the object throws into the current scan.
        let src = self.sim.current_source();
        if self.show_rays {
            let ray = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(40, 60, 220, 150));
            for o in &self.sim.objects {
                let Some((lo, hi)) = o.shadow_edges(src) else {
                    continue; // source sits inside the object: no edges
                };
                for a in [lo, hi] {
                    let (ux, uy) = (a.cos(), a.sin());
                    // second intersection of the ray with the unit circle
                    let t = -2.0 * (src.0 * ux + src.1 * uy);
                    if t > 0.0 {
                        painter.line_segment(
                            [
                                view.pos(src.0, src.1),
                                view.pos(src.0 + t * ux, src.1 + t * uy),
                            ],
                            ray,
                        );
                    }
                }
            }
        }
        // source
        painter.circle_stroke(
            view.pos(src.0, src.1),
            view.len(0.1),
            Stroke::new(1.5_f32, Color32::from_rgb(30, 50, 200)),
        );

        caption(&painter, view.rect, self.sim.phantom.caption(), Color32::from_gray(60));
    }

    /// One of the two intensity images, drawn in the same coordinates as the phantom.
    fn image_view(&self, ui: &mut egui::Ui, size: f32, title: &str, is_scan: bool) {
        let (response, painter) = ui.allocate_painter(Vec2::splat(size), Sense::hover());
        let view = View::new(response.rect);
        painter.rect_filled(view.rect, 4.0, Color32::BLACK);

        let texture = if is_scan { &self.scan_tex } else { &self.result_tex };
        if let Some(texture) = texture {
            // The image covers world [-1, 1] x [-1, 1].
            let image_rect = Rect::from_min_max(view.pos(-1.0, 1.0), view.pos(1.0, -1.0));
            let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
            painter.image(texture.id(), image_rect, uv, Color32::WHITE);
        }

        if is_scan && self.sim.take > 0 {
            let src = self.sim.current_source();
            painter.circle_filled(view.pos(src.0, src.1), 3.0, Color32::from_rgb(255, 200, 60));
        }
        caption(&painter, view.rect, title, Color32::from_gray(220));
    }

    /// Sinogram: one row per take (angle 0 at the top, growing downwards),
    /// each row is the line profile of that take's projection.
    fn sinogram_view(&self, ui: &mut egui::Ui, size: Vec2) {
        let (response, painter) = ui.allocate_painter(size, Sense::hover());
        let rect = response.rect;
        painter.rect_filled(rect, 4.0, Color32::BLACK);

        if let Some(texture) = &self.sino_tex {
            let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
            painter.image(texture.id(), rect, uv, Color32::WHITE);
        }

        // marker under the most recent row
        if self.sim.take > 0 && !self.sim.finished() {
            let y = rect.top() + rect.height() * self.sim.take as f32 / self.sim.takes as f32;
            painter.line_segment(
                [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                Stroke::new(1.0_f32, Color32::from_rgb(255, 200, 60)),
            );
        }

        let text = Color32::from_gray(220);
        caption(&painter, rect, "sinogram", text);
        let font = egui::FontId::proportional(11.0);
        painter.text(
            rect.right_top() + Vec2::new(-6.0, 4.0),
            egui::Align2::RIGHT_TOP,
            "0\u{00B0}",
            font.clone(),
            text,
        );
        painter.text(
            rect.right_bottom() + Vec2::new(-6.0, -4.0),
            egui::Align2::RIGHT_BOTTOM,
            "360\u{00B0}",
            font,
            text,
        );
    }
}

/// Maps world coordinates (y up, +-VIEW_EXTENT) into a square screen rect.
struct View {
    rect: Rect,
    scale: f32,
}

impl View {
    fn new(rect: Rect) -> Self {
        Self {
            rect,
            scale: rect.width().min(rect.height()) / (2.0 * VIEW_EXTENT),
        }
    }

    fn pos(&self, x: f32, y: f32) -> Pos2 {
        let c = self.rect.center();
        Pos2::new(c.x + x * self.scale, c.y - y * self.scale)
    }

    fn len(&self, world: f32) -> f32 {
        world * self.scale
    }
}

fn caption(painter: &egui::Painter, rect: Rect, text: &str, color: Color32) {
    painter.text(
        rect.left_top() + Vec2::new(6.0, 4.0),
        egui::Align2::LEFT_TOP,
        text,
        egui::FontId::proportional(13.0),
        color,
    );
}

fn upload(
    slot: &mut Option<egui::TextureHandle>,
    ctx: &egui::Context,
    name: &str,
    size: [usize; 2],
    data: &[f32],
) {
    let image = egui::ColorImage::from_rgb(size, &sim::to_rgb(data));
    // NEAREST keeps the blocky pixel look of the LabVIEW original.
    let options = egui::TextureOptions::NEAREST;
    match slot {
        Some(texture) => texture.set(image, options),
        None => *slot = Some(ctx.load_texture(name, image, options)),
    }
}
