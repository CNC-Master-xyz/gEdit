%SAMPLE G71 *
{n10} {note:Sample turned part}
{n20} * - Roughing
{n30} T "TURN1" G17 S1500 *
{n40} G00 G40 G90 X+0 Y+0 Z+50 M3 *
{n50} G01 Z-2 F250 *
{n60} I+10 J+0 *
{n70} G03 X+20 Y+0 DR+ *
{n80} Q10 = (12,5 + 3) * 2 *
{skip}{n90} L1,2 *
{n100} G00 Z+50 M30 *
N99999999 %SAMPLE G71 *
