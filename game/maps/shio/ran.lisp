; Ran, Shun's sister, behind a mask: a hard game of cards.
(on interact
  (face player)
  (if (enough-cards)
    (ask "The mask? So you can't see me enjoying this. A game?"
      ("Yes."
        (cards ran (deck owl-card eye-card skull-card flam-card racoon-card octopus-card mollusc-card cat-card) (skill 3))
        (if (won)
          (say "Hm. The mask is frowning.")
          (if (lost)
            (say "Mine. Come back for it. Please do.")
            (say "Run along, then."))))
      ("No."))
    (say "Five cards, and I'll look at you. Not before.")))
