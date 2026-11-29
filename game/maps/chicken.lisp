; Talking to a chicken: with a cookie in the bag, it may lay an egg for it.
(on talk
  (say "Cluck?")
  (when (has cookie)
    (ask "It eyes your cookie. Give it one?"
      ("Here you go."
        (take cookie)
        (one-of
          (do (say "Cluck cluck! It lays an egg.")
              (give egg))
          (say "It gobbles the cookie up, but no egg this time.")))
      ("No."))))
