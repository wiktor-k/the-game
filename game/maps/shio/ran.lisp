; Ran, Shun's sister, behind a mask: a hard game of cards. She hasn't
; seen her own face in years: Mirror shows it to her, for a card.
(on interact
  (face player)
  (if (enough-cards)
    (ask "The mask? So you don't see me smile. A game?"
      ("Yes."
        (cards ran (deck owl-card eye-card skull-card flam-card racoon-card octopus-card mollusc-card cat-card) (skill 3))
        (if (won)
          (say "Hm. The mask is frowning.")
          (if (lost)
            (say "Mine. Come back for it. Please do.")
            (say "Run along, then."))))
      ("No."))
    (say "Five cards, and I'll look at you. Not before."))
  (unless ran-saw-herself
    (say "Nine years in this mask. I couldn't tell you what's under it. No mirrors in Shio, I've checked.")))

(on cast mirror
  (face player)
  (if ran-saw-herself
    (say "Again? ...Oh, go on.")
    (do
      (say "Is that... me? I'd forgotten the freckles.")
      (if (has card-case)
        (do
          (set ran-saw-herself)
          (emote smile)
          (say "Here. My best. Don't tell Shun.")
          (give gold-turnip-card))
        (say "I'd give you my best card, if you'd anywhere to keep it. Come back with something.")))))
(on cast else)

(test "shown her own face, a card for it, once"
  (give card-case)
  (learn mirror)
  (at Ran)
  (cast mirror)
  (expect (said "freckles"))
  (expect (has-card gold-turnip-card))
  (heal)
  (at Ran)
  (cast mirror)
  (expect (said "Again")))

(test "a game, with five cards"
  (interact)
  (expect (said "Not before"))
  (give card-case (mouse-card 5))
  (interact)
  (answer "Yes")
  (expect (up cards)))
