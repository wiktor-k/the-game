; The morning after the dream, once.
(on start
  (if (and shrine-dreamt (not trail-morning))
    (do
      (lock)
      (set trail-morning)
      (spread)
      (wait 60)
      (say "Rin: You were humming in your sleep.")
      (emote dots hana)
      (wait 60)
      (say "Hana: ...Can we walk a little faster?"))
    (hide)))
