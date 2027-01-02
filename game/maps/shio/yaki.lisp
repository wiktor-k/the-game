; Yaki at his kiln, humming: weapons forged from another and a spare card
; (items.lisp says which), for no gold once his tune's been played back to
; him; and the Refiner: bad gear taken apart, its two scrolls given back
; whole.

(const forge-it "Forge")
(const melt-it "Refine")
(const leave "Leave")

(on start
  (loop
    (one-of (wait 420) (wait 540) (wait 660))
    (hum (down up x up))))

(on song (down up x up)
  (face player)
  (emote content)
  (set here:yaki-tune)
  (say "Ha! Somebody with ears. Today the coal's on me."))

(on interact
  (face player)
  (unless here:met-yaki
    (set here:met-yaki)
    (say "Bring me a blade and a card to spare. The fire does the introductions."))
  ; Of runes, to who has them, once a visit.
  (when (and (has runes) (not here:yaki-runes))
    (set here:yaki-runes)
    (say "One glaze, one cup. The year I used all four colours, the whole shelf cracked."))
  (ask "Forge, or melt?"
    ("{forge-it}"
      ; The card goes in, then the hammer comes down. Hoto helps (hoto.lisp).
      (forge (free here:yaki-tune)
        (lock)
        (face left)
        (trigger kiln-roars)
        (sound fire)
        (wait 70)
        (face down)
        (sound rock)
        (wait 24)
        (sound rock)
        (wait 24)
        (sound rock)
        (flash)
        (wait 40)
        (face player)
        (else (end)))
      (say "Careful. It's awake."))
    ("{melt-it}"
      (refine (else (say "Nothing odd on you? Come back when there is.") (end)))
      (say "There. Two scrolls, as good as new. The rest pays Hoto."))
    ("{leave}")))

(on cast scan
  (think "Hoto sneezed in the last one. They'll never know."))

(test "a blade from another and a card"
  (give katana card-case (flam-card 2))
  (give-money 300)
  (at Yaki)
  (interact)
  (expect (said "introductions"))
  (answer "{forge-it}")
  (shot forge)
  (pick flam-katana)
  (expect (said "It's awake"))
  (expect (and (has flam-katana) (not (has katana)) (has-card flam-card) (= (money) 0))))

(test "only with a card to spare, and the gold"
  (give katana card-case flam-card)
  (give-money 300)
  (at Yaki)
  (interact)
  (answer "{forge-it}")
  (press a)
  (press b)
  (expect (has katana))
  (expect (= (money) 300)))

(test "nothing to pay for his tune"
  (give katana card-case (flam-card 2) pan-flute)
  (at Yaki)
  (play (down up x up))
  (expect (said "Somebody with ears"))
  (interact)
  (answer "{forge-it}")
  (pick flam-katana)
  (expect (has flam-katana)))

(test "bad gear into two scrolls"
  (give iron-anklet)
  (at Yaki)
  (interact)
  (answer "{melt-it}")
  (pick iron-anklet)
  (expect (said "as good as new"))
  (expect (and (has wall-scroll) (has sloth-scroll) (not (has iron-anklet))))
  (at Yaki)
  (interact)
  (answer "{melt-it}")
  (press b)
  (interact)
  (expect (said "Nothing odd")))

(test "a word about runes, to who has them"
  (give runes)
  (interact)
  (expect (said "whole shelf")))
