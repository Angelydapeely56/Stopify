// @name Skip explicit songs
// @description Goes on to the next song when one is marked as explicit.
// @version 1.0
// @author Stopify

(function SkipExplicit() {
    const check = () => {
        const song = Spicetify.Player.data?.item;
        if (song?.isExplicit) {
            Spicetify.Player.next();
            Spicetify.showNotification(`Skipped ${song.name}`);
        }
    };
    Spicetify.Player.addEventListener("songchange", check);
    check();
})();
