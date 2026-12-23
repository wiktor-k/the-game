; The stone frog: a save point with a saying, that takes offerings, only
; those that do something: it eats an apple and heals the party, or a cookie
; and reads out its fortune, a hint, or ginseng, drawing out a curse: every
; cursed piece the party wears comes off, into the bag; the first time, it
; gives the Lotus Charm too. With one worn, it greets with a remark about it
; instead. The cups stay the party's: the
; Gold Cup takes them to Grod, the Silver Cup back to the village. It asks
; again until there's nothing more.
(on interact
  (if (cursed)
    (say "Ribbit. Something dark clings to one of you. Ginseng would draw it out.")
    (one-of
      (say "Ribbit. The pond never hurries, yet the lilies always bloom.")
      (say "Ribbit. Even the longest road is crossed one hop at a time.")
      (say "Ribbit. Rest is a weapon too.")
      (say "Ribbit. A full belly fights twice as hard.")
      (say "Ribbit. The bravest step is the first one.")
      (say "Ribbit. Even the slimes were small once.")
      (say "Ribbit. Gold shines, but friends shine longer.")
      (say "Ribbit. Who runs today fights tomorrow.")
      (say "Ribbit. The frog knows. The frog always knows.")))
  (loop
    (ask "What brings you here?"
      ("Save" (save))
      ("Offer"
        (pick-item
          (apple
            (take apple)
            (sound rest)
            (heal)
            (wait 48)
            (say "The frog gulps down the apple. Ribbit!"))
          (cookie
            (take cookie)
            (say "The frog cracks the cookie and croaks out the fortune:")
            (one-of
              (say "'What lives in fire drinks it. Bring the cold.'")
              (say "'Wings fear no falling rock, but lightning finds them.'")
              (say "'Bones laugh at frost. Give them flame.'")
              (say "'The one eye fears no fire, only ice.'")
              (say "'The great slime drinks the cold. Burn it.'")
              (say "'A stone from above, and the foe forgets its turn.'")
              (say "'Fire lingers, ice slows, lightning softens armour.'")
              (say "'The pond keeps what the river doesn't.'")
              (say "'A card lost can be won back.'")
              (say "'Rice in hand, and Mom will cook.'")
              (say "'Look up: what you seek may hang on a wall.'")
              (say "'A locked door is only a riddle.'")))
          (ginseng
            (if (cursed)
              (do (take ginseng)
                  (sound revive)
                  (flash)
                  (lift-curse)
                  (say "The frog gulps the ginseng. The dark blade slips free!")
                  (if (not got-lotus-charm)
                    (do (say "Ribbit. Take this lotus. Mud can't stain it."
                          "Lay what ails you in it, and fight. It comes clean.")
                        (give lotus-charm)
                        (set got-lotus-charm))))
              (say "Ribbit. Nothing here is cursed. Keep the ginseng.")))
          ; Only once Hana has woken it, at the elder's.
          (when gold-cup-awake
            (gold-cup
              (say "The cup glows in the frog's eyes...")
              (sound revive)
              (flash)
              (wait 20)
              (warp grod entrance)))
          (silver-cup
            (say "The cup shimmers like the village pond...")
            (sound revive)
            (flash)
            (wait 20)
            (warp village entrance))))
      ("Nothing" (break)))))

(on cast scan
  (think "All these apples and cookies... Not once a fly."))

; Songs played nearby: it listens.
(on song lullaby (emote content))
(on song joy (emote love))

(test "a cookie's fortune; no key on offer"
  (map village)
  (give cookie small-key)
  (at frog)
  (interact)
  (answer "Offer")
  (press a)
  (interact)
  (expect (said "fortune:"))
  (expect (and (not (has cookie)) (has small-key))))

(test "saves, after a word"
  (map cave2)
  (at frog)
  (interact)
  (answer "Save")
  (expect (up save)))

(test "an apple: the party healed, the apple eaten"
  (map village)
  (give (apple 2))
  (wound 1)
  (at frog)
  (interact)
  (answer "Offer")
  (pick apple)
  (expect (said "gulps down the apple"))
  (answer "Nothing")
  (expect (full-hp))
  (expect (and (has apple 1) (not (has apple 2)))))

(test "the Gold Cup, once it's awake, takes them to Grod and stays"
  (map village)
  (give gold-cup)
  (at frog)
  (interact)
  (answer "Offer")
  (pick gold-cup)
  (expect (up menu))
  (press b)
  (set gold-cup-awake)
  (at frog)
  (interact)
  (answer "Offer")
  (pick gold-cup)
  (expect (on-map grod))
  (expect (has gold-cup)))

(test "the Silver Cup from the mine back to the village"
  (map cave2)
  (give silver-cup)
  (at frog)
  (interact)
  (answer "Offer")
  (pick silver-cup)
  (expect (on-map village))
  (expect (has silver-cup)))

(test "ginseng lifts a curse, the Lotus Charm the first time only"
  (map village)
  (give night-fang ginseng)
  (wear night-fang)
  (at frog)
  (interact)
  (expect (said "Something dark"))
  (answer "Offer")
  (pick ginseng)
  (expect (said "Take this lotus"))
  (answer "Nothing")
  (expect (and (not (worn night-fang)) (has lotus-charm)))
  (give ginseng)
  (wear night-fang)
  (at frog)
  (interact)
  (answer "Offer")
  (pick ginseng)
  (expect (said "slips free"))
  (expect (not (said "lotus")))
  (answer "Nothing")
  (expect (has lotus-charm 1)))
