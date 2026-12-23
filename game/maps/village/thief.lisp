(on interact (face player)
  (say "What do you want?")
  (ask "Do you want to learn our arts?"
    ("Yes" (if shop-basket
             (do
               (done apples)
               (say "Great, I see you have some potential!")
               (say "But stealing an apple... even a kid could do it.")
               (if (enough-cards)
                 (ask "We need to settle it like real men..."
                   ("Let's go!"
                     (cards thief (deck larva-card bat-card spider-card racoon-card eye-card skull-card flam-card) (skill 2))
                     (if (won)
                       (do (say "Nice. Okay, I can let you on a little secret...")
                         (give thief-scroll)
                         (say "I have a feeling we'll meet again...")
                         (vanish)
                         (set got-steal))
                       (say "You need more skill to defeat me!")))
                   ("..." (say "Chicken?")))
                 (say "Go and see the world first. Return when you've grown a bit.")))
             (do
               (say "I need to test you. Go and steal some apples from the store.")
               (errand apples "Steal apples" apple "From the shop, to impress the thief."))))
    ("No" (say "Then beat it!"))))

(on cast scan
  (think "Don't look at the apples. Don't look at the apples."))

; Songs played nearby: the Lullaby nearly gets him; a happy tune annoys him.
(on song lullaby (emote sleepy))
(on song joy (face player) (emote annoyed))
