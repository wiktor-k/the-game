; Hakaru, by the sea at Kurogane: he weighed the iron for forty years, and
; measures what he catches now. His Fishing Log is for whoever comes with a
; rod; what was caught before then is in it already.
(on interact
  (face player)
  (if (has fishing-log)
    (one-of
      (say "Hakaru: \"This big\" isn't a number.")
      (say "Hakaru: Measure twice, throw back once."))
    (if (or (has fishing-rod) (worn fishing-rod))
      (do
        (say "Hakaru: A rod! Caught anything? ...No, not with your hands."
             "Write it down. Where, what, how long.")
        (give fishing-log))
      (do
        (say "Hakaru: I weighed iron for forty years. It never jumped back in."))))
  (face right))

(on cast scan
  (think "It was forty-one. I wrote forty-two."))

(test "the Log, for whoever has a rod"
  (at Hakaru)
  (interact)
  (expect (not (has fishing-log)))
  (press b)
  (give fishing-rod)
  (at Hakaru)
  (interact)
  (expect (has fishing-log))
  (at Hakaru)
  (interact)
  (expect (said "Hakaru")))
