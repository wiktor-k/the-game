; Gen, behind the counter of the Kamome.
(on interact
  (face player)
  (one-of
    (say "The finest house in Shio. The only one, but still.")
    (say "Buy Isao a drink, he'll tell of the strong room. Buy the bird one, it'll tell more."))
  (shop (off here:gen-off) yakitori sushi noodles spring-water))

(on cast scan
  (think "The parrot pays better than Isao does."))

; Whatever's played, as well as it's played.
(on song else
  (face player)
  (set here:gen-off (* 5 (grade)))
  (if (= (grade) 4)
    (do (emote love) (say "They'd have thrown coins, if they had any. Drinks are cheap tonight!"))
    (if (>= (grade) 2)
      (emote smile)
      (emote nervous))))

(test "food and drink"
  (interact)
  (expect (sells yakitori))
  (expect (sells sushi))
  (expect (sells noodles))
  (expect (sells spring-water)))

(test "cheaper, the better the song"
  (give pan-flute)
  (at Gen)
  (play (down left right up right left down))
  (expect (said "cheap tonight"))
  (expect (= here:gen-off 20))
  (play (down y down y down y))
  (expect (= here:gen-off 0)))
