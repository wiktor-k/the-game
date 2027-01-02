; A way into the cave behind the waterfall, for trying things out: nothing says
; so, and it takes asking three times.
(on interact hidden
  (when (< here:asked 3) (set here:asked (+ here:asked 1)))
  (if (< here:asked 3)
    (say "It's just a stump.")
    (code "What do you want?"
      ((up up down down x) (warp clearing-cave entrance)))))

(test "just a stump, twice; then it asks"
  (interact)
  (expect (said "just a stump"))
  (interact)
  (expect (said "just a stump"))
  (interact)
  (expect (said "What do you want?"))
  (enter (up up down down x))
  (expect (on-map clearing-cave)))
