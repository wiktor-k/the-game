; A pier of Shiohama's: no music on it, or the wind comes. Whoever's near
; says so (sen.lisp, mizuki.lisp).
(on song else
  (when (player-on)
    (clouds 4)
    (leaves 8)
    (trigger wind)))

(test "a song on the pier calls the wind"
  (give pan-flute)
  (learn-song twinkle)
  (at 21 50)
  (play twinkle)
  (expect (said "Not on the pier")))
