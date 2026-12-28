; The Burrow's bar, behind its counter.
(on interact
  (face player)
  (say "Mole: Welcome to the Burrow. Dirt-cheap, all of it. The cookies are dirt.")
  (shop (off here:mole-off) mud-cookie grub-skewer eye-broth slime-jelly bog-water old-cheese))

; Someone played well on the stage (stage.lisp): a card for his sister's
; club in Shiohama, the Low Tide, once.
(on event performed
  (face right)
  (wait 150)
  (when (and (>= (grade) 2) (not got-club-card))
    (set got-club-card)
    (say "Mole: You've got an ear. My sister keeps a club too, {highlight under the cliff in Shio}. Show them this.")
    (give club-card)
    (errand club "The Low Tide" club-card "A monsters' club under Shio."))
  (face down))

; Scanned: the hatch to Grandpa's cellar, hidden in the far corner.
(on cast scan
  (think "Grandpa's old study is still down there. The hatch was in the far corner, past the owl."))

; Songs played nearby: a happy one's worth something, but asleep he can't
; count.
(on song lullaby
  (emote sleepy)
  (set here:mole-off 50)
  (say "Mole: Mm? Half. Whatever. Leave it on the counter..."))
(on song joy
  (face player)
  (emote smile)
  (set here:mole-off 10))

(test "Scan★ shows the hatch down to the cellar"
  (master scan)
  (walk-to hatch)
  (cast scan-star)
  (press down 40)
  (expect (on-map burrow-cellar)))

(test "monsters' food"
  (give-money 500)
  (interact)
  (expect (sells eye-broth))
  (expect (sells old-cheese))
  (shot burrow-wares))

(test "a card for his sister's club, for a song played well"
  (give pan-flute)
  (at 12 4)
  (play (down y down y down y))
  (expect (not (has club-card)))
  (play (down left right down))
  (expect (= (count club-card) 1))
  (expect (errand club))
  (play (down left right down))
  (expect (= (count club-card) 1)))

(test "a little off for a happy song, half when he nods off"
  (give pan-flute)
  (learn-song joy)
  (learn-song lullaby)
  (at barkeeper)
  (play joy)
  (expect (= here:mole-off 10))
  (play lullaby)
  (expect (said "Whatever"))
  (expect (= here:mole-off 50)))
