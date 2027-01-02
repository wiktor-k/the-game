; The hermit out of the way, till the party's been up to the summit.
(on interact
  (face player)
  (one-of
    (say "Hermit: A scroll says one thing. Runes say what you like.")
    (say "Hermit: Two words on one blade? I've seen worse ideas. I've had them.")
    (say "Hermit: If you meet him, be polite. About the nose, above all."))
  (face down))

(on cast scan
  (think "They'll go up. Everyone goes up. I'd better hurry."))

(test "a word more, and gone once they've been up"
  (set tengu-lesson)
  (at Hermit-aside)
  (interact)
  (expect (said "Hermit"))
  (at 9 3)
  (exit up)
  (press down 30)
  (expect (on-map kuro-ledge))
  (at plume)
  (interact)
  (expect (has red-plume))
  (shot hermit-gone))
