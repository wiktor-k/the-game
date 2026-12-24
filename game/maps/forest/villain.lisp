; Kagemaru, chasing Hana a step behind; beaten, he makes off with the
; Hero's Amulet; see ambush.lisp.
(on start (hide))
(on event appear (show))
(on event chase (wait 12) (run right 18))
(on event strike (stance attack))
(on event turn (stance stand) (emote annoyed))
(on event beaten (stance down) (show))
(on event stare (stance stand) (face player) (emote alert))
(on event snatch (run right 2) (stance attack) (flash) (sound item) (wait 20) (stance stand) (run left 2) (face right))
(on event gone (stance stand) (vanish) (sound door))
