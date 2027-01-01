; The ninth cat Kenji counts (kenji.lisp), up by the stone frog. It washes
; its food as no cat does, and a hand in its fur finds a striped tail.
(on start
  (when shio-ninth-cat (hide) (end))
  (loop
    (wander 2)
    (one-of (wait 60) (wait 140) (wait 240))))

(on interact
  (one-of
    (say "Mrow. ...Mrow?")
    (say "It washes a shrimp before eating it. Twice.")))

(on cast scan
  (think "Meow. That's how it goes, isn't it? Meow."))

; Beaten or not, that's the last of it, unless the party loses; or it's given a
; fish (gold-racoon in monsters.lisp), and is a cat again.
(on cast steal
  (lock)
  (emote gasp)
  (say "Under the fur, there's a striped tail.")
  (fight ninth-cat gold-racoon)
  (when (success)
    (set shio-ninth-cat)
    (trigger cat-out)))

; Off down the lane, before anyone counts it again.
(on event cat-out
  (hop)
  (run-to cat-away)
  (hide))

; Songs played nearby.
(on song else (emote alert))

(test "no cat; then there are eight"
  (learn steal)
  (at ninth-cat)
  (cast steal)
  (expect (up fight))
  (fight lose)
  (expect (not shio-ninth-cat))
  (at ninth-cat)
  (cast steal)
  (fight win)
  (expect shio-ninth-cat))

(test "a fish, and it's a cat again"
  (learn steal)
  (give fish)
  (join hana)
  (at ninth-cat)
  (cast steal)
  (expect (up fight))
  (fight "LOOK")
  (expect (said "wash everything")))
