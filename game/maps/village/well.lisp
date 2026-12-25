(on interact
  (if well-unlocked (warp well entrance) (do
                                           (say "It's pitch dark inside.")
                                           (when (>= (money) 1)
                                             (ask "Throw a coin?" ("Yes"
                                                                    (take-money 1)
                                                                    (say "Clink.")
                                                                    (ask "Not a splash: something solid."
                                                                      ("Go in" (set well-unlocked) (warp well entrance))
                                                                      ("...")))
                                               ("..."))))))
