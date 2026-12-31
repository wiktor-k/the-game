; The miner by the mine's entrance.
(on interact
  (face player)
  (say "Careful! Something hisses in the dark further in."
       "I saw a chest up on that ledge, but how do you get up there?")
  (if rubble-cleared
    (say "And one of those slimes was solid gold, I swear. My pick bounced right off.")
    (do
      (say "The stairs down are buried, and my lunch with them. My wife keeps a {icon rock-scroll}rock scroll for that; she walks the {highlight village square}.")
      (errand rubble "The rubble" rock-scroll "Ask the miner's wife for a scroll."))))

(on cast scan
  (think "Up east there's an orb that lit the whole mine once. A spark would do it, if the pipe were whole."))

; His waking song, the first time: the Iron Anklet he can't wear any more.
(on song frere
  (face player)
  (emote love)
  (unless miner-anklet
    (say "Miner: Ha! My old waking song. Here, too heavy for me these days.")
    (set miner-anklet)
    (give iron-anklet)))
(on song else (emote content))

(test "his waking song: the Iron Anklet, once"
  (no-monsters)
  (give pan-flute)
  (learn-song frere)
  (play frere)
  (expect (has iron-anklet))
  (play frere)
  (expect (not (has iron-anklet 2))))

(test "Y brings up the flute where someone listens"
  (no-monsters)
  (give pan-flute)
  (learn-song frere)
  (press y)
  (press a)
  (expect (not (said "Careful")))
  (play frere)
  (expect (has iron-anklet)))

(test "ore at the walls, each piece picked up once"
  (no-monsters)
  (at ore)
  (interact)
  (expect (and (= (count ore) 1) ore-1)))

(test "a gold slime, once the rubble's gone"
  (no-monsters)
  (interact)
  (expect (not (said "solid gold")))
  (set rubble-cleared)
  (interact)
  (expect (said "solid gold")))
