// @name Skip explicit songs
// @description Goes on to the next song when one is marked as explicit.
// @about Automatically watches every track change and skips any song flagged as explicit on Spotify, showing a quick notification with the skipped track title.
// @icon SkipForward
// @category Playback, Filter
// @example Automatic filtering: Turn this extension on before playing a shared queue, party mix, or radio station to keep playback clean.
// @version 1.0
// @author Mystify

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
