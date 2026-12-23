; The fountain on the plaza: a coin in it, for luck.
(on interact
  (ask "Coins glint at the bottom. Toss one in?"
    ("Yes."
      (if (>= (money) 1)
        (do
          (take-money 1)
          (sound item)
          (if (chance 5)
            (do
              (say "It skips, bounces off the stone and comes back with friends.")
              (give-money 30))
            (say "Plink.")))
        (say "Not a coin to your name.")))
    ("No.")))
