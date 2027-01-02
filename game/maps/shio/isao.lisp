; Old Isao, who kept the strong room for thirty years; the parrot by him
; heard him say its code every night (parrot.lisp, strong-room.lisp).
(on interact
  (face player)
  ; Of runes, to who has them, once a visit.
  (when (and (has runes) (not here:isao-runes))
    (set here:isao-runes)
    (say "Over the strong room it said {icon yx}{icon yd}, always. What came before had rubbed off. I never found out what was, always.")
    (end))
  (one-of
    (say "Thirty years I kept the strong room. Said the code out loud every night, so I'd not forget it.")
    (say "What was it, the code? ...Do you know, I've forgotten it.")
    (say "The bird? Never forgot a thing. Dreadful company.")))

(on cast scan
  (think "Up... down... something about hoeing? No. That's some other old man."))

; The parrot by him sees it all.
(on cast steal
  (steals (cookie 55) (money 70 40) (old-cheese 25) (parrot-card 15)
    (else (face player) (say "Thirty years, and nobody ever tried! Now, when I'm retired!")))
  (when (success)
    (with parrot (emote alert))
    (say "Awk! Thief! Who's a pretty thief?" "Isao: Quiet, bird. Dreadful company.")))

(test "the parrot tells on whoever got something"
  (learn steal)
  (at Isao)
  (cast steal)
  (press b)
  (expect (not (said "pretty thief")))
  (seed 1)
  (cast steal)
  (pick cookie)
  (press b)
  (expect (said "pretty thief")))

(test "a word about runes, to who has them"
  (at Isao)
  (give runes)
  (interact)
  (expect (said "rubbed off")))
