(on interact "rest"
  (ask "Ben's bed. Rest a while?"
    ("Yes"
      (sleep)
      (heal))
    ("No")))

(test "a rest heals everyone"
  (join rin)
  (wound 1)
  (interact)
  (answer "Yes")
  (expect (full-hp)))
