; Old Isao, who kept the strong room for thirty years; the parrot by him
; heard him say its code every night (parrot.lisp, strong-room.lisp).
(on interact
  (face player)
  (one-of
    (say "Thirty years I kept the strong room. Said the code out loud every night, so I'd not forget it.")
    (say "What was it, the code? ...Do you know, I've forgotten it.")
    (say "The bird? Never forgot a thing. Dreadful company.")))

(on cast scan
  (think "Up... down... something about hoeing? No. That's some other old man."))
