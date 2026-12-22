(on start
  (when burrow-open (hide)))
(on interact
  (say "A tough bush. Something rustles under it.")
  (take-spell))
(on cast fire
  (set burrow-open)
  (say "The bush burns away! A ladder leads down into the dark.")
  (hide))
(on cast else)
