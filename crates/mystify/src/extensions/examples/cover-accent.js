// @name Colors from the cover
// @description Buttons and highlights take on the color of the cover that is playing.
// @about Dynamically adapts Mystify's accent color to match the artwork of the currently playing track, automatically brightening dark album covers so controls stay legible on dark surfaces.
// @icon Sparkles
// @category Appearance, Theme
// @example Live accent sync: Play tracks from different albums and watch play buttons, active icons, and progress highlights shift to match each cover.
// @version 1.0
// @author Mystify

(function CoverAccent() {
    // Light enough to be read on dark panels.
    const brighten = (hex) => {
        let [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
        for (let n = 0; n < 40 && 0.2126 * r + 0.7152 * g + 0.0722 * b < 150; n++)
            [r, g, b] = [r, g, b].map((v) => Math.min(255, v * 1.05 + 4));
        return "#" + [r, g, b].map((v) => Math.round(v).toString(16).padStart(2, "0")).join("");
    };
    const paint = () => {
        const color = Spicetify.Player.data?.item.color;
        if (color) Mystify.theme.set({ accent: brighten(color) });
        else Mystify.theme.reset();
    };
    Spicetify.Player.addEventListener("songchange", paint);
    // The color of a cover can arrive a moment after the song.
    Spicetify.Player.addEventListener("onplaypause", paint);
    setInterval(paint, 3000);
    paint();
})();
