; Kenji, the harbourmaster, who counts things. The Hayate waits on him.
(on interact
  (face player)
  ; Who took ship after the shrine.
  (when (and shrine-sumire (not kenji-asked))
    (set kenji-asked)
    (say "A black ship. No papers, no name, four men and a polite one. I put it down as 'rude'."))
  (one-of
    (say "The Hayate sails when the papers say so. The papers say: wait.")
    (say "Fifty-two stairs in Shio. Fifty-two this morning, too. One checks.")
    (say "Nine cats. There were eight in spring. I've asked them. They deny it."))
  (face down))

; The crab walks its mailbox's code (crab.lisp), till it's been opened today.
(on cast scan
  (if tomorrow:mailbox-crab
    (think "Fifty-two. Or was that fifty-three? ...I'll go and check.")
    (think "The crab on the beach. Five steps out, every time. Every time! ...Why five?")))

(test "asked about the black ship, once"
  (set shrine-sumire)
  (interact)
  (expect (said "a polite one"))
  (interact)
  (expect (not (said "a polite one"))))

(test "the crab on his mind, till its mailbox is opened"
  (master scan)
  (at Kenji)
  (cast scan)
  (expect (thought "Why five"))
  (tomorrow mailbox-crab)
  (cast scan)
  (expect (thought "fifty-three")))
