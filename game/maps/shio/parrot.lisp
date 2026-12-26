; Isao's parrot, and the strong room's code.
(on interact
  (one-of
    (say "Awk! Down, down! Up! Left! A! Goodnight, door!")
    (say "Awk! Down, down! Up! Left! A! Who's a pretty lock?"))
  (hint code down down up left a))

(on cast scan
  (think "He never gives me the A."))

; Songs played nearby.
(on song else (notes) (emote grin))
