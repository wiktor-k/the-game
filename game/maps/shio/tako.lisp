; Tako, cooking for the Low Tide: it's he who takes Nori's fish (nori.lisp),
; and pays. A plate's on the house.
(on interact
  (face player)
  (if met-tako
    (one-of
      (say "Tako: Eight arms, and I still burn the rice.")
      (say "Tako: Nori's calamari? We... don't buy the calamari."))
    (do
      (say "Tako: Nori's fish! Best in Shio. We fetch it nightly."
           "Tako: Steal? We leave a pearl in the bucket for every one!"
           "Tako: ...He never got them? Tell him! Oh, tell him.")
      (set met-tako)))
  (say "Tako: Eat something. You look dry.")
  (sound rest)
  (heal)
  (until (calm)))

(on cast scan
  (think "Nori waved at me once. With the cleaver."))

; He takes it for something else.
(on cast steal
  (face player)
  (emote love)
  (say "Tako: A handshake! Nobody ever does. Here, the other seven!"))

(test "it's he who takes the fish, and pays"
  (join rin)
  (wound 1)
  (at Tako)
  (interact)
  (expect (said "a pearl"))
  (expect met-tako)
  (expect (full-hp)))
