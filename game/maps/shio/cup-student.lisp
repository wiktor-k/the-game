; The student from Hinoki's dojo, watching the Shio Cup (ran.lisp) till
; somebody wins it: then he's off home to tell the elder, who holds one of
; his own from then on (village/hinoki-cup.lisp).
(on event cup-cheer
  (emote love))

(on event hinoki-idea
  (emote alarm)
  (wait 40)
  (say "Student: Hyah! Hinoki needs a Cup, too!"
       "Student: I'll tell the elder!")
  (walk-to entrance)
  (set hinoki-cup-told))
