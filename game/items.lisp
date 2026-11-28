; Items: (item id "Name" "icon" effect "Description")
;
; - id: name used in scripts, e.g. (give potion)
; - icon: image in assets/ninja-adventure/Items
; - effect: (heal hp) or (heal all)

(item potion "Potion" "Potion/LifePot.png" (heal 30)
  "Restores 30 HP.")

(item onigiri "Onigiri" "Food/Onigiri.png" (heal 10)
  "A rice ball. Restores 10 HP.")

(item medipack "Medipack" "Potion/Medipack.png" (heal all)
  "Restores all HP.")
