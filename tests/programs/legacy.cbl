      * Fixed format, sections, GO TO DEPENDING, ALTER, NEXT SENTENCE,
      * continuation lines and sequence numbers.
000100 IDENTIFICATION DIVISION.                                         LEGACY01
000200 PROGRAM-ID. LEGACY.                                              LEGACY01
000300 DATA DIVISION.                                                   LEGACY01
000400 WORKING-STORAGE SECTION.                                         LEGACY01
000500 01  WS-CHOICE       PIC 9 VALUE 2.                               LEGACY01
000600 01  WS-MSG          PIC X(60) VALUE "A LITERAL THAT GOES PAST COLULEGACY01
000700-    "MN SEVENTY-TWO".                                            LEGACY01
000800 01  WS-N            PIC S9(4) SIGN LEADING SEPARATE VALUE -42.   LEGACY01
000900 01  WS-X            PIC 9(3) VALUE 5.                            LEGACY01
001000 PROCEDURE DIVISION.                                              LEGACY01
001100 START-UP SECTION.                                                LEGACY01
001200 S-1.                                                             LEGACY01
001300     DISPLAY WS-MSG.                                              LEGACY01
001400     DISPLAY WS-N.                                                LEGACY01
001500     IF WS-X > 3 NEXT SENTENCE ELSE DISPLAY "NOT HERE".           LEGACY01
001600     IF WS-X = 1 OR 5 OR 9 DISPLAY "ODD ONE" ELSE DISPLAY "NO".   LEGACY01
001700     GO TO P-1 P-2 P-3 DEPENDING ON WS-CHOICE.                    LEGACY01
001800     DISPLAY "FELL THROUGH".                                      LEGACY01
001900 P-1.                                                             LEGACY01
002000     DISPLAY "P-1".                                               LEGACY01
002100 P-2.                                                             LEGACY01
002200     DISPLAY "P-2".                                               LEGACY01
002300     ALTER P-SWITCH TO PROCEED TO P-4.                            LEGACY01
002400 P-SWITCH.                                                        LEGACY01
002500     GO TO P-3.                                                   LEGACY01
002600 P-3.                                                             LEGACY01
002700     DISPLAY "P-3 (NOT REACHED)".                                 LEGACY01
002800 P-4.                                                             LEGACY01
002900     DISPLAY "P-4 VIA ALTER".                                     LEGACY01
003000     PERFORM OTHER-SEC.                                           LEGACY01
003100     STOP RUN.                                                    LEGACY01
003200 OTHER-SEC SECTION.                                               LEGACY01
003300 O-1.                                                             LEGACY01
003400     DISPLAY "IN OTHER-SEC".                                      LEGACY01
