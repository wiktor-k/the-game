; The little girl waiting for her sister Natsu, who went down the mine.
(on interact
  (face player)
  (if akane-saved
    (say "It isn't blue. It's GREEN. Natsu says those are rarer.")
    (say "My sister's gone down the mine. She's bringing me a blue stone."))
  (face up))

(on cast scan
  (if akane-saved
    (think "I'd have liked no stone, too.")
    (think "I said blue. Maybe blue's hard to find. I should've said any.")))

(test "waiting, and not any more"
  (interact)
  (expect (said "blue stone"))
  (set akane-saved)
  (interact)
  (expect (said "GREEN")))
