use super::*;

fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Independently drawn pieces of the existing blue MobSync icon.
pub(super) unsafe fn draw(dc: HDC, client: RECT, t: Theme, dpi: f32, ms: f32, font: HFONT) {
    let cx = client.right / 2;
    let cy = client.bottom / 2 - (27.0 * dpi) as i32;
    let px = |logical: f32| (logical * dpi).round() as i32;
    let r = |x: f32, y: f32, w: f32, h: f32| rect(cx + px(x), cy + px(y), px(w), px(h));
    let monitor = ease(ms / 400.0);
    let grow = 0.84 + monitor * 0.16;
    let face = mix(t.base, t.tint, monitor);
    let outline = mix(t.base, t.accent, monitor);
    round(
        dc,
        r(-67.0 * grow, -42.0 * grow, 116.0 * grow, 75.0 * grow),
        face,
        outline,
        px(15.0),
    );
    round(dc, r(-32.0, 40.0, 48.0, 5.0), outline, outline, px(4.0));
    if ms >= 400.0 {
        let enter = ease((ms - 400.0) / 300.0);
        let jump = ((ms - 700.0) / 400.0).clamp(0.0, 1.0);
        let settle = ((ms - 1100.0) / 400.0).clamp(0.0, 1.0);
        let lift = (std::f32::consts::PI * jump).sin() * 35.0
            + (settle * std::f32::consts::PI * 2.0).sin().max(0.0) * 8.0 * (1.0 - settle);
        let x = -49.0 + 22.0 * enter + 67.0 * ease(jump);
        let y = 17.0 + (1.0 - enter) * 18.0 - lift;
        let save = SaveDC(dc);
        SetGraphicsMode(dc, GM_ADVANCED);
        let theta = jump.sin() * 0.17 * (1.0 - jump);
        let pivot = (cx + px(x + 21.0), cy + px(y + 36.0));
        let (sin, cos) = theta.sin_cos();
        SetWorldTransform(
            dc,
            &XFORM {
                eM11: cos,
                eM12: sin,
                eM21: -sin,
                eM22: cos,
                eDx: pivot.0 as f32 * (1.0 - cos) + pivot.1 as f32 * sin,
                eDy: pivot.1 as f32 * (1.0 - cos) - pivot.0 as f32 * sin,
            },
        );
        let body = mix(t.base, t.surface, enter);
        let rim = mix(t.base, t.accent, enter);
        round(dc, r(x, y, 43.0, 73.0), body, rim, px(13.0));
        round(dc, r(x + 15.0, y + 58.0, 13.0, 3.0), rim, rim, px(3.0));
        RestoreDC(dc, save);
    }
    if ms >= 1500.0 {
        let appear = ease((ms - 1500.0) / 250.0);
        let arrow = mix(face, t.accent, appear);
        let pen = CreatePen(PS_SOLID, px(3.0).max(1), arrow);
        let old = SelectObject(dc, pen);
        for (start, end, y) in [(-27.0, 23.0, -11.0), (23.0, -27.0, 1.0)] {
            let tip = start + (end - start) * appear;
            let dir = if end > start { 1.0 } else { -1.0 };
            MoveToEx(dc, cx + px(start), cy + px(y), ptr::null_mut());
            LineTo(dc, cx + px(tip), cy + px(y));
            MoveToEx(
                dc,
                cx + px(tip - 6.0 * dir),
                cy + px(y - 5.0),
                ptr::null_mut(),
            );
            LineTo(dc, cx + px(tip), cy + px(y));
            LineTo(dc, cx + px(tip - 6.0 * dir), cy + px(y + 5.0));
        }
        SelectObject(dc, old);
        DeleteObject(pen);
        draw_text(
            dc,
            r(-142.0, 109.0, 284.0, 51.0),
            "MobSync",
            font,
            mix(t.base, t.text, appear),
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    }
}
