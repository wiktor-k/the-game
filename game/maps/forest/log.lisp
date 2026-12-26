; A log across the way to the bridge, three tiles of it, each with this
; script and `unless log-burnt`: Fire on any of them, and they're all gone,
; for good, each in smoke.
(on start
  ; Past it already, in a save from when a puddle lay here.
  (when ambush-done (set log-burnt))
  (unless log-burnt
    (until log-burnt)
    (vanish)))
(on interact
  (unless (can-cast fire)
    (say "A fallen log, right across the path."))
  (take-spell))
(on cast fire
  (set log-burnt)
  (vanish))
(on cast else)

(test "in the way till Fire burns it, and gone for good"
  (interact)
  (expect (said "right across"))
  (expect (not (up menu)))
  (learn fire)
  (cast fire)
  (expect log-burnt)
  (walk-to 2 15)
  (exit left)
  (expect (on-map bridge))
  (walk-to 38 7)
  (exit right)
  (expect (on-map forest))
  (walk-to 1 15))

(test "gone in a save of someone who's been past"
  (set ambush-done)
  (warp forest bridge)
  (wait 60)
  (expect log-burnt))

(test "Y burns it from any of its tiles, a Fire Scroll too"
  (give fire-scroll)
  (walk-to 2 16)
  (press left)
  (press y)
  (expect (up menu))
  (press a)
  (interact)
  (expect (and log-burnt (not (has fire-scroll))))
  (walk-to 1 16))
