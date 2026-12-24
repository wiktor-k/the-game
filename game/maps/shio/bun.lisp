; Bun, among the crates of the second warehouse: slatted ones slide, and a
; chest is behind them. They're back in place whenever the room's entered.
(on interact
  (face player)
  (one-of
    (say "The slatted ones slide, the rest are full. Made a mess? Go out, and I'll put them back.")
    (say "The third door? The strong room. Nobody knows the code since old Isao retired.")))

(on cast scan
  (think "I got to that chest once. I've never managed it again."))
