; The Hayate off Kurogane, there only as it sails back to Shio with the
; party in it (sailing-back), as hayate-out.lisp is on the way out.
(on start
  (when sailing-back
    (ride hayate-back)
    (music "39 - Boat")
    (walk right 1)
    (walk up 20)
    (ride off)
    (clear sailing-back)
    (warp shio-ship back)))

(on interact "deck"
  (warp at-sea entrance))
