       IDENTIFICATION DIVISION.
       PROGRAM-ID. PP1.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01  WS-LONG PIC X(80) VALUE "THIS LITERAL IS CONTINUED ON T
      -    "HE NEXT LINE".
       COPY REC REPLACING ==:P:== BY ==CUST==
                          LEADING ==FOO== BY ==BAR==
                          TRAILING ==FOO== BY ==BAZ==
                          ==PIC 9(2)== BY ==PIC 9(3)==.
       COPY LIBBOOK OF lib SUPPRESS PRINTING.
       COPY LIBBOOK IN lib
           REPLACING ==LIB-ITEM== BY ==LIB-TWO== =="LIB"== BY =="TWO"==.
       01  WS-N PIC 9(4) VA
      -    LUE 7.
       REPLACE ==WS-OLD== BY ==WS-NEW==
               ==ADD 1 TO== BY ==ADD 2 TO==.
       01  WS-OLD PIC 9(4) VALUE 0.
       PROCEDURE DIVISION.
           ADD 1 TO WS-OLD
           REPLACE ALSO ==DISPLAY "X"== BY ==DISPLAY "Y"==.
           DISPLAY "X" WS-OLD
           REPLACE LAST OFF.
           DISPLAY "X" WS-OLD
           ADD 1 TO WS-OLD
           REPLACE OFF.
           ADD 1 TO WS-NEW
           DISPLAY CUST-NAME CUST-TAG BAR-AMT AMT-BAZ X-SIZE
           DISPLAY LIB-ITEM LIB-TWO WS-LONG WS-N
           STOP RUN.
