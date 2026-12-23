(on start
  (loop
    (wander 4)
    (one-of
      (wait 15)
      (wait 40)
      (wait 120)
      (do (wander 4) (wander 4) (wander 4)))))

(on interact
  (face player)
  (say "Woof! Woof!"))
