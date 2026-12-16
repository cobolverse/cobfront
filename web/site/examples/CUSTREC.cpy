       01  :PFX:-REC.
           05  :PFX:-ID        PIC 9(6).
           05  :PFX:-NAME      PIC X(30).
           05  TMP-TOTAL       PIC S9(7)V99 COMP-3.
           05  :PFX:-STATUS    PIC X.
               88  :PFX:-OPEN  VALUE "O".
