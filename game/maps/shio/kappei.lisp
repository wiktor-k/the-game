; Kappei, the Kappa's cousin: he plays cards, not the flute.
(on interact
  (face player)
  (if (enough-cards)
    (ask "Kappei: Cousin has his flute, I've these. For keeps?"
      ("For keeps."
        (cards kappei (deck mushroom-card bat-card spider-card snake-card octopus-card mollusc-card fish-card) (skill 2))
        (if (won)
          (say "Kappei: Glub. Take it.")
          (if (lost)
            (say "Kappei: Mine! It'll dry out here nicely.")
            (say "Kappei: Later, then."))))
      ("Not now."))
    (say "Kappei: No cards? Then what are your hands for?")))

(on cast scan
  (think "Don't look at the mollusc. They always see me look at the mollusc."))

(test "a game, with five cards"
  (interact)
  (expect (said "what are your hands for"))
  (give card-case (mouse-card 5))
  (interact)
  (answer "For keeps")
  (expect (up cards)))
