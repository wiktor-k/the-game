(on interact
  (if well-unlocked (warp well entrance) (do
                                           (say "It's pitch dark inside.")
                                           (when (>= (money) 1)
                                             (ask "Throw a coin?" ("Yes"
                                                                    (take-money 1)
                                                                    (ask "The coin makes a sound as it hits something solid."
                                                                      ("Go in" (set well-unlocked) (warp well entrance))
                                                                      ("...")))
                                               ("..."))))))
