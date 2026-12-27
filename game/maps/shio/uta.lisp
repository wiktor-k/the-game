; Uta, an old musician in a town with rules about music. He judges what's
; played to him, and for something played well (an A), teaches Raindrop. What
; he hums is his mailbox's code (mailbox.lisp).
(on start
  (loop
    (one-of (wait 240) (wait 420))
    (hum (a a x a right))
    (hint code a a x a right)))

(on interact
  (face player)
  (one-of
    (say "A head full of songs, and nobody lets me near the water with one.")
    (say "Play me something, if you've got a flute. Indoors it only calls the neighbours."))
  (face down))

; What the tune's for, till his mailbox has been opened today.
(on cast scan
  (if tomorrow:mailbox-musician
    (think "One day I'll play on the pier. One note. A small one.")
    (think "That one's only for my mailbox. Good thing nobody listens.")))

(on song else
  (face player)
  (if (= (grade) 4)
    (do (emote love) (say "Uta: ...That's the one I've been looking for."))
    (if (>= (grade) 2)
      (do (emote smile) (say "Uta: Yes. Come home at the end, and it's a song."))
      (do (emote nervous) (say "Uta: That was certainly notes."))))
  (when (and (>= (grade) 3) (not (knows-song raindrop)))
    (say "Uta: You've earned one of mine. Slow, like drops on a roof. After me.")
    (teach-song raindrop)
    (if (knows-song raindrop)
      (say "Uta: Hear it? Fish bite twice as well in the rain. Not that I'd know.")
      (say "Uta: Slower. Play me something nice, and we'll try again.")))
  (face down))

(test "he judges what's played to him"
  (give pan-flute)
  (at Uta)
  (play (down y down y down y))
  (expect (said "certainly notes"))
  (play (down left right down))
  (expect (said "the one"))
  (expect (said "earned one"))
  (play raindrop)
  (expect (knows-song raindrop)))

(test "his mailbox on his mind, till it's opened"
  (master scan)
  (at Uta)
  (cast scan)
  (expect (thought "only for my mailbox"))
  (tomorrow mailbox-musician)
  (cast scan)
  (expect (thought "on the pier")))
