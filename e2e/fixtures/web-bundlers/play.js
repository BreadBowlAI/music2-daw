// The page's own lines, the same in every setup of web-bundlers: the song opened as the page
// loads, played from the first click. `open` is @music2/web's, imported by each setup's entry.
export function start(open) {
  const game = { song: null, states: [], said: null, error: null };
  globalThis.game = game;
  open(new URL("./music/", location.href).href).then(
    (song) => {
      game.song = song;
      song.on("state", (s) => game.states.push(s));
      document.querySelector("#go").addEventListener("click", () => {
        game.said = song.play().then(
          () => "",
          (e) => String(e?.message ?? e),
        );
      });
    },
    (e) => (game.error = String(e?.message ?? e)),
  );
}
