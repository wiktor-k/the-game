; Tetsu storming in as somebody lights his forge (kiln.lisp): about the coal
; first. Then it's hot already. For this visit; from the next, he's the one at the
; anvil.
(on start (hide))

(on event coal
  (show)
  (sound door)
  (run-to by-kiln)
  (emote angry)
  (say "Tetsu: Who's burning my COAL?")
  (wait 30)
  (emote dots)
  (wait 80)
  ; It was the scroll he gave for the snow.
  (when (and met-tetsu (not shrine-found) (not (can-cast fire)))
    (say "Tetsu: And that was for the SNOW. Here. Again.")
    (give fire-scroll))
  (say "Tetsu: ...Well. It's hot now.")
  (walk-to anvil))

(include "tetsu-talk.lisp")
