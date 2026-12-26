//! A round of Quick discover, with `sound.ogg` from the fixture folder as every song.
use super::*;

async fn until(w: &mut Walk, what: &str, done: impl Fn(&Desk) -> bool) -> Duration {
    let start = Instant::now();
    while !done(w.desk()) {
        assert!(start.elapsed().as_secs() < 10, "{what}: {:?}", w.desk().local.error);
        w.frames(1);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    start.elapsed()
}
fn sounding(d: &Desk) -> Option<&str> {
    let s = &d.local;
    s.now_playing.as_ref().filter(|_| s.clip && s.playing && !s.audio_loading).map(|t| t.uri.as_str())
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn a_round_of_quick_discover() {
    let mut w = Walk::new(NORMAL).await;
    let folder = std::env::var("MYSTIFY_FIXTURE").expect("a folder");
    let sound = std::fs::read(std::path::Path::new(&folder).join("sound.ogg")).expect("a song of five minutes to play");
    let cache = AudioCache::default_dir();
    let new = fixture::all_tracks().into_iter().filter(|t| !w.app.0.saved(&t.uri) || t.title == "Long Way Down to Water");
    for t in new.take(24) {
        cache.put(&t.uri, 1, &sound).expect("a cache to write to");
    }
    w.play("water", 1, 74_000, true).await;
    // Spotify gives the loudness with a song. Without it the player has to measure first.
    let loudness = mystify_core::spclient::loudness("spotify:track:water1").expect("a measured song");
    for t in fixture::all_tracks() {
        mystify_core::spclient::remember_loudness(&t.uri, loudness);
    }
    let before = w.desk().local.now_playing.clone().unwrap().uri;
    let at = w.desk().local.position_ms;
    w.go(Route::home()).await;
    w.save("home");
    w.click("Quick discover");
    until(&mut w, "the first clip", |d| sounding(d).is_some()).await;
    assert!(w.desk().local.position_ms > 20_000, "not from the middle: {}", w.desk().local.position_ms);
    w.wait().await;
    w.save("clip");
    let bar = w.desk().v.floating[0].top();
    assert!(w.node("Like").unwrap().rect.bottom() < bar || bar < 100., "the buttons lie under the player");
    let mut heard = Vec::new();
    for key in [Key::Right, Key::Left, Key::Right] {
        let song = sounding(w.desk()).unwrap().to_owned();
        w.key(key, false, false);
        // Without the time that drawing takes here.
        let start = Instant::now();
        while w.desk().player.snapshot().now_playing.as_ref().is_some_and(|t| t.uri == song) || !w.desk().player.snapshot().playing {
            assert!(start.elapsed().as_secs() < 10, "no next clip");
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        println!("gap {:?}", start.elapsed());
        until(&mut w, "the next clip", |d| sounding(d).is_some_and(|uri| uri != song)).await;
        heard.push(song);
    }
    let song = sounding(w.desk()).unwrap().to_owned();
    let near_end = w.desk().local.position_ms + 19_500;
    w.desk().player.seek_ms(near_end);
    until(&mut w, "the clip after a finished one", |d| sounding(d).is_some_and(|uri| uri != song)).await;
    w.key(Key::Escape, false, false);
    until(&mut w, "the song from before", |d| !d.local.clip).await;
    w.wait().await;
    w.save("over");
    let local = w.desk().local.clone();
    assert_eq!((local.now_playing.as_ref().unwrap().uri.as_str(), local.position_ms, local.paused), (before.as_str(), at, true));
    assert!(w.node("Save as playlist").is_some());
    let listed = |w: &Walk, uri: &str| w.node(&fixture::all_tracks().into_iter().find(|t| t.uri == uri).unwrap().title).is_some();
    assert!(listed(&w, &heard[0]) && !listed(&w, &heard[1]) && listed(&w, &heard[2]), "{heard:?}");
    w.click("Continue");
    until(&mut w, "the round to go on", |d| sounding(d).is_some()).await;
    w.key(Key::Up, false, false);
    until(&mut w, "the whole song", |d| !d.local.clip && d.local.playing && d.local.position_ms < 5_000).await;
    let whole = w.desk().local.now_playing.clone().unwrap().uri;
    w.go(Route::Listening).await;
    let counted = w.desk().v.listening.played_since(0).into_iter().map(str::to_owned).collect::<HashSet<_>>();
    assert_eq!(counted, HashSet::from([before, whole]), "clips are no plays");
    assert_eq!(w.desk().v.listening.count(), 2, "and a clip that goes on in full is one");
    w.click("Listening stats");
    w.wait().await;
    w.save("stats");
    w.click("Save as picture");
    let folder = offline::default_download_dir();
    let saved = || std::fs::read_dir(&folder).ok()?.flatten().map(|f| f.path()).find(|p| p.extension().is_some_and(|e| e == "png"));
    let start = Instant::now();
    let picture = loop {
        // Half a file does not open.
        if let Some(picture) = saved().and_then(|path| image::open(path).ok()) {
            break picture;
        }
        assert!(start.elapsed().as_secs() < 20, "no picture in {folder:?}");
        w.frames(1);
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    picture.save(w.out.join("recap.png")).expect("a writable folder");
    w.go(Route::home()).await;
    assert!(w.desk().local.playing, "leaving the page does not stop a whole song");
    w.app.0.set_skin(&mut w.host.ctx, Skin::Spotify);
    w.go(Route::Discover).await;
    w.save("over-Spotify");
    w.click("Continue");
    until(&mut w, "the round to go on again", |d| sounding(d).is_some()).await;
    w.wait().await;
    w.save("clip-Spotify");
    for _ in 0..20 {
        w.key(Key::Left, false, false);
        w.frames(2);
    }
    until(&mut w, "the end of the round", |d| !d.local.clip).await;
    w.wait().await;
    w.click("Another round");
    w.wait().await;
    w.save("another-Spotify");
    w.click("Another round");
    until(&mut w, "a round of songs that came up before", |d| sounding(d).is_some()).await;
    w.go(Route::home()).await;
    until(&mut w, "leaving to end it", |d| !d.local.clip).await;
}
