; Akane's gran, out at the table with everyone home. She has a cookbook for
; them, the big pot the first thing in it.
(on interact
  (face player)
  (unless (has cookbook)
    (say "Gran: Eaten? Good. Then you'll want this.")
    (give cookbook)
    (set cooked:hot-pot)
    (say "Gran: The big pot's on page one. You can add the ones you know already.")
    (face down)
    (end))
  (say "Gran: Sit, sit! There's enough for nine.")
  (face down))
(on cast heal
  (emote love)
  (say "Gran: From both sides, now! I'll live to a hundred."))
(on cast else)
(on cast scan
  (think "Six bowls out, and six bowls back. That's how it ought to be."))

(test "her cookbook, once, with the big pot in it"
  (set akane-saved)
  (set kurogane-home)
  (at Gran-out)
  (interact)
  (expect (has cookbook))
  (expect (said "page one"))
  (expect cooked:hot-pot)
  (at Gran-out)
  (interact)
  (expect (said "enough for nine")))
