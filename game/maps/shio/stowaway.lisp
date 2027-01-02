; A barrel on the Hayate's deck, once she's sailed: somebody's in it, who then
; swabs the deck (swabber.lisp).
(on interact "look"
  (sound open)
  (set slime-aboard)
  (trigger out))

(test "a slime comes out, and swabs the deck, more or less"
  (set hayate-sailed)
  (at stowaway)
  (interact)
  (expect slime-aboard)
  (expect (said "Blop"))
  (shot deck-slime)
  (at swabber)
  (interact)
  (expect (said "Blop"))
  (at hand)
  (interact)
  (expect (said "wetter")))
