; The Burrow's bar, behind its counter.
(on interact
  (face player)
  (say "Mole: Welcome to the Burrow. Dirt-cheap, all of it.")
  (shop spring-water cookie onigiri yakitori))

; Scanned: the hatch to Grandpa's cellar, hidden in the far corner.
(on cast scan
  (think "Grandpa's old study is still down there. The hatch was in the far corner, past the owl."))

; Songs played nearby.
(on song lullaby (emote sleepy))
(on song joy (face player) (emote smile))

(test "Scan★ shows the hatch down to the cellar"
  (master scan)
  (walk-to hatch)
  (cast scan-star)
  (press down 40)
  (expect (on-map burrow-cellar)))
