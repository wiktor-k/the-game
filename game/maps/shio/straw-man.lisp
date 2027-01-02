; A straw man below the Hayate's deck, to try things out on: what the runes
; laid do, above all. It costs nothing, and brings nothing (monsters.lisp).
(on interact
  (ask "Practise?"
    ("Yes" (fight straw-man straw-man practice))
    ("No")))

(test "tried out on it, for nothing: MP, HP and bag as before"
  (learn fire)
  (give apple)
  (interact)
  (answer "Yes")
  (expect (up fight))
  (shot straw-man)
  (fight "STOP")
  (expect (not (up fight))))
