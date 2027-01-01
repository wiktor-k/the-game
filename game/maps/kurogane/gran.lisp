; Akane's gran, kept well by her Care: a table laid for all who went down
; the mine, one a moon, and Akane, whose turn is tonight. She has the party
; stay the night, though Akane wants them gone.
(on start
  (when kurogane-night
    (tint night)
    (music)))

(on interact
  (when kurogane-night
    (say "She's facing the wall. She isn't asleep.")
    (end))
  (face player)
  (if akane-gone
    (say "Gran: You looked out of the window, didn't you? I never do."
      "She Cared for me twice last night. As if to last me.")
    (if met-akane
      (trigger offer)
      (say "Gran: Sit, sit. There's enough for six. There's always enough for six.")))
  (face right))

; Also asked by whoever tries the bed (guest-bed.lisp).
(on event offer
  (unless here:gran-greeted
    (set here:gran-greeted)
    (say "Gran: Friends of Akane's! Sit, sit. There's enough for six. There's always enough for six."))
  (ask "Stay the night?"
    ("Yes")
    ("No" (say "Gran: It's late for boats, dear.") (end)))
  (lock skippable)
  (with Akane (face left) (emote alert) (wait 40))
  (say "Akane: Gran! They have a boat.")
  (say "Gran: It'll float tomorrow, too. You'd like a friend here tonight.")
  (with Akane (face down) (emote dots) (wait 80) (face left))
  (say "Akane: ...Then sleep late. All of you. Promise?")
  (wait 40)
  (fade out)
  (set kurogane-night)
  (wake gran-house bedside))

(on cast heal
  (unless akane-gone
    (say "Gran: Spoilt, I am. Two of you!")
    (end))
  (emote smile)
  (wait 40)
  (say "Gran: That isn't her hand. ...It's warm, though. Thank you, dear."))
(on cast else)

(on cast scan
  (if akane-gone
    (think "Six bowls. I'll lay six bowls.")
    (think "If I keep them here, maybe she'll stay to pour the tea.")))

(test "a bed for the night, whatever Akane says"
  (join rin)
  (join hana)
  (interact)
  (expect (said "enough for six"))
  (expect (not (offers "Yes")))
  (set met-akane)
  (at Gran)
  (interact)
  (answer "No")
  (expect (said "late for boats"))
  (at Gran)
  (interact)
  (answer "Yes")
  (expect (said "sleep late"))
  (interact)
  (expect (on-map gran-house))
  (expect kurogane-night)
  (shot kurogane-night)
  (at Gran)
  (interact)
  (expect (said "isn't asleep"))
  ; The window's right over where they wake.
  (at bedside)
  (press up 20)
  (shot kurogane-window)
  (interact)
  (expect (said "Lights")))

(test "Hana's Care for her, with Akane gone"
  (join hana)
  (set met-akane)
  (set akane-gone)
  (at Gran)
  (interact)
  (expect (said "I never do"))
  (cast heal)
  (expect (said "her hand")))
