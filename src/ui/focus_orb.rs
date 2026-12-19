use std::f32::consts::{FRAC_PI_2, TAU};

use gpui::prelude::*;
use gpui::{canvas, div, point, px, rgb, Bounds, FontWeight, Hsla, PathBuilder, Pixels};

/// Exact 1-to-1 port of Tazk Android's `FocusOrb` (`FocusScreen.kt`):
/// 264px dial, 60 precision chronometer ticks inside the ring, hairline `#1E1E22` outer track,
/// crisp silver/blue swept arc with subtle leading-edge dot.
#[allow(clippy::too_many_arguments)]
pub fn render_focus_orb(
    progress: f32,
    is_break: bool,
    is_running: bool,
    time_text: String,
    phase_text: &'static str,
    fg: Hsla,
    muted: Hsla,
    accent: Hsla,
) -> impl IntoElement {
    let clamped = progress.clamp(0.0, 1.0);
    let size_px = px(264.);
    let break_color: Hsla = rgb(0x38bdf8).into();
    let ring_color = if is_break { break_color } else { fg };
    let track_color: Hsla = rgb(0x1e1e22).into();
    let tick_major_idle: Hsla = rgb(0x3a3a3e).into();
    let tick_minor_idle: Hsla = rgb(0x1c1c1f).into();
    let _ = accent;

    div()
        .relative()
        .w(size_px)
        .h(size_px)
        .flex()
        .items_center()
        .justify_center()
        .child(
            canvas(
                move |_bounds, _window, _cx| (),
                move |bounds: Bounds<Pixels>, _, window, _cx| {
                    let cx_p = bounds.origin.x + bounds.size.width / 2.0;
                    let cy_p = bounds.origin.y + bounds.size.height / 2.0;
                    let arc_inset = px(18.);
                    let arc_r = (bounds.size.width.min(bounds.size.height) / 2.0) - arc_inset;

                    // 60 radial precision chronometer ticks INSIDE the ring
                    let tick_outer = arc_r.to_f64() as f32 - 10.0;
                    for i in 0..60 {
                        let is_major = i % 5 == 0;
                        let tick_len = if is_major { 7.0 } else { 3.5 };
                        let tick_inner = tick_outer - tick_len;
                        let angle = -FRAC_PI_2 + (i as f32 / 60.0) * TAU;
                        let cos_a = angle.cos();
                        let sin_a = angle.sin();

                        let tick_fraction = i as f32 / 60.0;
                        let swept = clamped > 0.0 && clamped >= tick_fraction;
                        let tick_color = if swept && is_break {
                            break_color.opacity(if is_major { 0.90 } else { 0.55 })
                        } else if swept {
                            fg.opacity(if is_major { 0.85 } else { 0.50 })
                        } else if is_major {
                            tick_major_idle
                        } else {
                            tick_minor_idle
                        };

                        let mut tick = PathBuilder::stroke(px(if is_major { 1.5 } else { 1.0 }));
                        tick.move_to(point(
                            cx_p + px(tick_inner * cos_a),
                            cy_p + px(tick_inner * sin_a),
                        ));
                        tick.line_to(point(
                            cx_p + px(tick_outer * cos_a),
                            cy_p + px(tick_outer * sin_a),
                        ));
                        if let Ok(path) = tick.build() {
                            window.paint_path(path, tick_color);
                        }
                    }

                    // Crisp hairline outer track (#1E1E22, 1.5px)
                    let mut track = PathBuilder::stroke(px(1.5));
                    append_arc(&mut track, cx_p, cy_p, arc_r, 0.0, TAU, 96);
                    if let Ok(path) = track.build() {
                        window.paint_path(path, track_color);
                    }

                    // Swept progress arc + crisp leading-edge dot
                    if clamped > 0.002 {
                        let mut arc = PathBuilder::stroke(px(2.5));
                        let sweep = clamped * TAU;
                        append_arc(
                            &mut arc,
                            cx_p,
                            cy_p,
                            arc_r,
                            -FRAC_PI_2,
                            -FRAC_PI_2 + sweep,
                            ((clamped * 96.0).ceil() as usize).max(12),
                        );
                        if let Ok(path) = arc.build() {
                            window.paint_path(path, ring_color);
                        }

                        let tip_angle = -FRAC_PI_2 + sweep;
                        let r_f = arc_r.to_f64() as f32;
                        let tx = cx_p + px(r_f * tip_angle.cos());
                        let ty = cy_p + px(r_f * tip_angle.sin());
                        let mut dot = PathBuilder::stroke(px(4.0));
                        append_arc(&mut dot, tx, ty, px(1.0), 0.0, TAU, 12);
                        if let Ok(path) = dot.build() {
                            window.paint_path(path, ring_color);
                        }
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(52.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(fg)
                        .child(time_text),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if is_running { ring_color } else { muted })
                        .child(phase_text.to_uppercase()),
                ),
        )
}

fn append_arc(
    builder: &mut PathBuilder,
    cx: Pixels,
    cy: Pixels,
    radius: Pixels,
    start: f32,
    end: f32,
    segments: usize,
) {
    let r = radius.to_f64() as f32;
    let x0 = cx + px(r * start.cos());
    let y0 = cy + px(r * start.sin());
    builder.move_to(point(x0, y0));
    for i in 1..=segments {
        let t = i as f32 / segments as f32;
        let angle = start + (end - start) * t;
        builder.line_to(point(cx + px(r * angle.cos()), cy + px(r * angle.sin())));
    }
}
