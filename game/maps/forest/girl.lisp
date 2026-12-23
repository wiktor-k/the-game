; Hana, chased: hidden until the ambush (ambush.lisp) brings her out.
(on start (hide))
(on event appear (show))
(on event chase (run right 18) (stance down) (say "Hana: Ah...!"))
(on event rise (stance stand) (run right 1) (join hana) (hide))
(on event joined (goal "Hana's plea" "Take her to the elder."))
