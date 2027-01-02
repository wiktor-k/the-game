; The cave's other mailbox (see clearing-cards.lisp), the same code:
; scrolls and weapons for next to nothing, those with a scroll burned in, a
; skill of their own or a dark one, apart; and tiles for nothing, nine of each, and
; two of each in one piece.
(on interact "open"
  (code "SHOP, it says. The code?"
    ((up up down down x)
      (loop
        (ask "Which drawer?"
          ("Scrolls"
            (shop (call-scroll 1) (card-scroll 1) (scan-scroll 1) (empty-scroll 1) (haste-scroll 1) (mirror-scroll 1)
                  (sap-scroll 1) (still-scroll 1) (tile-bag 1)))
          ("Weapons"
            (shop (katana 1) (big-sword 1) (dojo-blade 1) (sword 1) (bo-staff 1) (flam-katana 1) (snake-sword 1)
                  (bat-ninjaku 1) (skull-blade 1)))
          ("Rare weapons"
            (shop (lotus-wand 1) (harpoon 1) (ink-harpoon 1) (kraken-spear 1) (cinderbrand 1) (basilisk 1) (bloodwing 1)
                  (skullreaver 1) (study-tome 1) (prayer-wand 1) (night-fang 1) (thorn-blade 1) (wasp-sai 1)
                  (leech-lance 1)))
          ("Tile pack"
            (unless (has tile-bag) (give tile-bag))
            (give (tile-rt 9) (tile-rw 9) (tile-rx 9) (tile-ro 9) (tile-bt 9) (tile-bw 9) (tile-bx 9) (tile-bo 9))
            (give (tile-gt 9) (tile-gw 9) (tile-gx 9) (tile-go 9) (tile-yt 9) (tile-yw 9) (tile-yx 9) (tile-yo 9))
            (give (tile-rd 9) (tile-rp 9) (tile-bd 9) (tile-bp 9) (tile-gd 9) (tile-gp 9) (tile-yd 9) (tile-yp 9))
            (give (tile-ro-rx-rp 2) (tile-ro-rd 2) (tile-bt-bw-bx 2) (tile-bo-bd 2) (tile-bd-bp 2) (tile-gt-gx-gw 2)
                  (tile-go-gp 2) (tile-yx-yt-yw 2))
            (give (tile-yo-yd 2) (tile-yt-yd 2) (tile-rt-rw-bx 2) (tile-gt-gx-yw 2) (tile-ro-gd 2) (tile-bp-yt 2)
                  (tile-rd-yx 2) (tile-bo-gp 2)))
          (else (break)))))
    (else (say "Nothing clicks."))))

(test "each opens by the code"
  (join hana)
  (at clearing-cards)
  (interact)
  (shot clearing-cave)
  (enter (up up down down a))
  (expect (said "Nothing clicks"))
  (interact)
  (enter (up up down down x))
  (expect (and (has card-case) (has-card flam-card) (has-card cyclops-card)))
  (at clearing-shop)
  (interact)
  (enter (up up down down x))
  (answer "Scrolls")
  (expect (sells call-scroll))
  (expect (sells tile-bag))
  (press b)
  (answer "Weapons")
  (expect (sells snake-sword))
  (press b)
  (answer "Rare weapons")
  (expect (sells basilisk))
  (shot clearing-rare)
  (press b)
  (answer "Tile pack")
  (expect (and (has tile-bag) (= (count tile-rt) 9) (= (count tile-yp) 9) (= (count tile-rt-rw-bx) 2)))
  (press b))

(test "Call mastered and the cards to call by, to play on from"
  (join rin)
  (join hana)
  (master call hana)
  (at clearing-cards)
  (interact)
  (enter (up up down down x))
  (expect (has-card cyclops-card)))
