; Ensei, a monk, watching Shiohama play cards and hardly bearing it: he
; knows what they're for, as they do at the shrine (shrine/haru.lisp). A hint
; at Call, which Hana gets there (shrine/sumire.lisp); with it, he sees that
; somebody else knows.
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
  (if here:met-ensei
    (one-of
      (say "Two of a kind, and they boast. Two is one to keep, and one to... No. You'd only play with it.")
      (say "It does make them stronger, all that flicking. I breathe in. I breathe out. They flick again.")
      (say "Nobody shuffles them, at a temple. You don't shuffle the sleeping."))
    (do
      (set here:met-ensei)
      (say "They FLICK them. Across a table! You'd be cross too, woken like that."))))

(on cast scan
  (think "Our abbot kept a racoon in a card. It swept the yard. Things went missing."))

(test "he can't watch"
  (learn scan)
  (at Ensei)
  (press a)
  (wait 90)
  (shot shio-ensei)
  (at Ensei)
  (interact)
  (expect (said "FLICK"))
  (interact)
  (expect (not (said "FLICK")))
  (cast scan)
  (expect (thought "racoon in a card")))

(test "somebody who reads them"
  (set suzu-gave)
  (at Ensei)
  (interact)
  (expect (said "Somebody READS them")))
