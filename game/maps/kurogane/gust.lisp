; Into the wind on the slope for the first time.
(on touch
  (hide)
  (set wind-felt)
  (when (in-party rin)
    (emote alarm rin)
    (say "Rin: How does ANYONE get up here?")))

(test "the wind has them back where they came in"
  (join rin)
  (warp kuro-summit entrance)
  (press up 60)
  (interact)
  (expect (said "ANYONE"))
  (press up 300)
  (shot wind)
  (expect (not hermit-gone)))
