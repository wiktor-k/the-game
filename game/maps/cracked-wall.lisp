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
