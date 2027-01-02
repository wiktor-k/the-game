; A miner at the foot of the mountain road, which they've dug out while the party
; was down in the mine.
(on interact
  (face player)
  (one-of
    (say "We couldn't just sit there and wait for her. So we dug. The old road's clear.")
    (say "More come down every night. One at a time. Rocks don't do that by themselves."))
  (face left))

(on cast scan
  (think "Somebody up there has an arm on him."))

(test "the road, once everyone's home"
  (set mine-open)
  (set akane-gone)
  (set akane-saved)
  (set kurogane-home)
  (at digger)
  (interact)
  (walk-to mountain)
  (exit up)
  (expect (on-map kuro-road))
  (shot mountain-road))
