; What's on the table: `icon` here:lot, whatever item that is, gone while
; it's none. No two the same in an evening.
(on interact "look"
  (describe here:lot))

; here:worth is what a shop asks, or what's written beside it here;
; here:dark, bad for whoever wears it; here:rare, no shop has it.
(on event pick-lot
  (set here:worth 0)
  (clear here:rare)
  (clear here:dark)
  (when (= here:n 1)
    (one-of
      (set here:lot honey)
      (set here:lot spring-water)
      (set here:lot bog-water)
      (set here:lot sushi)
      (set here:lot ramen)
      (set here:lot katana)
      (set here:lot thunder-scroll)
      (set here:lot old-cheese)
      (set here:lot guard-ring)
      (do (set here:lot iron-anklet) (set here:dark))))
  (when (= here:n 2)
    (one-of
      (set here:lot ginseng)
      (set here:lot sprout-band)
      (set here:lot dew-ring)
      (set here:lot spyglass)
      (set here:lot gold-turnip)
      (set here:lot swift-boots)
      (set here:lot ink-charm)
      (do (set here:lot brawl-band) (set here:dark))))
  (when (= here:n 3)
    (if (chance 40)
      (do
        (set here:rare)
        (one-of
          (do (set here:lot haste-scroll) (set here:worth 600))
          (do (set here:lot double-scroll) (set here:worth 800))
          (do (set here:lot star-qube) (set here:worth 700))
          (do (set here:lot golden-egg) (set here:worth 300))
          (do (set here:lot leak-scroll) (set here:worth 250) (set here:dark))
          (do (set here:lot sloth-scroll) (set here:worth 300) (set here:dark))
          (do (set here:lot thorn-blade) (set here:worth 800) (set here:dark))
          (do (set here:lot night-fang) (set here:worth 900) (set here:dark))))
      (one-of
        (set here:lot storm-ring)
        (set here:lot pearl-ring)
        (set here:lot coral-ring)
        (set here:lot harpoon))))
  (when (= here:worth 0) (set here:worth (price here:lot))))

(on cast steal (trigger thief))
