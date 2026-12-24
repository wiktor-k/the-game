(const not-now "Not now")
(const yes "Yes")

(on interact
  (face player)
  (lock)
  ; What's going round, once a visit.
  (unless here:bens-wife-news
    (set here:bens-wife-news)
    (if shrine-sumire
      (say "I've sent soup to the shrine. The long way round, the poor pot.")
      (when met-hana
        (say "That poor girl. Has she eaten? Nobody ever asks if they've eaten."))))
  (unless (has card-case)
    (if met-old-man
      (say "Ben gave you some of his yakitori? He must like you.")
      (say "Ben's out in the garden, tending the cabbages."))
    (say "Do you play cards? Here, take my old ones.")
    (give card-case mouse-card slime-card larva-card mushroom-card bat-card)
    (say
      "An arrow takes the card unless that one points back: then the stronger wins."))
  ; An errand: three carrots for her soup, a rare seed for them.
  (unless errand-carrots
    (if (has carrot 3)
      (ask "Are those carrots? Could I have three for my soup?"
        ("{yes}"
          (take carrot 3)
          (set errand-carrots)
          (done carrots)
          (say "Thank you, dear! Here, a strange seed I found by the river.")
          (give question-seed))
        ("No"))
      (do
        (unless asked-carrots
          (set asked-carrots)
          (say "Three carrots, and my soup would be perfect..."))
        (errand carrots "Three carrots" carrot "Ben's wife needs them for her soup."))))
  (ask "A friendly game?"
    ("{yes}"
      (cards bens-wife (deck mouse-card slime-card larva-card mushroom-card bat-card) (skill 0) friendly)
      (if (won) (say "My, you're a natural!") (say "Ha! I've still got it.")))
    ("{not-now}")))

(test "the Cards with five cards in them"
  (interact)
  (expect (said "take my old ones"))
  (answer "{not-now}")
  (expect
    (and (has card-case) (has-card mouse-card) (has-card slime-card) (has-card larva-card)
      (has-card mushroom-card) (has-card bat-card))))

(test "a friendly game"
  (interact)
  (answer "{yes}")
  (expect (up cards)))

(test "three carrots for her soup, once"
  (give card-case (carrot 3))
  (interact)
  (answer "{yes}")
  (expect (said "strange seed"))
  (answer "{not-now}")
  (expect (and (has question-seed) (not (has carrot))))
  (give (carrot 3))
  (interact)
  (expect (not (said "carrots")))
  (answer "{not-now}"))
