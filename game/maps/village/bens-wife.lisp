(on interact
  (face player)
  (lock)
  (unless (has card-case)
    (if met-old-man
      (say "Ben gave you some of his yakitori? He must like you.")
      (say "Ben's out in the garden, tending the cabbages."))
    (say "Do you play cards? Here, take my old ones.")
    (give card-case mouse-card slime-card larva-card mushroom-card bat-card)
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

(test "the Cards with five cards in them"
  (interact)
  (expect (said "take my old ones"))
  (answer "Not now")
  (expect
    (and (has card-case) (has-card mouse-card) (has-card slime-card) (has-card larva-card)
      (has-card mushroom-card) (has-card bat-card))))

(test "a friendly game"
  (interact)
  (answer "Yes")
  (expect (up cards)))

(test "three carrots for her soup, once"
  (give card-case (carrot 3))
  (interact)
  (answer "Yes")
  (expect (said "strange seed"))
  (answer "Not now")
  (expect (and (has question-seed) (not (has carrot))))
  (give (carrot 3))
  (interact)
  (expect (not (said "carrots")))
  (answer "Not now"))
