; A bed in Shiohama, whoever's: a rest, everyone's HP and MP back.
(on interact "rest"
  (ask "A bed. Rest a while?"
    ("Yes"
      (sleep)
      (heal)
      (say "You wake to gulls."))
    ("No")))

(test "everyone rested, or not"
  (join rin)
  (wound 1)
  (interact)
  (answer "No")
  (expect (not (full-hp)))
  (interact)
  (answer "Yes")
  (expect (said "gulls"))
  (expect (full-hp)))
