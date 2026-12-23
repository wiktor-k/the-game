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

(test "Ben's garden: his cabbage, seeds ripe by morning, a bush, weeds"
  (map village)
  (at 8 3)
  (press down)
  (interact)
  (expect (said "my cabbage"))
  (expect (has cabbage))
  (give turnip-seeds)
  (interact)
  (pick turnip-seeds)
  (expect (said "tomorrow"))
  (expect (not (has turnip-seeds)))
  (sleep)
  (interact)
  (expect (= (count turnip) 2))
  ; The bush, cleared with a scroll.
  (at 9 3)
  (press down)
  (give rock-scroll)
  (interact)
  (expect (said "unless something"))
  (pick rock-scroll)
  (wait 90)
  (interact)
  (expect (said "smash"))
  (expect (not (has rock-scroll)))
  ; Planted there; bare where the cabbage was, weeds after three nights.
  (give turnip-seeds)
  (interact)
  (pick turnip-seeds)
  (sleep)
  (sleep)
  (sleep)
  (at 8 3)
  (press down)
  (interact)
  (expect (said "weeds"))
  ; A Care Scroll ripens seeds at once; Y with only Fire, nothing.
  (give turnip-seeds)
  (interact)
  (pick turnip-seeds)
  (learn fire)
  (press y)
  (expect (not (up menu)))
  (give heal-scroll)
  (interact)
  (expect (said "tomorrow"))
  (pick heal-scroll)
  (wait 90)
  (interact)
  (expect (said "ripe already"))
  (expect (not (has heal-scroll))))

(test "the door from the village, and out again"
  (map village)
  (at house-ben-door)
  (press up 30)
  (wait 40)
  (expect (on-map house-ben))
  (walk-to 4 7)
  (press down 30)
  (wait 40)
  (expect (on-map village)))
