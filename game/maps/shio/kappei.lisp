; Kappei, the Kappa's cousin: he plays cards, not the flute.
(on interact
  (face player)
  (if (enough-cards)
    (ask "Kappei: My cousin plays the flute. I play this. For keeps?"
      ("For keeps."
        (cards kappei (deck mushroom-card bat-card spider-card snake-card octopus-card mollusc-card fish-card) (skill 2))
        (if (won)
          (say "Kappei: Glub. Take it.")
          (if (lost)
            (say "Kappei: Mine! It'll dry out here nicely.")
            (say "Kappei: Later, then."))))
      ("Not now."))
    (say "Kappei: No cards? Then what are your hands for?")))
