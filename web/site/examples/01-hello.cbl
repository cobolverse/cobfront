       IDENTIFICATION DIVISION.
       PROGRAM-ID. HELLO.
      * Fixed format: sequence area, indicator column, area A and B.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01  WS-NAME     PIC X(10) VALUE "WORLD".
       01  WS-COUNT    PIC 9(3)  VALUE 0.
       PROCEDURE DIVISION.
       MAIN-PARA.
           PERFORM 3 TIMES
               ADD 1 TO WS-COUNT
               DISPLAY "HELLO, " FUNCTION TRIM(WS-NAME) " #" WS-COUNT
           END-PERFORM
           STOP RUN.
