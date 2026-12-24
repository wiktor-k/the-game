; Sumire, the shrine's oldest, sitting before the lotus door since that
; night: Care brings her back. What she saw; and she knows the Hero's walk.
(on interact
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
  (set shrine-sumire))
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
  (interact)
  (expect (said "small key")))
