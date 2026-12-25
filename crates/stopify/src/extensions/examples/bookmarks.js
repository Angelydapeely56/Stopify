// @name Bookmarks
// @description Remembers a moment of a song. Shift+B saves it, Shift+G goes back to it.
// @about Save a timestamp for any track and jump straight back to your favorite drop, solo, or podcast moment whenever you listen to it again.
// @about Bookmarks are stored locally per track URI and stay saved across restarts.
// @icon Pin
// @category Playback, Shortcuts
// @example Save a bookmark: Press Shift+B (or use "Bookmark this moment" in the player menu) while a track is playing.
// @example Jump back: Press Shift+G (or use "Go to bookmark" in the player menu) to seek directly to the saved timestamp.
// @version 1.0
// @author Stopify

(function Bookmarks() {
    const { Player, LocalStorage, Playbar, Keyboard, showNotification } = Spicetify;
    const key = () => Player.data?.item.uri;

    const goTo = new Playbar.Button("Go to bookmark", "Clock", jump, true);
    new Playbar.Button("Bookmark this moment", "Pin", save);
    Keyboard.registerShortcut("shift+b", save);
    Keyboard.registerShortcut("shift+g", jump);
    Player.addEventListener("songchange", refresh);
    refresh();

    function refresh() {
        const at = key() && LocalStorage.get(key());
        goTo.disabled = !at;
        goTo.label = at ? `Go to bookmark at ${Player.formatTime(Number(at))}` : "Go to bookmark";
    }
    function save() {
        if (!key()) return;
        const at = Math.max(1, Math.round(Player.getProgress()));
        LocalStorage.set(key(), at);
        showNotification(`Bookmarked at ${Player.formatTime(at)}`);
        refresh();
    }
    function jump() {
        const at = Number(key() && LocalStorage.get(key()));
        if (at) Player.seek(Math.max(2, at));
    }
})();
