//! Display preferences and navigation on screens smaller than the zoomed layout.
use super::*;

pub fn volume_label(value: f32) -> String {
    format!("{}%", (value.clamp(0., 1.) * 100.).round() as u8)
}

pub fn zoom_input(ctx: &mut Context, current: u16) -> Option<u16> {
    let mut next = i32::from(current);
    let bump = |n: i32| n.clamp(i32::from(MIN_ZOOM), i32::from(MAX_ZOOM));
    ctx.input.keys.retain(|(key, m)| {
        if !m.command || m.alt {
            return true;
        }
        next = match *key {
            Key::Char('+' | '=') => bump(next + 5),
            Key::Char('-' | '_') => bump(next - 5),
            Key::Char('0') => 100,
            _ => return true,
        };
        false
    });
    let wheel = ctx.input.command_scroll;
    if wheel != 0. {
        ctx.input.scroll.y -= wheel;
        ctx.input.command_scroll = 0.;
        let id = Id::new("zoom-wheel");
        let (last, rest): (f64, f32) = ctx.get(id);
        let total = wheel + if ctx.time - last < 0.35 { rest } else { 0. };
        let ticks = (total / 56.).trunc().clamp(-50., 50.) as i32;
        ctx.set(id, (ctx.time, total % 56.));
        next = bump(next + ticks * 5);
    }
    (next != i32::from(current)).then_some(next as u16)
}

pub fn begin_view(ctx: &mut Context, mini: bool) -> Vec2 {
    if mini {
        return Vec2::ZERO;
    }
    let visible = ctx.screen.size();
    let size = visible.max(vec2(MIN_SIZE.0, MIN_SIZE.1));
    let limit = size - visible;
    let id = Id::new("zoom-pan");
    let (previous, old_scale): (Vec2, f32) = ctx.get(id);
    let mut pan = previous;
    if limit != Vec2::ZERO {
        // Keep the content beneath the pointer in view across a zoom change.
        if old_scale > 0. && old_scale != ctx.pixels_per_point {
            let at = ctx.input.pointer.unwrap_or(visible * 0.5);
            pan += at * (ctx.pixels_per_point / old_scale - 1.);
        }
        ctx.input.keys.retain(|(key, m)| {
            if !m.command || !m.shift || m.alt {
                return true;
            }
            match key {
                Key::Left => pan.x -= visible.x * 0.4,
                Key::Right => pan.x += visible.x * 0.4,
                Key::Up => pan.y -= visible.y * 0.4,
                Key::Down => pan.y += visible.y * 0.4,
                _ => return true,
            }
            false
        });
        if let Some(p) = ctx
            .input
            .pointer
            .filter(|_| ctx.input.focused && !ctx.input.down)
        {
            let edge = |x: f32, len: f32| {
                if x < 10. {
                    -1.
                } else if x > len - 10. {
                    1.
                } else {
                    0.
                }
            };
            pan += vec2(edge(p.x, visible.x), edge(p.y, visible.y)) * (ctx.dt * 420.);
        }
    }
    pan = pan.max(Vec2::ZERO).min(limit);
    if pan != previous {
        ctx.request_repaint();
    }
    ctx.set(id, (pan, ctx.pixels_per_point));
    ctx.begin_viewport(size, pan);
    pan
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_glass::input::{Event, Modifiers};

    #[test]
    fn volume_is_bounded_and_rounded() {
        for (v, s) in [
            (-0.2, "0%"),
            (0., "0%"),
            (0.354, "35%"),
            (0.356, "36%"),
            (1., "100%"),
            (2., "100%"),
        ] {
            assert_eq!(volume_label(v), s);
        }
    }

    #[test]
    fn saved_preferences_and_legacy_zoom() {
        let old: Extras = serde_json::from_str(r#"{"zoom":3}"#).unwrap();
        assert_eq!(old.percent(), 130);
        assert_eq!(old.graphics, Graphics::Medium);
        for graphics in [Graphics::Maximum, Graphics::Medium, Graphics::Off] {
            for pct in [50, 125, 300] {
                let settings = Extras {
                    graphics,
                    zoom_percent: Some(pct),
                    ..Default::default()
                };
                let bytes = serde_json::to_vec(&settings).unwrap();
                let loaded: Extras = serde_json::from_slice(&bytes).unwrap();
                assert_eq!((loaded.graphics, loaded.percent()), (graphics, pct));
            }
        }
    }

    #[test]
    fn shortcuts_limits_and_scroll_consumption() {
        let mut ctx = Context::new();
        let ctrl = Event::Modifiers(Modifiers {
            command: true,
            ctrl: true,
            ..Default::default()
        });
        let mut pct = 100;
        for (key, times, expected) in [('+', 1, 105), ('=', 50, 300), ('-', 60, 50), ('0', 1, 100)]
        {
            let mut keys = vec![ctrl.clone()];
            keys.extend(vec![Event::Key(Key::Char(key)); times]);
            ctx.begin_frame(vec2(800., 600.), 1., 0.1, &keys);
            pct = zoom_input(&mut ctx, pct).unwrap_or(pct);
            assert_eq!(pct, expected);
            assert!(ctx.input.keys.is_empty());
            ctx.end_frame();
        }
        ctx.begin_frame(
            vec2(800., 600.),
            1.,
            0.2,
            &[
                ctrl,
                Event::Scroll(vec2(0., -56.)),
                Event::Modifiers(Default::default()),
                Event::Scroll(vec2(0., 12.)),
            ],
        );
        assert_eq!(zoom_input(&mut ctx, 100), Some(95));
        assert_eq!(ctx.input.scroll.y, 12.);
    }

    #[test]
    fn zoomed_window_can_reach_all_corners() {
        let mut ctx = Context::new();
        let m = Event::Modifiers(Modifiers {
            command: true,
            shift: true,
            ..Default::default()
        });
        for i in 1..=6 {
            ctx.begin_frame(
                vec2(300., 200.),
                3.,
                i as f64,
                &[m.clone(), Event::Key(Key::Right), Event::Key(Key::Down)],
            );
            let visible = ctx.screen;
            let pan = begin_view(&mut ctx, false);
            assert_eq!(ctx.screen.size(), vec2(760., 540.));
            if i == 6 {
                assert_eq!(pan, vec2(460., 340.));
            }
            ctx.end_viewport(visible, pan);
            ctx.end_frame();
        }
        ctx.begin_frame(vec2(920., 650.), 1., 7., &[]);
        assert_eq!(begin_view(&mut ctx, false), Vec2::ZERO);
    }
}
