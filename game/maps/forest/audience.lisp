; Those at the Burrow's tables, included in their scripts: someone's played
; on the stage (stage.lisp), and they let them know how it went.
(on event performed
  (face up)
  (wait 20)
  (if (= (grade) 4)
    (do (emote love) (notes))
    (if (>= (grade) 2) (emote smile) (emote sleepy))))
