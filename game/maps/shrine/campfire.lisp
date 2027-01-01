; The fire at the camp: a rest, everyone's HP and MP back, or a meal.
(on interact "rest"
  (say "The fire's still going.")
  (ask "Rest a while?"
    ("Yes"
      (fade out)
      (sound rest)
      (heal)
      (wait 60)
      (fade in))
    ("Cook" (cook))
    ("No")))
