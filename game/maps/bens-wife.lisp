(on interact
  (face player)
  (lock)
  (unless (has card-case)
    (if met-old-man
      (say "Ben gave you some of his yakitori? He must like you.")
      (say "Ben's out in the garden, tending the cabbages."))
    (say "Do you play cards? Here, take my old ones.")
    (give card-case)
    (give mouse-card)
    (give slime-card)
    (give larva-card)
    (give mushroom-card)
    (give bat-card)
    (say
      "An arrow takes the card unless that one points back: then the stronger wins."))
  ; An errand: three carrots for her soup, a rare seed for them.
  (when (and (has carrot 3) (not errand-carrots))
    (ask "Are those carrots? Could I have three for my soup?"
      ("Yes"
        (take carrot 3)
        (set errand-carrots)
        (say "Thank you, dear! Here, a strange seed I found by the river.")
        (give question-seed))
      ("No")))
  (ask "A friendly game?"
    ("Yes"
      (cards bens-wife (deck mouse-card slime-card larva-card mushroom-card bat-card) (skill 0) friendly)
      (if (won) (say "My, you're a natural!") (say "Ha! I've still got it.")))
    ("Not now")))
