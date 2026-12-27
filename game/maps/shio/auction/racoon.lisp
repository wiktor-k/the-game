; Racoon, a dealer, who knows what a lot is worth.
(on interact
  (if here:over
    (do (face player) (say "Racoon: We never met. Same time tomorrow?"))
    (say "Racoon: Pretty words. I sell those too.")))
(on cast scan
  (if (and here:dark (not here:over))
    (think "I'm not putting my paws on that.")
    (think "About two thirds of a shop's price. Then I fold my arms.")))
