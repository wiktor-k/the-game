(on start
  (loop
    (wander 1)
    (one-of (wait 30) (wait 60) (wait 100))))

(on interact
  (say "Cock-a-doodle-doo!")
  (when (has worms)
    (say "The rooster puffs himself up. Eggs are the hen's business.")))
