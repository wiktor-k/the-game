; The master's sword on the dojo wall, both halves of it. Touching it, the
; master offers a fight for it; losing just gets mocked.

(const i-want-it "I want it!")

(on interact "take"
  (ask "Master: Your eyes are on my sword. Do you want it?"
    ("{i-want-it}"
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

(test "the master fights for it: lost, mocked; won, the sword"
  (walk-to sword)
  (interact)
  (answer "{i-want-it}")
  (expect (up fight))
  (fight lose)
  (expect (said "Master:"))
  (expect (not (up save)))
  (expect (not (has dojo-blade)))
  (walk-to sword)
  (interact)
  (answer "{i-want-it}")
  (fight win)
  (expect (said "Well fought"))
  (expect (and (has dojo-blade) dojo-blade-won)))
