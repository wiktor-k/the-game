; The cave's other mailbox (see clearing-cards.lisp), the same code:
; scrolls and weapons for next to nothing, those with a scroll burned in, a
; skill of their own or a dark one, apart; and runes for nothing, nine of each, and
; two of each in one piece.
(on interact "open"
  (code "SHOP, it says. The code?"
    ((up up down down x)
      (loop
        (ask "Which drawer?"
          ("Scrolls"
            (shop (call-scroll 1) (card-scroll 1) (scan-scroll 1) (empty-scroll 1) (haste-scroll 1) (mirror-scroll 1)
                  (sap-scroll 1) (still-scroll 1) (runes 1)))
          ("Weapons"
            (shop (katana 1) (big-sword 1) (dojo-blade 1) (sword 1) (bo-staff 1) (flam-katana 1) (snake-sword 1)
                  (bat-ninjaku 1) (skull-blade 1)))
          ("Rare weapons"
            (shop (lotus-wand 1) (harpoon 1) (ink-harpoon 1) (kraken-spear 1) (cinderbrand 1) (basilisk 1) (bloodwing 1)
                  (skullreaver 1) (study-tome 1) (prayer-wand 1) (night-fang 1) (thorn-blade 1) (wasp-sai 1)
                  (leech-lance 1)))
          ("Rune pack"
            (unless (has runes) (give runes))
            (give (rune-rt 9) (rune-rw 9) (rune-rx 9) (rune-ro 9) (rune-bt 9) (rune-bw 9) (rune-bx 9) (rune-bo 9))
            (give (rune-gt 9) (rune-gw 9) (rune-gx 9) (rune-go 9) (rune-yt 9) (rune-yw 9) (rune-yx 9) (rune-yo 9))
            (give (rune-rd 9) (rune-rp 9) (rune-bd 9) (rune-bp 9) (rune-gd 9) (rune-gp 9) (rune-yd 9) (rune-yp 9))
            (give (rune-ro-rx-rp 2) (rune-ro-rd 2) (rune-bt-bw-bx 2) (rune-bo-bd 2) (rune-bd-bp 2) (rune-gt-gx-gw 2)
                  (rune-go-gp 2) (rune-yx-yt-yw 2))
            (give (rune-yo-yd 2) (rune-yt-yd 2) (rune-rt-rw-bx 2) (rune-gt-gx-yw 2) (rune-ro-gd 2) (rune-bp-yt 2)
                  (rune-rd-yx 2) (rune-bo-gp 2))
            (give (rune-yw-yxyd-yt 2) (rune-rprt-_rw-_rx 2) (rune-bxbd-bw 2) (rune-gpgo-_gx 2)))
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
  (expect (sells runes))
  (press b)
  (answer "Weapons")
  (expect (sells snake-sword))
  (press b)
  (answer "Rare weapons")
  (expect (sells basilisk))
  (shot clearing-rare)
  (press b)
  (answer "Rune pack")
  (expect (and (has runes) (= (count rune-rt) 9) (= (count rune-yp) 9) (= (count rune-rt-rw-bx) 2)))
  (press b))

(test "Call mastered and the cards to call by, to play on from"
  (join rin)
  (join hana)
  (master call hana)
  (at clearing-cards)
  (interact)
  (enter (up up down down x))
  (expect (has-card cyclops-card)))
