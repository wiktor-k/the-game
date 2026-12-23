; Uta, an old musician in a town with rules about music. He judges what's
; played to him.
(on interact
  (face player)
  (one-of
    (say "Forty songs, and nobody lets me near the water with one.")
    (say "Play me something, if you've got a flute. Indoors it only calls the neighbours."))
  (face down))

(on song else
  (face player)
  (if (= (grade) 4)
    (do (emote love) (say "Uta: ...That's the one. I've been looking for that one."))
    (if (>= (grade) 2)
      (do (emote smile) (say "Uta: Yes. Come home at the end, and it's a song."))
      (do (emote nervous) (say "Uta: That was certainly notes."))))
  (face down))

(test "he judges what's played to him"
  (give pan-flute)
  (at Uta)
  (play (down left right down))
  (expect (said "the one"))
  (play (down y down y down y))
  (expect (said "certainly notes")))
