(on interact "rest"
  (ask "Rest a while?"
    ("Yes"
      (sleep)
      (heal))
    ("No")))
