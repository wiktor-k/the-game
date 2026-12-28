; Kiku, the spice seller: things to cook with that Mom hasn't got. Her
; pepper plant has withered (pepper.lisp); brought back, a pouch of curry
; a day, on her.
(on interact
  (face player)
  (if shio-pepper
    (if tomorrow:shio-curry
      (say "Look at it! It winks at customers.")
      (do
        (say "My pepper! Look at the colour. Here, today's curry is on the plant.")
        (give curry-spice)
        (tomorrow shio-curry)))
    (do
      (one-of
        (say "Kelp, wasabi, curry. My pepper plant's withered, so no pepper. Poor thing needs care.")
        (say "Wasabi with fish. Curry with rings. Kelp with anything. Pepper with nothing, it's dying."))
      (errand pepper "Withered plant" heal-scroll "Kiku's pepper needs some care.")))
  (shop (off here:kiku-off) kelp wasabi curry-spice))

(on cast scan
  (if shio-pepper
    (think "It winked at me first.")
    (think "I talked to it every day. Maybe that's what did it.")))

; What she thinks of, scanned, says which: the pepper winks.
(on song twinkle
  (face player)
  (if shio-pepper
    (do
      (emote love)
      (set here:kiku-off 25)
      (say "Look at it go! It's never winked so fast."))
    (do
      (emote sad)
      (say "I sang it that one every night. It doesn't wink any more."))))

(test "what Mom hasn't got"
  (interact)
  (expect (sells kelp))
  (expect (sells wasabi))
  (expect (sells curry-spice)))

(test "cheaper for the pepper's song, once it's well"
  (give pan-flute)
  (learn-song twinkle)
  (at Kiku)
  (play twinkle)
  (expect (said "doesn't wink"))
  (expect (= here:kiku-off 0))
  (set shio-pepper)
  (play twinkle)
  (expect (said "so fast"))
  (expect (= here:kiku-off 25)))
