# Web

Plays in the browser at <https://wiktor-k.github.io/the-game/>, deployed by
`.github/workflows/pages.yml` on every push to `main`. It takes the
simulator's keys, a gamepad (Xbox layout; press a button first so the
browser reports it) and, on phones, touch buttons. `?size=320x240` tries
other screen sizes. Sound starts with the first key press or tap. It plays
offline too: `web/sw.js`, a service worker, fetches everything from the
network while there is one (so a refresh gets the latest build) and keeps
the last page and wasm for when there isn't. With
`web/manifest.webmanifest` and the icons (the star cube) it can be
put on a phone's home screen. Phones that can vibrate do for the big blasts
(`AudioEvent::buzz`). What scripts `trap` goes to the console as errors,
what they `log` as info, and the last of either shows on the line under
the links, a trap in red; the line's there when empty, so nothing moves.
`?record` records the game, to go back to any moment of it, as the
simulator does (see [`README.md`](../README.md)): links under the others
save the recording and open one, played at once to its end, or to
`?to=3:25`; one dropped on the page is too, `?record` or not.
To run it locally:

```sh
rustup target add wasm32-unknown-unknown
cargo build -p web --profile web --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/web/web.wasm web/
python3 -m http.server -d web   # then open http://localhost:8000
```
