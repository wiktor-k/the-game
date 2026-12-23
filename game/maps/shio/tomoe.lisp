; Tomoe, keeper of the lighthouse Misaki, its lamp out: Fire lights it
; (lamp.lisp). Then a hard game of cards, for hers.
(on interact
  (face player)
  (if (not shio-lamp-lit)
    (do
      (say "The lamp's out, and my tinder's wet. Nine nights dark."
           "From up here I see everything. A light goes in at the cliff and comes out by the warehouses. Not mine!")
      (errand lamp "The lamp" fire-scroll "Light Misaki's lamp for Tomoe."))
    (do
      (unless shio-lamp-thanked
        (set shio-lamp-thanked)
        (say "Look at it! Ten miles out they'll see that. Here, it's what the harbour pays me.")
        (give-money 200))
      (if (enough-cards)
        (ask "Long nights, up here. A game?"
          ("Yes."
            (cards tomoe (deck owl-card eye-card skull-card flam-card octopus-card mollusc-card parrot-card tomoe-card) (skill 3))
            (if (won)
              (say "Well! That's the first time this year.")
              (if (lost)
                (say "The light's on my side.")
                (say "I'll be up."))))
          ("Not tonight."))
        (say "They say it calls ships home. Mostly it calls moths.")))))
