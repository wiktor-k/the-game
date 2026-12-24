; Kiku, the spice seller: things to cook with that Mom hasn't got.
(on interact
  (face player)
  (one-of
    (say "Kelp, wasabi, curry. Somebody's mother would know what to do with these.")
    (say "Wasabi with fish. Curry with rings. Kelp with anything."))
  (shop kelp wasabi curry-spice))

(test "what Mom hasn't got"
  (interact)
  (expect (sells kelp))
  (expect (sells wasabi))
  (expect (sells curry-spice)))
