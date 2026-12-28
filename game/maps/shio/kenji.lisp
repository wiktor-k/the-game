; Kenji, the harbourmaster, who counts things. The Hayate waits on him.
(on interact
  (face player)
  ; Who took ship after the shrine.
  (when (and shrine-sumire (not kenji-asked))
    (set kenji-asked)
    (say "A black ship. No papers, no name, four men and a polite one. I put it down as 'rude'."))
  ; The Hayate's papers, for a crew that's all there (mizuki.lisp).
  (when (and crew-wanted (not hayate-paid) (not (has ship-papers)))
    (if (and dozer-aboard pair-aboard (not hand-ashore))
      (do
        (say "Four. Five. Six. The papers say six. ...They say SIX!")
        (hop)
        (sound rock)
        (give ship-papers))
      (say "Papers for six. That isn't six out there, and one of those was counting me."))
    (face down)
    (end))
  (one-of
    (if hayate-sailed
      (say "The Hayate: out, in, out. I'm on my third ledger.")
      (say "The Hayate sails when the papers say so. The papers say: wait."))
    (say "Fifty-two stairs in Shio. Fifty-two this morning, too. One checks.")
    (if shio-ninth-cat
      (say "Eight cats. Eight! There were nine yesterday. I've asked them. They're relieved.")
      (say "Nine cats. There were eight in spring. I've asked them. They deny it.")))
  (face down))

; The crab walks its mailbox's code (crab.lisp), till it's been opened today.
(on cast scan
  (if tomorrow:mailbox-crab
    (think "Fifty-two. Or was that fifty-three? ...I'll go and check.")
    (think "The crab on the beach. Five steps out, every time. Every time! ...Why five?")))

(on cast steal
  (steals (onigiri 55) (smoke-bomb 40) (money 110 30) (spyglass 6)
    (else (face player) (say "Five fingers too many. I count everything.") (face down)))
  (when (success) (say "Eleven things in two pockets. ...Ten. I'll count again.")))

(test "asked about the black ship, once"
  (set shrine-sumire)
  (interact)
  (expect (said "a polite one"))
  (interact)
  (expect (not (said "a polite one"))))

(test "papers for all six, not for two"
  (set crew-wanted)
  (set hand-ashore)
  (interact)
  (expect (said "isn't six"))
  (expect (not (has ship-papers)))
  (set dozer-aboard)
  (set pair-aboard)
  (clear hand-ashore)
  (interact)
  (expect (said "They say SIX"))
  (expect (= (count ship-papers) 1))
  (interact)
  (expect (not (said "isn't six")))
  (expect (= (count ship-papers) 1)))

(test "the crab on his mind, till its mailbox is opened"
  (master scan)
  (at Kenji)
  (cast scan)
  (expect (thought "Why five"))
  (tomorrow mailbox-crab)
  (cast scan)
  (expect (thought "fifty-three")))
