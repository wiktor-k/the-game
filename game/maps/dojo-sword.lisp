; The master's sword on the dojo wall, both halves of it. Touching it, the
; master offers a fight for it; losing just gets mocked.
(on interact
  (ask "Master: Your eyes are on my sword. Do you want it?"
    ("I want it!"
      (say "Master: Then take it from me. Show me what you've got!")
      (fight monk master)
      (if (won)
        (do (say "Master: Well fought! It's yours. Use it well.")
            (give dojo-blade)
            (set dojo-blade-won))
        (one-of
          (say "Master: Ha! Come back when you can hold a chopstick.")
          (say "Master: Was that an attack, or were you swatting a fly?")
          (say "Master: My grandmother hits harder. And she's a pillow."))))
    ("Not yet.")))
