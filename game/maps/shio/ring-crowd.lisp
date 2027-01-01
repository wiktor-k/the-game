; One of the crowd round Gong's ring (gong.lisp).
(on interact
  (face player)
  (hop))

(on event cheer
  (one-of (wait 2) (wait 10) (wait 20))
  (one-of (emote star) (emote love) (emote smile))
  (hop)
  (hop))

(on event jeer
  (one-of (wait 2) (wait 10) (wait 20))
  (one-of (emote grin) (emote sad) (emote dizzy)))
