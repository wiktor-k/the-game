; Tetsu, just now a slime (tetsu-slime.lisp); then he's off to his forge
; (tetsu.lisp).
(on start (hide))

(on event uncursed
  (lock)
  (show)
  (wait 40)
  (emote dots)
  (wait 80)
  (say "Tetsu: ...Hands. Two of them.")
  (face player)
  (wait 30)
  (say "Tetsu: You poured that on me? It's cold.")
  (say "Tetsu: Not a word of this in Hinoki. Come to the {highlight forge}. I don't talk in cellars.")
  (set tetsu-forge)
  (goal "Tetsu's forge" "He's back in it, in Grod.")
  (fade out)
  (hide)
  (fade in))
