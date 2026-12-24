; Pictures of the game's screens, for `just shots`. They're tests too: each
; scene has to come about.

(test "the menu, each tab, and a picker"
  (join rin)
  (give card-case)
  (give apple onigiri sword fishing-rod shrimp fire-scroll pan-flute amulet)
  (give slime-card bat-card snake-card)
  (learn fire)
  (press x)
  (shot items)
  (press right)
  (shot equip)
  (press a)
  (press a)
  (shot picker)
  (press b)
  (press b)
  (press right)
  (shot skills)
  (press right)
  (shot status))

(test "a talk, and a question"
  (at Mom)
  (press a)
  (shot talk)
  (give gold-cup)
  (set got-allowance)
  (interact)
  (shot question))

(test "the flute, a song chosen"
  (give pan-flute)
  (learn-song lullaby)
  (learn-song joy)
  (press x)
  (press a)
  (press a)
  (expect (up flute))
  (shot flute))

(test "Hana, at home in leaf magic, won't hold a cursed weapon"
  (join hana)
  (give night-fang)
  (press x)
  (press a)
  (press down)
  (press a)
  (shot refuses)
  (press x)
  (expect (and (has night-fang) (not (worn night-fang)))))
