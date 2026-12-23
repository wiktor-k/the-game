; The orb on its iron post at the end of the mine's pipe: a bolt at it
; sends a spark along the pipe, and with both breaks bridged by blocks on
; their plates, the power's on.
(on interact
  (say "A dull glass orb on an iron post.")
  (unless (can-cast bolt)
    (say "The glass is cold. It looks like it wants a spark."))
  (take-spell))

; The spark runs down the pipe, as far as it's whole.
(on cast bolt
  (sound thunder)
  (flash)
  (spark wire)
  (when (and here:pipe-west here:pipe-east)
    (set mine-power)
    (sound rock)))
(on cast else
  (say "Nothing. It wants a spark."))

(test "a bolt at the orb powers the mine once both breaks are bridged"
  (no-monsters)
  (give (thunder-scroll 2))
  ; The east break: a block right, another up three.
  (walk-to 46 8)
  (push right)
  (walk-to 48 9)
  (push up)
  (push up)
  (push up)
  (expect here:pipe-east)
  (walk-to orb)
  (interact)
  (press a)
  (wait 300)
  (expect (not mine-power))
  ; The west one: a block left, then up two.
  (walk-to 46 7)
  (push left)
  (walk-to 44 8)
  (push up)
  (push up)
  (expect here:pipe-west)
  (walk-to orb)
  (interact)
  (press a)
  (wait 300)
  (expect mine-power)
  ; Past the sunk spikes, to the chest.
  (walk-to 40 3)
  (press up 8)
  (interact)
  (expect (has sprout-band)))
