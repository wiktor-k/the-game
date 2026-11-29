; The stone frog: a save point that takes offerings, only those that do
; something: it eats an apple and heals the party, or a cookie and reads out
; its fortune. The cups stay the party's: the Gold Cup takes them to Grod,
; the Silver Cup back to the village.
(on talk
  (if frog-spoke
    (do (clear frog-spoke)
        (say "Ribbit. The pond never hurries, yet the lilies always bloom."))
    (do (set frog-spoke)
        (say "Ribbit. Even the longest road is crossed one hop at a time.")))
  (ask "What brings you here?"
    ("Save" (save))
    ("Offer"
      (use
        (apple
          (take apple)
          (sound rest)
          (heal)
          (wait 48)
          (say "The frog gulps down the apple. Ribbit!"))
        (cookie
          (take cookie)
          (say "The frog cracks the cookie and croaks out the fortune:")
          (one-of
            (say "'Rest is a weapon too.'")
            (say "'A full belly fights twice as hard.'")
            (say "'The bravest step is the first one.'")
            (say "'Even the slimes were small once.'")
            (say "'Look up: what you seek may hang on a wall.'")
            (say "'Gold shines, but friends shine longer.'")
            (say "'A locked door is only a riddle.'")
            (say "'Who runs today fights tomorrow.'")
            (say "'The frog knows. The frog always knows.'")
            (say "'Luck favours the well-fed.'")))
        (gold-cup
          (say "The cup glows in the frog's eyes...")
          (sound revive)
          (warp grod entrance))
        (silver-cup
          (say "The cup shimmers like the village pond...")
          (sound revive)
          (warp village cave-door))))
    ("Nothing")))
