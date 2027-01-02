; Sumire, the shrine's oldest, sitting before the lotus door since that
; night: Care brings her back. What she saw; and she knows the Hero's walk.
; She gives Hana the scroll that calls monsters, and cards to call them by,
; two or more of each, as the last is kept (suzu-gave: Suzu used to). The
; second one, to master it with, is Akane's (kurogane/akane-below.lisp).
(on event sumire-gives
  (lock)
  (wait 40)
  (emote dots)
  (wait 60)
  (say "Sumire: Oh, and Hana. You mend what's hurt. You can wake what's asleep, too. Read it softly.")
  (set suzu-gave)
  (give call-scroll)
  (say "Sumire: These have slept longer than I've been here. Always keep one back.")
  (unless (has card-case) (give card-case))
  (give (flam-card 3) (mushroom-card 2)))

(on interact
  ; Back with them before she had it to give.
  (when (and shrine-sumire (not suzu-gave))
    (face player)
    (trigger sumire-gives)
    (end))
  (if shrine-sumire
    (do
      (face player)
      ; For the place between two torches aboard (shio/niche.lisp).
      (when hayate-sailed
        (once sumire-frog
          (say "Sumire: You smell of salt. Then you've a ship. Is there a pond on it? No?"
            "He's sat by ours since before me. He thinks it's all the water there is. Show him, would you?")
          (give stone-frog)))
      (if (and (can-cast call) (not (has call-scroll)))
        (say "They come when you call, then. Akane had one like it. She never called.")
        (say "Tsukishiro is a long way for a small key."))
      (face up))
    (do
      (unless (can-cast heal) (say "She sits looking at the door, and doesn't hear you."))
      (take-spell))))
(on cast heal
  (when shrine-sumire (emote smile) (end))
  (lock skippable)
  (wait 60)
  (emote dots)
  (wait 80)
  (face player)
  (say "Sumire: ...Hana. The bells. I heard you.")
  (say "Sumire: He had the key, child. It went in, and it wouldn't turn."
    "He sat down there and wept. I hadn't expected that.")
  (wait 40)
  (emote question)
  (wait 60)
  (say "Sumire: And you, boy. You walk like him. Did he ever finish his supper?")
  (when (in-party rin)
    (emote question rin)
    (wait 40)
    (say "Rin: Walk like who?")
    (emote smile)
    (wait 60))
  (say "Sumire: They'll be on the sea by now. Take this, Hana. Ring it if you get lost.")
  (give evening-bell)
  (goal "Tsukishiro" "By ship, from Shiohama.")
  (set shrine-sumire)
  (unless suzu-gave (trigger sumire-gives)))
; She'd have given it: so it weighs more than a theft.
(on cast steal
  (unless shrine-sumire
    (say "Your hand stops halfway.")
    (end))
  (face player)
  (once sumire-robbed
    (say "Sumire: Here. You only had to hold out your hand.")
    (give apple)
    (affinity (leaf -4))
    (face up)
    (end))
  (say "Sumire: Still hungry? Sit. There's a bowl for you.")
  (face up))

(on cast else)

(test "Care brings her back; where to go next"
  (join rin)
  (join hana)
  (cast heal)
  (expect (said "wouldn't turn"))
  (expect (said "finish his supper"))
  (expect (has evening-bell))
  (expect (goal "Tsukishiro"))
  (shot shrine-hall)
  (expect (said "Read it softly"))
  (expect (and (has call-scroll) (has card-case)))
  (expect (and (has-card flam-card) (has-card mushroom-card)))
  (interact)
  (expect (said "small key"))
  (expect (= (count call-scroll) 1)))

(test "a frog for the ship, once there is one"
  (join hana)
  (set shrine-sumire)
  (set suzu-gave)
  (set hayate-sailed)
  (interact)
  (expect (said "smell of salt"))
  (expect (= (count stone-frog) 1))
  (interact)
  (expect (= (count stone-frog) 1)))

(test "the scroll for those she sent on before she had it"
  (join hana)
  (set shrine-sumire)
  (interact)
  (expect (said "keep one back"))
  (expect (has call-scroll))
  (interact)
  (expect (said "small key")))

(test "no second scroll for who has it from Suzu"
  (join hana)
  (set suzu-gave)
  (cast heal)
  (expect (said "Ring it"))
  (expect (not (has call-scroll))))

(test "who else had one, once Call is learnt"
  (join hana)
  (set shrine-sumire)
  (set suzu-gave)
  (interact)
  (expect (said "small key"))
  (learn call hana)
  (interact)
  (expect (said "She never called"))
  (expect (not (has call-scroll))))

(test "stolen from, she gives"
  (join hana)
  (learn steal)
  (at Sumire)
  (cast steal)
  (expect (said "stops halfway"))
  (set shrine-sumire)
  (set suzu-gave)
  (cast steal)
  (expect (said "hold out your hand"))
  (expect (= (count apple) 1))
  (cast steal)
  (expect (said "Still hungry"))
  (expect (= (count apple) 1)))
