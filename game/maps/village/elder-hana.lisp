; Hana meets the elder, once: walking in with her, the party hears out her
; plea; the elder says they're the help she came for, and has her wake the
; Gold Cup for the frog (frog.lisp), the way to Grod.
(on start (unless (and (in-party hana) (not met-hana)) (hide)))
(on touch
  (lock)
  (hide)
  (spread)
  (wait 20)
  (say "Elder: Back so soon? And who is this young lady?")
  (say "Hana: I'm Hana, from the lotus shrine across the river. Elder, I've come to ask for your help."
    "Dark forces swarm the shrine, and a ninja called Kagemaru hunts what it guards."
    "Please, lend me your best people to protect it.")
  (say "Elder: My best people? Ho ho!"
    "My most ambitious ones are standing right beside you.")
  (emote gasp hana)
  (say "Hana: Them? They saved my life, yes... but they're so young!")
  (emote alarm rin)
  (say "Rin: Wait, us? Elder, we're no shrine guards!")
  (say "Elder: There's more to you two than meets the eye. Far more than you know."
    "Rin, haven't you always wanted to train beyond the dojo? You'll find no better chance.")
  (emote dots rin)
  (wait 40)
  (say "Rin: ...Well. When you put it like that.")
  (when amulet-stolen
    (emote sad hiro)
    (say "Elder: And you, my boy. Your family's amulet, in that ninja's hands?"
      "Then you have your own reason to go."))
  (when (has gold-cup)
    (say "Elder: Hana, would you hold the Gold Cup for a moment?"
      "It was blessed at the lotus shrine long ago. Only a shrine maiden can wake it.")
    (sound revive)
    (flash)
    (emote star hana)
    (say "The cup glows warm in Hana's hands.")
    (set gold-cup-awake)
    (say "Elder: Offer it to the stone frog, and it will carry you over the mountains to Grod."))
  (say "Elder: In Grod, find my old friend Tetsu. A smith, once."
    "He knows more of dark forces than anyone.")
  (say "Rin: Grod, then. Let's go!")
  (set met-hana)
  (trigger hana-heard))

; Songs played nearby.
(on song sun (face player) (emote smile))

(test "walking in with Hana, heard out once; she wakes the Gold Cup"
  (map house-elder)
  (join rin)
  (give gold-cup)
  (set amulet-stolen)
  (warp house-elder entrance)
  (wait 40)
  (press up 30)
  (expect (not met-hana))
  (join hana)
  (warp house-elder entrance)
  (wait 40)
  (press up 30)
  (interact)
  (expect (said "best people"))
  (expect (said "so young"))
  (expect (said "amulet"))
  (expect (said "glows"))
  (expect (said "Tetsu"))
  (expect (and gold-cup-awake met-hana))
  (expect (goal "Tetsu in Grod"))
  (expect (errand amulet))
  (warp house-elder entrance)
  (wait 40)
  (press up 30)
  (interact)
  (expect (not (said "best people"))))
