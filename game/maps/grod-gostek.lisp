(on start
  (loop
    (walk left 2)
    (wait 40)
    (walk right 2)
    (wait 40)))
(on interact
  (say "Green slimes is stronger than blue slime but green is slowly."))

(test "off Grod's south edge, the overworld; its gate leads back in"
  (map grod)
  (warp grod south)
  (wait 40)
  (press down 40)
  (wait 40)
  (expect (on-map overworld))
  (press up 40)
  (wait 40)
  (expect (on-map grod)))
