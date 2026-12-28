; Mizuki at sea: the Hayate waits on the world's map till she's told to go
; on (hayate-out.lisp, hayate-back.lisp).
(on interact
  (face player)
  (ask "Good wind. Go on?"
    ("Yes" (if sailing-back (warp overworld kurogane) (warp overworld shiohama)))
    ("No")))

(on cast scan
  (think "Barnabas the Third's still holding on. Good lad."))

(test "on, whichever way; from a save made on deck, from port again"
  (set sailing-out)
  (interact)
  (shot hayate-deck)
  (answer "Yes")
  (expect (on-map kurogane)))
