; The stone frog: a save point that takes offerings. An apple heals the
; party; the Gold Cup takes them to Grod, and stays theirs.
(on talk
  (if frog-spoke
    (do (clear frog-spoke)
        (say "Ribbit. The pond never hurries, yet the lilies always bloom."))
    (do (set frog-spoke)
        (say "Ribbit. Even the longest road is crossed one hop at a time.")))
  (ask "What brings you here?"
    ("Save" (save))
    ("Offer"
      (use apple gold-cup)
      (if (picked apple)
        (do (sound rest)
            (heal)
            (wait 48)
            (take apple)
            (say "The frog gulps down the apple. Ribbit!"))
        (do (say "The cup glows in the frog's eyes...")
            (sound revive)
            (warp grod entrance))))
    ("Nothing")))
