// @name Skip short songs
// @description Goes on to the next song when one is shorter than you like.
// @icon SkipForward
// @category Playback
// @permission none
// @version 1.0
// @author Stopify

Stopify.settings.define([
    { id: "seconds", type: "number", label: "Shortest song, in seconds", min: 10, max: 180, step: 10, default: 60 },
]);

Stopify.Player.addEventListener("songchange", () => {
    const song = Stopify.Player.data?.item;
    const length = Stopify.Player.getDuration();
    if (!song || !length || length >= Stopify.settings.get("seconds") * 1000) return;
    Stopify.Player.next();
    Stopify.showNotification(`Skipped ${song.name}`);
});
