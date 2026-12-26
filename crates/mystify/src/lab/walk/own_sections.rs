//! What Mystify adds to the home page.
use super::*;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn home_has_sections_of_its_own() {
    let mut w = Walk::new(NORMAL).await;
    for skin in [Skin::Glass, Skin::Spotify] {
        w.app.0.set_skin(&mut w.host.ctx, skin);
        w.go(Route::home()).await;
        let seen = w.desk().extra.seen_releases.clone().expect("Home remembers what it has shown");
        assert_eq!(seen.len(), 6);
        w.desk().v.own = Default::default();
        w.desk().extra.seen_releases = Some(seen[2..].to_vec());
        w.desk().reload(Route::Releases);
        w.wait().await;
        assert_eq!(w.desk().extra.seen_releases.as_ref().map(Vec::len), Some(6));
        w.save(&format!("home-{skin:?}"));
        let all = w.top("Show all");
        w.press(all);
        w.wait().await;
        w.save(&format!("releases-{skin:?}"));
        let route = w.desk().route.clone();
        let Some(Page::Cards(page)) = w.desk().pages.get(&route).map(AsRef::as_ref) else { panic!("{route:?}") };
        assert_eq!((page.title.as_str(), page.cards.len()), ("New releases", 6));
        w.go(Route::home()).await;
        let Some(Page::Home(h)) = w.desk().pages.get(&Route::home()).cloned().map(Arc::unwrap_or_clone) else { panic!("no home") };
        let forgotten = h.sections.iter().find(|s| s.title == "Forgotten favorites").expect("a section of old favorites");
        w.scroll_to(&forgotten.cards[0].title, 300.).await;
        w.save(&format!("forgotten-{skin:?}"));
    }
}
