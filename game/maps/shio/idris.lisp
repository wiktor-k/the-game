; Idris, from far away, watching Shiohama play cards and hardly bearing it:
; where he's from they're for something else. A hint at Call, which Hana gets
; at the shrine (shrine/sumire.lisp); with it, he sees that somebody knows.
(on start
  (loop
    (face left)
    (one-of (wait 240) (wait 360))
    (emote gasp)
    (wait 100)
    (face right)
    (wait 160)))

(on interact
  (face player)
  (when suzu-gave
    (emote gasp)
    (wait 60)
    (say "Somebody READS them. Softly, please. They've slept a long while.")
    (end))
  (if here:met-idris
    (one-of
      (say "Two of a kind, and they boast. Two is one to keep, and one to... No. You'd only play with it.")
      (say "Where I'm from, nobody shuffles them. You don't shuffle people."))
    (do
      (set here:met-idris)
      (say "They FLICK them. Across a table! You'd be cross too, woken like that."))))

(on cast scan
  (think "Grandmother kept a racoon in a card. It swept. Things went missing."))

(test "he can't watch"
  (learn scan)
  (at Idris)
  (press a)
  (wait 90)
  (shot shio-idris)
  (at Idris)
  (interact)
  (expect (said "FLICK"))
  (interact)
  (expect (not (said "FLICK")))
  (cast scan)
  (expect (thought "racoon in a card")))

(test "somebody who reads them"
  (set suzu-gave)
  (at Idris)
  (interact)
  (expect (said "Somebody READS them")))
