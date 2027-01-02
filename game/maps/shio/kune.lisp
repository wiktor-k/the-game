; Kune, the third of the snakes, in his room aboard the Hayate: wares from
; everywhere she's been to, a few more after each port.
(on interact
  (face player)
  (one-of
    (if kune-hold
      (say "Kune: Odd, sss. Things fall off this boat, too. Always at night.")
      (say "Kune: Mind the floor. It's an ordinary floor."))
    (say "Kune: My brothers went into cards. I went to sea, sss.")
    (say "Kune: Everything here swings. I find it soothing.")
    (say "Kune: Fell off a cart. The cart fell off a boat."))
  (if tengu-beaten
    (do
      (once kune-mountain (say "Kune: New on the shelf: mountain air, sss. In jars. And what goes with it."))
      (shop worms kelp wasabi curry-spice raw-meat ginseng rock-scroll honey spring-water smoke-bomb))
    (if kurogane-home
      (do
        (once kune-kurogane (say "Kune: Kurogane's been good to me. Look, sss. The lower shelf."))
        (shop worms kelp wasabi curry-spice raw-meat ginseng rock-scroll))
      (shop worms kelp wasabi curry-spice)))
  (face right))

(on cast scan
  (think "Don't look at the floor. Nobody's looking at the floor. Good."))

(test "more on his shelf after each port"
  (set ship+)
  (set kune-aboard)
  (at Kune)
  (interact)
  (expect (sells worms))
  (expect (not (sells rock-scroll)))
  (press b)
  (set kurogane-home)
  (interact)
  (expect (said "Kurogane's been good"))
  (expect (sells rock-scroll))
  (press b)
  (interact)
  (expect (not (said "Kurogane's been good")))
  (press b)
  (set tengu-beaten)
  (interact)
  (shot kune-shop)
  (expect (sells honey)))
