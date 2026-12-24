; Suzu, who rings the bells, hiding in a barrel by them and humming their
; tune, till someone she knows comes along.
(on start
  (loop
    (one-of (wait 240) (wait 360))
    (hum (a right down))))
(on interact "look"
  (if (in-party hana)
    (do
      (lock)
      (say "The barrel holds its breath.")
      (say "Hana: Suzu? It's me.")
      (sound door)
      (set shrine-suzu)
      (trigger suzu-out))
    (say "The barrel holds its breath.")))
(on song (a right down) (emote question))

(test "she's only out for Hana"
  (interact)
  (expect (said "holds its breath"))
  (expect (not shrine-suzu))
  (join hana)
  (interact)
  (expect (said "It's me"))
  (expect shrine-suzu)
  (expect (said "I counted"))
  (expect (has call-scroll)))
