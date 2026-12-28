; Frog, who wants things or doesn't, by its mood that lot.
(on interact
  (if here:over
    (do (face player) (say "Frog: I was never here. Which way is out?"))
    (say "Frog: I don't know what it is. Do you?")))
(on cast scan
  (when here:over (think "Soup.") (end))
  (if (> here:frog-most here:worth)
    (think "Mother isn't here tonight. It's MINE.")
    (if (< here:frog-most (/ (* here:worth 2) 3))
      (think "Is there soup after?")
      (think "Mother's watching. It has to be a bargain."))))

(on cast steal
  (hop)
  (say "Frog: There's a hand in my soup money! It isn't mine!")
  (trigger thief))
