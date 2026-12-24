<div align="center">

<img src="assets/logo-256.png" width="112" alt="">

# Stopify

A Spotify player for Windows that opens fast and looks the way you want.

[**Download**](../../releases/latest) · [Extensions](crates/stopify/src/extensions/README.md) · [Report a problem](../../issues)

</div>

![The home page of Stopify in the glass look](docs/images/home.webp)

Stopify plays your Spotify library in an app of its own. You sign in with your account, and your playlists, liked songs, podcasts and recommendations are there. It is written in Rust and draws its own interface, so there is no browser running behind the window.

## Two looks

Pick the glass look above, or one that feels like the Spotify desktop app. Both come with 15 themes, and you can switch whenever you like.

![An album in the Spotify look](docs/images/spotify.webp)

## Things you’ll use every day

**Songs that flow.** Let one song fade into the next, for up to 12 seconds, or play an album without gaps between the tracks.

**No sudden jumps in volume.** Songs are brought to about the same loudness, so a quiet one isn’t followed by one that hurts. You choose between Loud, Normal and Quiet.

**Your phone as the remote.** Music plays on the computer, you’re in bed. Open Spotify on your phone, tap the devices button and choose this computer. Now you can skip, change the volume and edit the queue from there.

**Lyrics that follow along.** Word by word when the song has them, and in the Latin alphabet too for Japanese, Korean and Chinese.

![Lyrics that follow the song](docs/images/lyrics.webp)

**A home page without clutter.** Move the sections you like to the top and turn off the rest.

![Choosing what the home page shows](docs/images/sections.webp)

**An equalizer that shows what it does.** Six bands, or twelve if you want to get into it, with presets, effects and a live spectrum.

![The equalizer with a live spectrum](docs/images/equalizer.webp)

There’s also a mini player, downloads for offline listening, music files from your own disk, a sleep timer, media keys and shortcuts, and an interface in 13 languages.

![Themes in Settings](docs/images/themes.webp)

## Install

1. Download `Setup.exe` from the [latest release](../../releases/latest), or `Portable.exe` if you’d rather not install anything.
2. Open it. The files aren’t signed yet, so Windows may warn you about an unknown publisher. Choose **More info**, then **Run anyway**, if you trust the download.
3. Sign in with your Spotify account.

You need Windows 10 or 11 and a Spotify account. Some songs, and Lossless, need Premium.

## Extensions

Stopify runs small JavaScript files that add features. Their interface has the same names as Spicetify’s, so simple extensions often work as they are.

```js
// @name Skip short songs
Spicetify.Player.addEventListener("songchange", () => {
    if (Spicetify.Player.getDuration() < 60_000) Spicetify.Player.next();
});
```

Drop the file on the window and turn it on in Settings. The [extension guide](crates/stopify/src/extensions/README.md) has the rest. Extensions can see what you play and control the player, so only turn on ones you trust.

## Build it yourself

You need [Rust](https://rustup.rs) and, on Windows, the C++ build tools of Visual Studio.

```bash
git clone https://github.com/Angelydapeely56/rustify-custom.git
cd rustify-custom
cargo build --release -p stopify
```

The app ends up in `target/release`. Run the tests with `cargo test -p stopify`.

## Good to know

Stopify is an independent project. It isn’t made, approved or supported by Spotify, and Spotify is a trademark of Spotify AB. Apps like this one may go against Spotify’s terms of use, so it’s your call whether to use it with your account.

Found a bug? Open an [issue](../../issues) and paste what **Copy debug info** in Settings gives you. It has no account, file or song names in it.

The artists, songs and covers in the pictures are made up.

## License

Stopify is under the [MIT license](LICENSE), which also names whose work it builds on. A few parts have terms of their own, listed next to them: [PlayPlay resources](crates/stopify-core/src/playplay/data/NOTICE.md) (CC BY-NC-SA 4.0, not for commercial use) and the [dictionaries for lyrics](crates/stopify-core/src/readings/data/NOTICE.md).
