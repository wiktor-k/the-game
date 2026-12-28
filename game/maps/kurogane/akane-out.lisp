; Akane at the table outside, back from the mine: cards, and her Care for
; whoever needs it.
(include "akane-plays.lisp")

(const play "Cards")

(on interact
  (face player)
  (say "Akane: Gran won't let me out of her sight. I'm letting her.")
  (ask "What'll it be?"
    (when (enough-cards) ("{play}" (trigger play)))
    ("Care"
      (sound heal)
      (heal)
      (emote smile)
      (say "Akane: There. Off you go."))
    ("Nothing"))
  (face down))

(on cast scan
  (think "Tomorrow I'll sleep late. And the day after. I've so many of them now."))

(test "her Care, for the asking"
  (join hana)
  (set akane-saved)
  (set kurogane-home)
  (wound 1)
  (at Akane-out)
  (interact)
  (answer "Care")
  (expect (full-hp)))
