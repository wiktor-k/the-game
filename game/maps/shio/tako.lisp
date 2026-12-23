; Tako, cooking for the Low Tide: it's he who takes Nori's fish (nori.lisp),
; and pays. A plate's on the house.
(on interact
  (face player)
  (if met-tako
    (one-of
      (say "Tako: Eight arms, and I still burn the rice.")
      (say "Tako: Nori's calamari? We... don't buy the calamari."))
    (do
      (say "Tako: Nori's fish, the best in Shio! We fetch it every night."
           "Tako: Steal? We leave a pearl in the bucket for every one!"
           "Tako: ...He never got them? Tell him! Oh, tell him.")
      (set met-tako)))
  (say "Tako: Eat something. You look dry.")
  (sound rest)
  (heal)
  (wait 48))

(test "it's he who takes the fish, and pays"
  (join rin)
  (wound 1)
  (at Tako)
  (interact)
  (expect (said "a pearl"))
  (expect met-tako)
  (expect (full-hp)))
