// @name Save to my playlist
// @description One button that puts the playing song into a playlist you choose.
// @icon Plus
// @category Playlists
// @permission playlists
// @version 1.0
// @author Mystify

const { Player, Playbar, playlists, settings, showNotification } = Mystify;

settings.define([{ id: "target", type: "playlist", label: "Playlist to save to" }]);

new Playbar.Button("Save to my playlist", "Plus", async () => {
    const song = Player.data?.item;
    const target = settings.get("target");
    if (!song) return;
    if (!target) return showNotification("Choose a playlist in the settings of this extension first", true);
    try {
        await playlists.add(target, [song.uri]);
        showNotification(`Saved ${song.name}`);
    } catch (e) {
        showNotification(e.message, true);
    }
});
