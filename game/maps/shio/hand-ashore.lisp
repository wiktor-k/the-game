; The Hayate's hand (hand.lisp) while Mizuki's short of crew: by the door
; whose password he knows, thrown out. Found, he's off back to the ship.
(on interact
  (face player)
  (lock)
  (say "I bid the captain's mop for a jar. I got the jar. ...She's counting, isn't she?")
  (run-to ladder)
  (clear hand-ashore))

(on cast scan
  (think "Right, right, up, left, A. They let you in. They don't let you win.")
  (hint code right right up left a))

(test "found, and off up the ladder"
  (no-monsters)
  (set hand-ashore)
  (at hand)
  (shot hand-ashore)
  (interact)
  (expect (said "I got the jar"))
  (expect (not hand-ashore)))

(test "nobody has to step aside, between him and the ladder"
  (no-monsters)
  (set hand-ashore)
  (at 31 5)
  (press right)
  (interact)
  (expect (not hand-ashore)))
