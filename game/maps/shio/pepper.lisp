; Kiku's pepper plant, withered: Care brings it back, and there's a pouch
; of curry a day for that (kiku.lisp).
(on interact
  (unless (can-cast heal)
    (say "A pepper plant, brown and curled. It's not quite gone."))
  (take-spell))
(on cast heal
  (set shio-pepper)
  (done pepper)
  (say "Leaf by leaf, it uncurls. And flowers. And there: a pepper."))

(test "Care brings it back, and Kiku's grateful daily"
  (at Kiku)
  (interact)
  (press b)
  (expect (errand pepper))
  (at pepper)
  (interact)
  (expect (said "brown and curled"))
  (learn heal)
  (at pepper)
  (cast heal)
  (shot shio-pepper)
  (expect (done pepper))
  (at Kiku)
  (interact)
  (press b)
  (expect (= (count curry-spice) 1))
  (at Kiku)
  (interact)
  (press b)
  (expect (= (count curry-spice) 1)))
