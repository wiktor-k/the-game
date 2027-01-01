; A fire or a stove anyone may cook at: two things put together, or a dish
; from the cookbook.
(on interact "cook" (cook))

(test "two things make a dish, and then it's by the book"
  (give (onigiri 2) fish shrimp)
  (interact)
  (pick onigiri)
  (pick fish)
  (expect (said "Sushi!"))
  (expect (= (count sushi) 1))
  (expect cooked:sushi)
  (give cookbook)
  (interact)
  (answer "By the book")
  (shot cookbook)
  (pick sushi)
  (expect (= (count sushi) 2))
  (expect (= (count shrimp) 0))
  (expect (= (count onigiri) 0)))

(test "something new, with the book too, or nothing"
  (give cookbook onigiri egg)
  (interact)
  (answer "Something new")
  (pick egg)
  (pick onigiri)
  (expect (has tamago-sushi))
  (interact)
  (answer "Nothing"))
