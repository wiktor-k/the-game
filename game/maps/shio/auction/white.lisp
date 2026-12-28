; White, the host's own man, there to raise the price.
(on interact
  (if here:over
    (do (face player) (say "White: You go ahead. I'll help sweep."))
    (say "White: Shh. I'm only a buyer. Like you.")))
(on cast scan
  (think "Little raises, I follow. Big ones scare me. He pays by the evening."))

; Not a buyer after all.
(on cast steal
  (emote nervous)
  (say "White: Psst! Not me. I'm staff."))
