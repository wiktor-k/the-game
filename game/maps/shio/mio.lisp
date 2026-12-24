; Mio, running round the fountain after Ren (ren.lisp). With a flute
; about, she teaches it a nursery rhyme, It's Raining, and it does.
(on start
  (loop
    (run up 1) (wait 20) (run down 2) (wait 20) (run up 1)
    (one-of (wait 30) (wait 90))))

(on interact
  (face player)
  (when (has pan-flute)
    (unless (knows-song raining)
      (say "A flute! We know one. It's for when you don't want to weed the garden. Play it after me!")
      (teach-song raining)
      (if (knows-song raining)
        (say "Now play it outside. Don't tell Grandma it was us.")
        (say "Nooo, listen. Again!"))
      (end)))
  (if shio-fish-solved
    (say "We gave the pearls back. Most of them.")
    (one-of
      (say "Ren's a sea monster. I'm a bigger one.")
      (say "Pearls! In Nori's fish bucket! Don't tell Grandma."))))

; Ren hurried along (ren.lisp): off after him, too late.
(on event race
  (emote alert)
  (wait 30)
  (run down 2)
  (emote angry)
  (run up 2))

(on song raining (emote grin))

(on cast scan
  (think "If I hold my breath, I'm invisible."))

(test "It's Raining, learnt from her"
  (at Mio)
  (interact)
  (expect (not (knows-song raining)))
  (give pan-flute)
  (at Mio)
  (interact)
  (play raining)
  (expect (knows-song raining)))
