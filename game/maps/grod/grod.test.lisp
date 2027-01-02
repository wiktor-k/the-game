; Grod's own tests: its ways.

(test "off Grod's south edge, the overworld; its gate leads back in"
  (warp grod south)
  (exit down)
  (expect (on-map overworld))
  (press up 40)
  (shot overworld-place)
  (press a)
  (expect (on-map grod)))

(test "over the bridge, in at the bear's feet, and out there again"
  (no-monsters)
  (warp grod entrance)
  (walk-to 14 23)
  (shot grod-bridge)
  (press right 30)
  (walk-to 4 30)
  (shot grod-bear)
  (exit up)
  (expect (on-map grod-system-domow))
  (walk-to 21 12)
  (press right 30)
  (exit up)
  (expect (on-map grod))
  (shot grod-bear-out))

(test "the sign, and the cave"
  (at 18 29)
  (press up)
  (interact)
  (expect (said "Grod"))
  (at 23 31)
  (press up 10)
  (shot grod-cave)
  (interact)
  (expect (said "From this side")))
