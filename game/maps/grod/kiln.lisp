; Tetsu's forge, cold for years. Fire lights it, and has him in before it's
; well alight (tetsu-in.lisp).
(on interact "look"
  (unless (can-cast fire)
    (say "Cold. Swept, though, and the coal's laid."))
  (take-spell))

(on cast fire
  (lock)
  (sound fire)
  (set here:coal)
  (set tetsu-forge)
  (trigger coal))
(on cast else)

(test "lit, and he's in at once, and stays"
  (shot grod-forge-cold)
  (interact)
  (expect (said "the coal's laid"))
  (learn fire)
  (at kiln)
  (cast fire)
  (expect (said "my COAL"))
  (expect (said "It's hot now"))
  (expect tetsu-forge)
  (shot grod-forge)
  (warp grod forge-door)
  (press up 30)
  (expect (on-map grod-forge))
  (at Tetsu)
  (interact)
  (answer "Iron")
  (expect (sells sword)))

(test "his own scroll lights it: he gives another, for the snow"
  (set met-tetsu)
  (give fire-scroll)
  (interact)
  (pick fire-scroll)
  (expect (said "the SNOW"))
  (expect (= (count fire-scroll) 1)))
