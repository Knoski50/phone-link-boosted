use super::*;

const SIDE: usize = 256;
const BYTES: usize = SIDE * SIDE * 4;

struct Sprite {
    frame: FrameStore,
}
impl Sprite {
    unsafe fn new(screen: HDC, bytes: &[u8; BYTES]) -> Option<Self> {
        let mut frame = FrameStore::default();
        frame.canvas(screen, SIDE as i32, SIDE as i32);
        if frame.pixels.is_null() {
            return None;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), frame.pixels, BYTES);
        Some(Self { frame })
    }

    unsafe fn blend(&self, dc: HDC, area: RECT, alpha: f32) {
        AlphaBlend(
            dc,
            area.left,
            area.top,
            area.right - area.left,
            area.bottom - area.top,
            self.frame.dc,
            0,
            0,
            SIDE as i32,
            SIDE as i32,
            BLENDFUNCTION {
                BlendOp: 0,
                BlendFlags: 0,
                SourceConstantAlpha: (alpha.clamp(0.0, 1.0) * 255.0) as u8,
                AlphaFormat: 1,
            },
        );
    }
}

const MONITOR: &[u8; BYTES] = include_bytes!("../../../../../../packaging/splash/monitor.bgra");
const PHONE: &[u8; BYTES] = include_bytes!("../../../../../../packaging/splash/phone.bgra");
const ARROWS: &[u8; BYTES] = include_bytes!("../../../../../../packaging/splash/arrows.bgra");
const LOGO: &[u8; BYTES] = include_bytes!("../../../../../../packaging/splash/logo.bgra");

pub(in crate::platform::ui) struct Artwork {
    monitor: Sprite,
    phone: Sprite,
    arrows: Sprite,
    logo: Sprite,
}
impl Artwork {
    pub(super) unsafe fn new(screen: HDC) -> Option<Self> {
        Some(Self {
            monitor: Sprite::new(screen, MONITOR)?,
            phone: Sprite::new(screen, PHONE)?,
            arrows: Sprite::new(screen, ARROWS)?,
            logo: Sprite::new(screen, LOGO)?,
        })
    }

    pub(super) unsafe fn draw(
        &mut self,
        dc: HDC,
        client: RECT,
        t: Theme,
        dpi: f32,
        ms: f32,
        font: HFONT,
    ) {
        let px = |n: f32| (n * dpi).round() as i32;
        let size = px(262.0);
        let base = rect(
            (client.right - size) / 2,
            (client.bottom - size) / 2 - px(25.0),
            size,
            size,
        );
        let progress = |first: f32, last: f32| ((ms - first) / (last - first)).clamp(0.0, 1.0);
        let ease = |p: f32| 1.0 - (1.0 - p).powi(3);
        let monitor = ease(progress(0.0, 400.0));
        let grow = ((1.0 - monitor) * size as f32 * 0.09) as i32;
        let logo = ease(progress(1640.0, 1750.0));
        if logo < 1.0 {
            let remaining = 1.0 - logo;
            self.monitor
                .blend(dc, inset(base, grow), monitor * remaining);
            if ms >= 400.0 {
                let enter = ease(progress(400.0, 700.0));
                let jump = progress(700.0, 1100.0);
                let settle = progress(1100.0, 1500.0);
                let lift = (std::f32::consts::PI * jump).sin() * 30.0
                    + (settle * std::f32::consts::TAU * 1.4).sin().abs()
                        * 9.0
                        * (1.0 - settle).powi(2);
                let mut position = shift(base, px((1.0 - enter) * 17.0 - lift));
                let distance = px(-54.0 * (1.0 - ease(jump)));
                position.left += distance;
                position.right += distance;
                self.rotate_phone((jump * std::f32::consts::PI).sin() * 0.15);
                self.phone.blend(dc, position, enter * remaining);
            }
            self.arrows
                .blend(dc, base, ease(progress(1500.0, 1690.0)) * remaining);
        }
        self.logo.blend(dc, base, logo);
        if ms >= 1500.0 {
            draw_text(
                dc,
                rect(base.left, base.bottom - px(10.0), size, px(48.0)),
                "MobSync",
                font,
                mix(t.base, t.text, ease(progress(1500.0, 1750.0))),
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }
    }

    unsafe fn rotate_phone(&mut self, angle: f32) {
        GdiFlush();
        let output = std::slice::from_raw_parts_mut(self.phone.frame.pixels, BYTES);
        if angle.abs() < 0.001 {
            output.copy_from_slice(PHONE);
            return;
        }
        let (sin, cos) = angle.sin_cos();
        let pivot = (179.0, 150.0);
        for y in 0..SIDE {
            for x in 0..SIDE {
                let dx = x as f32 - pivot.0;
                let dy = y as f32 - pivot.1;
                let sx = (pivot.0 + dx * cos + dy * sin).round() as isize;
                let sy = (pivot.1 - dx * sin + dy * cos).round() as isize;
                let index = (y * SIDE + x) * 4;
                let source = if (0..SIDE as isize).contains(&sx) && (0..SIDE as isize).contains(&sy)
                {
                    let i = (sy as usize * SIDE + sx as usize) * 4;
                    &PHONE[i..i + 4]
                } else {
                    &[0, 0, 0, 0]
                };
                output[index..index + 4].copy_from_slice(source);
            }
        }
    }
}
