; Ban, cooking in his own kitchen: noodles for sale, or with one thing of
; the player's in them, dishes Mom doesn't know (mom.lisp); and the roof,
; which people walk on (a ladder outside, a chest up there).
(const noodles-only "Just noodles.")
(const put-this-in "Put this in.")

(on interact
  (face player)
  (one-of
    (say "Footsteps on my roof again! That ladder's for the tiles, not for sightseeing.")
    (say "Sit, sit. Noodles. No, I didn't ask."))
  (ask "What'll it be?"
    ("{noodles-only}" (shop noodles onigiri))
    ("{put-this-in}"
      (pick-item "Noodles and what?"
        ((noodles kelp) (take noodles) (take kelp) (give kelp-soba)
          (say "Kelp soba. Eat it slowly. Your head will thank you."))
        ((noodles curry-spice) (take noodles) (take curry-spice) (give curry-udon)
          (say "Curry udon! A pot for the lot of you." "Share it in a fight, and see how fast you all get up."))
        ((noodles raw-meat) (take noodles) (take raw-meat) (give ramen)
          (say "Ramen. Six hours, that broth. You're welcome." "After a bowl of that, nothing knocks you over."))
        ((noodles gold-turnip) (take noodles) (take gold-turnip) (give gold-ramen)
          (say "Gold? In my broth? ...Give it here."
               "I've cooked since I could reach the pot, and never one like this. It'll stay with you."))
        (else (say "Noodles, and one thing. Kiku's got things. That's the whole secret."))))
    ("Nothing.")))

(on cast scan
  (think "I had the dream again. A golden turnip, turning over in my broth."))

(test "up the ladder, and over the roofs to a chest"
  (join rin)
  (warp shiohama noodles-1)
  (at 15 18)
  (press up 70)
  (press right 200)
  (shot shio-roofs)
  (at 25 14)
  (press right 10)
  (interact)
  (expect (has sword)))

(test "noodles for sale, or with something in them"
  (give (noodles 4) kelp curry-spice raw-meat gold-turnip)
  (at Ban)
  (interact)
  (answer "{noodles-only}")
  (expect (sells noodles))
  (press b)
  (at Ban)
  (interact)
  (answer "{put-this-in}")
  (shot ban)
  (pick noodles)
  (pick kelp)
  (expect (has kelp-soba))
  (at Ban)
  (interact)
  (answer "{put-this-in}")
  (pick noodles)
  (pick curry-spice)
  (expect (has curry-udon))
  (at Ban)
  (interact)
  (answer "{put-this-in}")
  (pick noodles)
  (pick raw-meat)
  (expect (has ramen))
  (at Ban)
  (interact)
  (answer "{put-this-in}")
  (pick gold-turnip)
  (pick noodles)
  (expect (has gold-ramen))
  (expect (not (or (has noodles) (has kelp) (has curry-spice) (has raw-meat) (has gold-turnip)))))
