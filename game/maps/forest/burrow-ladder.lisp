(on touch
  (unless snake-secret
    (set snake-secret)
    (say "The snake calls after you: \"Not a word up there, yes?\""))
  (warp forest burrow))
