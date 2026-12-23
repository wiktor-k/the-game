; Captain Mizuki by her ship, the Hayate, which doesn't sail yet; a hard
; game of cards for her card.
(on event wind
  (emote star)
  (say "Mizuki: A wind! ...And gone. Not enough to fill a sock."))

(on interact
  (face player)
  (unless met-mizuki
    (set met-mizuki)
    (say "The Hayate. Fastest ship on this coast, standing still."
         "No wind, no papers, no orders. Go aboard if you like. She enjoys the company."))
  (if (enough-cards)
    (ask "A game while we wait? For my own card."
      ("Deal."
        (cards mizuki (deck snake-card owl-card skull-card flam-card octopus-card mollusc-card parrot-card captain-card) (skill 3))
        (if (won)
          (say "Boarded and sunk. The card's yours.")
          (if (lost)
            (say "The sea takes. Come and take back.")
            (say "I'll be here. Clearly."))))
      ("Not now."))
    (say "Nine days. I've named the barnacles.")))

(test "aboard, or a game"
  (give card-case (mouse-card 5))
  (at Mizuki)
  (interact)
  (expect (said "standing still"))
  (answer "Deal")
  (expect (up cards)))
