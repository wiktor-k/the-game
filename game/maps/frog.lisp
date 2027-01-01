; The stone frog: a save point with a saying, that takes offerings, only
; those that do something: it eats an apple and heals the party, or a cookie
; and reads out its fortune, a hint, or ginseng, drawing out a curse: every
; cursed piece the party wears comes off, into the bag, and a scroll stuck in
; a weapon comes out; the first time, it gives the Lotus Charm too. With one
; worn, it greets with a remark about it instead. Among its sayings: what was
; taken while nobody was looking. The cups stay the party's: the Gold Cup
; takes them to Grod, the Silver Cup back to the village. It asks again until
; there's nothing more.

(const nothing "Nothing")
(const offer "Offer")
(const save "Save")

(on interact "talk"
  (waypoint)
  (if (cursed)
    (say "Ribbit. Something dark clings to one of you. {icon ginseng}Ginseng would draw it out.")
    (one-of
      (say "Ribbit. The pond never hurries, yet the lilies always bloom.")
      (say "Ribbit. Even the longest road is crossed one hop at a time.")
      (if ben-cabbage
        (say "Ribbit. Ben says he gave you that cabbage. Ben is kind.")
        (say "Ribbit. Rest is a weapon too."))
      (if elder-jar
        (say "Ribbit. The Elder's jar had one apple in it. Had.")
        (say "Ribbit. A full belly fights twice as hard."))
      (say "Ribbit. The first hop is the brave one. After that it's only hopping.")
      (if shop-basket
        (say "Ribbit. Three apples walked out of a shop. Apples don't walk.")
        (say "Ribbit. Even the slimes were small once."))
      (if dojo-jar
        (do
          (say "Ribbit. She threw her card away. Somebody kept it.")
          (when (in-party rin) (emote question rin)))
        (say "Ribbit. Gold shines. So does a pond, and there are friends in it."))
      (if tent-apples
        (say "Ribbit. Two apples, from a tent. Somebody did miss them.")
        (say "Ribbit. Who runs today fights tomorrow."))
      (say "Ribbit. The frog knows. The frog always knows.")))
  (loop
    (ask "What brings you?"
      ("{save}" (save))
      ("{offer}"
        (pick-item
          (apple
            (take apple)
            (sound rest)
            (heal)
            (until (calm))
            (say "The frog gulps down the apple. Ribbit!"))
          (cookie
            (take cookie)
            (say "The frog cracks the cookie, and croaks:")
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
                  (say "The frog gulps the ginseng. Something dark slips free!")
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
              ; The first time, meanwhile, elsewhere (master.lisp).
              (if (and amulet-stolen (not seen-master))
                (warp black-hall doors)
                (warp grod entrance))))
          (silver-cup
            (say "The cup shimmers like the village pond...")
            (sound revive)
            (flash)
            (wait 20)
            (warp village entrance))))
      ("{nothing}" (break)))))

(on cast scan
  (think "All these apples and cookies... Not once a fly."))

; Songs played nearby: it listens.
(on song lullaby (emote content))
(on song joy (emote love))

(include "frog.test.lisp")
