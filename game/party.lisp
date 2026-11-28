; Characters who can be in the party; the first one starts in it. Scripts
; add others with (join id).
;
; (character id "Name" "Sprite" (hp now max) (mp now max) (attack n) (defense n))
; - id: name used in scripts, e.g. (join rin)
; - Sprite: a folder in assets/ninja-adventure/Actor/Character; its
;   SpriteSheet.png walks on the map, Faceset.png shows in the menu.

(character hiro "Hiro" "NinjaBlue" (hp 64 100) (mp 10 10) (attack 12) (defense 8))
(character rin "Rin" "Samurai" (hp 90 90) (mp 24 24) (attack 10) (defense 6))
