(on start
  (unless woke-up
    (set woke-up)
    (wake)
    (say "Good morning, Hero!"
         "The elder is waiting for you.")))

(on interact
  (ask "Rest a while?"
    ("Yes"
      (sleep)
      (heal))
    ("No")))
