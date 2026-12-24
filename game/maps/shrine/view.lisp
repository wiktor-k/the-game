; Up on the last pass, once, with Hana along: the valley below, and what's
; rising from it.
(on start (when (or shrine-found pass-seen (not (in-party hana))) (hide)))
(on touch
  (lock)
  (hide)
  (set pass-seen)
  (lead edge)
  (spread)
  (wait 100)
  (emote gasp hana)
  (wait 60)
  (say "Hana: That isn't supper smoke."))

(test "the valley from the pass, once, then down to the shrine"
  (join rin)
  (join hana)
  (warp trail top)
  (press up 60)
  (expect (on-map shrine-pass))
  (press up 120)
  (interact)
  (expect (said "supper smoke"))
  (shot shrine-pass)
  (walk-to 12 11)
  (press right 60)
  (expect (on-map shrine)))
