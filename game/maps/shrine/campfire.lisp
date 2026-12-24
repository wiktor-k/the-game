; The fire at the camp: a rest, everyone's HP and MP back.
(on interact "rest"
  (ask "The fire's still going. Rest a while?"
    ("Yes"
      (fade out)
      (sound rest)
      (heal)
      (wait 60)
      (fade in))
    ("No")))
