(const meat "Meat")
(const cards "Cards")

(on interact
  (face player)
  (if met-hunter
    (when (chance 30)
      (say "Saw a racoon shine like a coin, once. It saw me first, and that was that."))
    (do
      (set met-hunter)
      (say "Ho there! Not many come this deep into Hinoki."
           "Mind the bear, he doesn't share.")))
  (when (and bear-beaten (not hunter-heard))
    (set hunter-heard)
    (say "No more bear at my supper! There's raw meat to spare now, if you cook."))

    (ask "Buy some, or a game of cards by the fire?"
      ("{meat}"
        (if bear-beaten (shop roast-meat raw-meat) (shop roast-meat)))
      ("{cards}"
        (if (has card-case)
          (do
            (cards hunter (deck mouse-card slime-card mushroom-card bat-card snake-card owl-card skull-card hunter-card) (skill 2))
            (if (won)
              (say "Ha! You play like a fox. It's yours.")
              (if (lost)
                (say "The fire's luck is mine tonight."
                     "Come back and win it off me.")
                (say "Another night, then."))))
            (say "No cards on you? Ask in the village. Somebody always has an old pack.")))
      ("Leave")))

(test "meat for sale, raw once the bear's beaten"
  (at hunter)
  (interact)
  (expect (said "bear"))
  (answer "{meat}")
  (expect (sells roast-meat))
  (expect (not (sells raw-meat)))
  (press b)
  (set bear-beaten)
  (at hunter)
  (interact)
  (expect (said "raw meat"))
  (answer "{meat}")
  (expect (sells raw-meat)))

(test "a game of cards with the Cards, else not"
  (at hunter)
  (interact)
  (answer "{cards}")
  (expect (said "No cards on you"))
  (give card-case (mouse-card 5))
  (at hunter)
  (interact)
  (answer "{cards}")
  (expect (up cards))
  (shot cards))

(test "a racoon that shines, he says now and then"
  (at hunter)
  (set met-hunter)
  (seed 5)
  (interact)
  (expect (said "racoon")))
