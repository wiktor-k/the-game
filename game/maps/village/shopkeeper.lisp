(on interact
  (face player)
  ; What's going round, once a visit.
  (unless here:shopkeeper-news
    (set here:shopkeeper-news)
    (if shrine-sumire
      (say "Tsukishiro? There's a trader from there, buys every old charm I get. Never haggles.")
      (when met-hana
        (say "A shrine maiden, in here? We don't get many. We don't get any."))))
  (say "Welcome! Have a look around.")
  ; Until the mine is safe, no traders come: only what the village makes.
  (if brought-gold-cup
    (do
      (unless shop-restocked
        (set shop-restocked)
        (say "The mine's safe again, so the traders are back. Fresh stock!"))
      (shop (off here:shopkeeper-off) apple onigiri cookie yakitori noodles honey roast-meat ginseng spring-water smoke-bomb ninjaku katana
        chain-mail))
    (shop (off here:shopkeeper-off) apple onigiri cookie yakitori noodles ginseng spring-water smoke-bomb ninjaku))
  (say "Come again, and mind the monsters!"))

(on cast steal
  (steals (apple 70) (honey 25) (money 150 20) (ninjaku 10)
    (else (face player) (say "Come again! With money, next time.")))
  (when (success) (say "Thank you! Come again!")))

; What he'd come down for, only he knows.
(on cast scan
  (think "Twenty years on Thursday. What was it they played, when she walked in?"))

(on song bridal
  (face player)
  (emote love)
  (set here:shopkeeper-off 25)
  (say "The very one! Go on, look around, and never mind the price tags."))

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

(test "cheaper for the song he can't remember"
  (give pan-flute)
  (master scan)
  (at shopkeeper)
  (cast scan)
  (expect (thought "when she walked in"))
  (learn-song bridal)
  (play bridal)
  (expect (said "price tags"))
  (expect (= here:shopkeeper-off 25))
  (give-money 40)
  (interact)
  (shot haggled))
