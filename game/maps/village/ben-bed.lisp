(const yes-please "Yes, please.")

(on interact "rest"
  (ask "Ben's bed. Rest a while?"
    ("{yes-please}"
      (sleep)
      (heal)
      (say "You wake up rested. Everyone is in top shape."))
    ("Not now.")))

(test "a rest heals everyone"
  (join rin)
  (wound 1)
  (interact)
  (answer "{yes-please}")
  (expect (said "rested"))
  (expect (full-hp)))
