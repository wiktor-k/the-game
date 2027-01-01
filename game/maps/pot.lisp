; A fire or a stove anyone may cook at, by the cookbook: what they've cooked
; before, with Mom (mom.lisp) or Ban (shio/ban.lisp).
(on interact "cook"
  (if (has cookbook)
    (cook-book)
    (say "Cook what? A cookbook would help.")))

(test "by the book, what's in it"
  (interact)
  (expect (said "A cookbook would help"))
  (give cookbook (onigiri 2) fish shrimp)
  (set cooked:sushi)
  (interact)
  (shot cookbook)
  (pick sushi)
  (expect (= (count sushi) 1))
  (expect (= (count onigiri) 1)))
