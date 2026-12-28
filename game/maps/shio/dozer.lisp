; A sailor asleep by the mailbox, in the middle of getting his letters out:
; his drawer's code (mailbox.lisp). When Mizuki wants her crew, Frère
; Jacques wakes him, or something cold, and he's off to the Hayate, to
; sleep on there (dozer-aboard).
(on start
  (loop
    (emote sleepy)
    (wait 200)))

(on interact
  (when (and crew-wanted (not dozer-aboard))
    (say "Zzz... five more bells... ding, dang... not yet... zzz")
    (end))
  (one-of
    (say "Zzz... X... down, down... Y... left... any post? ...zzz")
    (say "...X... down, down... mmm... Y, left... it sticks a bit... zzz"))
  (hint code x down down y left))

(on cast scan
  (think "A letter from Mother. It says to go to bed."))

(on song frere
  (if (and crew-wanted (not dozer-aboard))
    (trigger dozer-up)
    (emote dizzy)))
(on song else (emote dizzy))
(on cast ice
  (if (and crew-wanted (not dozer-aboard))
    (trigger dozer-up)
    (say "...brr... who took the blanket... zzz")))

(on event dozer-up
  (lock)
  (emote alert)
  (hop)
  (say "Dozer: Morning bell! I'm up! I was never not up!")
  (run-to gangway)
  (set dozer-aboard))

(test "asleep, till the morning bell; and on deck, asleep again"
  (map shiohama)
  (give pan-flute)
  (learn-song frere)
  (play frere)
  (expect (not (said "never not up")))
  (set crew-wanted)
  (interact)
  (expect (said "ding, dang"))
  (play frere)
  (expect (said "never not up"))
  (expect dozer-aboard)
  (warp shio-ship entrance)
  (at dozer)
  (interact)
  (expect (said "down, down")))

(test "or something cold"
  (map shiohama)
  (set crew-wanted)
  (learn ice)
  (cast ice)
  (expect dozer-aboard))
