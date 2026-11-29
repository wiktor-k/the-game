; The stone frog: a save point that takes offerings. It eats food: an apple
; heals the party, a cookie's fortune gets read out. The Gold Cup takes the
; party to Grod, and stays theirs; other key items it won't take.
(on talk
  (if frog-spoke
    (do (clear frog-spoke)
        (say "Ribbit. The pond never hurries, yet the lilies always bloom."))
    (do (set frog-spoke)
        (say "Ribbit. Even the longest road is crossed one hop at a time.")))
  (ask "What brings you here?"
    ("Save" (save))
    ("Offer"
      (use apple cookie onigiri egg yakitori noodles sushi honey gold-cup)
      (if (picked gold-cup)
        (do (say "The cup glows in the frog's eyes...")
            (sound revive)
            (warp grod entrance))
        (do (take picked)
            (if (picked apple)
              (do (sound rest)
                  (heal)
                  (wait 48)
                  (say "The frog gulps down the apple. Ribbit!"))
              (if (picked cookie)
                (do (say "The frog cracks the cookie and croaks out the fortune:")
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
                (say "The frog gulps it down. Ribbit!"))))))
    ("Nothing")))
