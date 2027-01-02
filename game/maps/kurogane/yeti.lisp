; A yeti on Kurogane's shore, come after a fish, too far: it's hot here. Ice
; cools him, and he comes along, for more of it (shio/yuki.lisp).
(on start
  (loop
    (emote worried)
    (wait 260)))

(on interact
  (face player)
  (say "Yeti: Hot.")
  (take-spell))

(on cast ice
  (face player)
  (emote love)
  (wait 60)
  (say "Yeti: Ohhh. ...More?")
  (say "Yuki: Yuki, me. You, boat. Boat has cold? Boat gets cold.")
  (set yuki-aboard)
  (vanish))
(on cast fire
  (emote crying)
  (say "Yeti: No. No no."))
(on cast scan
  (think "Big fish. Yuki follows. Now no fish. No snow. Hot."))
(on cast else)

(test "Ice, and he's aboard"
  (set kurogane-home)
  (give fire-scroll ice-scroll)
  (at yeti)
  (shot yeti-shore)
  (interact)
  (pick fire-scroll)
  (expect (said "No no"))
  (interact)
  (pick ice-scroll)
  (expect (said "Ohhh"))
  (expect yuki-aboard))
