(on interact
  (face player)
  (say "Welcome! Have a look around.")
  ; Until the mine is safe, no traders come: only what the village makes.
  (if brought-gold-cup
    (do
      (unless shop-restocked
        (set shop-restocked)
        (say "The mine's safe again, so the traders are back. Fresh stock!"))
      (shop apple onigiri cookie yakitori noodles honey roast-meat ginseng spring-water smoke-bomb ninjaku katana
        chain-mail))
    (shop apple onigiri cookie yakitori noodles ginseng spring-water smoke-bomb ninjaku))
  (say "Come again, and mind the monsters!"))

(test "the village's wares across the counter"
  (at shopkeeper)
  (interact)
  (expect (said "Welcome"))
  (expect (up shop))
  (expect (sells ninjaku))
  (expect (not (sells chain-mail))))

(test "the traders back once the mine's safe"
  (set brought-gold-cup)
  (at shopkeeper)
  (interact)
  (expect (said "traders are back"))
  (expect (sells chain-mail)))
