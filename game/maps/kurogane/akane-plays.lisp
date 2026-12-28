; Akane's cards: she learnt at the shrine, off everyone who couldn't sleep,
; and nobody on the island beats her. Her own can be won off her.
(on event play
  (cards akane (deck akane-card flam-card snake-card owl-card skull-card mollusc-card captain-card) (skill 3))
  (if (success)
    (say "Akane: Ha! At last. I've been playing the kid too long.")
    (when (failure)
      (say "Akane: You looked at the card you wanted. Never look at it."))))
