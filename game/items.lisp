; Items: (item id "Name" "icon" effect "Description" (price n))
;
; - id: name used in scripts, e.g. (give potion)
; - icon: image in assets/ninja-adventure/Items
; - effect: (heal hp), (heal all), key: kept for scripts, not used up, or
;   gear, worn by one party member and raising one of attack, defense or
;   speed: (weapon (attack n)), (armor (defense n)), (accessory (speed n)).
;   A weapon with a SpriteInHand.png next to its icon shows when striking.
;   A weapon may also add a hidden (critical n): n more chances in a hundred
;   of a critical hit, double damage, on top of everyone's 5.
; - price: optional; what shops ask for it, and they buy it back for half.
;   Shops don't sell or buy items without one, like key items.

(item potion "Potion" "Potion/LifePot.png" (heal 30)
  "Restores 30 HP."
  (price 30))

(item onigiri "Onigiri" "Food/Onigiri.png" (heal 10)
  "A rice ball. Restores 10 HP."
  (price 12))

(item medipack "Medipack" "Potion/Medipack.png" (heal all)
  "Restores all HP."
  (price 120))

(item dynamite "Dynamite" "Projectile/Dynamite.png" key
  "Clears rubble. Stand well back.")

(item small-key "Small Key" "Treasure/SilverKey.png" key
  "Opens a locked door.")

(item gold-cup "Gold Cup" "Treasure/GoldCup.png" key
  "From the Demon Cyclops' hall. Proof of a true hero.")

(item ninjaku "Ninjaku" "Weapons/Ninjaku/Sprite.png" (weapon (attack 3) (critical 8))
  "A short, straight ninja blade."
  (price 80))

(item katana "Katana" "Weapons/Katana/Sprite.png" (weapon (attack 4) (critical 15))
  "A samurai's curved sword."
  (price 120))

(item big-sword "Big Sword" "Weapons/BigSword/Sprite.png" (weapon (attack 8))
  "Heavy, and it hits like it."
  (price 400))

(item chain-mail "Chain Mail" "Gear/Armor.png" (armor (defense 4))
  "Iron rings that turn a blade."
  (price 250))

(item guard-ring "Guard Ring" "Gear/Ring.png" (accessory (defense 2))
  "A ring that wards off blows."
  (price 150))

(item swift-boots "Swift Boots" "Gear/Boot.png" (accessory (speed 3))
  "Light boots. Turns come sooner."
  (price 200))
(item Master-Obliterator "Master-Obliterator" "Projectile/Dynamite.png" (weapon (attack 3) (critical 8))
  "A short, straight ninja blade."
  (price 80))