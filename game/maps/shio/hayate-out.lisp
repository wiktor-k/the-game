; The Hayate as the world's map shows it, at Shio's pier, and out to
; Kurogane with the party in it (sailing-out). A takes them on deck, the
; at-sea map, where Mizuki sails on (at-sea.lisp); left alone, it just
; gets there. In port it's got to over ice, if at all.
(on start
  (when sailing-out
    (ride hayate)
    (music "39 - Boat")
    (walk down 20)
    (walk left 1)
    (ride off)
    (clear sailing-out)
    (warp kurogane pier)))

(on interact "deck"
  (if sailing-out
    (warp at-sea entrance)
    (warp shio-ship entrance)))

(test "out to Kurogane, on deck for a while on the way"
  (set sailing-out)
  (warp overworld shiohama)
  (wait 260)
  (shot hayate-sails)
  (press a)
  (expect (on-map at-sea))
  (warp overworld shiohama)
  (shot hayate-sails-on)
  (expect (on-map kurogane))
  (expect (not sailing-out)))
