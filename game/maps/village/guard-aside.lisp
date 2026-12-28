; The guard at the mine, stood aside once he's seen the permit; with the
; Cards, up for a game.
(on interact
  (face player)
  ; What's going round, once a visit.
  (unless here:guard-news
    (set here:guard-news)
    (if shrine-sumire
      (say "The elder's doubled the watch. That's me, twice.")
      (when met-hana
        (say "A fight on the bridge, on my watch? ...I watch the mine. It doesn't count."))))
  (if (has card-case)
    (do (say "Standing here is dull.")
      (ask "A game of cards?"
        ("Yes"
          (cards guard (deck mouse-card slime-card larva-card snake-card owl-card eye-card skull-card flam-card guard-card) (skill 1))
          (if (success)
            (say "Well played. You've earned that card.")
            (if (failure)
              (say "The guard wins! I'll keep that one."
                   "Win a rematch, and it's yours again.")
              (say "Another time, then."))))
        ("No")))
      (say "Your permit's in order. Be careful down there.")))

(on cast steal
  (steals (onigiri 60) (money 60 40) (smoke-bomb 30) (chain-mail 5)
    (else (face player) (say "I watch the mine. And my pockets.")))
  (when (success) (say "Nothing gets past me.")))
