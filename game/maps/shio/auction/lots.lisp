; What's on the table: `icon` here:lot, whatever item that is, gone while
; it's none. No two the same in an evening.
(on interact "look"
  (describe here:lot))

; here:worth is what a shop asks, or what's written beside it here;
; here:dark, bad for whoever wears it; here:rare, no shop has it. Some gear's
; unknown, and what it's worth is what it is: Racoon's bids tell, and he
; makes none on what's dark.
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
    (if (chance 40)
      (one-of
        (do (set here:lot unknown:sprout-band) (set here:worth (price sprout-band)))
        (do (set here:lot unknown:dew-ring) (set here:worth (price dew-ring)))
        (do (set here:lot unknown:spyglass) (set here:worth (price spyglass)))
        (do (set here:lot unknown:swift-boots) (set here:worth (price swift-boots)))
        (do (set here:lot unknown:brawl-band) (set here:worth (price brawl-band)) (set here:dark))
        (do (set here:lot unknown:leech-lance) (set here:worth 400) (set here:dark)))
      (one-of
        (set here:lot ginseng)
        (set here:lot sprout-band)
        (set here:lot dew-ring)
        (set here:lot spyglass)
        (set here:lot gold-turnip)
        (set here:lot swift-boots)
        (set here:lot ink-charm)
        (do (set here:lot brawl-band) (set here:dark)))))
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
      (if (chance 40)
        (one-of
          (do (set here:lot unknown:storm-ring) (set here:worth (price storm-ring)))
          (do (set here:lot unknown:pearl-ring) (set here:worth (price pearl-ring)))
          (do (set here:lot unknown:coral-ring) (set here:worth (price coral-ring)))
          (do (set here:lot unknown:harpoon) (set here:worth (price harpoon)))
          (do (set here:lot unknown:wasp-sai) (set here:worth 500) (set here:dark))
          (do (set here:lot unknown:thorn-blade) (set here:worth 800) (set here:dark)))
        (one-of
          (set here:lot storm-ring)
          (set here:lot pearl-ring)
          (set here:lot coral-ring)
          (set here:lot harpoon)))))
  (when (= here:worth 0) (set here:worth (price here:lot))))

(on cast steal (trigger thief))

(test "a lot nobody knows says nothing"
  (interact)
  (set here:lot unknown:thorn-blade)
  (at lot)
  (interact)
  (expect (said "Who knows"))
  (shot auction-unknown)
  (expect (= (price here:lot) (price unknown:dew-ring))))
