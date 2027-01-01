; The Low Tide's own tests.

(test "down the hatch in the ring of stones, with Scan★"
  (learn scan)
  (master scan)
  (at 12 7)
  (cast scan-star)
  (shot club-hatch)
  (exit left)
  (expect (on-map shio-ring)))
