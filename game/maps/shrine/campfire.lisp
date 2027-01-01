; The fire at the camp: a rest, everyone's HP and MP back, or a meal by the
; cookbook.
(on interact "rest"
  (say "The fire's still going.")
  (ask "Rest a while?"
    ("Yes"
      (fade out)
      (sound rest)
      (heal)
      (wait 60)
      (fade in))
    (when (has cookbook)
      ("Cook" (cook-book)))
    ("No")))
