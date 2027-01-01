; The sailor who'd like to whistle, in the Kamome; a song there, or he's let
; whistle himself, and his mate has them both back on the Hayate
; (mate.lisp), if Mizuki wants her crew.
(on interact
  (face player)
  (if pair-aboard
    (if hayate-sailed
      (say "Hear that? The wind's whistling. Nobody tells the wind.")
      (say "Not on deck, he says. Not in port, he says. I know nine tunes."))
    (do
      (say "No wind for nine days. Somebody ought to whistle.")
      (when crew-wanted
        (ask "Should I?"
          ("Yes"
            (face down)
            (notes)
            (wait 60)
            (trigger whistled))
          ("No"))))))

(on song else
  (when (and crew-wanted (not pair-aboard))
    (emote grin)
    (trigger whistled)))

(on cast scan
  (think "I could whistle in my head. Would that count?"))

(test "whistling, and they're off to the ship"
  (map shio-tavern)
  (at sailor)
  (interact)
  (expect (not (offers "Yes")))
  (set crew-wanted)
  (interact)
  (answer "Yes")
  (expect (said "the roof goes"))
  (expect pair-aboard))

(test "they get out, whichever side of him it's asked from"
  (set crew-wanted)
  (warp shio-tavern entrance)
  (at 9 4)
  (press right)
  (interact)
  (answer "Yes")
  (expect pair-aboard)
  (warp shio-tavern entrance)
  (clear pair-aboard)
  (warp shio-tavern entrance)
  (at 11 4)
  (press left)
  (interact)
  (answer "Yes")
  (expect pair-aboard))

(test "or a song, from someone else"
  (map shio-tavern)
  (set crew-wanted)
  (give pan-flute)
  (learn-song twinkle)
  (at sailor)
  (play twinkle)
  (expect (said "the roof goes"))
  (expect pair-aboard)
  (warp shio-ship entrance)
  (at sailor)
  (interact)
  (expect (said "nine tunes")))
