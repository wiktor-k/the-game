; Talking to a chicken: with worms in the bag, it may lay an egg for one.
(on talk
  (say "Cluck?")
  (when (has worms)
    (ask "It eyes your worms. Give it one?"
      ("Here you go."
        (take worms)
        (one-of
          (do (say "Cluck cluck! It lays an egg.")
              (give egg))
          (say "It gobbles the worm up, but no egg this time.")))
      ("No."))))
