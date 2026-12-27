; Frog, who wants things or doesn't, by its mood that lot.
(on interact
  (say "Frog: I don't know what it is. Do you?"))
(on cast scan
  (if (> here:frog-most here:worth)
    (think "Mother isn't here tonight. It's MINE.")
    (if (< here:frog-most (/ (* here:worth 2) 3))
      (think "Is there soup after?")
      (think "Mother's watching. It has to be a bargain."))))
