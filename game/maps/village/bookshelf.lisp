; The bookshelf at home: Mom's old card between the books, once there are
; the Cards to keep it in.
(on interact "read"
  (if mom-card-found
    (say "Mom's old books.")
    (if (has card-case)
      (do
        (say "Between the books, a card... with Mom on it!")
        (set mom-card-found)
        (trigger mom-saw-card))
      (say "Between the books, a little picture of Mom."))))

(test "Mom's card, with the Cards"
  (at bookshelf)
  (interact)
  (expect (said "picture of Mom"))
  (give card-case)
  (at bookshelf)
  (interact)
  (expect (said "with Mom on it"))
  (expect (said "don't play anymore"))
  (at bookshelf)
  (interact)
  (expect (said "old books")))
