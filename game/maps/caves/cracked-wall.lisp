(on start
  (when wall-broken (hide)))

(on interact
  (unless (can-cast rock)
    (say "Old stones fill a doorway here, loose and cracked."))
  (take-spell))
(on cast rock
  (sound boom)
  (set wall-broken)
  (hide)
  (say "The stones crumble away! A passage lies behind them."))
(on cast else)

(test "Rock breaks it; the sealed room behind, and back"
  (interact)
  (expect (said "loose and cracked"))
  (learn rock)
  (cast rock)
  (expect (said "crumble"))
  (walk-to 20 15)
  (press up 30)
  (wait 40)
  (expect (on-map cave-nook))
  (walk-to 4 7)
  (press down 30)
  (wait 40)
  (expect (on-map cave))
  (expect wall-broken))
