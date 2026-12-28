; Kappei, the Kappa's cousin: he plays cards, not the flute.
(on interact
  (face player)
  (if (enough-cards)
    (do (say "Kappei: Cousin has his flute, I've these.")
      (ask "For keeps?"
        ("Yes"
          (cards kappei (deck mushroom-card bat-card spider-card snake-card octopus-card mollusc-card fish-card lizard-card) (skill 2))
          (if (success)
            (say "Kappei: Glub. Take it.")
            (if (failure)
              (say "Kappei: Mine! It'll dry out here nicely.")
              (say "Kappei: Later, then."))))
        ("No")))
    (say "Kappei: No cards? Then what are your hands for?")))

(on cast scan
  (think "Don't look at the mollusc. They always see me look at the mollusc."))

(test "a game, with five cards"
  (interact)
  (expect (said "what are your hands for"))
  (give card-case (mouse-card 5))
  (interact)
  (answer "Yes")
  (expect (up cards)))
