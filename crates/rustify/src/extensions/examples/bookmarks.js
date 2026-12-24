// @name Bookmarks
// @description Remembers a moment of a song. Shift+B saves it, Shift+G goes back to it.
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
