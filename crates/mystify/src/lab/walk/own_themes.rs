//! Themes that listeners make.
use super::*;

const NEON: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/examples/neon-night.css");

async fn seconds(w: &mut Walk, n: f32) {
    let start = Instant::now();
    while start.elapsed().as_secs_f32() < n {
        w.frames(1);
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
}
fn own(w: &mut Walk) -> String {
    let id = w.desk().extra.theme.clone();
    let file = id.strip_prefix("file:").unwrap_or_else(|| panic!("{id:?} is no file")).to_owned();
    std::fs::read_to_string(themes::folder().join(file)).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn a_theme_is_made_changed_and_added() {
    let mut w = Walk::playing(NORMAL).await;
    let usual = w.desk().look;
    w.go(Route::Settings).await;
    w.click("Appearance");
    w.wait().await;
    w.scroll_to("New theme", 300.).await;
    w.save("settings");
    w.click("New theme");
    w.wait().await;
    assert!(own(&mut w).contains("@name My theme"));
    w.scroll_to("Theme name", 60.).await;
    w.save("editor-colors");
    w.click("Colors");
    w.wait().await;
    w.click("Shapes and sizes");
    w.wait().await;
    w.scroll_to("Theme name", 60.).await;
    w.save("editor-sizes");
    // The slider jumps to where it is pressed.
    let slider = w.host.ctx.access_nodes().iter().filter(|n| n.label == "Space between panels").map(|n| n.rect).min_by(|a, b| a.width().total_cmp(&b.width())).unwrap();
    w.press(vec2(slider.right() - 6., slider.center().y));
    w.wait().await;
    assert!(w.desk().look.gap > usual.gap + 8., "{:?}", w.desk().look);
    seconds(&mut w, 1.).await;
    assert!(own(&mut w).contains("--gap: 2"), "{}", own(&mut w));
    w.save("editor-moved");

    // From outside, as with a text editor.
    let file = themes::folder().join("my-theme.css");
    let source = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, source.replace("@name My theme", "@name Hand made") + "\n:root { --accent: #ff0000; --row-height: 60px }\n").unwrap();
    seconds(&mut w, 1.5).await;
    assert_eq!((w.desk().theme_name().as_str(), w.desk().look.row, css::active().accent), ("Hand made", 60., Some(Color::hex(0xff0000))));

    w.app.0.install_theme(&mut w.host.ctx, std::path::Path::new(NEON));
    w.wait().await;
    assert_eq!(w.desk().theme_name(), "Neon night");
    assert_eq!(w.host.ctx.text.sans, "Segoe UI");
    for skin in [Skin::Glass, Skin::Spotify] {
        w.app.0.set_skin(&mut w.host.ctx, skin);
        assert_eq!((w.desk().look.gap, w.desk().look.row), (6., 44.), "{skin:?}");
        for (name, page) in [("home", Route::home()), ("playlist", list("m_road")), ("settings", Route::Settings)] {
            w.go(page).await;
            w.save(&format!("neon-{name}-{skin:?}"));
        }
    }
    // A picture of the theme itself.
    image::RgbImage::from_fn(640, 360, |x, y| image::Rgb([(x / 3) as u8, 40, (y / 2) as u8 + 60])).save(themes::folder().join("sky.png")).unwrap();
    let file = themes::folder().join("neon-night.css");
    let source = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, source.replace("  --font", "  --wallpaper: url(\"sky.png\");\n  --wallpaper-dim: 20%;\n  --font")).unwrap();
    for skin in [Skin::Spotify, Skin::Glass] {
        w.app.0.set_skin(&mut w.host.ctx, skin);
        w.go(Route::home()).await;
        seconds(&mut w, 1.5).await;
        assert!(w.desk().has_background());
        w.save(&format!("wallpaper-{skin:?}"));
    }
    w.go(Route::Settings).await;
    w.wait().await;
    w.scroll_to("Remove theme", 400.).await;
    w.click("Remove theme");
    w.wait().await;
    assert!(w.desk().extra.theme.is_empty());
    assert_eq!(w.desk().look, usual, "everything is as before");
    assert_eq!(w.host.ctx.text.sans, themes::FONT);
    assert!(themes::folder().join("neon-night.css.bak").is_file());
    w.save("removed");
}
