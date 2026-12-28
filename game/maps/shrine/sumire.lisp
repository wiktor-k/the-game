; Sumire, the shrine's oldest, sitting before the lotus door since that
; night: Care brings her back. What she saw; and she knows the Hero's walk.
; She gives Hana the scroll that calls monsters, and cards to call them by,
; two or more of each, as the last is kept (suzu-gave: Suzu used to); and
; her own, once that one's learnt, to master it with (sumire-gave-hers).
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
  (when (and shrine-sumire (can-cast call) (not (has call-scroll)))
    (once sumire-gave-hers
      (face player)
      (say "Sumire: They come when you call, then. Here, have mine. I never did like to wake anyone.")
      (give call-scroll)
      (face up)
      (end)))
  (if shrine-sumire
    (do
      (face player)
      (say "Tsukishiro is a long way for a small key.")
      (face up))
    (do
      (unless (can-cast heal) (say "She sits looking at the door, and doesn't hear you."))
      (take-spell))))
(on cast heal
  (when shrine-sumire (emote smile) (end))
  (lock)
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

(test "her own scroll once Call is learnt, only once"
  (join hana)
  (set shrine-sumire)
  (set suzu-gave)
  (interact)
  (expect (said "small key"))
  (learn call hana)
  (interact)
  (expect (said "have mine"))
  (expect (has call-scroll))
  (interact)
  (expect (said "small key"))
  (expect (= (count call-scroll) 1)))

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
