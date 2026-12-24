(on touch
  (unless snake-secret
    (set snake-secret)
    (say "The snake calls after you: \"Not a word, yes?\""))
  (warp forest burrow))
