; The forest's own tests: its ways.

(test "the tent, in and out"
  (at tent-door)
  (exit up)
  (expect (on-map tent))
  (exit down)
  (expect (on-map forest)))

(test "a hidden way behind the trees east of the camp"
  (no-monsters)
  (at 27 5)
  (walk-to 33 4))
