; A jar in the elder's house, an apple in it.
(on interact
  (if elder-jar
    (say "An empty jar.")
    (do
      (set elder-jar)
      (give apple))))

(test "an apple, once"
  (at jar)
  (interact)
  (expect (= (count apple) 1))
  (at jar)
  (interact)
  (expect (= (count apple) 1)))
