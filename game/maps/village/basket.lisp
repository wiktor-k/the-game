(on interact "take"
  (if shop-basket
    (say "Hey! No shoplifting!")
    (do
      (set shop-basket)
      (give (apple 3)))))
