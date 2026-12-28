; Nori, the fishmonger: fish for sale, and some of it gone every night.
; Who takes it is found under the cliff, in the Low Tide (tako.lisp).
(on interact
  (face player)
  (if shio-fish-solved
    (say "A pearl a fish! The best customers I've got.")
    (if met-tako
      (do
        (say "They PAY? In pearls? ...So that's what the children have been selling me."
             "Then they're customers. Here: a sailor paid me with this once. Never got the hang of it.")
        (give haste-scroll)
        (set shio-fish-solved)
        (done fish))
      (do
        (say "Fresh this morning! What's left of it. Somebody helps himself, every night."
             "The cats, they say. Cats don't carry a light.")
        (errand fish "Missing fish" fish "Nori's fish vanish at night. Who?"))))
  (shop (off here:nori-off) fish shrimp calamari octopus))

; His tub iced (tub.lisp).
(on event iced
  (face player)
  (say "Nori: Ahh, cold! They'll last till evening. Take one.")
  (give fish)
  (face down))

(on cast scan
  (if shio-fish-solved
    (think "Pearls in my buckets. And I still smell of fish.")
    (think "If it's the cats, I'm moving inland.")))

(on cast steal
  (steals (fish 60) (fish 60) (octopus 35) (money 120 25)
    (else
      (face player)
      (if shio-fish-solved
        (say "My other customers leave a pearl.")
        (say "YOU! Every night, was it?"))))
  (when (success)
    (if shio-fish-solved
      (say "One gone? Then there's a pearl coming.")
      (say "Now they come by day, too!"))))

; What gets him up; Oshige's heard him (oshige.lisp).
(on song frere
  (face player)
  (emote grin)
  (set here:nori-off 20)
  (say "Ding, dang, dong! That's what gets me up at four. Here, four o'clock prices."))

(test "his fish gone, found out, and a scroll for it"
  (at Nori)
  (interact)
  (expect (sells calamari))
  (expect (errand fish))
  (press b)
  (set met-tako)
  (at Nori)
  (interact)
  (expect (said "In pearls"))
  (expect (done fish))
  (press b)
  (expect (= (count haste-scroll) 1))
  (at Nori)
  (interact)
  (expect (said "A pearl a fish")))
