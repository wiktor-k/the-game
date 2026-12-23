(on interact
  (ask "Ben's bed. Rest a while?"
    ("Yes, please."
      (sleep)
      (heal)
      (say "You wake up rested. Everyone is in top shape."))
    ("Not now.")))

(test "a rest heals everyone"
  (join rin)
  (wound 1)
  (interact)
  (answer "Yes, please.")
  (expect (said "rested"))
  (expect (full-hp)))
