; Who plays in a Cup (shio/ran.lisp, village/hinoki-cup.lisp), there only
; while it's on: when it's their turn, event prop:turn, they step up to the
; table, prop:up, and say prop:line; then back, prop:back. prop:seated is
; the flag that they're at it.
(on event prop:turn
  (walk prop:up 2)
  (face down)
  (set prop:seated)
  (say prop:line))

(on event cup-back
  (when prop:seated
    (clear prop:seated)
    (walk prop:back 2)
    (face prop:up)))

; All three games won.
(on event cup-cheer
  (emote gasp)
  (wait 40)
  (emote star))
