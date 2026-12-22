; Kagemaru, chasing Hana a step behind; see ambush.lisp.
(on start (hide))
(on event appear (show))
(on event chase (wait 12) (run right 18))
(on event strike (stance attack))
(on event turn (stance stand) (emote annoyed))
(on event took-amulet (set amulet-stolen))
