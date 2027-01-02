; The pilgrims' inn: its door, and who's in it.

(test "six beds and one pair of sandals; in and out"
  (shot grod-inn)
  (exit down)
  (expect (on-map grod))
  (press up 30)
  (expect (on-map grod-inn)))
