; One of the girls at the bellows, with Kurogane beaten and nothing to push
; for; home once Akane's said so (hall.lisp).
(on event kurogane-fell
  (wait prop:rest)
  (emote gasp))

(on interact
  (face player)
  (emote smile))

(on cast scan
  (think "It's quiet. It's QUIET."))
