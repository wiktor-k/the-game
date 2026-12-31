; What the snake in the Burrow and his brother in the Low Tide do with cards,
; included by both: cards for their scales, a row of the Cards for more,
; scales for their wares, and a game for those with scales to show. It's one
; business: a row's paid for once, the prize for every card there is given
; once, and a card one of them won can be won back from the other.
;
; Each says it his own way, in consts: hello, found (cards set free),
; whole-row (then what it's worth), thanks, every-card and prize, and after a
; game beaten, winner and nobody.

(const give-cards "Give cards")
(const leave "Leave")
(const play "Play")
(const wares "Wares")

(on interact
  (face player)
  (unless star-qube-given
    (errand snake "Snake's cards" card-case "The snake pays for cards, in scales."))
  ; Cards the player set free, having too many, end up here.
  (when (freed-cards)
    (say "{found}")
    (pay-freed))
  ; A full row of the Cards, once each (cards.lisp says for how much), as
  ; long as the bag holds that many more scales.
  (each-row
    (when (and (has-card {cards}) (not snake-row-{row}) (<= (+ (count scale) {scales}) 250))
      (say "{whole-row} For that, {scales} scales.")
      (set snake-row-{row})
      (give (scale {scales}))))
  (say "{hello}")
  (loop
    (ask ""
      ; Cards for scales; a full set wins its prize, once.
      ("{give-cards}"
        (give-cards)
        (say "{thanks}")
        (when (and (all-cards) (not star-qube-given))
          (say "{every-card}" "{prize}")
          (set star-qube-given)
          (done snake)
          (give star-qube)))
      ("{wares}"
        (shop-scales (ginseng 8) (fire-scroll 12) (ice-scroll 12) (thunder-scroll 12) (rock-scroll 12)
                     (heal-scroll 25) (scan-scroll 15) (empty-scroll 20) (card-scroll 50)))
      ; A game only for those with scales to show: 20, kept.
      (when (and (has scale 20) (enough-cards))
        ("{play}"
          (cards snake (deck zero-card mushroom-card bat-card spider-card snake-card owl-card eye-card) (skill 2))
          (if (success)
            (say "{beaten}")
            (if (failure)
              (say "{winner}")
              (say "{nobody}")))))
      ("{leave}" (break)))))
