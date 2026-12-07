(on talk
  (face player)
  (if (not (has gold-cup))
  (do
    (say "Something has been moving down the mine at night."
        "If you go, take food. Lots of food.")
    (unless got-guard-ring
        (say "And take this. It turned many blows in its day.")
        (give guard-ring)
        (set got-guard-ring))
    (say "Look after Rin... She's my best student.")
  )
    ; With Rin along: his quick draw, for her.
    (if (and (in-party rin) (not got-draw-scroll))
        (do
            (say "Rin. Your hands have grown quick. It is time."
                "My quick draw, written down. Put it in your blade and learn it.")
            (say "Rin: Master... thank you! I won't let you down.")
            (give draw-scroll)
            (set got-draw-scroll))
        (do
            (say "Rin is my best student.")
            (say "I'm sure she will surpass me one day.")
        )
    )
  ))