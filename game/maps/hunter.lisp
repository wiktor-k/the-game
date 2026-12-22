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
