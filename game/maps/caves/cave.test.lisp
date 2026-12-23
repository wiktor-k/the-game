; The old mine's own tests: its ways.

(test "the ledge, up the ladder, along to its chest"
  (no-monsters)
  (at 5 16)
  (press up 150)
  (walk-to chest)
  (interact)
  (expect (has chain-mail)))
