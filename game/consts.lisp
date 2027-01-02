; Names written into script text as {id}: (say "Welcome to {town}!").
; Characters' names need no entry: {rin} is "Rin", from party.lisp.
;
; (const id "text"), pictures in it too, {icon …}.

; What the game itself plays, says and asks, used by name.
;
; Music in battle, unless the monsters have their own, and over cards;
; tracks as in the assets' Audio/Musics.
(const battle-music "17 - Fight")
(const card-music "27 - Chill")

; What grows or lies about, for Forage, on maps with no `forage` of their own:
; items, and how often, out of their sum.
(const forage-anywhere "apple 60, cookie 25, spring-water 15")

; How the elements are written in runes, to be told: (say "{runes-fire}, see?").
(const runes-fire "{icon rt}{icon rw}{icon rx}")
(const runes-ice "{icon bx}{icon bw}{icon bt}")
(const runes-bolt "{icon yt}{icon yx}{icon yw}")
(const runes-rock "{icon yw}{icon yx}{icon yt}")
(const runes-leaf "{icon gx}{icon gt}{icon gw}")
(const runes-steel "{icon rw}{icon rt}{icon rx}")

; Chests, and what's kept in things. A card stays in them till there are
; the Cards to keep it in.
(const chest-empty "It's empty.")
(const chest-code "Locked. The code?")
(const chest-shut "It won't open.")
(const chest-card "Huh? Just a card.")
; A mimic's thoughts.
(const chest-mimic "Open me. Go on. Everybody does.")

; Colours for scenes, (tint evening): how much red, green and blue stays.
(const evening "ffd0a8")
(const night "6878c0")
(const firelight "ff9870")

; Garden squares.
(const soil "Soft soil, good for seeds.")
(const soil-ask "Plant what?")
(const soil-planted "Planted! It'll be ready tomorrow.")
(const soil-growing "Something's growing. It'll be ready tomorrow.")
(const soil-ripened "It shoots up, ripe already!")
(const soil-weeds "You pull out the weeds.")
(const bush "A tough bush. Nothing can grow here unless something is done about it.")
(const bush-burns "The bush burns away!")
(const bush-smashed "Rocks smash the bush to bits!")

; Fishing with no worms left, and with none left of what's in the rod.
(const no-bait "No bait left. The fisher by the river sells worms.")
(const no-slotted-bait "None of the rod's bait left. Change it, or buy some.")
