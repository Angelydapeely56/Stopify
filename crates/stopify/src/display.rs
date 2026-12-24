//! Display preferences.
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
}
