(on interact
  (face player)
  (unless met-hunter
    (set met-hunter)
    (say "Ho there! Not many come this deep into Hinoki."
         "Mind the bear, he doesn't share."))
  (when (and bear-beaten (not hunter-heard))
    (set hunter-heard)
    (say "I've got fresh meat now, if you want it raw. Excellent for cooking!"))

    (ask "Buy some, or a game of cards by the fire?"
      ("Meat"
        (if bear-beaten (shop roast-meat raw-meat) (shop roast-meat)))
      ("Cards"
        (if (has card-case)
          (do
            (cards hunter (deck mouse-card slime-card mushroom-card bat-card snake-card owl-card skull-card hunter-card) (skill 2))
            (if (won)
              (say "Ha! You play like a fox. It's yours.")
              (if (lost)
                (say "The fire's luck is mine tonight."
                     "Come back and win it off me.")
                (say "Another night, then."))))
            (say "Oh, it seems you don't know how to play yet."
              "Ask in the village.")))
      ("Leave")))

(test "meat for sale, raw once the bear's beaten"
  (at hunter)
  (interact)
  (expect (said "bear"))
  (answer "Meat")
  (expect (sells roast-meat))
  (expect (not (sells raw-meat)))
  (press b)
  (set bear-beaten)
  (at hunter)
  (interact)
  (expect (said "fresh meat"))
  (answer "Meat")
  (expect (sells raw-meat)))

(test "a game of cards with the Cards, else not"
  (at hunter)
  (interact)
  (answer "Cards")
  (expect (said "don't know how to play"))
  (give card-case (mouse-card 5))
  (at hunter)
  (interact)
  (answer "Cards")
  (expect (up cards)))

(test "the tent, in and out"
  (map forest)
  (at tent-door)
  (press up 30)
  (wait 40)
  (expect (on-map tent))
  (press down 30)
  (wait 40)
  (expect (on-map forest)))

(test "a hidden way behind the trees east of the camp"
  (map forest)
  (no-monsters)
  (at 27 5)
  (walk-to 33 4))
