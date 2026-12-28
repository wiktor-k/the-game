; The sailor's mate, in the Kamome, who knows what whistling does: after it,
; both are off to the Hayate (pair-aboard), where he goes on watching him.
(on event whistled
  (lock)
  (emote angry)
  (hop)
  (say "Mate: Out! Back to the ship, before the roof goes!")
  (with sailor (run-to entrance) (hide))
  (run-to entrance)
  (set pair-aboard))

(on interact
  (face player)
  (if hayate-sailed
    (say "It was the flute. It was NOT him.")
    (say "Don't you dare whistle!")))

(on cast scan
  (think "He's whistling in his head. I can tell."))
