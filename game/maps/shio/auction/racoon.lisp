; Racoon, a dealer, who knows what a lot is worth.
(on interact
  (if here:over
    (do (face player) (say "Racoon: We never met. Same time tomorrow?"))
    (say "Racoon: Pretty words. I sell those too.")))
; Over, he thinks of what's hidden in his corner: a secret chest.
(on cast scan
  (if here:over
    (think "My good gloves, right in the corner here. And nobody's looked.")
    (if here:dark
      (think "I'm not putting my paws on that.")
      (think "About two thirds of a shop's price. Then I fold my arms."))))

; Better at it than anyone who tries.
(on cast steal
  (face player)
  (if (< (money) 50)
    (say "Racoon: I looked in yours first. You need it more than I do.")
    (do
      (take-money 50)
      (emote smug)
      (say "Racoon: Too slow. I'd been in yours already."))))
