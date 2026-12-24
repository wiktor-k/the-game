; Gen, behind the counter of the Kamome.
(on interact
  (face player)
  (one-of
    (say "The finest house in Shio. The only one, but still.")
    (say "Buy Isao a drink, he'll tell of the strong room. Buy the bird one, it'll tell more."))
  (shop yakitori sushi noodles spring-water))

(test "food and drink"
  (interact)
  (expect (sells yakitori))
  (expect (sells sushi))
  (expect (sells noodles))
  (expect (sells spring-water)))
