; The hermit out of the way, till the party's got past the wind.
(on interact
  (face player)
  (one-of
    (say "Hermit: Blown back down? My clogs never are.")
    (say "Hermit: A scroll says one thing. Runes say what you like.")
    (say "Hermit: Two words on one blade? I've seen worse ideas. I've had them.")
    (say "Hermit: If you meet him, be polite. About the nose, above all."))
  (face down))

(on cast scan
  (think "They'll go up. Everyone goes up. I'd better hurry."))

(test "a word more, and gone once they're past the wind"
  (set tengu-lesson)
  (at Hermit-aside)
  (interact)
  (expect (said "Hermit"))
  (warp kuro-summit back-off)
  (press down 60)
  (expect hermit-gone)
  (warp kuro-ledge down)
  (at plume)
  (interact)
  (expect (has red-plume))
  (shot hermit-gone))
