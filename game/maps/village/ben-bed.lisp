(const yes-please "Yes, please.")

(on interact "rest"
  (ask "Ben's bed. Rest a while?"
    ("{yes-please}"
      (sleep)
      (heal))
    ("Not now.")))

(test "a rest heals everyone"
  (join rin)
  (wound 1)
  (interact)
  (answer "{yes-please}")
  (expect (full-hp)))
