; Skills, learnt from scrolls in a weapon's slots (items.lisp: a scroll's
; (teaches id)). Battles won teach them their monsters' AP; once a scroll
; has had what its skill needs, the character knows it and the scroll
; crumbles away.
;
; (spell id "Name" what (mp n) (learn n) "About.")
; - what: (fire n), (ice n), (thunder n) or (rock n), damage to one foe;
;   or (heal n), HP to one of the party.
; - mp: what casting it costs once learnt; while it's being learnt, more
;   (twice at first), and it's weaker (half at first) and may fizzle.
; - learn: the AP to learn it; faster in an element the character is at
;   home in (party.lisp's affinity), which learning it moves their way.
; - (rank n), optional: how long until the caster's next turn, 1 to 8, as
;   in Final Fantasy X: 3 (as an attack) unless given, 2 for something
;   quick, up to 8 for something mighty. A wait of rank/3 times their usual.
;
; (tech id "Name" (hit n) (mp n) (learn n) "About.")
; - a technique: a strike at one foe, n in a hundred of a plain attack's
;   damage, its defense counting; no element, so it moves no affinity.
;   Learnt and cast like a spell, rank too, but only in battle.
;
; (gain id "Name" what (learn n) "About.")
; - what: (attack n), (defense n), (speed n), (max-hp n) or (max-mp n),
;   more of it for good; while it's being learnt, as much of it as is
;   learnt. Learnt again and again, each time half as slow again as the
;   first.
;
; Names: 11 letters at most, as the scrolls'.

(spell fire "Fire" (fire 40) (mp 4) (learn 150) "A burst of flame.")
(spell ice "Ice" (ice 50) (mp 5) (learn 160) "A blast of frost.")
(spell bolt "Bolt" (thunder 60) (mp 6) (learn 180) "A crack of lightning.")
(spell rock "Rock" (rock 45) (mp 5) (learn 160) "A falling boulder.")
; Care: leaf magic. Its id stays heal, for saves.
(spell heal "Care" (heal 30) (mp 4) (learn 120) "Leaf magic that heals.")

; The master's, for Rin: quicker than a plain attack, and harder.
(tech quick-draw "Quick Draw" (hit 150) (mp 3) (learn 120) (rank 2) "A cut faster than the eye.")

(gain fury "Fury" (attack 3) (learn 100) "Hits harder, for good.")
(gain wall "Wall" (defense 6) (learn 100) "Shrugs off hits, for good.")
(gain dash "Dash" (speed 2) (learn 150) "Moves sooner, for good.")
(gain mind "Mind" (max-mp 5) (learn 100) "More MP, for good.")
(gain life "Life" (max-hp 15) (learn 100) "More HP, for good.")
