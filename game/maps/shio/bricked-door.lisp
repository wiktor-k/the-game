; A doorway in the cliff by the smugglers' way, bricked up: Rock breaks
; it, to a small cave (shio-grotto).
(on interact
  (unless (can-cast rock)
    (say "Somebody bricked up a doorway here, in a hurry. The bricks are loose."))
  (take-spell))
(on cast rock
  (sound boom)
  (set shio-door-broken)
  (vanish))
(on cast else)

(test "Rock breaks it; a scroll behind"
  (at bricked-door)
  (interact)
  (expect (said "bricked up"))
  (shot shio-bricks)
  (learn rock)
  (at bricked-door)
  (cast rock)
  (expect shio-door-broken)
  (press up 40)
  (wait 40)
  (expect (on-map shio-grotto))
  (no-monsters)
  (walk-to chest)
  (interact)
  (expect (has mirror-scroll))
  (walk-to 6 8)
  (press down 40)
  (wait 40)
  (expect (on-map shiohama)))
