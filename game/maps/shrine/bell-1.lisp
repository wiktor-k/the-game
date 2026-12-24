; The shrine's three bells, rung to one tune, (a right down): the middle
; one, the right, the left; or played near them. Rung right, whoever
; waits for it acts on bells-rung. This is the middle one, the first.
(on interact "ring"
  (hum (a))
  (clear here:bell-2)
  (set here:bell-1))
(on event ring-1 (hum (a)))
(on song (a right down) (trigger bells-rung))

(test "in the shrine's ruins they open the gate, rung right"
  (map shrine)
  (set shrine-found)
  (at bell-3)
  (interact)
  (at bell-1)
  (interact)
  (at bell-3)
  (interact)
  (expect (not shrine-open))
  (at bell-1)
  (interact)
  (at bell-2)
  (interact)
  (at bell-3)
  (interact)
  (expect shrine-open)
  (at 13 10)
  (exit up)
  (expect (on-map shrine-hall)))

(test "or their tune played by them"
  (map shrine)
  (set shrine-found)
  (at bell-1)
  (play (a right down))
  (expect shrine-open))
