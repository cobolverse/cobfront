       >>SOURCE FORMAT FREE
*> Abbreviated combined relations: the subject and the operator carry over.
*> Look at the "Reprinted" tab: every condition comes back fully parenthesised.
IDENTIFICATION DIVISION.
PROGRAM-ID. CONDITIONS.
DATA DIVISION.
WORKING-STORAGE SECTION.
01 A          PIC S9(3) VALUE 2.
01 B          PIC S9(3) VALUE 7.
01 STATUS-CODE PIC X VALUE "A".
   88 ACTIVE  VALUE "A".
   88 CLOSED  VALUE "C" "X".
PROCEDURE DIVISION.
    IF A = 1 OR 2 OR > B
        DISPLAY "A IS 1, 2 OR MORE THAN B"
    END-IF
    IF A NOT > B AND NOT = 0 AND ACTIVE
        DISPLAY "NOT > IS <="
    END-IF
    IF NOT CLOSED AND (A < B OR = 99)
        DISPLAY "88-LEVELS ARE CONDITIONS, A LONE NAME IS NOT"
    END-IF
    EVALUATE TRUE ALSO A
        WHEN ACTIVE ALSO 1 THRU 5
            DISPLAY "EVALUATE ... ALSO ... THRU"
        WHEN OTHER
            CONTINUE
    END-EVALUATE
    STOP RUN.
