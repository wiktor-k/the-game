; Taku, the shipwright, by a hull in the dry dock; his crane has stopped
; (crane.lisp).
(on interact
  (face player)
  (if shio-crane
    (one-of
      (say "The crane! Runs like new. Smells like burnt hair, but it runs.")
      (say "The hull's sound. The mast's sound. The money isn't.")
      (say "She'll float. They all float. It's going somewhere that's the trick."))
    (do
      (one-of
        (say "Crane's stopped, halfway up with something heavy. The wheel wants one good jolt.")
        (say "Octopuses in that cave. They hate thunder. So does my crane, but it needs some."))
      (errand crane "Stuck crane" thunder-scroll "Taku's crane wants a good jolt.")))
  (face left))

(on cast scan
  (one-of
    (think "If she floats they'll want me aboard. I can't swim.")
    (think "Up it goes, twice left, down, left. Same as yesterday. At least the crab knows where it's going.")))
