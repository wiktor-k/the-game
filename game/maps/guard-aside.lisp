; The guard at the mine, stood aside once he's seen the permit; with the
; Cards, up for a game.
(on interact
  (face player)
  (when (has card-case)
    (ask "Standing here is dull. A game of cards?"
      ("Yes"
        (cards guard (deck mouse-card slime-card larva-card snake-card owl-card eye-card skull-card flam-card guard-card) (skill 1))
        (if (won)
          (say "Well played. You've earned that card.")
          (if (lost)
            (say "The guard wins! I'll keep that one."
                 "Win a rematch, and it's yours again.")
            (say "Another time, then."))))
      ("Not now"))
      (say "Your permit's in order. Be careful down there.")
))
