// @name Copy as Markdown link
// @description Adds "Copy as Markdown link" to the menus of songs, albums, artists and playlists.
// @icon Link
// @category Sharing
// @permission none
// @version 1.0
// @author Stopify

const { ContextMenu, Platform, Player, URI, showNotification } = Stopify;

new ContextMenu.Item(
    "Copy as Markdown link",
    ([uri]) => {
        const playing = Player.data?.item;
        const name = playing?.uri === uri ? playing.name : "Listen on Spotify";
        Platform.ClipboardAPI.copy(`[${name}](${URI.fromString(uri).toURL()})`);
        showNotification("Link copied");
    },
    (uris) => uris.length === 1,
    "Link",
).register();
