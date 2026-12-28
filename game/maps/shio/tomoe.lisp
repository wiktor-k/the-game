; Tomoe, keeper of the lighthouse Misaki, its lamp out: Fire lights it
; (lamp.lisp). Then a hard game of cards, for hers.
(on interact
  (face player)
  (if (not shio-lamp-lit)
    (do
      (say "The lamp's out, my tinder's wet. Nine nights dark."
           "I see it all from here. A light goes in at the cliff and out by the warehouses. Not mine!")
      (errand lamp "The lamp" fire-scroll "Light Misaki's lamp for Tomoe."))
    (do
      (unless shio-lamp-thanked
        (set shio-lamp-thanked)
        (say "Look at it! Ten miles out they'll see that. Here, it's what the harbour pays me.")
        (give-money 200))
      (unless shio-spyglass
        (set shio-spyglass)
        (say "And take my spyglass. I see everything as it is.")
        (give spyglass))
      (if (enough-cards)
        (ask "Long nights, up here. A game?"
          ("Yes"
            (cards tomoe (deck owl-card eye-card skull-card flam-card octopus-card mollusc-card parrot-card tomoe-card) (skill 3))
            (if (success)
              (say "Well! That's the first time this year.")
              (if (failure)
                (say "The light's on my side.")
                (say "I'll be up."))))
          ("No"))
        (say "They say it calls ships home. Mostly it calls moths.")))))

(on cast scan
  (think "I wave at every ship. One waved back, once."))

(test "in at her door, and out"
  (warp shiohama light-1)
  (exit up)
  (expect (on-map shio-light))
  (exit down)
  (expect (on-map shiohama)))

(test "her spyglass, and the monsters' HP through it"
  (set shio-lamp-lit)
  (interact)
  (wear spyglass)
  (warp shio-passage entrance)
  (at 21 5)
  (press down 1)
  (expect (foes 1))
  (shot spyglass))
