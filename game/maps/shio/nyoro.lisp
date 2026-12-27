; Nyoro, at a low table in the Low Tide: the brother of the Burrow's snake,
; in the same business (snake-cards.lisp). It's his old skin the other one
; pays with.

(const hello "Nyoro: Same as at my brother's, sss. Only damper.")
(const found "Nyoro: These cards washed in with the tide. Yours, by the smell. I pay for those.")
(const whole-row "Nyoro: A whole row! My brother will go green.")
(const thanks "Nyoro: Sss. Straight to the dry shelf.")
(const every-card "Nyoro: That's... every card there is. He'll never believe me.")
(const prize "Nyoro: He left me this for you. The Star Qube. Once, in battle, it hits every foe for 999.")
(const beaten "Nyoro: Sss. Take it. Not a word to my brother.")
(const winner "Nyoro: Mine! Well, ours. Win it back from either of us.")
(const nobody "Nyoro: Another tide, then.")

(include "../snake-cards.lisp")

(on cast scan
  (think "He pays in scales. I'd like to know whose."))

(test "all his brother does with cards: his scales, his wares, his journal's entry"
  (give card-case mouse-card slime-card larva-card mushroom-card bat-card)
  (interact)
  (expect (said "will go green"))
  (expect (errand snake))
  (answer "{wares}")
  (expect (sells ginseng))
  (press b)
  (answer "{leave}")
  (expect (= (count scale) 14)))

(test "a row his brother paid for isn't paid for again"
  (give card-case mouse-card slime-card larva-card mushroom-card bat-card)
  (set snake-row-small)
  (interact)
  (expect (not (said "will go green")))
  (answer "{leave}")
  (expect (not (has scale))))

(test "a game with him too, for those with 20 scales to show"
  (give card-case (bear-card 5) (scale 20))
  (interact)
  (answer "{play}")
  (expect (up cards)))
