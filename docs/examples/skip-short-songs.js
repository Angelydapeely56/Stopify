// @name Skip short songs
// @description Goes on to the next song when one is shorter than you like.
// @icon SkipForward
// @category Playback
// @permission none
// @version 1.0
// @author Mystify

Mystify.settings.define([
    { id: "seconds", type: "number", label: "Shortest song, in seconds", min: 10, max: 180, step: 10, default: 60 },
]);

Mystify.Player.addEventListener("songchange", () => {
    const song = Mystify.Player.data?.item;
    const length = Mystify.Player.getDuration();
    if (!song || !length || length >= Mystify.settings.get("seconds") * 1000) return;
    Mystify.Player.next();
    Mystify.showNotification(`Skipped ${song.name}`);
});
