use egui::{
    Align, Align2, Area, Color32, ColorImage, CornerRadius, FontId, Id, Key, Layout, Order, Rect,
    Shadow, Stroke, TextureHandle, TextureOptions, Vec2,
};
use std::io::Cursor;
use std::time::{Duration, Instant};

pub const BRAND_ICON_PNG: &[u8] = include_bytes!("../../../assets/wolfbasic.png");
pub const SPLASH_LOGO_PNG: &[u8] = include_bytes!("../../../assets/wolfbasic-splash-logo.png");

const SPLASH_DURATION: Duration = Duration::from_millis(1800);
const WOLF_RED: Color32 = Color32::from_rgb(220, 38, 38);
const SPLASH_BG: Color32 = Color32::from_rgb(247, 246, 243);
const SPLASH_BORDER: Color32 = Color32::from_rgb(217, 215, 210);

pub fn decode_png_rgba(png_bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let mut decoder = png::Decoder::new(Cursor::new(png_bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let buf_len = reader.output_buffer_size()?;
    let mut buf = vec![0u8; buf_len];
    let info = reader.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());

    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => buf
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Grayscale => buf.into_iter().flat_map(|g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return None,
    };

    Some((rgba, info.width, info.height))
}

pub fn decode_brand_icon_rgba() -> Option<(Vec<u8>, u32, u32)> {
    decode_png_rgba(BRAND_ICON_PNG)
}

pub fn load_window_icon() -> Option<egui::IconData> {
    let (rgba, width, height) = decode_brand_icon_rgba()?;
    Some(egui::IconData {
        rgba,
        width,
        height,
    })
}

pub fn ensure_brand_texture<'a>(
    ctx: &egui::Context,
    slot: &'a mut Option<TextureHandle>,
) -> Option<&'a TextureHandle> {
    if slot.is_none()
        && let Some((rgba, width, height)) = decode_brand_icon_rgba()
    {
        let img = ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &rgba);
        *slot = Some(ctx.load_texture("wolfbasic-brand-icon", img, TextureOptions::LINEAR));
    }
    slot.as_ref()
}

pub fn ensure_splash_wordmark_texture<'a>(
    ctx: &egui::Context,
    slot: &'a mut Option<TextureHandle>,
) -> Option<&'a TextureHandle> {
    if slot.is_none()
        && let Some((rgba, width, height)) = decode_png_rgba(SPLASH_LOGO_PNG)
    {
        let img = ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &rgba);
        *slot = Some(ctx.load_texture("wolfbasic-splash-wordmark", img, TextureOptions::LINEAR));
    }
    slot.as_ref()
}

pub struct SplashState {
    started_at: Instant,
    duration: Duration,
    dismissed: bool,
}

impl Default for SplashState {
    fn default() -> Self {
        Self::new()
    }
}

impl SplashState {
    pub fn new() -> Self {
        Self {
            started_at: Instant::now(),
            duration: SPLASH_DURATION,
            dismissed: false,
        }
    }

    pub fn is_active(&self) -> bool {
        !self.dismissed
    }

    pub fn dismiss(&mut self) {
        self.dismissed = true;
    }

    pub fn progress_at(&self, elapsed: Duration) -> f32 {
        let total = self.duration.as_secs_f32();
        if total <= 0.0 {
            return 1.0;
        }
        (elapsed.as_secs_f32() / total).clamp(0.0, 1.0)
    }

    pub fn show(&mut self, ctx: &egui::Context, wordmark_tex: Option<&TextureHandle>) {
        if !self.is_active() {
            return;
        }

        let elapsed = self.started_at.elapsed();
        let t = self.progress_at(elapsed);
        let user_dismissed = ctx.input(|i| {
            i.pointer.any_pressed()
                || i.key_pressed(Key::Escape)
                || i.key_pressed(Key::Space)
                || i.key_pressed(Key::Enter)
        });
        if t >= 1.0 || user_dismissed {
            self.dismiss();
            return;
        }

        ctx.request_repaint_after(Duration::from_millis(16));

        let screen = ctx.content_rect();
        Area::new(Id::unique("wb_splash_backdrop"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .interactable(true)
            .show(ctx, |ui| {
                ui.allocate_rect(screen, egui::Sense::click());
                ui.painter()
                    .rect_filled(screen, 0.0, Color32::from_black_alpha(130));
            });

        Area::new(Id::unique("wb_splash_card"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .interactable(true)
            .show(ctx, |ui| {
                let frame = egui::Frame::new()
                    .fill(SPLASH_BG)
                    .stroke(Stroke::new(1.5, SPLASH_BORDER))
                    .corner_radius(CornerRadius::same(12))
                    .shadow(Shadow {
                        offset: [0, 12],
                        blur: 28,
                        spread: 2,
                        color: Color32::from_black_alpha(100),
                    })
                    .inner_margin(28.0);

                let resp = frame
                    .show(ui, |ui| {
                        ui.set_min_size(Vec2::new(520.0, 210.0));
                        ui.set_max_width(520.0);

                        ui.with_layout(Layout::top_down(Align::Center), |ui| {
                            ui.add_space(4.0);
                            if let Some(tex) = wordmark_tex {
                                let size = tex.resolution_vec2();
                                let w = 360.0f32;
                                let h = if size.x > 0.0 {
                                    w * (size.y / size.x)
                                } else {
                                    100.0
                                };
                                ui.add(egui::Image::from_texture((tex.id(), Vec2::new(w, h))));
                            }
                            ui.add_space(16.0);
                            ui.label(
                                egui::RichText::new(
                                    "Studio IDE & Native Rust Compiler  •  IntelligentWolf Ltd",
                                )
                                .font(FontId::proportional(13.5))
                                .strong()
                                .color(Color32::from_rgb(37, 35, 37)),
                            );
                            ui.add_space(6.0);
                            let stage = if t < 0.38 {
                                "Initializing Rust bytecode VM..."
                            } else if t < 0.78 {
                                "Loading Form Designer & Toolbox..."
                            } else {
                                "Ready"
                            };
                            ui.label(
                                egui::RichText::new(format!(
                                    "Version {}  •  {stage}",
                                    env!("CARGO_PKG_VERSION")
                                ))
                                .font(FontId::proportional(12.0))
                                .color(Color32::from_rgb(100, 116, 139)),
                            );
                            ui.add_space(18.0);
                        });

                        let (bar_rect, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 6.0),
                            egui::Sense::hover(),
                        );
                        let painter = ui.painter();
                        painter.rect_filled(
                            bar_rect,
                            CornerRadius::same(3),
                            Color32::from_rgb(226, 224, 218),
                        );

                        let fill_w = (bar_rect.width() * t).max(8.0);
                        let fill_rect = Rect::from_min_max(
                            bar_rect.min,
                            egui::pos2(bar_rect.min.x + fill_w, bar_rect.max.y),
                        );
                        painter.rect_filled(fill_rect, CornerRadius::same(3), WOLF_RED);
                    })
                    .response;

                if resp.interact(egui::Sense::click()).clicked() {
                    self.dismiss();
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brand_icon_png_decodes_to_256x256_rgba() {
        let decoded = decode_brand_icon_rgba().expect("embedded wolfbasic.png must decode");
        assert_eq!(decoded.1, 256);
        assert_eq!(decoded.2, 256);
        assert_eq!(decoded.0.len(), 256 * 256 * 4);
    }

    #[test]
    fn splash_wordmark_png_decodes_cleanly() {
        let decoded =
            decode_png_rgba(SPLASH_LOGO_PNG).expect("embedded wolfbasic-splash-logo.png must decode");
        assert_eq!(decoded.1, 640);
        assert!(decoded.2 > 100);
        assert_eq!(decoded.0.len(), (decoded.1 * decoded.2 * 4) as usize);
    }

    #[test]
    fn splash_state_dismisses_and_clamps_progress() {
        let mut splash = SplashState::new();
        assert!(splash.is_active());
        assert_eq!(splash.progress_at(Duration::ZERO), 0.0);
        assert!((splash.progress_at(SPLASH_DURATION / 2) - 0.5).abs() < 0.01);
        assert_eq!(splash.progress_at(SPLASH_DURATION + Duration::from_secs(5)), 1.0);
        splash.dismiss();
        assert!(!splash.is_active());
    }
}
