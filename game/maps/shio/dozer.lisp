; A sailor asleep by the mailbox, in the middle of getting his letters out:
; the bottom drawer's code (mailbox.lisp).
(on start
  (loop
    (emote sleepy)
    (wait 200)))

(on interact
  (one-of
    (say "Zzz... X... down, down... Y... left... any post? ...zzz")
    (say "...X... down, down... mmm... Y, left... it sticks a bit... zzz"))
  (hint code x down down y left))

(on cast scan
  (think "A letter from Mother. It says to go to bed."))

(on song else (emote dizzy))
