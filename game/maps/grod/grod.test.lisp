; Grod's own tests: its ways.

(test "off Grod's south edge, the overworld; its gate leads back in"
  (warp grod south)
  (wait 40)
  (press down 40)
  (wait 40)
  (expect (on-map overworld))
  (press up 40)
  (wait 40)
  (expect (on-map grod)))
