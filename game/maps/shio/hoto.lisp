; Hoto, the tame Flam that keeps Yaki's kiln going.
(on start
  (loop
    (wander 1)
    (one-of (wait 60) (wait 120))))

(on interact
  (say "A tame Flam. It crackles, pleased with itself."))

; Yaki forges (yaki.lisp): his part of it.
(on event kiln-roars
  (emote star)
  (dance 90))

(on cast scan
  (think "Warm. Warm warm. Warm!"))
