(on interact (face player)
  (say "You didn't see me.")
  (ask "...Or here to learn the trade?"
    ("Yes" (if shop-basket
             (do
               (done apples)
               (say "Apples! And nobody's chasing you. Not bad."
                 "But any kid can take an apple. Cards, now. Cards take nerve.")
               (if (enough-cards)
                 (ask "Sit down, if you dare."
                   ("Let's go!"
                     (cards thief (deck larva-card bat-card spider-card racoon-card eye-card skull-card flam-card) (skill 2))
                     (if (success)
                       (do (say "...Nobody beats me. Fine. Watch their pockets, not their claws.")
                         (give thief-scroll)
                         (say "And you still didn't see me.")
                         (vanish)
                         (set got-steal))
                       (say "Too honest. It's all over your face.")))
                   ("..." (say "Chicken?")))
                 (say "You'll need more cards for that. Come back when you've got a handful.")))
             (do
               (say "Then get me some {icon apple}apples. From the shop. And don't you dare pay.")
               (errand apples "Steal apples" apple "From the shop, to impress the thief."))))
    ("No" (say "Then beat it!"))))

(on cast scan
  (think "Don't look at the apples. Don't look at the apples."))

; Songs played nearby: the Lullaby nearly gets him; a happy tune annoys him.
(on song lullaby (emote sleepy))
(on song joy (face player) (emote annoyed))
