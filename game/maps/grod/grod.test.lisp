; Grod's own tests: its ways.

(test "off Grod's south edge, the overworld; its gate leads back in"
  (warp grod south)
  (exit down)
  (expect (on-map overworld))
  (exit up)
  (expect (on-map grod)))
