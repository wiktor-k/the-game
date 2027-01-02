; The kid by the road, who plays cards with whatever he's found, and with
; Akane every day.
(const play "Yes")

(on interact
  (face player)
  ; Of runes, to who has them, once a visit.
  (when (and (has runes) (not here:kid-runes))
    (set here:kid-runes)
    (say "I wrote {runes-fire} on my pillow, for winter. BACKWARDS. I nearly froze."))
  (if akane-saved
    (say "She let me win again. I SAW.")
    (if akane-gone
      (say "Akane said she'd play me tomorrow. It IS tomorrow.")
      (say "You came on a SHIP? Did you see the edge?"
        "Don't stand in the purple. I did. I got to TEN.")))
  (when (enough-cards)
    (ask "Play me?"
      ("{play}"
        (cards kurogane-kid (deck mouse-card slime-card bat-card larva-card mushroom-card spider-card snake-card) (skill 1))
        (if (success)
          (say "You didn't let me win. Nobody does that!")
          (when (failure) (say "I win! And you weren't letting me. Were you?"))))
      ("No")))
  (face up))

(on cast scan
  (if akane-saved
    (think "I'm never winning again. I want to see her TRY.")
    (think "She lets me win. She thinks I can't tell.")))

(test "a game, and what he says of Akane"
  (interact)
  (expect (said "the edge"))
  (give card-case (mouse-card 5))
  (at kid)
  (interact)
  (answer "{play}")
  (expect (up cards)))

(test "it's tomorrow"
  (set akane-gone)
  (interact)
  (expect (said "It IS tomorrow"))
  (set akane-saved)
  (at kid)
  (interact)
  (expect (said "I SAW")))

(test "the purple by the mine"
  (at 8 6)
  (wait 120)
  (shot kurogane-poison)
  (expect (not (full-hp))))

(test "a word about runes, to who has them"
  (give runes)
  (interact)
  (expect (said "nearly froze")))
