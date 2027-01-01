; The Hayate off Kurogane, there instead of at Shio's pier while that's where
; it is (here:hayate-away, in the overworld's init), till they're off this map:
; and back to Shio with the party in it (sailing-back), as hayate-out.lisp is
; on the way out.
(on start
  (when sailing-back
    (music "39 - Boat")
    (when steering
      (ride hayate-back steered)
      (end))
    (ride hayate-back)
    (walk right 1)
    (walk up 20)
    (ride off)
    (clear sailing-back)
    (set spot:pier shiohama gangway)
    (warp shio-ship back)))

(on interact "deck"
  (warp shio-ship back))

(test "steered back, or only out of port and in again"
  (set sailing-back)
  (set steering)
  (warp overworld kurogane)
  (press right 40)
  (press left 60)
  (press a)
  (expect (on-map kurogane))
  (set sailing-back)
  (set steering)
  (warp overworld kurogane)
  (press right 16)
  (press up 340)
  (shot shio-port)
  (press a)
  (expect (on-map shio-ship))
  (expect (not sailing-back)))
