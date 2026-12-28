; Who's who: a form to fill in for everyone who matters, before they get a
; line, and to look into before every line after that. If a line could be
; anyone's, it's nobody's yet (STORY.md, tip 10).
;
; None of it goes into the game. The editor shows a form over what its
; person says; what's missing or "?" is still to be written, and the build
; says so. `just who-said-it` shows lines without their names, to guess.
;
; (cast id "Name" (field "Text." …) …)
; - id: as in party.lisp, else their object's name on the maps.
; - Name: as it stands before what they say, "Rin: …".
; - grew-up: where, with whom, and what of it stayed with them.
; - wants: for themselves, besides helping.
; - likes, hates: small things they can talk about.
; - bad-at: what they get wrong, again and again.
; - hides: what they'd rather not be asked.
; - changes: from what to what, by what they go through.
; - talks: how; long or short, what about, what they do instead.
; - never: what they'd never say or do.
; - lines: some only they could say.

(cast hiro "Hero"
  (grew-up "In Hinoki, with his mother. He has his grandfather's walk, and had his charm.")
  (wants "The Amulet back. It's all he has of his grandfather.")
  (likes "Okonomiyaki, the river, carrying things for people.")
  (hates "Leaving anyone behind.")
  (bad-at "Saying no. All of Hinoki has found out.")
  (hides "Nothing. He couldn't.")
  (changes "From going where he's sent to choosing where to go.")
  (talks "Not at all. What he does speaks: he looks up, holds out a hand, turns away.")
  (never "Says a word.")
  (lines "(looks up)" "(holds out a hand)" "(turns away)"))

(cast rin "Rin"
  (grew-up
    "In the dojo. She was left behind, small, by nobody knows whom; the master found her and raised her as his own daughter.")
  (wants "To go in front, where nobody can leave without her.")
  (likes "What hits back. Races. Arm wrestling. Takoyaki.")
  (hates "Cards. Waiting. Goodbyes.")
  (bad-at "Keeping her left hand up when she's winning. Being thanked.")
  (hides "That she wonders who left her. When it gets close, she jokes or changes the subject.")
  (changes "?")
  (talks "Short. Acts first, then talks. Jokes when she's scared.")
  (never "Says that she's afraid, or that she'd miss anyone.")
  (lines "One piece. Maybe two." "Us? I punch wood!" "...Fine. But I go in front."))

(cast hana "Hana"
  (grew-up
    "A princess in a faraway land, given to the lotus shrine as a priestess when she was small. Well taught in both places.")
  (wants "Everyone at the shrine safe, and the bells rung in time for supper.")
  (likes "Books. Apples. The hour when the lamps are lit.")
  (hates "Being waited on. Being carried.")
  (bad-at "Asking for something for herself. Raising her voice.")
  (hides "The title, which she doesn't use any more. Asked where she's from: \"across the river\".")
  (changes "From being sorry to come in to giving an order, once, when it counts.")
  (talks
    "Educated: whole sentences, the right word. A little coy: she stops just short of what she means, and looks elsewhere. Sorry more often than she should be.")
  (never "Says princess. Boasts of what she's read.")
  (lines "Hana, of the lotus shrine. I'm sorry to come in like this."
    "They'd be sitting down to supper now." "...Can we walk a little faster?"))

(cast mom "Mom"
  (grew-up "In Hinoki. Her father walked her home along the river, humming.")
  (wants "Him home, in one piece, in time for supper.")
  (likes "A full table. Humming as she works. Cards, once; there's a picture.")
  (hates "An empty bowl. Sweets before the main dish.")
  (bad-at "Saying that she's worried. She cooks instead.")
  (hides "That she knows more about the Amulet than she tells.")
  (changes "From calling it an errand to packing for a journey.")
  (talks "Food, coats, \"dear\". Worries by feeding people.")
  (never "Asks him to stay.")
  (lines "Your allowance, dear. Not all of it on sweets!" "Not in my kitchen!"
    "Sit, dear, sit. There's always a spare bowl in this house."))

(cast elder "Elder"
  (grew-up "In Hinoki, eighty years of it, much of that beside the Hero's grandfather.")
  (wants "To sleep at night, and to win at cards.")
  (likes "Cards. His own jokes. His jar.")
  (hates "Losing. The name Tsukishiro.")
  (bad-at "Paying his debts: he owes Tetsu a sword.")
  (hides "What he knows of Tsukishiro.")
  (changes "The further the party gets, the less he laughs.")
  (talks "Ho! Laughs at his own jokes, answers beside the question. When he doesn't laugh, it matters.")
  (never "Gives a straight answer the first time.")
  (lines "My best people? Ho ho! You walked in with them."
    "And these are for running away. No shame in it, I'm eighty."
    "Tetsu, in Grod. If he asks about a sword, I'm out."))

(cast monk "Master"
  (grew-up "?")
  (wants "Someone who can take the sword off his wall. And Rin back for supper, though he'd not say so.")
  (likes "An even fight. Things that hang straight.")
  (hates "Writing.")
  (bad-at "Telling Rin what he thinks of her. He tells whoever stands next to her.")
  (hides "How proud he is of his daughter.")
  (changes "?")
  (talks "Dry and brief. Praise from him sounds like a complaint.")
  (never "Says well done.")
  (lines "My grandmother hits harder. And she's a pillow." "It never hung straight up there."
    "Rin still drops her left hand when she's winning. Stand on that side of her."))

(cast tetsu "Tetsu"
  (grew-up "At the forge in Grod. Forty years ago he hung the lotus shrine's gate.")
  (wants "Peace, tea, and the money for that sword.")
  (likes "Good iron. Hot tea. Bells.")
  (hates "Orders. Wasted coal.")
  (bad-at "Being retired.")
  (hides "That he'd light the forge again for work worth it.")
  (changes "From a cold forge to a lit one.")
  (talks "Grumbles, and leaves out the small words. Everything is iron, work or a waste of coal.")
  (never "Wishes anyone luck.")
  (lines "Here. Mind your eyebrows." "No orders. My hands retired before I did."
    "And the gate held? Hah. Course it held."))

(cast kagemaru "Kagemaru"
  (grew-up "With his master, who took him in, and trained him well and long.")
  (wants "His master's good word.")
  (likes "Quiet. A clean way out.")
  (hates "Children in the way.")
  (bad-at "Keeping anything from his master.")
  (hides "?")
  (changes "?")
  (talks "Calm, almost kind. Short sentences, as if to someone hurt.")
  (never "Raises his voice, gloats, or says why.")
  (lines "Hold still, and it won't hurt." "Children. Go home." "You run well, shrine maiden. That's enough now."))

; Kagemaru's master, whose face nobody sees yet.
(cast master "???"
  (grew-up "?")
  (wants "What's behind the lotus door. He had the key, and it wouldn't turn.")
  (likes "?")
  (hates "Having to say a thing twice.")
  (bad-at "Waiting, after all these years of it.")
  (hides "That he wept at that door.")
  (changes "?")
  (talks "Slowly. Questions he knows the answer to. From cold to tender in a sentence, and that's worse.")
  (never "Thinks he's doing wrong.")
  (lines "I gave you one word to remember. Which was it?" "Kagemaru. My boy. When did you last eat?"))

(cast sumire "Sumire"
  (grew-up "At the lotus shrine, its oldest now. The Hero's grandfather sat at her table once.")
  (wants "The bells rung, and the seventh bowl filled.")
  (likes "Evenings. Guests.")
  (hates "?")
  (bad-at "Being angry with anyone, even him.")
  (hides "What the door is for.")
  (changes "?")
  (talks "Gently, and past what was asked. Remembers people by how they walk and eat.")
  (never "Hurries.")
  (lines "Ring them kindly. They carry over the river, you know." "Did he ever finish his supper?"
    "Tsukishiro is a long way for a small key."))

(cast Mizuki "Mizuki"
  (grew-up "?")
  (wants "To catch the ship that sails against the wind.")
  (likes "Speed. Cards. Her barnacles, by name.")
  (hates "Standing still.")
  (bad-at "Waiting.")
  (hides "?")
  (changes "?")
  (talks "Dry and short, as if giving orders, and the joke last. The ship's a she with a mind of her own.")
  (never "Says she's worried.")
  (lines "Fastest ship on this coast, standing still." "The day she has both, we're going after that one."
    "Nine days. I've named the barnacles."))

(cast MIKSEN "MIXEN"
  (grew-up "?")
  (wants "To defeat the KING OF THE SLIMES.")
  (likes "?")
  (hates "?")
  (bad-at "?")
  (hides "?")
  (changes "?")
  (talks "Big. The KING OF THE SLIMES in capitals, every time.")
  (never "?")
  (lines "KING OF THE SLIMES, here we come!" "I'll be waiting here. So will HE."))

(cast Knight "Slime-y"
  (grew-up "?")
  (wants "To be in the squad, at last.")
  (likes "Fun places.")
  (hates "Being bored.")
  (bad-at "?")
  (hides "?")
  (changes "?")
  (talks "Two or three words, some of them missing. Very loud or very quiet.")
  (never "?")
  (lines "You going to fun place?" "Yahoo!!!" "Okay..."))
