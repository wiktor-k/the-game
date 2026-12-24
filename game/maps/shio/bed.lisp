; A bed in Shiohama, whoever's: a rest, everyone's HP and MP back.
(on interact "rest"
  (ask "A bed. Rest a while?"
    ("Yes, please."
      (sleep)
      (heal)
      (say "You wake to gulls. Everyone is in top shape."))
    ("Not now.")))

(test "everyone rested, or not"
  (join rin)
  (wound 1)
  (interact)
  (answer "Not now")
  (expect (not (full-hp)))
  (interact)
  (answer "Yes")
  (expect (said "top shape"))
  (expect (full-hp)))
