; Ban, cooking in his own kitchen: noodles for sale, or with one thing of
; the player's in them, dishes Mom doesn't know (mom.lisp); and the roof,
; which people walk on (a ladder outside, a chest up there).
(const noodles "Noodles")
(const extras "Extras")

(on interact
  (face player)
  (one-of
    (say "Footsteps on my roof again! That ladder's for the tiles, not for sightseeing.")
    (say "Sit, sit. Noodles. No, I didn't ask."))
  (ask "What'll it be?"
    ("{noodles}" (shop (off here:ban-off) noodles onigiri))
    ("{extras}"
      (pick-item "Noodles and what?"
        ((noodles kelp) (take noodles) (take kelp) (give kelp-soba) (set cooked:kelp-soba)
          (say "Kelp soba. Eat it slowly. Your head will thank you."))
        ((noodles curry-spice) (take noodles) (take curry-spice) (give curry-udon) (set cooked:curry-udon)
          (say "Curry udon! A pot for the lot of you." "Share it in a fight, and see how fast you all get up."))
        ((noodles raw-meat) (take noodles) (take raw-meat) (give ramen) (set cooked:ramen)
          (say "Ramen. Six hours, that broth. You're welcome." "After a bowl of that, nothing knocks you over."))
        ((noodles gold-turnip) (take noodles) (take gold-turnip) (give gold-ramen) (set cooked:gold-ramen)
          (say "Gold? In my broth? ...Give it here."
               "I've cooked since I could reach the pot, and never one like this. It'll stay with you."))
        (else (say "Noodles, and one thing. Kiku's got things. That's the whole secret."))))
    ("Nothing")))

(on cast scan
  (think "I had the dream again. A golden turnip, turning over in my broth."))

; His roof: rain on it he likes (Uta says what Raindrop's like, uta.lisp),
; trolls he doesn't.
(on song raindrop
  (emote content)
  (set here:ban-off 20)
  (say "Rain on the roof. That, I don't mind."))
(on song mountain
  (face player)
  (emote angry)
  (set here:ban-off 0)
  (say "Stomping! And on MY roof, I suppose?"))

(test "up the ladder, and over the roofs to a chest"
  (join rin)
  (warp shiohama noodles-1)
  (at 3 15)
  (press up 70)
  (press right 200)
  (shot shio-roofs)
  (at 9 12)
  (press right 10)
  (interact)
  (expect (has sword)))

(test "noodles for sale, or with something in them"
  (give (noodles 4) kelp curry-spice raw-meat gold-turnip)
  (at Ban)
  (interact)
  (answer "{noodles}")
  (expect (sells noodles))
  (press b)
  (at Ban)
  (interact)
  (answer "{extras}")
  (shot ban)
  (pick noodles)
  (pick kelp)
  (expect (and (has kelp-soba) cooked:kelp-soba))
  (at Ban)
  (interact)
  (answer "{extras}")
  (pick noodles)
  (pick curry-spice)
  (expect (has curry-udon))
  (at Ban)
  (interact)
  (answer "{extras}")
  (pick noodles)
  (pick raw-meat)
  (expect (has ramen))
  (at Ban)
  (interact)
  (answer "{extras}")
  (pick gold-turnip)
  (pick noodles)
  (expect (has gold-ramen))
  (expect (not (or (has noodles) (has kelp) (has curry-spice) (has raw-meat) (has gold-turnip)))))
