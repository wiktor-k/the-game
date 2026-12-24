(on start
  (loop
    (walk left 2)
    (wait 40)
    (walk right 2)
    (wait 40)))
(on interact
  (say "Green slimes are stronger than blue ones, but slower."))
