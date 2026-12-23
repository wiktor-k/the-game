; The miner's wife, walking the village square: a rock scroll for the
; mine's rubble; once the party has a flute, the songs she knows.
(on start
  (loop
    (wander 3)
    (one-of
      (wait 40)
      (wait 90)
      (do (wander 3) (wait 30))
      (do (face left) (wait 50) (face right) (wait 50))
      (do (face down) (wait 120)))))

(on interact
  (face player)
  ; A rock scroll for the rubble, only while it's there and the party has
  ; none: one to read at the rubble, not to use up in battles.
  (unless rubble-cleared
    (if (has rock-scroll)
      (say "Read that rock scroll at the rubble, and stand well back!")
      (if seen-rubble
        (do
          (say "Rubble in the old mine? My husband works down there."
               "He keeps a rock scroll for that in our shed. Take it, and stand well back!")
          (give rock-scroll))
        (do
          (say "Lovely day for a walk!")
          (when met-old-man
            (say "Old Ben told you about the bridge? He tells everyone.")))))
    (end))
  ; Her songs, once the party has a flute: one a visit, each till it's
  ; played right.
  (when (has pan-flute)
    (unless (knows-song twinkle)
      (say "A flute! I sang this to our boy every night. Play it after me.")
      (teach-song twinkle)
      (unless (knows-song twinkle)
        (say "Almost. Again whenever you like."))
      (end))
    (unless (knows-song frere)
      (say "His father's waking song, for the early shift.")
      (teach-song frere)
      (unless (knows-song frere)
        (say "Almost. Again whenever you like."))
      (end))
    (unless (knows-song bridal)
      (say "And the one from our wedding.")
      (teach-song bridal)
      (unless (knows-song bridal)
        (say "Almost. Again whenever you like."))
      (end)))
  (say "Was that a boom from the mine? Be careful down there."))

; Songs played nearby: she listens, smiling.
(on song else (face player) (emote smile))

(test "a rock scroll for the rubble, while it's there and the party has none"
  (at villager)
  (interact)
  (expect (not (has rock-scroll)))
  (set seen-rubble)
  (at villager)
  (interact)
  (expect (has rock-scroll))
  (at villager)
  (interact)
  (expect (said "Read that rock scroll"))
  (expect (= (count rock-scroll) 1)))

(test "teaches her three songs once there's a flute"
  (set rubble-cleared)
  (at villager)
  (interact)
  (expect (said "boom"))
  (give pan-flute)
  (at villager)
  (interact)
  (play twinkle)
  (at villager)
  (interact)
  (play frere)
  (at villager)
  (interact)
  (play bridal)
  (expect (and (knows-song twinkle) (knows-song frere) (knows-song bridal))))
